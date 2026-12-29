//! A replay of retained tick-lake history yields the decisions the
//! original session made (R12-TICK-9006).
//!
//! `tick_replay.rs` and the lake suites prove that the lake reproduces
//! events, books and fills. None of them proves the claim a desk relies on
//! when it replays a session to explain what the cell did: that a cell fed
//! the retained history decides as the original did. A book that rebuilds
//! correctly is necessary for that and not sufficient. The cell decides
//! from its decoder's output, its sequencer, its features and its own fills,
//! and a replay that skipped any of them would rebuild the book and still
//! explain nothing.
//!
//! So the session runs twice through `run_pass`'s own decide-act-reconcile
//! step. The original run takes its market view from the simulated venue
//! through `SimulatedFeed`, and every pass's applied ticks are sealed by the
//! drain's production `LakeSink`. The replay runs a fresh cell, built
//! identically, that sees the market only as `qip_storage::lake_history`
//! reads it back. Those ticks go through `ReplayFeed` and the feed's own
//! decoder. The venue the replay sends to is a second simulator with the
//! same seed and the same exogenous seeding. That is the fill model, and it
//! is not a market view: the replayed cell never reads it.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::market_event::MarketEvent;
use qip_contracts::message::MarketMessage;
use qip_contracts::policy::{GrantManifest, PolicyPayload, Slot};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::hash::sha256_hex;
use qip_core::ids::ObjectId;
use qip_core::lineage::Lineage;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Decimal, EventId, ManualClock, dec};
use qip_edge::cell::{Cell, CellConfig, PricingPolicy};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::policy::VerifiedPolicy;
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::assemble;
use qip_edge_node::event_fabric::drain::{LakeSink, Sink, default_retention, deployed_lake_sink};
use qip_edge_node::feed::{ReplayFeed, SIMULATED_DATASET, SimulatedFeed};
use qip_edge_node::gateway::SimulatedGateway;
use qip_edge_node::pass::{PassOutcome, PassStats, run_pass, run_replay_pass};
use qip_events::AnyEvent;
use qip_events::event_fabric::bindings::MARKET_EVENT_APPLIED;
use qip_events::event_fabric::codec::{Batch, MessageType, PayloadCodec, Record};
use qip_events::event_fabric::policy::QosClass;
use qip_execution_engine::creation::{
    CreationAction, CreationAuthority, CreationPermissions, CreationRequest,
};
use qip_execution_engine::order::Side;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::Metrics;
use qip_orderbook::venue::VenueState;
use qip_storage::lake::Lake;
use qip_storage::lake_codec::SegmentCodec;
use qip_storage::lake_history::HistoryQuery;
use qip_storage::{BlobStore, FileBlobStore, MemoryBlobStore};
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::StrategyCompiler;
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CELL: &str = "replay-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const STRATEGY: &str = "always-enter";
const ENVELOPE_KEY: &[u8] = b"lake-replay-envelope-key";
/// The simulator's seed, the same for the original venue and the replay's.
const SEED: u64 = 7;
/// The session's passes, one second apart.
const PASSES: std::ops::Range<i64> = 10..40;

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn object() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

/// A grant bounded as the centre's issuer bounds every grant, signed.
fn grant() -> Result<VerifiedEnvelope> {
    let unsigned = CapitalEnvelope::new(
        StrategyId::new(STRATEGY),
        CELL,
        dec!("1000000"),
        dec!("100000"),
        dec!("50000"),
        vec![venue()],
        t(0),
        t(36_000),
        "alice@example.com",
        "unsigned",
    )?;
    let capital = unsigned.gross_limit();
    let unsigned = unsigned.with_exposure(qip_contracts::capital::ExposureBounds::bounded(
        2_500,
        Decimal::ONE,
        capital,
    )?)?;
    let loss_limit = unsigned.loss_limit();
    let unsigned = unsigned.with_drawdown(qip_contracts::DrawdownBounds::bounded(
        loss_limit, None, None,
    )?)?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(unsigned.signed(signature), ENVELOPE_KEY, CELL, t(1))
}

/// The cell, built the same way every time it is called: a strategy whose
/// one rule always holds and rests at mid, so every pass decides something
/// and the price it decides depends on the book. The clock is a fixed
/// manual one, so nothing the cell stamps can differ between two builds.
fn cell() -> Result<Cell> {
    cell_at(Arc::new(ManualClock::new(t(0))))
}

fn cell_at(clock: Arc<ManualClock>) -> Result<Cell> {
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    let node = assemble(config, features, clock, allocation, None)?;
    let mut cell = node.cell;
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(STRATEGY), object(), Duration::from_secs(30))
        .with_rule(Rule::new(
            "always",
            SignalKind::Enter,
            Expr::Flag(true),
            Expr::Exact(dec!("1")),
            Expr::Statistic(0.5),
            10,
        ));
    let compiled = compiler.compile(&spec)?;
    cell.deploy_with_pricing(
        compiled,
        compiler.into_program(),
        grant()?,
        PricingPolicy::rest_at_mid(Duration::from_secs(5))?,
    )?;
    let mut payload = PolicyPayload::unproduced(1, CELL, t(5));
    payload.capital_grants = Slot::produced(
        GrantManifest {
            live_grants: vec![grant()?.signature().to_string()],
        },
        t(5),
    );
    let policy = VerifiedPolicy::verify(payload.signed(ENVELOPE_KEY)?, ENVELOPE_KEY, CELL, t(5))?;
    cell.apply_policy(policy, t(5))?;
    Ok(cell)
}

/// The simulated venue, permitted to list and seed the instrument, with
/// the touch every session opens on.
fn simulated_venue() -> Result<SimulatedGateway> {
    let mut permissions = CreationPermissions::new();
    for action in [
        CreationAction::Create,
        CreationAction::List,
        CreationAction::Seed,
    ] {
        let request = CreationRequest::new(action, VENUE, object().as_str(), "paper");
        for authority in CreationAuthority::ALL {
            permissions.record(authority, &request, "test fixture")?;
        }
    }
    let mut gateway = SimulatedGateway::new(venue(), SEED, t(0))?
        .with_listing_permissions(permissions, "paper")?;
    gateway.seed_touch(&object(), Side::Buy, dec!("99"), dec!("500"), t(1))?;
    gateway.seed_touch(&object(), Side::Sell, dec!("101"), dec!("400"), t(1))?;
    Ok(gateway)
}

/// The exogenous seeding of pass `second`, applied to whichever venue the
/// run sends to: the touch moves every pass and an ask comes and goes, so
/// the book the replay must reproduce is not the first one.
fn seed(gateway: &mut SimulatedGateway, second: i64) -> Result<()> {
    let bid = dec!("99") - Decimal::from(second % 3);
    gateway.seed_touch(&object(), Side::Buy, bid, dec!("500"), t(second))?;
    if second % 4 == 0 {
        gateway.seed_touch(&object(), Side::Sell, dec!("101"), dec!("300"), t(second))?;
    }
    Ok(())
}

/// What a pass decided, rendered whole: every order, fill, refusal, signal
/// and cancellation in the cell's report, every requote and every break.
/// The feed's own tally is left out on purpose. The live feed counts the
/// instruments the venue lists and the replay counts the instruments that
/// ticked, and that tally is not a decision.
fn decided(outcome: &PassOutcome) -> String {
    match outcome {
        PassOutcome::Ran {
            report,
            requotes,
            breaks,
            ..
        } => format!("ran {report:?} requotes {requotes:?} breaks {breaks:?}"),
        PassOutcome::Halted { fills, .. } => format!("halted fills {fills:?}"),
    }
}

/// One pass's applied ticks as the spool carries them to the drain.
fn batch_of(events: &[MarketEvent], pass: i64) -> Result<Batch> {
    let records = events
        .iter()
        .map(|event| {
            let payload = serde_json::to_value(event)?;
            let payload_hash = sha256_hex(qip_core::canonical::canonical_json(&payload).as_bytes());
            let id = format!("{CELL}/{pass}/{}", event.origin().sequence);
            Record::from_any_event(
                &AnyEvent {
                    event_id: EventId::from_string(id.clone()),
                    topic: MARKET_EVENT_APPLIED.topic,
                    schema_version: MARKET_EVENT_APPLIED.schema_version,
                    occurred_at: event.event_time(),
                    recorded_at: event.receive_time(),
                    sequence: 0,
                    lineage: Lineage::root(
                        qip_core::lineage::CorrelationId::from_string("c-1"),
                        "test",
                    ),
                    idempotency_key: Some(id),
                    payload,
                    payload_hash,
                },
                PayloadCodec::CanonicalJson,
            )
        })
        .collect::<Result<Vec<_>>>()?;
    Batch::new(
        MessageType::Data,
        QosClass::P2MarketJournal.batch_schema_id(),
        1,
        PayloadCodec::CanonicalJson,
        records,
    )
}

/// What a run decided, and the journal it left.
struct Run {
    decisions: Vec<String>,
    orders: usize,
    /// Every journal entry's sequence, instant and decision. The journal
    /// holds decisions a pass report does not carry, such as the venue
    /// chosen for each signal and the candidates it was chosen from.
    journal: Vec<String>,
    journal_digest: String,
    /// Every message the cell's decoder normalized the feed's bytes into,
    /// in pass and decode order.
    normalized: Vec<MarketMessage>,
    /// The cell's book for the instrument at the session's end.
    book: Option<String>,
}

impl Run {
    fn of(
        cell: &Cell,
        decisions: Vec<String>,
        orders: usize,
        normalized: Vec<MarketMessage>,
    ) -> Self {
        let entries = cell.journal().entries();
        Self {
            decisions,
            orders,
            journal: entries
                .iter()
                .map(|entry| {
                    format!(
                        "{} {} {:?}",
                        entry.sequence,
                        entry.at.as_nanos(),
                        entry.decision
                    )
                })
                .collect(),
            journal_digest: entries
                .last()
                .map(|entry| entry.digest.clone())
                .unwrap_or_default(),
            normalized,
            book: cell.book_digest(&venue(), &object()),
        }
    }
}

/// The original session: the cell's market view from the simulated venue,
/// every pass's applied ticks sealed into `lake` by the drain's `LakeSink`.
/// Returns what it decided and how many ticks it sealed.
/// The cell discards its book at `second`, as an abandoned sequence gap
/// would leave it — exogenous to both runs, like the venue's seeding.
fn discard_at(cell: &mut Cell, discard: Option<i64>, second: i64) {
    if discard == Some(second) {
        let mut discarded = VenueState::aggregated(object(), venue(), VenueStatus::Open);
        discarded.reset("a sequence gap was abandoned");
        cell.track(discarded);
    }
}

fn original_session(lake: &Arc<MemoryBlobStore>) -> Result<(Run, usize)> {
    original_session_discarding(lake, None)
}

fn original_session_discarding(
    lake: &Arc<MemoryBlobStore>,
    discard: Option<i64>,
) -> Result<(Run, usize)> {
    let mut cell = cell()?;
    let mut gateway = simulated_venue()?;
    let mut feed = SimulatedFeed::new(venue());
    feed.attach(&mut cell)?;
    let mut sink = LakeSink::new(
        Arc::clone(lake) as Arc<dyn BlobStore>,
        CELL,
        REGION,
        default_retention(),
        SegmentCodec::Identity,
    )?;
    let mut stats = PassStats::default();
    let mut decisions = Vec::new();
    let mut orders = 0usize;
    let mut sealed = 0usize;
    let mut normalized = Vec::new();
    for second in PASSES {
        seed(&mut gateway, second)?;
        discard_at(&mut cell, discard, second);
        let outcome = run_pass(
            &mut cell,
            &mut gateway,
            &mut feed,
            None,
            &mut stats,
            t(second),
        )?;
        if let PassOutcome::Ran { report, .. } = &outcome {
            orders += report.orders.len();
        }
        decisions.push(decided(&outcome));
        normalized.extend(feed.take_normalized());
        let applied = feed.take_captured();
        if !applied.is_empty() {
            sealed += applied.len();
            sink.deliver(
                second as u64,
                QosClass::P2MarketJournal,
                &batch_of(&applied, second)?,
            )?;
        }
    }
    Ok((Run::of(&cell, decisions, orders, normalized), sealed))
}

/// Every tick `lake` retains, read back through `qip_storage::lake_history`
/// (pinned, checksums verified) and grouped by the pass that received it.
fn retained_history(
    lake: &MemoryBlobStore,
) -> Result<(BTreeMap<Timestamp, Vec<MarketMessage>>, usize)> {
    let granted = BTreeSet::from([SIMULATED_DATASET.to_string()]);
    let reader = Lake::new(lake);
    reader.pin_market_history(
        "tick-9006",
        &HistoryQuery {
            from_date: "2000-01-01".to_string(),
            to_date: "2100-01-01".to_string(),
            venues: BTreeSet::new(),
            instruments: BTreeSet::new(),
            granted: granted.clone(),
            max_segments: 10_000,
            max_ticks: 100_000,
        },
    )?;
    let history = reader.read_market_history("tick-9006", &granted, 100_000)?;
    assert_eq!(history.unparsed, 0, "every retained line parses");
    let count = history.ticks.len();
    let mut by_pass: BTreeMap<Timestamp, Vec<MarketMessage>> = BTreeMap::new();
    for tick in history.ticks {
        by_pass
            .entry(tick.message.capture_time)
            .or_default()
            .push(tick.message);
    }
    Ok((by_pass, count))
}

/// The replay: a fresh cell built identically, whose only market view is
/// the retained history, sending to a fresh simulator under the same seed
/// and the same exogenous seeding.
fn replayed_session(history: &BTreeMap<Timestamp, Vec<MarketMessage>>) -> Result<Run> {
    replayed_session_discarding(history, None)
}

fn replayed_session_discarding(
    history: &BTreeMap<Timestamp, Vec<MarketMessage>>,
    discard: Option<i64>,
) -> Result<Run> {
    let mut cell = cell()?;
    let mut gateway = simulated_venue()?;
    let mut feed = ReplayFeed::new(venue());
    feed.attach(&mut cell)?;
    let mut stats = PassStats::default();
    let mut decisions = Vec::new();
    let mut orders = 0usize;
    let mut normalized = Vec::new();
    for second in PASSES {
        seed(&mut gateway, second)?;
        discard_at(&mut cell, discard, second);
        let ticks = history.get(&t(second)).map_or(&[][..], Vec::as_slice);
        let outcome = run_replay_pass(
            &mut cell,
            &mut gateway,
            &mut feed,
            ticks,
            None,
            &mut stats,
            t(second),
        )?;
        if let PassOutcome::Ran { report, .. } = &outcome {
            orders += report.orders.len();
        }
        decisions.push(decided(&outcome));
        normalized.extend(feed.take_normalized());
    }
    Ok(Run::of(&cell, decisions, orders, normalized))
}

/// R12-TICK-9006: replaying retained lake history through a fresh cell
/// yields the decisions the original session made: each pass's report, and
/// then every journal entry and the hash-chained journal's tail.
///
/// The journal is compared entry by entry as well as the reports, because
/// it holds decisions no report carries. Under the mutation below every
/// report matched while the venue choice's journaled candidates did not.
/// A test that compared reports alone would have passed a replay that
/// decided differently.
///
/// Mutation: in `ReplayFeed::publish` (src/feed.rs), add one to the price
/// of the first level of each replayed frame (perturb one replayed tick per
/// pass). The journal comparison fails at entry 132, a `VenueChosen` whose
/// candidates read ("XLON", "1") where the original read ("XLON", "2").
#[test]
fn replaying_retained_lake_history_through_a_fresh_cell_yields_the_same_decisions() -> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    let (original, sealed) = original_session(&lake)?;
    assert!(
        original.orders > 0,
        "premise: the original session placed orders, so there are decisions to reproduce"
    );
    assert!(sealed > 10, "premise: the passes sealed ticks ({sealed})");

    let (history, retained) = retained_history(lake.as_ref())?;
    assert_eq!(
        retained, sealed,
        "premise: the lake retains every tick the passes applied"
    );
    assert!(
        history.len() > 1,
        "premise: more than one pass has ticks to replay ({})",
        history.len()
    );

    let replay = replayed_session(&history)?;
    assert_eq!(replay.decisions.len(), original.decisions.len());
    for (pass, (replayed, recorded)) in replay.decisions.iter().zip(&original.decisions).enumerate()
    {
        assert_eq!(
            replayed, recorded,
            "pass {pass}: the replay decided differently from the session it replays"
        );
    }
    assert_eq!(replay.orders, original.orders);
    assert!(
        original
            .journal
            .iter()
            .any(|entry| entry.contains("OrderSent")),
        "premise: the original cell journaled orders it sent"
    );
    assert_eq!(replay.journal.len(), original.journal.len());
    for (replayed, recorded) in replay.journal.iter().zip(&original.journal) {
        assert_eq!(
            replayed, recorded,
            "the replayed cell journaled a decision the original did not"
        );
    }
    assert_eq!(
        replay.journal_digest, original.journal_digest,
        "the replayed cell's hash-chained journal is not the original's"
    );
    Ok(())
}

/// R12-TICK-1201: the tick lake seals the events the cell normalized, and a
/// replay from the lake reproduces them field for field.
///
/// The failure it prevents, found by an independent review on 2026-10-25:
/// the lake sealed the publisher's messages, so the record the desk replays
/// from was what the venue meant to say, and nothing proved it was what the
/// cell read. A book rebuilt from the lake can match the cell's book and
/// still not be the cell's events — a status, an order count or a stamp the
/// decoder normalized differently leaves the book alone. So three sequences
/// are compared whole, every field of every message: what the original
/// cell's decoder produced from the bytes, what the lake retains, and what a
/// fresh cell's decoder produces from the lake's lines.
///
/// Mutation: in `SimulatedFeed::capture` (src/feed.rs), stamp the payload's
/// receive instant one nanosecond late (`now.saturating_add(1ns)`) — the
/// capture check refuses every line, the lake retains nothing and the first
/// premise fails. Mutation: drop the check (`Ok(event) =>` without the
/// equality) and have `capture` write `order_count: Some(1)` on a level —
/// the lake retains the publisher's message and the lake-against-cell
/// comparison fails at message 0. (Dropping the check with the late stamp
/// instead does not fire: the lake re-derives a line's receive instant from
/// the event header, so that stamp is not a field the lake keeps.) Mutation: in
/// `ReplayFeed::publish`, decode the frame at `now + 1ns` — the replay's
/// normalized events differ from the original's in `capture_time`.
#[test]
fn the_lake_seals_the_events_the_cell_normalized_and_replay_from_it_reproduces_them_field_for_field()
-> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    let (original, sealed) = original_session(&lake)?;
    assert!(
        sealed > 10,
        "premise: the passes sealed ticks ({sealed}), so equal sequences are not two empty ones"
    );
    assert_eq!(
        original.normalized.len(),
        sealed,
        "every message the cell normalized was sealed, and nothing else was"
    );

    let (history, retained) = retained_history(lake.as_ref())?;
    assert_eq!(
        retained, sealed,
        "premise: the lake retains every sealed tick"
    );
    // The lake's order: by pass, and within a pass by the feed's sequence,
    // which is the order the cell decoded the frame in.
    let mut from_lake: Vec<MarketMessage> = Vec::new();
    for ticks in history.values() {
        let mut ticks = ticks.clone();
        ticks.sort_by_key(|tick| tick.origin.sequence);
        from_lake.extend(ticks);
    }
    assert_eq!(from_lake.len(), original.normalized.len());
    for (index, (kept, read)) in from_lake.iter().zip(&original.normalized).enumerate() {
        assert_eq!(
            kept, read,
            "message {index}: the lake retains an event the cell did not normalize"
        );
    }

    let replay = replayed_session(&history)?;
    assert_eq!(replay.normalized.len(), original.normalized.len());
    for (index, (replayed, read)) in replay
        .normalized
        .iter()
        .zip(&original.normalized)
        .enumerate()
    {
        assert_eq!(
            replayed, read,
            "message {index}: the replay from the lake normalized an event the original cell \
             did not"
        );
    }
    Ok(())
}

/// R12-TICK-1201's resynchronisation case: a book the cell rebuilt from a
/// snapshot is sealed in the lake, and a replay from the lake rebuilds it.
///
/// The failure it prevents, found by an independent review on 2026-11-14:
/// `SimulatedFeed::publish` answered a snapshot request through
/// `Cell::apply_snapshot`, past the decoder and past the capture, so a
/// session with a resynchronisation left a lake that could not rebuild the
/// book the cell traded on. A replayed cell asked for the same snapshot,
/// was never answered, and refused every order against a book it held
/// stale — and every earlier lake test passed, because none drove a resync.
///
/// Mutation: in `SimulatedFeed::publish` skip `record_snapshot` — the lake
/// holds no snapshot ("the original session sealed no snapshot"). Mutation:
/// make `ReplayFeed::answer_snapshots` return `Ok(0)` without applying —
/// the replayed cell's book stays discarded and it decides differently on
/// the resync pass ("pass 10: the replay decided differently").
#[test]
fn a_book_rebuilt_by_resynchronisation_is_sealed_in_the_lake_and_rebuilt_by_replay_from_it()
-> Result<()> {
    const DISCARD: i64 = 20;
    let lake = Arc::new(MemoryBlobStore::new());
    let (original, sealed) = original_session_discarding(&lake, Some(DISCARD))?;
    assert!(sealed > 10, "premise: the passes sealed ticks ({sealed})");
    let (history, retained) = retained_history(lake.as_ref())?;
    assert_eq!(
        retained, sealed,
        "premise: the lake retains every sealed tick"
    );
    let snapshot: Vec<&MarketMessage> = history
        .values()
        .flatten()
        .filter(|tick| tick.origin.partition == qip_edge_node::feed::SNAPSHOT_PARTITION)
        .collect();
    assert!(
        snapshot.len() > 1,
        "the original session sealed no snapshot, though its cell rebuilt a book from one: \
         {snapshot:?}"
    );
    assert!(
        snapshot.iter().all(|tick| tick.capture_time == t(DISCARD)),
        "premise: the snapshot was answered on the pass the book was discarded"
    );
    let held = original
        .book
        .clone()
        .expect("premise: the original cell holds the instrument's book");

    let replay = replayed_session_discarding(&history, Some(DISCARD))?;
    assert_eq!(
        replay.book.as_deref(),
        Some(held.as_str()),
        "the replay from the lake did not rebuild the book the original cell held"
    );
    assert_eq!(replay.decisions.len(), original.decisions.len());
    for (pass, (replayed, recorded)) in replay.decisions.iter().zip(&original.decisions).enumerate()
    {
        assert_eq!(
            replayed, recorded,
            "pass {pass}: the replay decided differently from the session it replays"
        );
    }
    assert_eq!(
        replay.journal_digest, original.journal_digest,
        "the replayed cell's hash-chained journal is not the original's"
    );
    assert_eq!(
        replay.normalized, original.normalized,
        "the replay applied messages, snapshot included, that the original did not"
    );
    Ok(())
}

/// A recorded tick another venue published is refused by the replay before
/// any of it reaches the cell. The feed's decoder stamps every line it reads
/// with its own venue, so a tick of XPAR's written onto XLON's wire would
/// decode as XLON's and replay a session that never happened.
///
/// Mutation: drop the venue comparison in `ReplayFeed::publish`. The
/// publication succeeds, the cell decodes the line as XLON's and tracks a
/// book for it, and the first assertion fails.
#[test]
fn a_recorded_tick_another_venue_published_is_refused_before_it_reaches_the_cell() -> Result<()> {
    use qip_contracts::message::{BookSide, MessageBody};
    use qip_contracts::venue::Origin;

    let mut cell = cell()?;
    let mut feed = ReplayFeed::new(venue());
    feed.attach(&mut cell)?;
    let tracked_before = cell.liquidity().len();
    let elsewhere = MarketMessage::new(
        object(),
        Origin::new(VenueId::new("XPAR"), qip_edge_node::feed::FEED_NAME, 0, 1),
        MessageBody::LevelSet {
            side: BookSide::Bid,
            price: dec!("99"),
            quantity: dec!("5"),
            order_count: None,
        },
        t(10),
        t(10),
    );
    let refused = feed
        .publish(&mut cell, std::slice::from_ref(&elsewhere), t(10))
        .expect_err("a tick of another venue was replayed as this one's");
    assert_eq!(refused.code(), "invalid", "{}", refused.message());
    assert_eq!(
        cell.liquidity().len(),
        tracked_before,
        "the refused tick still reached the cell"
    );
    // Premise: the same tick under this feed's venue is replayable, so the
    // refusal was about the venue and nothing else.
    let mut here = elsewhere;
    here.origin.venue = venue();
    assert_eq!(feed.publish(&mut cell, &[here], t(10))?.messages, 1);
    Ok(())
}

/// R12-TICK-9006 (owner decision 13 of 2026-11-29): the shipped durable-lake
/// replay path reads a filesystem lake sealed by a node pass on the
/// simulated feed and, on a fresh cell and fresh simulated venue, yields the
/// same reports, journal and chain tail.
///
/// The original session is a node pass loop over `SimulatedFeed` whose
/// applied ticks the production `LakeSink` seals into a `FileBlobStore` on
/// disk. The replay is `qip_edge_node::lake_replay::replay_history`: it
/// opens the durable lake, builds `ReplayFeed` over the retained ticks and
/// runs `run_replay_pass` on a fresh `Cell` and `SimulatedGateway` assembled
/// identically. The venue is seeded only by the same initial touch as the
/// original; it is the fill model, not a market view.
///
/// Mutation: skip the `run_replay_pass` loop in
/// `lake_replay::replay_history` (the reports comparison fails); replace the
/// journal tail with a wrong digest (the chain-tail assertion fails); perturb
/// `ReplayFeed::publish` (reports or journal differ); replace the fresh
/// cell's gateway with another seed (fills and journal differ).
#[test]
fn a_durable_filesystem_lake_sealed_on_the_simulated_feed_replays_through_replay_mode_to_the_same_reports_journal_and_chain_tail()
-> Result<()> {
    let root = std::env::temp_dir().join(format!("qip-lake-replay-mode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root)?;
    let store: Arc<dyn BlobStore> = Arc::new(FileBlobStore::open(&root)?);
    let (original, sealed) = original_durable(&store)?;
    assert!(
        original.orders > 0,
        "premise: the original simulated-feed session placed orders"
    );
    assert!(
        original
            .journal
            .iter()
            .any(|entry| entry.contains("OrderSent")),
        "premise: the original cell journaled orders it sent"
    );
    assert!(sealed > 0, "premise: the passes sealed ticks ({sealed})");

    let history = qip_edge_node::lake_replay::read_durable_lake(&root)?;
    assert_eq!(
        history.root, root,
        "the lake reader did not open the durable lake root"
    );
    assert_eq!(
        history.tick_count, sealed,
        "premise: the durable lake retained every tick the passes applied"
    );
    assert!(
        history.pass_count() > 1,
        "premise: more than one pass has retained ticks ({})",
        history.pass_count()
    );
    assert!(
        history.segments > 0,
        "premise: the lake holds sealed segments"
    );

    let clock = Arc::new(ManualClock::new(t(0)));
    let mut fresh_cell = cell_at(Arc::clone(&clock))?;
    let mut fresh_gateway = simulated_venue()?;
    let report = qip_edge_node::lake_replay::replay_history(
        &history,
        &mut fresh_cell,
        &mut fresh_gateway,
        None,
        &clock,
    )?;
    assert_eq!(report.ticks, history.tick_count);
    assert_eq!(
        report.reports.len(),
        original.decisions.len(),
        "replay passes {} vs original passes {}",
        report.reports.len(),
        original.decisions.len()
    );
    let first_diff = report
        .reports
        .iter()
        .zip(&original.decisions)
        .enumerate()
        .find(|(_, (left, right))| left != right)
        .map(|(index, (left, right))| {
            format!("pass {index}:\n  replay: {left}\n  original: {right}")
        });
    if let Some(diff) = first_diff {
        panic!("the replay mode reported a different pass outcome: {diff}");
    }
    assert_eq!(
        report.journal, original.journal,
        "the replay mode journaled different decisions"
    );
    assert_eq!(
        report.journal_tail, original.journal_digest,
        "the replay mode's chain tail is not the original's"
    );
    assert_eq!(
        report.reports_digest,
        sha256_hex(report.reports.join("\n").as_bytes()),
        "the report digest does not name the reports it returned"
    );
    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}

/// The original node pass loop over `SimulatedFeed`, sealing each pass's
/// applied ticks into a durable lake store with the production `LakeSink`.
/// The venue is seeded once, as the deployed node seeds it from its tape;
/// every later venue change comes from the cell's own orders and fills, so
/// a fresh gateway with the same seed and touch is the same fill model.
fn original_durable(store: &Arc<dyn BlobStore>) -> Result<(Run, usize)> {
    let clock = Arc::new(ManualClock::new(t(0)));
    let mut cell = cell_at(Arc::clone(&clock))?;
    let mut gateway = simulated_venue()?;
    let mut feed = SimulatedFeed::new(venue());
    feed.attach(&mut cell)?;
    // The production deployed lake sink: metered and batched at the deployed
    // bounds. The test seals its held history at the end of the run, as a
    // node's drain does on the age bound or when it drains out.
    let mut sink = deployed_lake_sink(
        LakeSink::new(
            Arc::clone(store),
            CELL,
            REGION,
            default_retention(),
            SegmentCodec::Identity,
        )?,
        Arc::new(Metrics::new("qip-edge-node-test")),
    );
    let mut stats = PassStats::default();
    let mut decisions = Vec::new();
    let mut orders = 0usize;
    let mut sealed = 0usize;
    let mut normalized = Vec::new();
    // The ten-to-thirty-two run is the interval before the strategy's conduct
    // window has accumulated its unfilled cancels; every pass in it changes
    // the venue's book and so leaves at least one tick in the lake. The
    // replay reads passes from retained ticks, so this is the session whose
    // every pass the durable lake can schedule.
    for second in 10..33 {
        clock.set(t(second));
        let outcome = run_pass(
            &mut cell,
            &mut gateway,
            &mut feed,
            None,
            &mut stats,
            t(second),
        )?;
        if let PassOutcome::Ran { report, .. } = &outcome {
            orders += report.orders.len();
        }
        decisions.push(decided(&outcome));
        normalized.extend(feed.take_normalized());
        let applied = feed.take_captured();
        if !applied.is_empty() {
            sealed += applied.len();
            sink.deliver(
                second as u64,
                QosClass::P2MarketJournal,
                &batch_of(&applied, second)?,
            )?;
        }
    }
    sink.seal()?;
    Ok((Run::of(&cell, decisions, orders, normalized), sealed))
}

/// The shipped `qip-edge-node replay <lake-dir>` entry point replays a
/// durable lake through the production lake reader and `run_replay_pass`,
/// and refuses a memory lake, an empty lake, a missing lake and an invalid
/// `QIP_VENUE_FEED` without opening a venue feed.
///
/// Mutation: make `replay_command` always call `replay_once` (the spool
/// path) and a valid lake is refused as a spool; drop the memory check in
/// `lake_replay_command` and a memory configuration replays; drop the
/// empty-listing refusal in `lake_replay::read_durable_lake` and an empty
/// lake is no longer refused for holding no market segment; skipping
/// `run_replay_pass` fails the durable replay's reports comparison.
#[test]
fn the_replay_subcommand_replays_a_durable_lake_and_refuses_memory_empty_or_missing_ones()
-> Result<()> {
    use std::process::{Command, Stdio};

    let base = std::env::temp_dir().join(format!("qip-lake-replay-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base)?;
    let lake = base.join("lake-root");
    std::fs::create_dir_all(&lake)?;
    let store: Arc<dyn BlobStore> = Arc::new(FileBlobStore::open(&lake)?);
    let (_original, sealed) = original_durable(&store)?;
    assert!(sealed > 0, "premise: the durable lake holds sealed ticks");
    let key = base.join("capital-envelope-key");
    std::fs::write(&key, "a-cell-envelope-key-for-tests")?;
    let journal = base.join("journal");
    std::fs::create_dir_all(&journal)?;

    let command = |args: &[&str], storage_target: &str, root: Option<&std::path::Path>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_qip-edge-node"));
        command
            .env_clear()
            .env("QIP_CELL_ID", CELL)
            .env("QIP_CELL_REGION", REGION)
            .env("QIP_DEPLOYMENT", "local")
            .env("QIP_VENUES", VENUE)
            .env("QIP_REGION_ALLOCATION", "1000000000")
            .env("QIP_CAPITAL_ENVELOPE_KEY_FILE", &key)
            .env("QIP_STORAGE_TARGET", storage_target)
            .env("QIP_HEALTH_PORT", "0")
            .env("QIP_VENUE_FEED", qip_edge_node::feed::SIMULATED_FEED)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(root) = root {
            command.env("QIP_STORAGE_ROOT", root);
        }
        command
    };

    let lake_arg = lake.to_string_lossy().to_string();
    let output = command(&["replay", &lake_arg], "engine", Some(&journal))
        .output()
        .map_err(|error| qip_core::error::Error::io(format!("binary did not run: {error}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lake replay exited {:?}: {stdout} {stderr}",
        output.status
    );
    assert!(stdout.contains("REPLAYED"), "{stdout}");
    assert!(stdout.contains("lake replay:"), "{stdout}");
    assert!(
        stdout.contains("tick(s)"),
        "the lake replay report did not name the ticks it replayed: {stdout}"
    );

    // Empty lake: an existing directory with no market segment is refused by
    // name before any pass runs.
    let empty = base.join("empty-lake");
    // A lake directory with its market prefix present but no sealed
    // segment exercises the reader's empty-listing refusal, not only the
    // root finder's.
    std::fs::create_dir_all(empty.join("lake/class=market"))?;
    let empty_arg = empty.to_string_lossy().to_string();
    let refused = command(&["replay", &empty_arg], "engine", Some(&journal))
        .output()
        .map_err(|error| qip_core::error::Error::io(format!("binary did not run: {error}")))?;
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "an empty lake replayed: {refused_err}"
    );
    assert!(
        refused_err.contains("holds no market segment") && refused_err.contains("empty lake"),
        "an empty lake was not refused by name for holding no market segment: {refused_err}"
    );

    // Missing lake: a path with no directory is refused, never created.
    let missing = base.join("missing-lake");
    let missing_arg = missing.to_string_lossy().to_string();
    let refused = command(&["replay", &missing_arg], "engine", Some(&journal))
        .output()
        .map_err(|error| qip_core::error::Error::io(format!("binary did not run: {error}")))?;
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "a missing lake replayed: {refused_err}"
    );
    assert!(
        refused_err.contains("no lake"),
        "a missing lake was not refused by name: {refused_err}"
    );
    assert!(
        !missing.exists(),
        "the replay command created the missing lake directory"
    );

    // A memory storage configuration is refused: it has no retained history.
    let refused = command(&["replay", &lake_arg], "memory", None)
        .output()
        .map_err(|error| qip_core::error::Error::io(format!("binary did not run: {error}")))?;
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "a memory lake configuration replayed: {refused_err}"
    );
    assert!(
        refused_err.contains("memory lake holds no retained history"),
        "the memory refusal did not name the memory lake: {refused_err}"
    );

    // QIP_VENUE_FEED's refusal is unchanged: a value that is not simulated
    // is refused by the same configuration reader, before the lake is read.
    let mut bad_feed = command(&["replay", &empty_arg], "engine", Some(&journal));
    bad_feed.env("QIP_VENUE_FEED", "live");
    let refused = bad_feed
        .output()
        .map_err(|error| qip_core::error::Error::io(format!("binary did not run: {error}")))?;
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "an invalid QIP_VENUE_FEED replayed: {refused_err}"
    );
    assert!(
        refused_err.contains("QIP_VENUE_FEED") && refused_err.contains("does not have"),
        "QIP_VENUE_FEED's refusal changed: {refused_err}"
    );

    let _ = std::fs::remove_dir_all(&base);
    Ok(())
}
