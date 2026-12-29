//! What a cell given a registry must record, proven by driving the cell.
//!
//! Every test here takes a `Cell` through the event that produces a fact — a
//! central halt, a policy going stale, a signal becoming an order, two
//! strategies cancelling, a drop-copy break — and asserts that the *specific*
//! series moved. None asserts a counter is zero after doing nothing: a
//! recording site that was never wired passes that test forever, and a
//! recording site nobody has proven fires is the same shape as a control that
//! cannot — present to a reader, silent in fact.
//!
//! The registry is the one the composition root would hand over. It is read
//! through `Metrics::snapshot`, which is what `qip-edge-node` serves at
//! `/metrics`, so what these tests see is what a scraper would.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::degradation::Capability;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{
    BeliefPriors, CausalDigest, EpisodicDigest, GrantManifest, HaltCommand, PolicyPayload, Slot,
};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::cell::{Cell, CellConfig, Placer, PricingPolicy, WorkReport};
use qip_edge::dropcopy::DropCopyFill;
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::policy::{VerifiedHalt, VerifiedPolicy};
use qip_edge::region::RegionOutlook;
use qip_edge::reservation::RegionTable;
use qip_edge::resume::VenueAccount;
use qip_edge::telemetry::{
    EDGE_REGION_SHARE_APPLIED, EDGE_REGION_SHARE_BOUND, EDGE_REGIONS_DARK,
    EDGE_VENUES_AWAITING_RECONCILIATION,
};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::{Labels, Metrics, labels, names};
use qip_orderbook::venue::VenueState;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use std::collections::BTreeMap;
use std::sync::Arc;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const SYMBOL: &str = "ACME";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-tests";
const POLICY_KEY: &[u8] = b"a-cell-policy-key-for-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn object() -> ObjectId {
    ObjectId::from_string(format!("obj-{SYMBOL}"))
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

/// The two labels every cell series carries, plus one more.
fn by(key: &str, value: &str) -> Labels {
    labels([("cell", CELL), ("region", REGION), (key, value)])
}

fn base() -> Labels {
    labels([("cell", CELL), ("region", REGION)])
}

fn level(sequence: u64, side: BookSide, price: &str, size: &str, when: Timestamp) -> MarketMessage {
    MarketMessage::new(
        object(),
        Origin::new(venue(), "feed-a", 0, sequence),
        MessageBody::LevelSet {
            side,
            price: d(price),
            quantity: d(size),
            order_count: None,
        },
        when,
        when,
    )
}

/// A two-sided book with a mid of 100, built from messages because there is
/// deliberately no setter that bypasses the feed.
fn book() -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "500"), (BookSide::Ask, "101", "400")]
            .iter()
            .enumerate()
    {
        state.apply(&level(index as u64, *side, price, size, t(index as i64)))?;
    }
    Ok(state)
}

/// A strategy whose one rule always holds, so a pass raises exactly the
/// signal the test asked for. What is under test is what the cell records
/// about a signal, not how a strategy decides to raise one.
fn firing_strategy(id: &str, kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(id), object(), Duration::from_secs(30)).with_rule(
        Rule::new(
            "always",
            kind,
            Expr::Flag(true),
            Expr::Exact(d(size)),
            Expr::Statistic(0.5),
            10,
        ),
    );
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

/// An envelope signed the way the central allocator would sign it, wide
/// enough that capital is never the gate under test.
fn signed_envelope(strategy: &str) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(strategy),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            vec![venue()],
            t(0),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))
}

/// A gateway that accepts everything and is honest that it is simulated.
#[derive(Debug, Default)]
struct PaperGateway {
    placed: usize,
}

impl Placer for PaperGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.placed += 1;
        Ok(())
    }
}

/// A cell wired the way `qip-edge-node` wires it: the registry handle is
/// taken first and the cell records into that same handle.
fn wired_cell() -> Result<(Cell, Arc<Metrics>)> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));
    Ok((cell, metrics))
}

/// A wired cell with a priced book and the named strategies deployed.
fn trading_cell(strategies: &[(&str, SignalKind, &str)]) -> Result<(Cell, Arc<Metrics>)> {
    let (mut cell, metrics) = wired_cell()?;
    cell.track(book()?);
    for (id, kind, size) in strategies {
        let (compiled, program) = firing_strategy(id, *kind, size)?;
        cell.deploy_with_pricing(
            compiled,
            program,
            signed_envelope(id)?,
            PricingPolicy::Marketable,
        )?;
    }
    Ok((cell, metrics))
}

/// A payload whose three capability-bearing slots were produced at
/// `issued_at`, so at that instant every policy-fed capability is fresh and
/// the sizing multiplier is one.
fn fresh_policy(sequence: u64, issued_at: Timestamp) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, issued_at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        issued_at,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        issued_at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        issued_at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

fn halt(issued_at: Timestamp) -> Result<VerifiedHalt> {
    let command = HaltCommand::new(CELL, issued_at, "operator halt").signed(POLICY_KEY)?;
    VerifiedHalt::verify(command, POLICY_KEY, CELL, issued_at)
}

fn work(cell: &mut Cell, at: Timestamp) -> Result<WorkReport> {
    let mut gateway = PaperGateway::default();
    cell.work(at, &mut gateway)
}

// --- the halt gauge ----------------------------------------------------------

#[test]
fn a_wired_cell_reports_not_halted_before_its_first_pass_and_a_central_halt_moves_the_gauge()
-> Result<()> {
    // The failure this prevents: a gauge written only inside `work`. A cell
    // halted by the centre before its first pass never runs one, so the
    // series would be absent — and absent reads as "running" on every chart.
    let (mut cell, metrics) = wired_cell()?;

    let before = metrics.snapshot();
    assert_eq!(
        before.gauge(names::EDGE_HALTED, &by("source", "policy")),
        Some(0.0),
        "the premise failed: a freshly wired cell published no policy-halt gauge"
    );
    assert_eq!(
        before.gauge(names::EDGE_HALTED, &by("source", "kill_switch")),
        Some(0.0),
        "the premise failed: a freshly wired cell published no kill-switch gauge"
    );

    cell.apply_halt(halt(t(10))?, t(10));
    assert!(
        cell.is_halted(),
        "the premise failed: the halt did not take"
    );
    let halted = metrics.snapshot();
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "policy")),
        Some(1.0),
        "a central halt left the policy-halt gauge at zero"
    );
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "kill_switch")),
        Some(0.0),
        "a central halt was attributed to the kill switch, which has a different release"
    );

    // A newer payload issued after the barrier releases it. The gauge must
    // fall, not stop being written.
    cell.apply_policy(fresh_policy(7, t(20))?, t(20))?;
    assert!(
        !cell.is_halted(),
        "the premise failed: the release did not take"
    );
    let released = metrics.snapshot();
    assert_eq!(
        released.gauge(names::EDGE_HALTED, &by("source", "policy")),
        Some(0.0),
        "a released halt still reads as halted"
    );
    assert_eq!(
        released.gauge(names::EDGE_POLICY_SEQUENCE, &base()),
        Some(7.0),
        "the applied policy sequence was not published"
    );
    Ok(())
}

#[test]
fn a_pass_while_halted_is_counted_and_refused_under_the_halt_that_stopped_it() -> Result<()> {
    // A refusal count with no pass count underneath it cannot tell "nothing
    // was refused" from "the cell never ran". The pass must be counted even
    // though it returned at the halt check.
    let (mut cell, metrics) = wired_cell()?;
    cell.apply_halt(halt(t(10))?, t(10));

    let report = work(&mut cell, t(11))?;
    assert!(
        report.halted,
        "the premise failed: the pass did not see the halt"
    );

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_WORK_PASSES, &base()),
        1,
        "a halted pass was not counted as a pass"
    );
    assert_eq!(
        snapshot.counter(names::EDGE_REFUSALS, &by("gate", "policy_halt")),
        1,
        "the halted pass was not refused under the policy-halt gate"
    );
    Ok(())
}

// --- freshness and the sizing floor -----------------------------------------

#[test]
fn a_policy_going_stale_narrows_the_cell_to_the_floor_and_the_gauges_move_with_it() -> Result<()> {
    // Three states, each asserted: no policy at all (unavailable, the 0.375
    // floor), a fresh payload (fresh, 1.0), and the same payload past its
    // window (stale, back at the floor). The failure this prevents: a gauge
    // recorded when the payload was applied rather than when the pass sized
    // against it, which would report 1.0 for as long as the payload sat
    // there going stale.
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let fed = [
        Capability::CausalGraph,
        Capability::EpisodicMemory,
        Capability::BeliefState,
    ];

    work(&mut cell, t(50))?;
    let blind = metrics.snapshot();
    for capability in fed {
        assert_eq!(
            blind.gauge(
                names::EDGE_CAPABILITY_FRESHNESS,
                &by("capability", capability.as_str())
            ),
            Some(2.0),
            "{} should read unavailable with no policy applied",
            capability.as_str()
        );
    }
    assert_eq!(
        blind.gauge(names::EDGE_SIZING_MULTIPLIER, &base()),
        Some(0.375),
        "a cell with no policy should size at the 0.375 floor"
    );
    // The two capabilities the cell never measures must not appear at all:
    // `nothing_known()` calls ingestion unavailable by default, not by
    // observation, and a permanent `2` on a chart whose purpose is a `max`
    // teaches an operator to ignore the one series that pages on a real
    // narrowing.
    for unmeasured in [Capability::Ingestion, Capability::CounterfactualScoring] {
        assert_eq!(
            blind.gauge(
                names::EDGE_CAPABILITY_FRESHNESS,
                &by("capability", unmeasured.as_str())
            ),
            None,
            "{} was published although the cell never measures it",
            unmeasured.as_str()
        );
    }

    cell.apply_policy(fresh_policy(1, t(100))?, t(100))?;
    work(&mut cell, t(100))?;
    let fresh = metrics.snapshot();
    for capability in fed {
        assert_eq!(
            fresh.gauge(
                names::EDGE_CAPABILITY_FRESHNESS,
                &by("capability", capability.as_str())
            ),
            Some(0.0),
            "{} should read fresh at the instant the payload was produced",
            capability.as_str()
        );
    }
    assert_eq!(
        fresh.gauge(names::EDGE_SIZING_MULTIPLIER, &base()),
        Some(1.0),
        "the premise failed: a fresh payload did not lift the multiplier to one"
    );

    // Past `valid_for` (300 s) every slot is at best stale, whatever its
    // own TTL says. Nothing was applied; only the clock moved.
    work(&mut cell, t(500))?;
    let stale = metrics.snapshot();
    for capability in fed {
        assert_eq!(
            stale.gauge(
                names::EDGE_CAPABILITY_FRESHNESS,
                &by("capability", capability.as_str())
            ),
            Some(1.0),
            "{} should read stale once the payload's window has passed",
            capability.as_str()
        );
    }
    assert_eq!(
        stale.gauge(names::EDGE_SIZING_MULTIPLIER, &base()),
        Some(0.375),
        "a stale payload should narrow the cell back to the 0.375 floor"
    );
    Ok(())
}

#[test]
fn a_cell_whose_centre_has_stopped_makes_the_same_decision_as_one_still_served_and_differs_only_by_the_stated_narrowing()
-> Result<()> {
    // ARCH-026: the Cognitive Core is never the hot-path trader. Two cells
    // identical in every local respect; one is re-served a fresh payload
    // before each pass, the other is served once and then the centre stops.
    // The failure this prevents is a cell that, with the centre gone, either
    // stops deciding or decides something else — a different venue, side or
    // price — which would make the centre a participant in the order decision
    // rather than the source of a bound on it. What may differ is the size,
    // by §6.2's multiplier and by nothing else.
    let (mut served, _) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let (mut orphaned, _) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    served.apply_policy(fresh_policy(1, t(100))?, t(100))?;
    // The orphaned cell's payload was issued at t(100) too, with its belief
    // priors produced at t(40); the rest match so the two cells are alike at
    // t(100), and the belief row ages stale at t(340) while the payload stays
    // inside its 300 s validity window up to but not including t(400)
    // (R12-REFLEX-7061).
    let mut orphan_payload = PolicyPayload::unproduced(1, CELL, t(100));
    orphan_payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        t(40),
    );
    orphan_payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        t(100),
    );
    orphan_payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        t(100),
    );
    orphaned.apply_policy(
        VerifiedPolicy::verify(orphan_payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, t(100))?,
        t(100),
    )?;
    let first = work(&mut served, t(100))?;
    assert_eq!(
        first.orders.len(),
        1,
        "the premise is a cell that decides something: {:?}",
        first.refusals
    );
    assert_eq!(
        work(&mut orphaned, t(100))?.orders,
        first.orders,
        "the two cells differ before the centre has stopped, so nothing below compares like \
         with like"
    );

    // The centre keeps one cell served and falls silent to the other. At
    // t(350) the orphaned payload is still valid but its belief row is stale,
    // so the cell decides the same way at the §6.2 narrowed size.
    served.apply_policy(fresh_policy(2, t(350))?, t(350))?;
    let with_centre = work(&mut served, t(350))?;
    let without_centre = work(&mut orphaned, t(350))?;

    let narrowed = orphaned.narrowing(t(350)).sizing_multiplier();
    assert_eq!(served.narrowing(t(350)).sizing_multiplier(), d("1"));
    assert_eq!(
        narrowed,
        d("0.5"),
        "the premise is that the centre's silence has aged the orphaned cell's belief row"
    );

    assert_eq!(with_centre.orders.len(), 1, "{:?}", with_centre.refusals);
    assert_eq!(
        without_centre.orders.len(),
        1,
        "the cell stopped deciding while its payload was still valid: {:?}",
        without_centre.refusals
    );
    let (kept, lost) = (&with_centre.orders[0], &without_centre.orders[0]);
    assert_eq!(
        (
            &lost.strategy,
            &lost.object_id,
            &lost.venue,
            lost.side,
            lost.price
        ),
        (
            &kept.strategy,
            &kept.object_id,
            &kept.venue,
            kept.side,
            kept.price
        ),
        "losing the centre changed what the cell decided, not only how much"
    );
    assert_eq!(
        Some(lost.quantity),
        kept.quantity.checked_mul(narrowed),
        "the size differs by something other than the §6.2 multiplier"
    );
    assert_eq!(
        without_centre.refusals, with_centre.refusals,
        "losing the centre refused something a served cell admitted"
    );

    // At exactly valid_for (t(100) + 300 s = t(400)) with no fresh payload,
    // the cell refuses with no grace rather than deciding under an expired
    // package (owner decision 33.178).
    let expired = work(&mut orphaned, t(400))?;
    assert!(
        expired.orders.is_empty(),
        "an order was formed past the orphaned payload's window: {expired:?}"
    );
    assert!(
        expired
            .refusals
            .iter()
            .any(|(gate, _)| gate == "policy_expired"),
        "the expired payload did not refuse under policy_expired: {:?}",
        expired.refusals
    );
    Ok(())
}

// --- signals, orders, netting and crossing ----------------------------------

#[test]
fn a_signal_that_becomes_an_order_moves_the_signal_order_and_netting_series() -> Result<()> {
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;

    let report = work(&mut cell, t(50))?;
    assert_eq!(
        report.orders.len(),
        1,
        "the premise failed: the cell placed no order: {:?}",
        report.refusals
    );

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_SIGNALS_RAISED, &by("kind", "enter")),
        1,
        "the signal was not counted by kind"
    );
    assert_eq!(
        snapshot.counter(names::EDGE_ORDERS_PLACED, &by("venue", VENUE)),
        1,
        "the order was not counted on the venue that received it"
    );
    let ratio = snapshot
        .histogram(names::EDGE_NETTING_RATIO, &base())
        .ok_or_else(|| Error::not_found("the netting ratio histogram"))?;
    assert_eq!(ratio.count, 1, "one pass should be one netting observation");
    assert_eq!(
        ratio.counts[0], 1,
        "a single strategy nets nothing, so the ratio is exactly 1.0 and lands in the first bucket"
    );
    Ok(())
}

#[test]
fn two_strategies_that_cancel_to_zero_count_a_cancellation_and_a_cap_refusal_and_no_order()
-> Result<()> {
    // An entry and an exit of equal size on the same instrument net to
    // nothing. Three facts must be recorded and one must not: the
    // cancellation, the cap's refusal of the cross (a full cancellation is
    // always over the forty percent cap — see `Cell::cross_internally`), no
    // order, and *no* netting-ratio observation, because the ratio is
    // unbounded there and a sentinel would be a number nobody computed.
    let (mut cell, metrics) = trading_cell(&[
        ("alpha", SignalKind::Enter, "100"),
        ("beta", SignalKind::Exit, "100"),
    ])?;

    let report = work(&mut cell, t(50))?;
    assert_eq!(
        report.cancelled.len(),
        1,
        "the premise failed: the two intents did not cancel: {:?}",
        report.refusals
    );
    assert!(
        report.orders.is_empty(),
        "a cancelled net reached the venue"
    );

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_INTENTS_CANCELLED, &base()),
        1,
        "the cancellation was not counted"
    );
    assert_eq!(
        snapshot.counter(names::EDGE_REFUSALS, &by("gate", "internal_cross_cap")),
        1,
        "the cap's refusal of the cross was not counted under its gate"
    );
    assert_eq!(
        snapshot.counter(names::EDGE_ORDERS_PLACED, &by("venue", VENUE)),
        0,
        "an order was counted for a net that never reached the venue"
    );
    assert!(
        snapshot
            .histogram(names::EDGE_NETTING_RATIO, &base())
            .is_none(),
        "a pass with no net volume observed a netting ratio nobody computed"
    );
    Ok(())
}

#[test]
fn an_offsetting_portion_under_the_cap_is_counted_as_a_cross_on_the_venue_that_priced_it()
-> Result<()> {
    // One hundred against forty: forty crosses internally (under the cap,
    // since 40 * 5 < 140 * 2) and sixty goes to the venue as one order.
    let (mut cell, metrics) = trading_cell(&[
        ("alpha", SignalKind::Enter, "100"),
        ("beta", SignalKind::Exit, "40"),
    ])?;

    let report = work(&mut cell, t(50))?;
    assert_eq!(
        report.crosses.len(),
        1,
        "the premise failed: no cross was booked: {:?}",
        report.refusals
    );
    assert_eq!(
        report.orders.len(),
        1,
        "the residual did not reach the venue"
    );

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_INTERNAL_CROSSES, &by("venue", VENUE)),
        1,
        "the internal cross was not counted on the venue whose mid priced it"
    );
    assert_eq!(
        snapshot.counter(names::EDGE_ORDERS_PLACED, &by("venue", VENUE)),
        1,
        "the residual order was not counted"
    );
    Ok(())
}

// --- the polled halt wire ----------------------------------------------------

#[test]
fn a_polled_halt_moves_its_own_gauge_refuses_the_pass_under_its_own_gate_and_no_payload_releases_it()
-> Result<()> {
    // §46.2's second wire, seen from the series and the chain. It must chart
    // under `source="polled"` and not under either of the other two, so an
    // incident can tell which path stopped the cell; a pass must refuse
    // under `polled_halt`; and a fresh, verified policy payload — the thing
    // that releases the *broadcast* halt — must leave it engaged, because a
    // wire the mesh can release is a wire that shares the mesh's failure.
    use qip_edge::cell::PolledHalt;
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "10")])?;
    assert!(!cell.is_halted(), "the premise is a running cell");

    cell.apply_polled_halt(PolledHalt::Engaged("drill".to_string()), t(10));
    assert!(
        cell.is_halted(),
        "the premise failed: the polled halt did not take"
    );
    let halted = metrics.snapshot();
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(1.0),
        "a polled halt left its own gauge at zero"
    );
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "policy")),
        Some(0.0),
        "a polled halt was attributed to the broadcast, which has a different release"
    );
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "kill_switch")),
        Some(0.0),
        "a polled halt was attributed to the kill switch, which has a different release"
    );

    let report = work(&mut cell, t(11))?;
    assert!(report.halted && report.orders.is_empty());
    assert_eq!(
        metrics
            .snapshot()
            .counter(names::EDGE_REFUSALS, &by("gate", "polled_halt")),
        1,
        "the halted pass was not refused under the polled-halt gate"
    );

    // A newer signed payload that is not halting: releases the broadcast
    // halt, and must not release this one.
    cell.apply_policy(fresh_policy(1, t(12))?, t(12))?;
    assert!(
        cell.is_halted(),
        "a policy payload released the polled halt, so the two wires share a release"
    );
    assert_eq!(
        metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(1.0),
        "the polled gauge fell on a payload that cannot release it"
    );

    cell.apply_polled_halt(PolledHalt::Absent, t(13));
    assert!(
        !cell.is_halted(),
        "an absent flag did not release the polled halt"
    );
    assert_eq!(
        metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(0.0),
        "a released polled halt still reads as halted"
    );
    Ok(())
}

#[test]
fn clearing_the_kill_switch_while_the_polled_flag_is_present_leaves_the_cell_halted() -> Result<()>
{
    // The third independence direction. The other two are proven above: a
    // policy payload does not release the polled halt, and the polled flag
    // does not release the others. What neither covers is the operator
    // credential that clears the kill switch — the one release that carries
    // authority — reaching past its own wire. If it did, an operator
    // clearing a drop-copy trip while the halt flag was still on the disk
    // would resume a cell somebody else had stopped by hand, and the flag
    // they were relying on would have been released by a credential that
    // never named it.
    use qip_edge::cell::PolledHalt;
    use qip_risk_engine::autonomy::OperatorIdentity;
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "10")])?;
    assert!(!cell.is_halted(), "the premise is a running cell");

    cell.autonomy_mut()
        .kill_switch_mut()
        .trip_global(t(10), "drop-copy", "a break");
    cell.apply_polled_halt(PolledHalt::Engaged("drill".to_string()), t(11));
    assert!(
        cell.autonomy().kill_switch().is_globally_tripped() && cell.polled_halt().is_some(),
        "the premise is a cell held by both wires"
    );

    let operator = OperatorIdentity::verified("alice@example.com", "hardware-key", t(12));
    cell.autonomy_mut()
        .kill_switch_mut()
        .clear_global(&operator, t(12))?;
    assert!(
        !cell.autonomy().kill_switch().is_globally_tripped(),
        "the premise failed: the credential did not clear the kill switch"
    );

    assert!(
        cell.is_halted(),
        "clearing the kill switch released the polled halt, so the two wires share a release"
    );
    assert!(
        cell.polled_halt().is_some(),
        "the polled halt's own state was cleared by a credential that never named it"
    );
    let report = work(&mut cell, t(13))?;
    assert!(
        report.halted && report.orders.is_empty(),
        "a cell whose flag is still present ran a pass"
    );
    assert_eq!(
        metrics
            .snapshot()
            .counter(names::EDGE_REFUSALS, &by("gate", "polled_halt")),
        1,
        "the pass was not refused under the wire that still holds the cell"
    );
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.gauge(names::EDGE_HALTED, &by("source", "kill_switch")),
        Some(0.0),
        "the cleared kill switch still charts as engaged"
    );
    assert_eq!(
        snapshot.gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(1.0),
        "the polled halt fell on a clearance that cannot release it"
    );
    Ok(())
}

// --- the journal-pressure wire -----------------------------------------------

#[test]
fn the_halted_gauge_reports_the_journal_source() -> Result<()> {
    // ADR 0100 §6's fourth wire must chart under its own `source`. Its
    // release is the spool recovering, not the flag file and not a payload,
    // so an operator paged on it under `polled` would go looking at the
    // wrong thing. And a cell built without the wire must publish no
    // journal series at all: a permanent zero there is a number nobody
    // computed.
    use qip_edge::cell::GATE_JOURNAL_PRESSURE;
    use qip_edge::pressure::{Exhaustion, JournalPressure};
    let (_unwired, unwired_metrics) = wired_cell()?;
    assert_eq!(
        unwired_metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(0.0),
        "the premise failed: the unwired cell published no halt gauge at all"
    );
    assert_eq!(
        unwired_metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "journal")),
        None,
        "a cell built without the journal wire published a journal halt series"
    );

    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_journal_heartbeat(Duration::from_secs(2))
        .expect("a positive heartbeat bound");
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));
    cell.track(book()?);

    // Wired and never fed: halted at wiring time, before any pass.
    assert_eq!(
        metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "journal")),
        Some(1.0),
        "a wired cell with no reading did not chart the journal halt at wiring time"
    );

    cell.apply_journal_pressure(JournalPressure::Exhausted(Exhaustion::Fenced), t(10))?;
    let halted = metrics.snapshot();
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "journal")),
        Some(1.0),
        "an exhausted spool left the journal gauge at zero"
    );
    assert_eq!(
        halted.gauge(names::EDGE_HALTED, &by("source", "polled")),
        Some(0.0),
        "the journal halt was charted as the polled flag, which has a different release"
    );
    let report = work(&mut cell, t(11))?;
    assert!(report.halted && report.orders.is_empty());
    assert_eq!(
        metrics
            .snapshot()
            .counter(names::EDGE_REFUSALS, &by("gate", GATE_JOURNAL_PRESSURE)),
        1,
        "the halted pass was not refused under the journal-pressure gate"
    );

    cell.apply_journal_pressure(JournalPressure::Normal, t(12))?;
    assert_eq!(
        metrics
            .snapshot()
            .gauge(names::EDGE_HALTED, &by("source", "journal")),
        Some(0.0),
        "a recovered spool still charts the journal halt"
    );
    Ok(())
}

// --- reconciliation ----------------------------------------------------------

#[test]
fn a_reconciliation_break_is_counted_and_raises_the_kill_switch_gauge() -> Result<()> {
    // The venue's own account says half the order traded. That is a break,
    // the break trips the kill switch, and the kill switch stops passes —
    // so the gauge must be written by the break itself, not by the next
    // pass, which will never run.
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let report = work(&mut cell, t(50))?;
    let order = report
        .orders
        .first()
        .cloned()
        .ok_or_else(|| Error::not_found("an order from a cell that signalled"))?;

    cell.observe_drop_copy(DropCopyFill {
        order_id: order.order_id.clone(),
        venue: order.venue.clone(),
        quantity: order.quantity / dec!("2"),
        price: order.price,
        at: t(55),
    });
    let breaks = cell.reconcile(t(60));
    assert_eq!(
        breaks.len(),
        1,
        "the premise failed: a half fill reconciled clean"
    );
    assert!(
        cell.is_halted(),
        "the premise failed: the break did not halt the cell"
    );

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_RECONCILIATION_BREAKS, &base()),
        1,
        "the break was not counted"
    );
    assert_eq!(
        snapshot.gauge(names::EDGE_HALTED, &by("source", "kill_switch")),
        Some(1.0),
        "a break tripped the kill switch and the gauge did not say so"
    );

    // The pass that follows is refused under the switch, and counted.
    let halted = work(&mut cell, t(61))?;
    assert!(halted.halted);
    let after = metrics.snapshot();
    assert_eq!(
        after.counter(names::EDGE_REFUSALS, &by("gate", "kill_switch")),
        1,
        "the halted pass was not refused under the kill-switch gate"
    );
    assert_eq!(
        after.counter(names::EDGE_WORK_PASSES, &base()),
        2,
        "the halted pass was not counted"
    );
    Ok(())
}

// --- ADR 0039: the cell's share of its region's grant ------------------------

/// The operator's ceiling on every table below. High enough that what the
/// bound gauge reports is always the centre's share and never the local
/// backstop, which would make a narrowed cell and a capped one identical.
const CEILING: &str = "100000000";

/// One grant, sized exactly, so the share a manifest naming it derives is
/// this number and every assertion below is against something the test
/// computed rather than against whatever the cell happened to produce.
const GRANT: &str = "250000";

/// An envelope whose gross, per-order and loss limits are all `gross`.
///
/// The signature is deterministic over the envelope's terms, so signing the
/// same terms twice names the grant the cell already holds. That is how a
/// manifest names a grant without the test reaching inside the cell for it —
/// and it is how the centre does it too.
fn envelope_of(strategy: &str, gross: Decimal) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(strategy),
            CELL,
            gross,
            gross,
            gross,
            vec![venue()],
            t(0),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))
}

fn deploy_under(cell: &mut Cell, strategy: &str, envelope: VerifiedEnvelope) -> Result<()> {
    let (compiled, program) = firing_strategy(strategy, SignalKind::Enter, "10")?;
    cell.deploy_with_pricing(compiled, program, envelope, PricingPolicy::Marketable)
}

/// A wired cell over `table`, holding a grant of `GRANT` for each named
/// strategy. Deploying before any payload arrives moves nothing on the share
/// series — `Cell::deploy` re-derives only under a payload already applied —
/// so every test below starts from a cell that has recorded no share.
fn share_cell(table: &RegionTable, strategies: &[&str]) -> Result<(Cell, Arc<Metrics>)> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?
        .with_metrics(Arc::clone(&metrics))
        .with_region_table(table.clone());
    cell.track(book()?);
    for strategy in strategies {
        deploy_under(&mut cell, strategy, envelope_of(strategy, d(GRANT))?)?;
    }
    Ok((cell, metrics))
}

/// A verified payload for this cell whose `capital_grants` slot names
/// `grants`, or is unproduced when `None` — the centre withholding it.
fn share_policy(
    sequence: u64,
    issued_at: Timestamp,
    grants: Option<Vec<String>>,
) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, issued_at);
    if let Some(live_grants) = grants {
        payload.capital_grants = Slot::produced(GrantManifest { live_grants }, issued_at);
    }
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

fn shares(metrics: &Metrics, outcome: &str) -> u64 {
    metrics
        .snapshot()
        .counter(EDGE_REGION_SHARE_APPLIED, &by("outcome", outcome))
}

fn share_bound(metrics: &Metrics) -> Option<f64> {
    metrics.snapshot().gauge(EDGE_REGION_SHARE_BOUND, &base())
}

#[test]
fn a_payload_naming_this_cells_grant_charts_the_bound_and_counts_the_share_as_applied() -> Result<()>
{
    // The failure this prevents: a bound that moves only in the journal. A
    // cell the centre has narrowed to nothing and a cell that has spent its
    // share both report a free balance of zero, and with no bound beside it
    // nothing on a chart tells those two apart.
    let table = RegionTable::unfunded(d(CEILING))?;
    let (mut cell, metrics) = share_cell(&table, &["alpha"])?;
    let signature = envelope_of("alpha", d(GRANT))?.signature().to_string();

    assert_eq!(
        share_bound(&metrics),
        None,
        "the premise failed: a cell nobody has named a share for already published a bound"
    );
    assert_eq!(
        shares(&metrics, "applied"),
        0,
        "the premise failed: a share was counted before any payload arrived"
    );

    cell.apply_policy(share_policy(1, t(10), Some(vec![signature]))?, t(10))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(d(GRANT)),
        "the premise failed: the payload did not re-base the table to the grant it named"
    );

    assert_eq!(
        share_bound(&metrics),
        Some(d(GRANT).to_f64()),
        "the applied share left the bound uncharted"
    );
    assert_eq!(
        shares(&metrics, "applied"),
        1,
        "the applied share was not counted under its own outcome"
    );
    for other in ["rederived", "refused_lower_sequence", "withheld"] {
        assert_eq!(
            shares(&metrics, other),
            0,
            "a payload's re-base was counted as {other}"
        );
    }
    Ok(())
}

#[test]
fn a_grant_landing_after_the_payload_naming_it_raises_the_bound_and_counts_a_rederivation()
-> Result<()> {
    // A node applies a payload before it deploys the plan that payload names,
    // so the first sum over the manifest finds no grant and the table funds
    // nothing. What happens when the grant lands is invisible otherwise: the
    // bound rises with no payload behind it, and an operator reading only
    // `applied` sees a cell whose share never moved after sequence one.
    let table = RegionTable::unfunded(d(CEILING))?;
    let (mut cell, metrics) = share_cell(&table, &[])?;
    let envelope = envelope_of("alpha", d(GRANT))?;
    let signature = envelope.signature().to_string();

    cell.apply_policy(share_policy(1, t(10), Some(vec![signature]))?, t(10))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(Decimal::ZERO),
        "the premise failed: a manifest naming a grant nobody holds yet funded the table"
    );
    assert_eq!(
        share_bound(&metrics),
        Some(0.0),
        "the premise failed: the first sum over the manifest charted no bound"
    );
    assert_eq!(
        shares(&metrics, "rederived"),
        0,
        "the premise failed: a re-derivation was counted before the grant landed"
    );

    deploy_under(&mut cell, "alpha", envelope)?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(d(GRANT)),
        "the premise failed: the landed grant did not fund the table"
    );

    assert_eq!(
        share_bound(&metrics),
        Some(d(GRANT).to_f64()),
        "the bound charted still reads the nothing the payload alone summed to"
    );
    assert_eq!(
        shares(&metrics, "rederived"),
        1,
        "the re-derivation was not counted under its own outcome"
    );
    assert_eq!(
        shares(&metrics, "applied"),
        1,
        "the re-derivation was counted as a fresh re-base, so the two cannot be told apart"
    );
    Ok(())
}

#[test]
fn a_share_offered_under_a_sequence_the_ledger_has_passed_is_counted_as_a_replay() -> Result<()> {
    // The ledger keeps the sequence guard itself so the guarantee does not
    // rest on `Cell::apply_policy` remembering to check — and here the cell's
    // own guard cannot fire, because this cell has applied no payload at all
    // and the table it was handed already carries a newer share. Without the
    // counter the refusal is one line in a journal nobody reads, and
    // something re-sending captured payloads at a cell looks like silence.
    let table = RegionTable::unfunded(d(CEILING))?;
    let held = d("500000");
    table.rebase(CELL, held, 9)?;
    let (mut cell, metrics) = share_cell(&table, &["alpha"])?;

    assert_eq!(
        shares(&metrics, "refused_lower_sequence"),
        0,
        "the premise failed: a replay was counted before one was offered"
    );
    assert_eq!(
        share_bound(&metrics),
        None,
        "the premise failed: the cell charted a bound it never applied"
    );

    let signature = envelope_of("alpha", d(GRANT))?.signature().to_string();
    cell.apply_policy(share_policy(5, t(10), Some(vec![signature]))?, t(10))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(held),
        "the premise failed: a share under a sequence the ledger has passed moved the bound"
    );

    assert_eq!(
        shares(&metrics, "refused_lower_sequence"),
        1,
        "the replayed share was not counted under its own outcome"
    );
    assert_eq!(
        shares(&metrics, "applied"),
        0,
        "a share the ledger refused was counted as applied"
    );
    assert_eq!(
        share_bound(&metrics),
        None,
        "a refused share published a bound the ledger never took"
    );
    Ok(())
}

#[test]
fn a_payload_that_says_nothing_about_capital_is_counted_as_withheld_and_moves_no_bound()
-> Result<()> {
    // "The centre narrowed us to nothing" and "the centre has stopped saying
    // anything about capital" leave the same table and the same balance. One
    // is a plan and the other is an outage, and the only thing separating
    // them on a chart is that the second was counted.
    let table = RegionTable::unfunded(d(CEILING))?;
    let (mut cell, metrics) = share_cell(&table, &["alpha"])?;
    assert_eq!(
        shares(&metrics, "withheld"),
        0,
        "the premise failed: a withheld manifest was counted before any payload arrived"
    );

    // `fresh_policy` produces the three capability slots and leaves
    // `capital_grants` unproduced, which is the centre saying nothing.
    cell.apply_policy(fresh_policy(1, t(10))?, t(10))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(Decimal::ZERO),
        "the premise failed: a payload carrying no manifest moved the bound"
    );

    assert_eq!(
        shares(&metrics, "withheld"),
        1,
        "a payload that said nothing about capital was not counted as withheld"
    );
    assert_eq!(
        share_bound(&metrics),
        None,
        "a withheld manifest published a bound nobody applied"
    );
    for other in ["applied", "rederived", "refused_lower_sequence"] {
        assert_eq!(
            shares(&metrics, other),
            0,
            "a withheld manifest was counted as {other}"
        );
    }

    // A cell holding no table counts nothing: it has no share for the centre
    // to withhold, and counting one would put every table-less cell in the
    // tree on a series meant to say a downlink has gone quiet about capital.
    let (mut tableless, tableless_metrics) = wired_cell()?;
    assert!(
        tableless.region_allocation_bound().is_none(),
        "the premise failed: the contrast cell holds a region table"
    );
    tableless.apply_policy(fresh_policy(1, t(10))?, t(10))?;
    assert_eq!(
        shares(&tableless_metrics, "withheld"),
        0,
        "a cell with no region table counted a share the centre withheld from nobody"
    );
    Ok(())
}

// --- §36.3: dark regions, and reconciling before resuming --------------------

#[test]
fn a_cell_told_a_region_it_mirrors_into_is_dark_publishes_it_before_its_first_pass_and_until_it_returns()
-> Result<()> {
    // The failure this prevents: a gauge written only where the reading
    // changes. A cell told a peer is dark and then halted for its own
    // reasons would stop publishing, and a series that stops being updated
    // reads exactly like a cell whose peers are all answering — which is the
    // reading an operator takes during somebody else's incident.
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_venue_in_region(VenueId::new("XPAR"), "europe-west9")?;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));

    // Premise: both arms are published before anything is dark, so the
    // assertions below are about a number that moved rather than about a
    // series that appeared.
    let before = metrics.snapshot();
    assert_eq!(
        before.gauge(EDGE_REGIONS_DARK, &by("source", "declared")),
        Some(0.0),
        "a freshly wired cell published no declared-dark gauge"
    );
    assert_eq!(
        before.gauge(EDGE_REGIONS_DARK, &by("source", "unreadable")),
        Some(0.0),
        "a freshly wired cell published no unreadable-wire gauge"
    );

    cell.apply_region_outlook(RegionOutlook::declared(["europe-west9".to_string()])?, t(9));
    let dark = metrics.snapshot();
    assert_eq!(
        dark.gauge(EDGE_REGIONS_DARK, &by("source", "declared")),
        Some(1.0),
        "a declared dark region left the gauge at zero"
    );
    assert_eq!(
        dark.gauge(EDGE_REGIONS_DARK, &by("source", "unreadable")),
        Some(0.0),
        "a declared region was attributed to an unreadable wire"
    );

    // A halted pass leaves it standing. Stated as what it is rather than as
    // proof of the write inside `Cell::work`: the registry's gauge holds its
    // last value and every path that can change this reading records at its
    // own seam, so no mutation of the pass-time write could be seen here.
    // What this does falsify is a halt path that reset the reading.
    cell.apply_halt(halt(t(10))?, t(10));
    assert!(
        cell.is_halted(),
        "the premise failed: the halt did not take"
    );
    let report = work(&mut cell, t(11))?;
    assert!(report.halted, "the premise failed: the pass was not halted");
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_REGIONS_DARK, &by("source", "declared")),
        Some(1.0),
        "a halted pass left the cell reading as though its peers were answering"
    );

    // And a region that comes back is the series falling, not stopping.
    cell.apply_region_outlook(RegionOutlook::AllLit, t(12));
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_REGIONS_DARK, &by("source", "declared")),
        Some(0.0),
        "a region that came back still reads as dark"
    );
    Ok(())
}

#[test]
fn a_cell_whose_region_wire_cannot_be_read_publishes_every_foreign_region_it_holds_as_dark()
-> Result<()> {
    // The count is over the regions this cell's own venue map places abroad,
    // because that is what the suspension costs *here*. A gauge counting the
    // names in a declaration would have an operator hunting for mirrors that
    // never existed.
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_venue_in_region(VenueId::new("XPAR"), "europe-west9")?
        .with_venue_in_region(VenueId::new("XTSE"), "northamerica-northeast1")?;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));
    cell.apply_region_outlook(RegionOutlook::unreadable("the mount is gone")?, t(9));

    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.gauge(EDGE_REGIONS_DARK, &by("source", "unreadable")),
        Some(2.0),
        "an unreadable wire should darken both foreign regions and not the cell's own"
    );
    assert_eq!(
        snapshot.gauge(EDGE_REGIONS_DARK, &by("source", "declared")),
        Some(0.0),
        "an unreadable wire was charted as a declaration"
    );
    Ok(())
}

#[test]
fn a_restarted_cell_publishes_how_many_venues_have_yet_to_answer_and_the_gauge_falls_to_zero()
-> Result<()> {
    // "Nothing is outstanding" and "this node is paused pending
    // reconciliation" are the two states this series exists to tell apart,
    // and both of them look like a quiet node on every other series the cell
    // publishes.
    let (mut cell, metrics) = wired_cell()?;
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_VENUES_AWAITING_RECONCILIATION, &base()),
        Some(0.0),
        "a freshly wired cell published no reconciliation gauge"
    );

    cell.require_reconciliation_before_resuming("a prior session was found in the store", t(5))?;
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_VENUES_AWAITING_RECONCILIATION, &base()),
        Some(1.0),
        "an armed discipline left the gauge at zero"
    );
    // Still standing on the refused pass — the pass an operator is looking at
    // when they ask why the node is quiet. Asserted with the same honest
    // limit as the halted pass in the test above: the gauge holds its last
    // value, so this falsifies a pass that cleared it rather than the
    // pass-time write itself.
    let report = work(&mut cell, t(10))?;
    assert!(
        report
            .refusals
            .iter()
            .any(|(gate, _)| gate == "awaiting_reconciliation"),
        "the premise failed: the pass was not refused under the reconciliation gate: {:?}",
        report.refusals
    );
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_VENUES_AWAITING_RECONCILIATION, &base()),
        Some(1.0)
    );

    cell.observe_venue_account(VenueAccount::empty(venue(), t(11)), t(11))?;
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_VENUES_AWAITING_RECONCILIATION, &base()),
        Some(0.0),
        "the venue answered and the gauge still reads as waiting"
    );
    Ok(())
}
// --- slot 12 at the cell -------------------------------------------------------

/// The slot-12 series for this cell's venue, one arm.
fn posture_gauge(metrics: &Metrics, arm: &str) -> Option<f64> {
    metrics.snapshot().gauge(
        qip_edge::telemetry::EDGE_VENUE_ADVERSARY_POSTURE,
        &labels([
            ("cell", CELL),
            ("region", REGION),
            ("venue", VENUE),
            ("posture", arm),
        ]),
    )
}

/// A policy whose only produced slot is slot 12, naming `venue` with the
/// given profile.
fn policy_with_profile(
    sequence: u64,
    issued_at: Timestamp,
    venue: &str,
    profile: serde_json::Value,
) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, issued_at);
    payload.adversary_profiles = Slot::produced(
        qip_contracts::policy::AdversaryProfiles {
            venues: [(venue.to_string(), profile)].into_iter().collect(),
        },
        issued_at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

#[test]
fn slot_twelves_posture_for_a_configured_venue_reaches_the_cells_exposition_one_hot_and_moves_with_the_policy()
-> Result<()> {
    // The failure this closes: slot 12 was produced at the centre and read by
    // nothing on the edge, so a posture the centre found about a venue
    // reached no process that trades there. It is now charted at the cell —
    // and charted one-hot, because a gauge that only ever wrote the current
    // arm would leave `adapting` at one for ever after the venue went benign.
    use qip_edge::telemetry::AdversaryPostureLabel;
    let (mut cell, metrics) = wired_cell()?;

    // Premise: nothing is charted and nothing is stated before a policy.
    assert_eq!(
        posture_gauge(&metrics, "adapting"),
        None,
        "the premise failed: a posture was charted before any policy"
    );
    assert_eq!(
        cell.adversary_posture(&venue()),
        AdversaryPostureLabel::Unstated,
        "the premise failed: a cell with no policy states a posture"
    );

    // The centre says this venue is adapting.
    cell.apply_policy(
        policy_with_profile(
            1,
            t(10),
            VENUE,
            serde_json::json!({ "posture": "adapting", "measured": 12 }),
        )?,
        t(10),
    )?;
    assert_eq!(
        cell.adversary_posture(&venue()),
        AdversaryPostureLabel::Adapting
    );
    assert_eq!(
        posture_gauge(&metrics, "adapting"),
        Some(1.0),
        "the stated posture is not at one"
    );
    for arm in [
        "unmeasured",
        "benign",
        "deteriorating",
        "unstated",
        "unknown",
    ] {
        assert_eq!(
            posture_gauge(&metrics, arm),
            Some(0.0),
            "the {arm} arm was not written at zero beside the stated one"
        );
    }

    // The next payload names a venue this cell is not configured for and
    // says nothing about this one: the venue is unstated, `adapting` drops
    // to zero rather than lingering, and no series is minted for a venue
    // outside the deployment's list.
    cell.apply_policy(
        policy_with_profile(
            2,
            t(20),
            "ELSEWHERE",
            serde_json::json!({ "posture": "benign" }),
        )?,
        t(20),
    )?;
    assert_eq!(
        cell.adversary_posture(&venue()),
        AdversaryPostureLabel::Unstated
    );
    assert_eq!(
        posture_gauge(&metrics, "adapting"),
        Some(0.0),
        "the earlier posture lingered at one after the centre stopped stating it"
    );
    assert_eq!(posture_gauge(&metrics, "unstated"), Some(1.0));
    assert_eq!(
        metrics.snapshot().gauge(
            qip_edge::telemetry::EDGE_VENUE_ADVERSARY_POSTURE,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("venue", "ELSEWHERE"),
                ("posture", "benign"),
            ]),
        ),
        None,
        "a payload naming an unconfigured venue minted a series for it"
    );

    // A posture string this build does not know is charted as unknown, not
    // as any measurement.
    cell.apply_policy(
        policy_with_profile(3, t(30), VENUE, serde_json::json!({ "posture": "hostile" }))?,
        t(30),
    )?;
    assert_eq!(
        cell.adversary_posture(&venue()),
        AdversaryPostureLabel::Unknown
    );
    assert_eq!(posture_gauge(&metrics, "unknown"), Some(1.0));
    assert_eq!(posture_gauge(&metrics, "unstated"), Some(0.0));
    assert_eq!(posture_gauge(&metrics, "unmeasured"), Some(0.0));
    Ok(())
}

// --- EXEC-020: execution-mode enablement --------------------------------------

fn mode_support() -> qip_execution_engine::modes::ModeSupport {
    qip_execution_engine::modes::ModeSupport {
        jurisdiction: "US".to_string(),
        legally_permitted: true,
        operationally_supported: true,
    }
}

#[test]
fn an_order_in_a_mode_not_enabled_at_its_venue_is_refused_before_an_order_number_is_spent()
-> Result<()> {
    use qip_execution_engine::modes::{ExecutionMode, ModeGate};

    // Premise: the same strategy on a cell with no gate does place an order, so
    // the refusal below is the gate's and not a cell that could never trade.
    let (mut ungated, _) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    assert_eq!(work(&mut ungated, t(50))?.orders.len(), 1);

    // A gate with nothing enabled refuses the order and says so on its own gate.
    let (cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let mut cell = cell.with_mode_gate(ModeGate::new());
    assert!(work(&mut cell, t(50)).is_err());
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::EDGE_REFUSALS, &by("gate", "mode_disabled")),
        1
    );
    assert_eq!(
        snapshot.counter(names::EDGE_ORDERS_PLACED, &by("venue", VENUE)),
        0
    );

    // Enabling the wrong mode at the venue still refuses; the right one admits.
    let mut wrong = ModeGate::new();
    wrong.enable(VENUE, ExecutionMode::Derivatives, &mode_support())?;
    let (cell, _) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let mut cell = cell.with_mode_gate(wrong);
    assert!(work(&mut cell, t(50)).is_err());

    let mut right = ModeGate::new();
    right.enable(VENUE, ExecutionMode::OrderTaking, &mode_support())?;
    let (cell, _) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    let mut cell = cell.with_mode_gate(right);
    assert_eq!(work(&mut cell, t(50))?.orders.len(), 1);
    Ok(())
}
// --- the dependency rows the cell measures itself (R12-RES-8026) -------------
//
// `qip_edge_capability_freshness` carried only the three policy-fed rows, so
// a cell whose venue feed had gone silent, whose venues were all quarantined
// or whose venues' clocks had run ahead sized and refused accordingly while
// the chart a desk watches said nothing had narrowed. Each test below drives
// the cell through the event and asserts the specific `capability` series
// moved, and that it was absent before the cell had measured anything — a
// `2` charted for a row nobody measured is the number this series refuses.

fn freshness(metrics: &Metrics, capability: Capability) -> Option<f64> {
    metrics.snapshot().gauge(
        names::EDGE_CAPABILITY_FRESHNESS,
        &by("capability", capability.as_str()),
    )
}

/// Mutation: drop `Capability::Feed` from the dependency-row loop in
/// `CellMetrics::narrowing` — the series stays absent and the `Some(0.0)`
/// assertion fires.
#[test]
fn a_venue_feed_going_silent_moves_the_feed_row_from_fresh_to_unavailable() -> Result<()> {
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    work(&mut cell, t(10))?;
    assert_eq!(
        freshness(&metrics, Capability::Feed),
        None,
        "a feed row was charted before the cell had heard any venue"
    );

    cell.feed_heartbeat(&venue(), t(20));
    work(&mut cell, t(21))?;
    assert_eq!(
        freshness(&metrics, Capability::Feed),
        Some(0.0),
        "a venue heard a second ago did not chart as fresh"
    );

    // Past the five-second bound, and the cell's only venue: no venue heard.
    work(&mut cell, t(40))?;
    assert_eq!(
        freshness(&metrics, Capability::Feed),
        Some(2.0),
        "every venue silent past its bound did not chart as unavailable"
    );
    Ok(())
}

/// One level per call, stamped `lead` milliseconds (the bytes, as text) ahead
/// of the cell's capture instant, so a test can run a venue's clock ahead.
#[derive(Debug, Default)]
struct LeadDecoder {
    sequence: u64,
    consumed: usize,
    diagnostics: qip_protocols::decoder::Diagnostics,
}

impl qip_protocols::decoder::Decoder for LeadDecoder {
    fn decode(&mut self, bytes: &[u8], captured_at: Timestamp) -> Result<Vec<MarketMessage>> {
        let lead: i64 = std::str::from_utf8(bytes)
            .map_err(|e| Error::invalid(e.to_string()))?
            .trim()
            .parse()
            .map_err(|_| Error::invalid("a lead is a number of milliseconds"))?;
        self.sequence += 1;
        self.consumed = bytes.len();
        Ok(vec![MarketMessage::new(
            object(),
            Origin::new(venue(), "feed-a", 0, self.sequence),
            MessageBody::LevelSet {
                side: BookSide::Bid,
                price: d("99"),
                quantity: d("500"),
                order_count: None,
            },
            captured_at.saturating_add(Duration::from_millis(lead)),
            captured_at,
        )])
    }

    fn protocol(&self) -> &str {
        "lead"
    }

    fn consumed(&self) -> usize {
        self.consumed
    }

    fn diagnostics(&self) -> &qip_protocols::decoder::Diagnostics {
        &self.diagnostics
    }
}

/// Mutation: drop `Capability::Clock` from the dependency-row loop in
/// `CellMetrics::narrowing` — the series stays absent and the `Some(0.0)`
/// assertion fires.
#[test]
fn a_venue_clock_running_ahead_of_the_cell_moves_the_clock_row() -> Result<()> {
    let (mut cell, metrics) = wired_cell()?;
    cell.protocols_mut()
        .register(venue(), "feed-a", Box::new(LeadDecoder::default()))?;
    let feed = qip_protocols::FeedKey::new(venue(), "feed-a");
    work(&mut cell, t(10))?;
    assert_eq!(
        freshness(&metrics, Capability::Clock),
        None,
        "a clock row was charted before any venue time had been measured"
    );

    cell.on_bytes(&feed, b"0", t(20))?;
    work(&mut cell, t(20))?;
    assert_eq!(
        freshness(&metrics, Capability::Clock),
        Some(0.0),
        "a venue stamping at the cell's own instant did not chart as fresh"
    );

    // Two seconds ahead, past the 500 ms default bound, on the only venue.
    cell.on_bytes(&feed, b"2000", t(21))?;
    work(&mut cell, t(21))?;
    assert_eq!(
        freshness(&metrics, Capability::Clock),
        Some(2.0),
        "every measured venue skewed did not chart as unavailable"
    );
    Ok(())
}

/// A placer whose venue rejects every order, so venue health quarantines it.
#[derive(Debug, Default)]
struct RejectingGateway;

impl Placer for RejectingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        Err(Error::unavailable(format!(
            "{} is not accepting orders",
            venue.as_str()
        )))
    }
}

/// Mutation: drop `Capability::VenueSession` from the dependency-row loop in
/// `CellMetrics::narrowing` — the series stays absent and the `Some(0.0)`
/// assertion fires.
#[test]
fn a_venue_quarantined_for_rejecting_orders_moves_the_venue_session_row() -> Result<()> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_venue_health(qip_routing::health::HealthPolicy {
            min_samples: 3,
            quarantine_reject_rate_f64: 0.5,
            quarantine_for: Duration::from_secs(60),
            ..qip_routing::health::HealthPolicy::default()
        });
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));
    cell.track(book()?);
    let (compiled, program) = firing_strategy("alpha", SignalKind::Enter, "100")?;
    cell.deploy_with_pricing(
        compiled,
        program,
        signed_envelope("alpha")?,
        PricingPolicy::Marketable,
    )?;

    let mut gateway = RejectingGateway;
    for now in [10, 11, 12] {
        // Each pass's order is rejected; what the pass is for here is the
        // rejection venue health records.
        assert!(
            cell.work(t(now), &mut gateway).is_err(),
            "premise: the rejecting venue's order failed"
        );
        if now == 10 {
            // Recorded before the first rejection was counted: one sample is
            // under the three the quarantine waits for.
            assert_eq!(
                freshness(&metrics, Capability::VenueSession),
                Some(0.0),
                "a cell holding venue health and no quarantine did not chart its session row \
                 as fresh"
            );
        }
    }
    work(&mut cell, t(13))?;
    assert_eq!(
        freshness(&metrics, Capability::VenueSession),
        Some(2.0),
        "the cell's only venue quarantined did not chart its session row as unavailable"
    );
    Ok(())
}

/// The session row is not charted on a cell with no venue health: it has no
/// reading of it, and `unavailable` would be a default, not a measurement.
///
/// Mutation: publish the three dependency rows through
/// `state.freshness(capability)` instead of `state.observed(capability)` —
/// the session row appears as `2` and the assertion fires.
#[test]
fn a_cell_without_venue_health_charts_no_venue_session_row() -> Result<()> {
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    work(&mut cell, t(10))?;
    assert!(
        freshness(&metrics, Capability::BeliefState).is_some(),
        "premise: the pass recorded the narrowing at all"
    );
    assert_eq!(freshness(&metrics, Capability::VenueSession), None);
    Ok(())
}

// --- the declared dependencies are the observed ones -------------------------

/// Every capability as the contract names it: the six cognitive rows and the
/// six dependency rows.
fn every_capability() -> std::collections::BTreeSet<Capability> {
    Capability::all()
        .into_iter()
        .chain(Capability::dependencies())
        .collect()
}

/// The capabilities `Cell::narrowing` has a reading of at `now`.
fn observed(cell: &Cell, now: Timestamp) -> std::collections::BTreeSet<Capability> {
    let state = cell.narrowing(now);
    every_capability()
        .into_iter()
        .filter(|capability| state.observed(*capability).is_some())
        .collect()
}

/// Drive `cell` until it has observed every reading it can: a fresh policy
/// for the payload-fed rows and the fabric, a journal-pressure reading and a
/// custody reading where the cell is wired for them, and one venue batch for
/// the feed and the clock. The venue-session row needs nothing beyond venue
/// health being held. Returns the instant the readings were taken at.
fn drive_every_reading(cell: &mut Cell) -> Result<Timestamp> {
    cell.apply_policy(fresh_policy(1, t(10))?, t(10))?;
    if cell.config().journal_wire {
        cell.apply_journal_pressure(qip_edge::pressure::JournalPressure::Normal, t(10))?;
    }
    if cell.config().custody_statements {
        cell.observe_custody(qip_contracts::degradation::Freshness::Fresh)?;
    }
    cell.protocols_mut()
        .register(venue(), "feed-a", Box::new(LeadDecoder::default()))?;
    let feed = qip_protocols::FeedKey::new(venue(), "feed-a");
    cell.on_bytes(&feed, b"0", t(20))?;
    work(cell, t(20))?;
    Ok(t(20))
}

/// R12-RES-8026: the inputs a cell's degradation table declares
/// (`DegradationEnvelope::dependencies_of`, a hand-kept list) are exactly the
/// inputs `Cell::narrowing` reads, with ingestion the one declared input it
/// never observes — ingestion's envelope is the per-book `stale_book` gate,
/// not a table row. Checked on a cell wired for every input and on a cell
/// wired for none of the optional ones, so a row the list adds that the cell
/// never reads, and a reading the cell takes that the list forgot, each fail.
/// Premise: the driven cell observed something in both arms.
///
/// Mutations: drop the `Capability::VenueSession` insert from
/// `dependencies_of`, or make `Cell::narrowing` skip the custody reading; each
/// fails here.
#[test]
fn the_inputs_a_cell_declares_an_envelope_for_are_the_inputs_its_narrowing_reads() -> Result<()> {
    use qip_edge::degradation::DegradationEnvelope;
    let wired = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_journal_heartbeat(Duration::from_secs(2))
        .expect("a positive heartbeat bound")
        .with_custody_statements(Duration::from_secs(300))
        .expect("a positive statement period")
        .with_venue_health(qip_routing::health::HealthPolicy::default());
    let bare = CellConfig::new(CELL, REGION).with_venue(venue());
    for (arm, config) in [("wired", wired), ("bare", bare)] {
        let declared = DegradationEnvelope::dependencies_of(&config);
        let mut cell = Cell::new(
            config,
            FeatureEngine::new(MarketState::default(), Duration::from_secs(5)),
        )?;
        let now = drive_every_reading(&mut cell)?;
        let seen = observed(&cell, now);
        assert!(
            seen.contains(&Capability::Feed) && seen.contains(&Capability::Clock),
            "premise ({arm}): the venue batch was read: {seen:?}"
        );
        let mut expected = declared.clone();
        assert!(
            expected.remove(&Capability::Ingestion),
            "premise ({arm}): ingestion is declared, as the per-book row"
        );
        assert_eq!(
            seen, expected,
            "{arm}: the cell's narrowing reads {seen:?} but its table declares {declared:?}"
        );
    }
    Ok(())
}

// --- the ledger-lag halt (R12-RES-10127) ---------------------------------------

fn refusals_under(metrics: &Metrics, gate: &str) -> u64 {
    metrics
        .snapshot()
        .counter(names::EDGE_REFUSALS, &by("gate", gate))
}

fn ledger_lag_gauge(metrics: &Metrics) -> Option<f64> {
    metrics
        .snapshot()
        .gauge(names::EDGE_HALTED, &by("source", "ledger_lag"))
}

/// Orders stop when the ledger trails by more than the committed ceiling and
/// resume when it has caught up. The ceiling itself is still keeping up, as the
/// objective that declares it reads it.
///
/// The failure this prevents: a cell that goes on trading on capital the ledger
/// has not confirmed because the lag it could see never reached it. A cell fed
/// nothing is not halted and charts nothing, because there is no ledger for it
/// to be behind.
///
/// Mutations: `>` to `>=` on the ceiling (the boundary reading halts); drop
/// `ledger_lag_halted` from `halted_other_than_by_journal` (no pass is refused);
/// drop the gate arm (the refusal is filed under `journal_pressure`).
#[test]
fn orders_stop_past_the_ledger_lag_ceiling_and_resume_when_the_ledger_catches_up() -> Result<()> {
    let ceiling = qip_observability::critical_paths::LEDGER_LAG_CEILING_RECORDS;
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;

    // Premise: nothing has been fed, so nothing is charted and the cell trades.
    assert_eq!(
        ledger_lag_gauge(&metrics),
        None,
        "premise: a series before any reading"
    );
    let quiet = work(&mut cell, t(50))?;
    assert_eq!(
        quiet.orders.len(),
        1,
        "premise: the cell placed no order: {:?}",
        quiet.refusals
    );

    cell.observe_ledger_lag(ceiling, t(51))?;
    assert_eq!(
        ledger_lag_gauge(&metrics),
        Some(0.0),
        "a lag at the ceiling is keeping up"
    );
    assert!(!cell.ledger_lagging());

    cell.observe_ledger_lag(ceiling + 1.0, t(52))?;
    assert_eq!(ledger_lag_gauge(&metrics), Some(1.0));
    let before = refusals_under(&metrics, "ledger_lag");
    let halted = work(&mut cell, t(53))?;
    assert!(halted.halted, "a lagging cell did not halt");
    assert!(
        halted.orders.is_empty(),
        "a lagging cell placed an order: {:?}",
        halted.orders
    );
    assert_eq!(
        refusals_under(&metrics, "ledger_lag"),
        before + 1,
        "the halt was not refused under its own gate"
    );

    cell.observe_ledger_lag(0.0, t(54))?;
    let resumed = work(&mut cell, t(55))?;
    assert_eq!(
        resumed.orders.len(),
        1,
        "the cell stayed stopped after the ledger caught up"
    );
    assert_eq!(ledger_lag_gauge(&metrics), Some(0.0));
    Ok(())
}

/// A reading that is not a count is refused, not read as zero.
///
/// Mutation: delete the finiteness and sign check in `observe_ledger_lag` -
/// the NaN is stored, the comparison with the ceiling is false, and the cell
/// reads as keeping up.
#[test]
fn a_ledger_lag_that_is_not_a_count_is_refused_and_leaves_the_cell_as_it_was() -> Result<()> {
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    cell.observe_ledger_lag(5000.0, t(10))?;
    assert!(
        cell.ledger_lagging(),
        "premise: a lag past the ceiling halts"
    );
    for bad in [f64::NAN, f64::INFINITY, -1.0] {
        let refusal = cell
            .observe_ledger_lag(bad, t(11))
            .expect_err("a lag nobody can read was accepted");
        assert!(
            refusal.message().contains("not a count"),
            "{}",
            refusal.message()
        );
        assert!(cell.ledger_lagging(), "{bad} released a halt");
    }
    assert_eq!(ledger_lag_gauge(&metrics), Some(1.0));
    Ok(())
}

/// A capital share is not re-based while the ledger lags, and is taken when it
/// has caught up, without waiting for the centre's next payload.
///
/// Mutations: delete the `ledger_lag_holds_share` check in `apply_region_share`
/// (the bound is funded during the lag); delete the re-apply on catching up (the
/// bound stays unfunded until the next payload).
#[test]
fn a_region_share_is_not_rebased_while_the_ledger_lags_and_is_taken_once_it_catches_up()
-> Result<()> {
    let table = RegionTable::unfunded(d(CEILING))?;
    let (mut cell, metrics) = share_cell(&table, &["alpha"])?;
    let signature = envelope_of("alpha", d(GRANT))?.signature().to_string();

    cell.observe_ledger_lag(5000.0, t(9))?;
    let before = refusals_under(&metrics, "ledger_lag");
    cell.apply_policy(share_policy(1, t(10), Some(vec![signature]))?, t(10))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(Decimal::ZERO),
        "a share was re-based while the ledger lagged"
    );
    assert_eq!(
        shares(&metrics, "applied"),
        0,
        "the share was counted as applied while held"
    );
    assert_eq!(
        refusals_under(&metrics, "ledger_lag"),
        before + 1,
        "the hold was not refused under its gate"
    );

    cell.observe_ledger_lag(10.0, t(11))?;
    assert_eq!(
        cell.region_allocation_bound(),
        Some(d(GRANT)),
        "the held share was not taken when the ledger caught up"
    );
    assert_eq!(shares(&metrics, "applied"), 1);
    Ok(())
}

/// A reading the node cannot supply halts the cell like one over the ceiling,
/// and says which it is.
///
/// The failure this prevents: a node whose scrape has died keeps the last good
/// reading in force, and a cell that was keeping up an hour ago trades on a
/// ledger nobody has looked at since. Stale and failed are told apart in the
/// refusal because they are repaired differently (the ledger catching up is not
/// the node's scrape recovering).
///
/// Mutations: make `observe_ledger_unreadable` leave `ledger_lag_halted` false
/// (the cell trades); give both causes one description (the reason assertions
/// fail); let a measured lag through the unreadable door (the refusal assertion
/// fails).
#[test]
fn a_ledger_lag_the_node_cannot_read_halts_the_cell_and_names_whether_stale_or_failed() -> Result<()>
{
    use qip_edge::cell::LedgerLagCause;
    let (mut cell, metrics) = trading_cell(&[("alpha", SignalKind::Enter, "100")])?;
    cell.observe_ledger_lag(0.0, t(10))?;
    assert!(!cell.ledger_lagging(), "premise: a ledger at zero lag");

    let mut reasons = Vec::new();
    for (cause, at) in [
        (LedgerLagCause::Stale, 20),
        (LedgerLagCause::ScrapeFailed, 30),
    ] {
        cell.observe_ledger_unreadable(cause)?;
        assert!(cell.ledger_lagging(), "{cause:?} left the cell trading");
        assert_eq!(cell.ledger_lag_cause(), Some(cause));
        assert_eq!(ledger_lag_gauge(&metrics), Some(1.0));
        let report = work(&mut cell, t(at))?;
        assert!(
            report.halted && report.orders.is_empty(),
            "{cause:?}: {:?}",
            report.orders
        );
        let reason = report
            .refusals
            .iter()
            .find(|(gate, _)| gate == "ledger_lag")
            .map(|(_, reason)| reason.clone())
            .expect("the pass was refused under the ledger_lag gate");
        reasons.push(reason);
    }
    assert!(reasons[0].contains("older than"), "{}", reasons[0]);
    assert!(reasons[1].contains("scrape"), "{}", reasons[1]);
    assert_ne!(reasons[0], reasons[1], "stale and failed read alike");

    assert!(
        cell.observe_ledger_unreadable(LedgerLagCause::Over(5000.0))
            .is_err(),
        "a measured lag was passed through the door for an unread one"
    );

    // A fresh reading under the ceiling releases it.
    cell.observe_ledger_lag(3.0, t(40))?;
    assert!(!cell.ledger_lagging());
    assert_eq!(cell.ledger_lag_cause(), None);
    assert_eq!(
        work(&mut cell, t(41))?.orders.len(),
        1,
        "the cell stayed stopped"
    );
    Ok(())
}

// --- the uplink circuit as the region outlook (R12-RES-10131) ----------------

fn outlook_entries(cell: &Cell) -> usize {
    cell.journal()
        .entries()
        .iter()
        .filter(|entry| entry.decision.kind() == "region_outlook_changed")
        .count()
}

/// While the uplink's circuit is not closed the cell reads the other regions as
/// unreadable, and when it closes the wire's own declaration is the outlook
/// again, not the lit default.
///
/// The failure this prevents: a cell cut off from the centre keeps a mounted
/// declaration of "all lit" and mirrors into regions it has stopped hearing
/// about. The second half is that the circuit does not overwrite the wire: if
/// recovery restored `AllLit`, a cell that had been told europe-west9 was dark
/// would light it the moment its circuit closed.
///
/// Mutations: ignore `uplink_unreachable` in `settle_outlook` (the first
/// assertion fails); on recovery set `declared_outlook` to `AllLit` (the dark
/// region comes back lit); write the circuit through `apply_region_outlook`
/// instead of its own input (the wire's re-assertion while open lights the
/// regions, and the journal count rises).
#[test]
fn an_open_uplink_circuit_makes_every_other_region_unreadable_and_closing_it_restores_the_wires_reading()
-> Result<()> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_venue_in_region(VenueId::new("XPAR"), "europe-west9")?
        .with_venue_in_region(VenueId::new("XTSE"), "northamerica-northeast1")?;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));

    // The wire declares europe-west9 dark and the circuit is closed.
    cell.apply_region_outlook(RegionOutlook::declared(["europe-west9".to_string()])?, t(9));
    assert!(
        cell.is_region_dark("europe-west9"),
        "premise: the declaration darkens it"
    );
    assert!(
        !cell.is_region_dark("northamerica-northeast1"),
        "premise: the other region is lit"
    );
    let baseline = outlook_entries(&cell);

    // The circuit opens: everything abroad is unreadable, and that is one entry.
    cell.apply_uplink_circuit(Some("the uplink's circuit is open".to_string()), t(10));
    assert!(
        cell.is_region_dark("northamerica-northeast1"),
        "an open circuit left a region lit"
    );
    assert!(cell.is_region_dark("europe-west9"));
    assert!(
        !cell.is_region_dark(REGION),
        "a cell is never dark to itself"
    );
    assert_eq!(outlook_entries(&cell), baseline + 1);
    assert_eq!(
        metrics
            .snapshot()
            .gauge(EDGE_REGIONS_DARK, &by("source", "unreadable")),
        Some(2.0)
    );

    // The wire's poller re-asserts its reading every turn; the open circuit
    // stays the last word and writes nothing more.
    cell.apply_region_outlook(
        RegionOutlook::declared(["europe-west9".to_string()])?,
        t(11),
    );
    cell.apply_region_outlook(RegionOutlook::AllLit, t(12));
    cell.apply_uplink_circuit(Some("the uplink's circuit is open".to_string()), t(13));
    assert!(
        cell.is_region_dark("northamerica-northeast1"),
        "the wire lit a region over an open circuit"
    );
    assert_eq!(
        outlook_entries(&cell),
        baseline + 1,
        "the circuit and the wire flip-flopped in the journal"
    );

    // The circuit closes: the wire's LAST declaration (all lit, at t(12)) is the
    // outlook again.
    cell.apply_uplink_circuit(None, t(14));
    assert!(!cell.is_region_dark("northamerica-northeast1"));
    assert!(!cell.is_region_dark("europe-west9"));

    // And a declaration made before the circuit opened survives an outage.
    cell.apply_region_outlook(
        RegionOutlook::declared(["europe-west9".to_string()])?,
        t(15),
    );
    cell.apply_uplink_circuit(Some("half-open".to_string()), t(16));
    cell.apply_uplink_circuit(None, t(17));
    assert!(
        cell.is_region_dark("europe-west9"),
        "recovery lit a region the wire declared dark"
    );
    assert!(!cell.is_region_dark("northamerica-northeast1"));
    Ok(())
}
