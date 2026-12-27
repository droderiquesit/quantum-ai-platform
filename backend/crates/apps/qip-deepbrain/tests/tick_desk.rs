//! The deep brain's tick desk, reached from its run loop: recorded market
//! history pinned out of the lake, replayed tick by tick, labelled, trained
//! on, fused with the world model, distilled into a map shipped only where
//! the licence permits, and explored with synthetic futures (R12-TICK-2059,
//! 2061, 2065, 2067, 2068, 2069, 2076, 2081–2086, 2091, 7199, 2057;
//! R12-DATA-1039).
//!
//! Each test asserts its premise first: that the lake holds history under
//! the granted entitlement, so an empty lake cannot pass for a quiet one.

#![allow(clippy::panic_in_result_fn)]

use qip_contracts::governance::{Entitlement as Licence, Usage};
use qip_contracts::market_event::MarketEvent;
use qip_contracts::message::{MarketMessage, MessageBody, TradeCondition};
use qip_contracts::venue::{Origin, VenueId};
use qip_core::error::Result;
use qip_core::ids::OrderId;
use qip_core::{Clock, Context, Decimal, Duration, ManualClock, ObjectId, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::status::NodeStatus;
use qip_deepbrain::tick_desk::{
    ENTITLEMENTS_VARIABLE, EVERY_VARIABLE, MEASURE_CODEC_VARIABLE, OUTPUT_NAMESPACE, TickDesk,
    TickDeskConfig, read_world_branches, replay_world_branches, skill_gate, world_branch_key,
};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance as Quality;
use qip_financial::universe::Universe;
use qip_kernel::platform::FillScore;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_simulation_engine::tick_replay::{OrderSide, ReplayOrder};
use qip_storage::lake::{Entitlement, Lake, Partition, RecordClass};
use qip_storage::lake_codec::SegmentCodec;
use qip_storage::{BlobStore, ChainArchive, MemoryBlobStore, MemoryKeyValueStore};
use qip_training::microstructure::{FillModel, Scaling};
use qip_twin::futures::Provenance;
use qip_world_model::graph::{EntityKind, Fact, KnowledgeGraph, Node, NodeKind};
use qip_world_model::relationship::{Relationship, RelationshipKind};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// 2026-10-11T00:00:00Z plus `ms`.
fn at(ms: i64) -> Timestamp {
    Timestamp::from_millis(1_791_676_800_000 + ms)
}

fn d(v: f64) -> Decimal {
    Decimal::from_f64(v).unwrap_or_else(|| panic!("{v} is representable"))
}

/// One tick in the edge node's lake line shape.
/// One tick received `received_after_ms` after the venue stamped it — a
/// negative value is a tick the platform says it knew before it happened.
fn stamped_line(
    sequence: u64,
    ms: i64,
    received_after_ms: i64,
    uncertainty: Duration,
    body: MessageBody,
    dataset: &str,
) -> Result<String> {
    let message = MarketMessage::new(
        ObjectId::from_string("obj-ACME"),
        Origin::new(VenueId::new("XLON"), "itch-a", 0, sequence),
        body,
        at(ms),
        // The payload's capture instant is the header's receive instant:
        // `MarketEvent::new` admits through `Admitted::admit`, which refuses
        // a payload and header that give two accounts of one instant.
        at(ms + received_after_ms.max(0)),
    );
    let hash = MarketEvent::hash_payload(&message)?;
    // Admission refuses an event received before it happened by more than
    // its doubt (ADR 0132, `qip_contracts::admission`), so a contaminated
    // line cannot be built through `MarketEvent::new`. The fixture builds
    // the admitted event and then writes the earlier receipt into its lake
    // line by hand: the line a producer without admission could have left
    // on the lake, which is what the replay's own exclusion exists for.
    let received = at(ms + received_after_ms);
    let event = MarketEvent::new(
        message,
        at(ms),
        at(ms + received_after_ms.max(0)),
        at(ms + received_after_ms.max(0)),
        uncertainty,
        hash,
        Licence::Granted {
            dataset: dataset.into(),
            usage: Usage::Trade,
            expires_at: Timestamp::MAX,
        },
    )?;
    let mut event = serde_json::to_value(&event)?;
    if received_after_ms < 0 {
        event["receive_time"] = serde_json::to_value(received)?;
        event["normalized_time"] = serde_json::to_value(received)?;
    }
    Ok(qip_core::canonical::canonical_json(&serde_json::json!({
        "exchange_time_ns": at(ms).as_nanos(),
        "capture_time_ns": received.as_nanos(),
        "feed": "itch-a",
        "partition": 0,
        "sequence": sequence,
        "event": event,
    })))
}

/// Five minutes of a book whose next move follows its touch imbalance, as
/// the edge node would have sealed it: a quote each second, and half a
/// second later a print through the bid after a thin bid or at the ask after
/// a thick one.
fn seal_session(store: &MemoryBlobStore, dataset: &str) -> Result<usize> {
    seal_session_uncertain(store, dataset, Duration::ZERO)
}

/// [`seal_session`], every tick captured with `uncertainty` of clock doubt.
fn seal_session_uncertain(
    store: &MemoryBlobStore,
    dataset: &str,
    uncertainty: Duration,
) -> Result<usize> {
    let mut lines = Vec::new();
    let mut mid = 100.0;
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut sequence = 0;
    for i in 0..300 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let thin = state.is_multiple_of(2);
        let (bid_size, ask_size) = if thin { (2.0, 8.0) } else { (8.0, 2.0) };
        let t = i * 1_000;
        sequence += 1;
        lines.push(stamped_line(
            sequence,
            t,
            3,
            uncertainty,
            MessageBody::Quote {
                bid: Some((d(mid - 0.01), d(bid_size))),
                ask: Some((d(mid + 0.01), d(ask_size))),
            },
            dataset,
        )?);
        sequence += 1;
        lines.push(stamped_line(
            sequence,
            t + 500,
            3,
            uncertainty,
            MessageBody::Trade {
                price: d(if thin { mid - 0.02 } else { mid + 0.01 }),
                quantity: d(1.0),
                condition: TradeCondition::Regular,
                aggressor: None,
            },
            dataset,
        )?);
        mid += if thin { -0.01 } else { 0.01 };
    }
    let partition = Partition::new(
        RecordClass::Market,
        "XLON",
        "2026-10-11",
        "obj-ACME",
        Entitlement {
            id: dataset.into(),
            raw_retention_permitted: false,
        },
    )?;
    let mut body = Vec::new();
    for l in &lines {
        body.extend_from_slice(l.as_bytes());
        body.push(b'\n');
    }
    Lake::new(store).write_segment(&partition, "edge-1-o00000000000000000001", body, None)?;
    Ok(lines.len())
}

/// The world model's view: a strike at ACME, learned at 100 s, expected to
/// push the price down.
fn graph() -> Result<KnowledgeGraph> {
    graph_expecting("down")
}

/// [`graph`] with the strike expected to move the price `direction`.
fn graph_expecting(direction: &str) -> Result<KnowledgeGraph> {
    let mut graph = KnowledgeGraph::new();
    graph.add_node(
        Node::event("evt-strike", "strike", at(90_000), at(100_000))
            .with_attribute("expected_direction", direction)
            .with_attribute("evidence_quality", "0.9"),
    )?;
    graph.add_node(Node::entity("acme", EntityKind::Company, "Acme", at(0)))?;
    graph.add_node(
        Node::new("inst-acme", NodeKind::FinancialObject, "ACME", at(0))
            .with_attribute("object_id", "obj-ACME"),
    )?;
    graph.assert_fact(Fact::new(
        Relationship::new(
            "evt-strike",
            "acme",
            RelationshipKind::ConcernsEntity,
            1.0,
            "wire:1",
        ),
        at(90_000),
        at(100_000),
        0.9,
    )?);
    graph.assert_fact(Fact::new(
        Relationship::new(
            "acme",
            "inst-acme",
            RelationshipKind::Issues,
            1.0,
            "registry:1",
        ),
        at(0),
        at(0),
        1.0,
    )?);
    Ok(graph)
}

fn config() -> TickDeskConfig {
    let mut config = TickDeskConfig::off();
    config.every_cycles = 1;
    config.granted = BTreeSet::from(["vendor-depth".to_string()]);
    config.entitlement_regions = BTreeMap::from([(
        "vendor-depth".to_string(),
        BTreeSet::from(["europe-west2".to_string()]),
    )]);
    config.map_regions = BTreeSet::from(["europe-west2".to_string(), "us-east4".to_string()]);
    config.measure_codec = Some(SegmentCodec::Zstd { level: 3 });
    config
}

/// Mutation: make `TickDeskConfig::from_lookup` default the cadence to 1,
/// or accept an empty grant — the desk runs on configuration nobody gave it.
#[test]
fn the_desk_is_off_by_default_and_refuses_to_start_on_with_no_entitlement_grant() -> Result<()> {
    let none = TickDeskConfig::from_lookup(&|_| None)?;
    assert!(!none.enabled());
    let on_without_grant =
        TickDeskConfig::from_lookup(&|name| (name == EVERY_VARIABLE).then(|| "3".to_string()));
    assert!(
        on_without_grant.is_err(),
        "an enabled desk with nothing granted is refused"
    );
    let bad_codec = TickDeskConfig::from_lookup(&|name| match name {
        n if n == EVERY_VARIABLE => Some("3".into()),
        n if n == ENTITLEMENTS_VARIABLE => Some("vendor-depth".into()),
        n if n == MEASURE_CODEC_VARIABLE => Some("lz4".into()),
        _ => None,
    });
    assert!(
        bad_codec.is_err(),
        "a codec this lake does not write is refused by name"
    );
    Ok(())
}

/// Mutation: in `TickDesk::round`, skip `pin_market_history` (read the
/// segments directly), drop the replay, skip the label job, or ship the map
/// without `authorise_for` — the respective assertion fails.
#[test]
fn a_round_replays_the_lake_trains_on_its_labels_and_ships_the_map_only_where_the_licence_permits()
-> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    let ticks = seal_session(&lake, "vendor-depth")?;
    seal_session(&lake, "research-only")?;
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    let now = at(400_000);
    let decisions = vec![ReplayOrder {
        id: "decision-1".into(),
        instrument: "obj-ACME".into(),
        side: OrderSide::Buy,
        quantity: d(5.0),
        limit: None,
        decided_at: at(150_000),
    }];
    let round = desk.round(&graph()?, now, decisions)?;

    assert_eq!(round.segments, 1, "premise: the granted segment was pinned");
    assert_eq!(
        round.withheld, 1,
        "the research-only segment was withheld and never read"
    );
    assert_eq!(round.ticks, ticks);
    assert_eq!(round.unparsed, 0);
    assert_eq!(
        round.entitlements_read,
        BTreeSet::from(["vendor-depth".to_string()])
    );
    let replay = round.replay.as_ref().expect("the history was replayed");
    assert_eq!(
        replay.steps as usize, ticks,
        "every recorded tick was replayed"
    );
    let execution = &replay.executions[0];
    assert!(execution.filled.is_positive() && execution.fees.is_positive());
    assert_eq!(
        execution.arrived_at,
        Some(at(150_005)),
        "the decision met the book after latency"
    );

    assert!(
        round.examples > 100,
        "labels were built from the replayed books: {}",
        round.examples
    );
    let model = round.fill_model.as_ref().expect("a fill model was trained");
    assert!(
        model.beats_baseline(),
        "{} vs {}",
        model.holdout_brier,
        model.baseline_brier
    );
    assert!(round.benchmark.as_ref().is_some_and(|b| !b.rows.is_empty()));
    // R12-TICK-2069: the volatility model is benchmarked per cell too, on the
    // same holdout, and the round carries it.
    assert!(
        round.volatility_model.is_some(),
        "premise: a volatility model was trained"
    );
    assert!(
        round
            .volatility_benchmark
            .as_ref()
            .is_some_and(|b| !b.rows.is_empty()),
        "the round dropped the volatility benchmark"
    );

    let card = round.model_card.as_ref().expect("a card was issued");
    assert_eq!(
        card.data_entitlements,
        BTreeSet::from(["vendor-depth".to_string()])
    );
    assert_eq!(
        card.permitted_locations,
        BTreeSet::from(["europe-west2".to_string()])
    );
    assert!(
        outputs
            .list(&format!("{OUTPUT_NAMESPACE}/model-cards/"))?
            .len()
            == 1
    );

    assert_eq!(
        round.fused_events, 1,
        "the strike was fused with the replayed market"
    );
    assert_eq!(
        round.shipped_to,
        BTreeSet::from(["europe-west2".to_string()])
    );
    assert!(round.refused_regions.contains_key("us-east4"));
    assert_eq!(
        outputs
            .list(&format!(
                "{OUTPUT_NAMESPACE}/opportunity-maps/region=europe-west2/"
            ))?
            .len(),
        1
    );
    assert!(
        outputs
            .list(&format!(
                "{OUTPUT_NAMESPACE}/opportunity-maps/region=us-east4/"
            ))?
            .is_empty()
    );

    assert!(round.branches_grown > 1, "a future tree was grown");
    // R12-CONTRACT-6110: the live branches cross as WorldBranch contracts, and
    // none is silently absent: every live branch was either written or refused
    // by the contract (the baseline is its parent's own future).
    assert!(
        round.world_branches > 0 && round.world_branches_refused > 0,
        "premise: some live branch is stateable and the baseline is not ({} written, {} refused)",
        round.world_branches,
        round.world_branches_refused
    );
    assert_eq!(
        round.world_branches + round.world_branches_refused,
        round.branches_live
    );
    let written = outputs.list(&format!("{OUTPUT_NAMESPACE}/world-branches/"))?;
    assert_eq!(written.len(), 1, "one file per round");
    let contracts: Vec<qip_contracts::WorldBranch> =
        serde_json::from_slice(&outputs.get(&written[0])?.expect("the file was listed"))?;
    assert_eq!(contracts.len(), round.world_branches);
    // R12-CONTRACT-6110: the replay consumer reads the record back through
    // the WorldBranch contract and returns the same branches keyed by the
    // round's manifest; the desk's method is the same reader.
    let direct = read_world_branches(outputs.as_ref(), &round.manifest)?;
    assert_eq!(direct, contracts);
    let replayed = replay_world_branches(outputs.as_ref())?;
    assert_eq!(replayed.len(), 1, "one world-branch record per round");
    assert_eq!(replayed[0].manifest, round.manifest);
    assert_eq!(replayed[0].branches, contracts);
    assert_eq!(desk.replay_world_branches()?, replayed);
    let tree = desk.tree().expect("the desk holds its tree");
    assert!(
        tree.branches
            .values()
            .all(|b| b.provenance == Provenance::Synthetic)
    );
    let compression = round.compression.as_ref().expect("the codec was measured");
    assert!(compression.total().ratio().is_some_and(|r| r < 1.0));

    // A later round pins the same bytes, replays the same market, and scores
    // the previous round's futures against what happened since.
    let again = desk.round(&graph()?, at(460_000), Vec::new())?;
    assert_eq!(again.ticks, ticks);
    assert!(
        again.tree_log_score.is_some(),
        "the previous tree was scored against reality"
    );
    Ok(())
}

/// Mutation: drop the empty-record refusal in `read_world_branches` — an
/// empty record is accepted as replayable; return an empty list from
/// `replay_world_branches` — the consumer misses the written record. Each
/// mutation fails this test.
#[test]
fn the_replay_consumer_reads_written_world_branch_records_and_refuses_a_missing_broken_or_empty_one()
-> Result<()> {
    use qip_contracts::world_model::{BranchParent, CausalEdge, WorldBranch, WorldBranchFields};
    let branch = |id: &str| -> Result<WorldBranch> {
        WorldBranch::new(WorldBranchFields {
            schema_version: 1,
            branch_id: id.to_string(),
            parent: BranchParent::Root,
            assumptions: vec!["core CPI above 3%".to_string()],
            probability_bp: 3_000,
            causal_deltas: vec![CausalEdge {
                cause: "cpi".to_string(),
                effect: "fed_funds_move".to_string(),
                strength_bp: 4_000,
            }],
            unresolved_evidence: Vec::new(),
        })
    };
    let outputs = MemoryBlobStore::new();
    let first = vec![branch("br-first")?];
    let second = vec![branch("br-second-a")?, branch("br-third")?];
    // Written out of manifest order: the consumer reads every record under
    // the prefix and refuses to lose one.
    outputs.put(
        &world_branch_key("tick-desk-2")?,
        serde_json::to_vec(&second)?,
    )?;
    outputs.put(
        &world_branch_key("tick-desk-1")?,
        serde_json::to_vec(&first)?,
    )?;
    let records = replay_world_branches(&outputs)?;
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].manifest, "tick-desk-1");
    assert_eq!(records[0].branches, first);
    assert_eq!(records[1].manifest, "tick-desk-2");
    assert_eq!(records[1].branches, second);
    assert_eq!(read_world_branches(&outputs, "tick-desk-1")?, first);

    // A manifest the desk never wrote is refused, not read as no branches.
    let missing = read_world_branches(&outputs, "tick-desk-absent")
        .expect_err("a missing record must be refused");
    assert!(
        missing.message().contains("no world-branch record"),
        "{}",
        missing.message()
    );

    // A blank or path-like manifest cannot name a record, and a key under the
    // prefix that is not <manifest>.json is refused rather than skipped.
    for manifest in ["", "   ", "../escape", "a/b"] {
        let err =
            world_branch_key(manifest).expect_err("a blank or path-like manifest must be refused");
        assert!(
            err.message().contains("cannot name a record"),
            "{}",
            err.message()
        );
    }
    let malformed = MemoryBlobStore::new();
    malformed.put(
        &format!("{OUTPUT_NAMESPACE}/world-branches/not-json"),
        b"[]".to_vec(),
    )?;
    let bad_key =
        replay_world_branches(&malformed).expect_err("a malformed record key must be refused");
    assert!(
        bad_key.message().contains("is not named <manifest>.json"),
        "{}",
        bad_key.message()
    );

    // An empty list and a record whose branch is missing a required field are
    // refused: the consumer validates through the WorldBranch contract.
    let broken = MemoryBlobStore::new();
    broken.put(&world_branch_key("empty")?, b"[]".to_vec())?;
    let empty = read_world_branches(&broken, "empty")
        .expect_err("an empty world-branch record must be refused");
    assert!(
        empty.message().contains("holds no branch"),
        "{}",
        empty.message()
    );

    let partial = MemoryBlobStore::new();
    partial.put(
        &world_branch_key("partial")?,
        serde_json::to_vec(&vec![serde_json::json!({
            "schema_version": 1,
            "branch_id": "br-partial",
            "parent": "root",
            "assumptions": ["a"],
            "probability_bp": 3_000,
            "causal_deltas": [{"cause":"cpi","effect":"fed","strength_bp":1}]
        })])?,
    )?;
    let broken_record = replay_world_branches(&partial)
        .expect_err("a record missing unresolved_evidence must be refused");
    assert!(
        broken_record.message().contains("WorldBranch"),
        "{}",
        broken_record.message()
    );
    Ok(())
}

/// Mutation: drop the `tick` arm from `node::run_with` — no cycle carries a
/// tick round, though the desk is configured and the lake holds history.
#[test]
fn the_run_loop_runs_the_tick_desk_on_its_cadence() -> Result<()> {
    let start = at(400_000);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock.clone(), platform_config.seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )?;
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(2),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start)?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start,
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    let lake = Arc::new(MemoryBlobStore::new());
    let ticks = seal_session(&lake, "vendor-depth")?;
    assert!(ticks > 0, "premise: the lake holds history");
    let mut desk = TickDesk::new(
        config(),
        lake as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let mut rounds = Vec::new();
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        None,
        Loops {
            desk: None,
            research: None,
            operations: None,
            tick: Some(&mut desk),
            permissions: None,
            ambient: None,
            agency: None,
            warehouse: None,
            backlog: None,
            scout_records: None,
        },
        |outcome| {
            assert!(
                outcome.side_failures.is_empty(),
                "{:?}",
                outcome.side_failures
            );
            if let Some(round) = &outcome.tick {
                rounds.push((round.segments, round.ticks));
            }
        },
    )?;
    assert_eq!(
        rounds,
        vec![(1, ticks), (1, ticks)],
        "a round on each of the two cycles"
    );
    Ok(())
}

/// R12-TICK-2083. A recorded reaction's belief update is not computed and
/// dropped: after a cycle the platform holds the desk's outside priors (which
/// narrow REASON), and the engine holds its posteriors (which size its
/// search). Each hand-off is a separate call in the run loop.
///
/// Mutation: delete the `hand_outside_priors` call in `node::run_with`, or the
/// `set_outside_priors` call inside it, and the platform holds no prior; delete
/// the `set_priors` call in `hand_posteriors` and the engine holds none.
#[test]
fn a_recorded_reactions_belief_reaches_the_platform_and_the_engine_through_the_run_loop()
-> Result<()> {
    let start = at(400_000);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock.clone(), platform_config.seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )?;
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(1),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start)?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start,
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    // The desk's round is on a cadence the run never reaches, so the belief it
    // holds is the one this test gave it and the loop's own round cannot
    // replace it with one grown from the platform's empty world.
    let mut quiet = config();
    quiet.every_cycles = u64::MAX;
    let mut desk = TickDesk::new(
        quiet,
        lake as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    desk.round(&graph()?, start, Vec::new())?;
    let mut engine = qip_deepbrain::evolution::EvolutionEngine::new(
        qip_deepbrain::evolution::EvolutionConfig::default(),
        Box::new(qip_market_ingestion::synthetic::SyntheticEnvironment::demo(
            start,
            qip_market_ingestion::synthetic::EnvironmentConfig::default(),
        )),
        qip_deepbrain::evolution::CardProvenance::Synthetic,
        7,
        Universe::new(),
    )?;
    // Premise: the desk holds a belief; neither side has been handed it yet.
    assert!(
        !desk.outside_priors().is_empty() && !desk.posteriors().is_empty(),
        "the desk's round fused no belief to hand over"
    );
    assert_eq!(platform.outside_priors().count(), 0);
    assert!(engine.priors().is_empty());
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        Some(&mut engine),
        Loops {
            desk: None,
            research: None,
            operations: None,
            tick: Some(&mut desk),
            permissions: None,
            ambient: None,
            agency: None,
            warehouse: None,
            backlog: None,
            scout_records: None,
        },
        |outcome| {
            assert!(
                outcome.side_failures.is_empty(),
                "{:?}",
                outcome.side_failures
            );
        },
    )?;
    let held: BTreeSet<String> = platform
        .outside_priors()
        .map(|prior| prior.subject().to_string())
        .collect();
    let offered: BTreeSet<String> = desk
        .outside_priors()
        .iter()
        .map(|prior| prior.subject().to_string())
        .collect();
    assert_eq!(
        held, offered,
        "the platform holds the desk's outside priors"
    );
    assert_eq!(
        engine.priors(),
        desk.posteriors(),
        "the engine holds the desk's posteriors"
    );
    Ok(())
}

/// R12-TICK-1049, 1050, 1051: every training row the desk builds from
/// replayed history carries the venue, the venue's own sequence and the
/// entitlement of the message it was drawn at.
///
/// Mutation: set `sequence: 0` or `entitlement: String::new()` where
/// `build_examples` builds a `MicroExample`, or `venue` to the instrument —
/// the row no longer names its message, and the matching assertion fails.
#[test]
fn every_training_row_carries_its_venue_sequence_and_entitlement() -> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    let ticks = seal_session(&lake, "vendor-depth")?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(round.ticks, ticks, "premise: the history was read");
    assert!(
        round.labelled.len() > 100,
        "premise: rows were labelled: {}",
        round.labelled.len()
    );
    assert_eq!(round.labelled.len(), round.examples);
    // `seal_session` stamps sequence 2i+1 (a quote) at i seconds and 2i+2
    // (a print) half a second later, each received 3 ms after; so a row's
    // sequence fixes the instant it must have been drawn at.
    let drawn_at = |sequence: u64| {
        let i = (sequence - 1) / 2;
        at(i as i64 * 1_000 + ((sequence - 1) % 2) as i64 * 500 + 3)
    };
    assert!(
        round.labelled.iter().all(|r| r.sequence > 0),
        "a row names no sequence"
    );
    if let Some(row) = round.labelled.iter().find(|r| drawn_at(r.sequence) != r.at) {
        panic!(
            "a row at {} names sequence {}, which was knowable at {}",
            row.at,
            row.sequence,
            drawn_at(row.sequence)
        );
    }
    let sequences: BTreeSet<u64> = round.labelled.iter().map(|r| r.sequence).collect();
    assert!(
        sequences.len() > 50,
        "rows share sequences: {} distinct over {} rows",
        sequences.len(),
        round.labelled.len()
    );
    assert!(round.labelled.iter().all(|r| r.venue == "XLON"));
    assert!(
        round
            .labelled
            .iter()
            .all(|r| r.entitlement == "vendor-depth"),
        "a row does not name the entitlement it was obtained under"
    );
    Ok(())
}

/// R12-TICK-1053: a tick stamped knowable before the venue says it happened
/// is excluded from replay and training and counted, never read on either
/// clock.
///
/// Mutation: drop the `knowable_at < event_time` exclusion in
/// `TickDesk::round` and the contaminated tick is replayed.
#[test]
fn a_tick_received_before_it_happened_is_excluded_from_replay_and_counted() -> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    let clean = seal_session(&lake, "vendor-depth")?;
    // A print the platform claims to have received two seconds before the
    // venue stamped it.
    let contaminated = stamped_line(
        10_000,
        200_000,
        -2_000,
        Duration::ZERO,
        MessageBody::Trade {
            price: d(100.0),
            quantity: d(1.0),
            condition: TradeCondition::Regular,
            aggressor: None,
        },
        "vendor-depth",
    )?;
    let partition = Partition::new(
        RecordClass::Market,
        "XLON",
        "2026-10-11",
        "obj-ACME",
        Entitlement {
            id: "vendor-depth".into(),
            raw_retention_permitted: false,
        },
    )?;
    let mut body = contaminated.into_bytes();
    body.push(b'\n');
    Lake::new(lake.as_ref()).write_segment(
        &partition,
        "edge-1-o00000000000000000002",
        body,
        None,
    )?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(round.segments, 2, "premise: both segments were pinned");
    assert_eq!(round.unparsed, 0, "premise: the contaminated tick parsed");
    assert_eq!(round.contaminated, 1);
    assert_eq!(round.ticks, clean, "the contaminated tick was replayed");
    Ok(())
}

/// A fill model whose holdout skill does not beat the base rate is refused
/// a card (R12-TICK-2092), and the same model with a better holdout Brier
/// passes, so the gate is the comparison and not a refusal of everything.
/// The gate is the one `TickDesk::round` runs before `ModelCard::new`, so a
/// refusal here is a round with `card_refused` set and no map authorised.
/// Mutation: make `skill_gate` return `Ok(())` unconditionally — the first
/// assertion fails.
#[test]
fn a_fill_model_that_does_not_beat_its_baseline_issues_no_card() {
    let model = |holdout_brier: f64| FillModel {
        features: vec!["spread".to_string()],
        scaling: Scaling {
            means: vec![0.0],
            scales: vec![1.0],
        },
        intercept: 0.0,
        weights: vec![0.1],
        base_rate: 0.4,
        train_examples: 40,
        holdout_examples: 10,
        holdout_brier,
        baseline_brier: 0.24,
    };
    let unskilled = model(0.25);
    assert!(
        !unskilled.beats_baseline(),
        "premise: 0.25 does not beat 0.24"
    );
    let refused = skill_gate(&unskilled).expect_err("no card for a model with no skill");
    assert!(
        refused
            .message()
            .contains("does not beat its base-rate baseline"),
        "{refused}"
    );
    let skilled = model(0.20);
    assert!(skilled.beats_baseline(), "premise: 0.20 beats 0.24");
    skill_gate(&skilled).expect("a skilled model passes the gate");
}

fn fill(venue: &str, ms: i64, error: Option<f64>) -> FillScore {
    FillScore {
        models: None,
        order_id: OrderId::from_string(format!("ord-{venue}-{ms}")),
        object_id: ObjectId::from_string("obj-ACME".to_string()),
        venue: venue.to_string(),
        filled_at: at(ms),
        scored_at: at(ms + 1),
        smaller_favoured: false,
        larger_favoured: false,
        trade_error_bps: error,
        unfilled: Decimal::ZERO,
        realised_slippage_bps: None,
        predicted_slippage_bps: None,
        predicted_outcome_bps: None,
        realised_outcome_bps: None,
        outcome_error_bps: None,
    }
}

/// R12-TICK-6014: a venue fill whose simulated entry was off becomes a
/// training row, joined to the labelled instant it followed.
///
/// The failure this prevents: `qip_venue_fill_error_bps` charted how wrong
/// the twin was about every fill and no microstructure model was ever fitted
/// or judged on those fills, so the number a desk looked at never reached
/// the data that could correct it. Mutation: passing `&[]` for the fills in
/// `round_with_fills`'s join, or dropping the join, empties the rows and the
/// first assertion after the premise fails.
#[test]
fn a_mispriced_fill_becomes_a_microstructure_training_row() -> Result<()> {
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let now = at(400_000);
    let fills = vec![
        // Inside the replayed history, on a venue it covers: a row.
        fill("XLON", 250_000, Some(7.5)),
        // On a venue the history does not cover: counted, never matched.
        fill("XNYS", 250_000, Some(3.0)),
        // Before the first replayed instant: no example to follow.
        fill("XLON", -5_000, Some(1.0)),
        // The twin never filled, so there is no error to learn from.
        fill("XLON", 260_000, None),
    ];
    let round = desk.round_with_fills(&graph()?, now, Vec::new(), &fills)?;

    assert!(
        round.examples > 100,
        "premise: the history was labelled: {}",
        round.examples
    );
    assert_eq!(round.residuals_offered, 3, "a fill with no error is no row");
    let [row] = round.residual_examples.as_slice() else {
        panic!("expected one residual row: {:?}", round.residual_examples);
    };
    assert_eq!(round.residuals_unmatched, 2);
    assert_eq!(row.example.venue, "XLON");
    assert_eq!(row.example.instrument, "obj-ACME");
    assert!((row.error_bps - 7.5).abs() < 1e-12);
    assert!(
        row.example.at <= at(250_000),
        "the row was drawn after the fill it is joined to: {:?}",
        row.example.at
    );
    assert!(
        row.example.at > at(240_000),
        "the row is not the nearest instant before the fill: {:?}",
        row.example.at
    );
    assert!(
        round.describe().contains("1 of 3 venue fill(s) joined"),
        "{}",
        round.describe()
    );
    Ok(())
}

/// R12-RES-7103: a window captured under a clock too imprecise for the
/// shortest label horizon is refused whole by name, and nothing is labelled
/// or trained from it. The same session captured exactly is labelled (the
/// premise).
///
/// Mutation: admit every window in `TickDesk::round_with_fills`.
#[test]
fn a_window_captured_under_a_degraded_clock_is_not_labelled_or_trained_on() -> Result<()> {
    let exact = Arc::new(MemoryBlobStore::new());
    seal_session(&exact, "vendor-depth")?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&exact) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert!(round.examples > 100, "premise: an exact window is labelled");

    let doubtful = Arc::new(MemoryBlobStore::new());
    let ticks = seal_session_uncertain(&doubtful, "vendor-depth", Duration::from_secs(2))?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&doubtful) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(round.ticks, ticks, "premise: the history was read");
    assert_eq!(
        round.examples, 0,
        "a window with two seconds of clock doubt was labelled"
    );
    assert!(round.labelled.is_empty());
    assert!(
        round.fill_model.is_none(),
        "a model was trained on an imprecise window"
    );
    assert!(
        round
            .training_refused
            .iter()
            .any(|r| r.starts_with("labels: ") && r.contains(&round.manifest)),
        "the refusal does not name the window: {:?}",
        round.training_refused
    );
    Ok(())
}

/// An order the platform sent, as the kernel's order manager holds it.
fn platform_order(
    id: &str,
    order_type: qip_execution_engine::order::OrderType,
    created_ms: i64,
    filled_at: Option<f64>,
) -> qip_execution_engine::order::Order {
    use qip_execution_engine::order::{Fill, Order, Side};
    let mut order = Order::new(
        OrderId::from_string(id),
        ObjectId::from_string("obj-ACME"),
        Side::Buy,
        d(5.0),
        order_type,
        d(100.0),
        "proposal-1",
        vec!["hypothesis-1".to_string()],
        "desk",
        at(created_ms),
    );
    if let Some(price) = filled_at {
        order.fills.push(Fill {
            fill_id: qip_core::ids::FillId::from_string(format!("fill-{id}")),
            order_id: OrderId::from_string(id),
            at: at(created_ms + 10),
            quantity: d(5.0),
            price: d(price),
            costs: Decimal::ZERO,
            venue: "XLON".to_string(),
            simulated: true,
        });
    }
    order
}

/// R12-TICK-2073: the round the run loop calls replays the platform's own
/// orders against the recorded market and records, per order, the replayed
/// fill beside the venue's. A scheduled algorithm the replay cannot express
/// is counted, not replayed as a market order nobody sent, and an order
/// from outside the window is not replayed at all. Mutation: hand
/// `round_with_fills` `Vec::new()` in `maybe_round_with_orders` again — no
/// order row is recorded and the first assertion fails.
#[test]
fn a_tick_round_replays_the_platforms_own_orders_and_records_fill_versus_assumption_rows()
-> Result<()> {
    use qip_execution_engine::order::OrderType;
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    let now = at(400_000);
    let orders = vec![
        platform_order("market-1", OrderType::Market, 150_000, Some(100.02)),
        platform_order(
            "limit-1",
            OrderType::Limit { price: d(99.0) },
            160_000,
            None,
        ),
        platform_order(
            "twap-1",
            OrderType::TimeWeighted { minutes: 5 },
            170_000,
            None,
        ),
        // Two days before `now`: outside the desk's one-day lookback.
        platform_order("stale-1", OrderType::Market, -172_800_000, Some(100.0)),
    ];

    let round = desk
        .maybe_round_with_orders(&graph()?, 1, now, &orders, &[])?
        .expect("cadence 1 runs every cycle");

    let ids: Vec<&str> = round
        .order_rows
        .iter()
        .map(|row| row.order_id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["market-1", "limit-1"],
        "the replay did not take the platform's own orders: {:?}",
        round.order_rows
    );
    assert_eq!(
        round.unreplayable_orders, 1,
        "the scheduled algorithm is counted"
    );
    let market = &round.order_rows[0];
    assert!(
        market.replayed_price.is_some(),
        "the recorded market filled the buy"
    );
    assert_eq!(market.actual_price, Some(d(100.02)));
    assert!(
        market.gap_bps.is_some_and(f64::is_finite),
        "the replayed fill sits beside the venue's: {market:?}"
    );
    let limit = &round.order_rows[1];
    assert_eq!(
        limit.actual_price, None,
        "an unfilled order has no actual price"
    );
    assert_eq!(limit.gap_bps, None);
    Ok(())
}

/// R12-TICK-2073: the run loop hands the tick desk the platform's own
/// orders, so a round replays what the desk actually sent against the market
/// that existed rather than an empty decision list. `node.rs` is the only
/// caller of `maybe_round_with_orders`, and until this test the handoff was
/// pinned by nothing: the run-loop test above holds no orders, so passing
/// `Vec::new()` again would have left every test green.
///
/// Mutation: hand the desk an empty order list in `node.rs` and every round
/// reports no order row and nothing unreplayable; the test fails.
#[test]
fn the_run_loop_hands_the_platforms_own_orders_to_the_tick_desk() -> Result<()> {
    let start = at(400_000);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock.clone(), platform_config.seed);
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            ObjectId::from_string("obj-ACME"),
            "obj-ACME",
            InstrumentType::CommonStock,
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
        )
        .venue("XLON")
        .sector(Sector::InformationTechnology)
        .price(d(100.0))
        .provenance(Quality::synthetic("tick-desk-test", start))
        .build(start)?,
    )?;
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    // The book trades below, so it first holds the two returns the shipped
    // tail limits need: three real cycles, each recording the book's own
    // equity (R12-RISK-4095, owner decision 33.286). A book with fewer is
    // refused as unmeasured, which is the control working, not what this
    // test is about.
    for _ in 0..3 {
        platform.run_cycle(start);
    }
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start);
    let order = platform.order_for(
        ObjectId::from_string("obj-ACME"),
        qip_execution_engine::order::Side::Buy,
        d(5.0),
        d(100.0),
        "proposal-1",
        vec!["hypothesis-1".to_string()],
        start,
    )?;
    platform.submit_order(order, start)?;
    let held = platform.orders().orders().count();
    assert!(held >= 1, "premise: the platform holds an order of its own");
    let positions = platform.positions_at_cost();
    assert!(
        positions
            .get("obj-ACME")
            .is_some_and(|(quantity, _)| quantity.is_positive()),
        "premise: the order filled into an open paper position"
    );

    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(2),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start)?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start,
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    let lake = Arc::new(MemoryBlobStore::new());
    let ticks = seal_session(&lake, "vendor-depth")?;
    assert!(ticks > 0, "premise: the lake holds history");
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        lake as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    let mut rounds = Vec::new();
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        None,
        Loops {
            desk: None,
            research: None,
            operations: None,
            tick: Some(&mut desk),
            permissions: None,
            ambient: None,
            agency: None,
            warehouse: None,
            backlog: None,
            scout_records: None,
        },
        |outcome| {
            assert!(
                outcome.side_failures.is_empty(),
                "{:?}",
                outcome.side_failures
            );
            if let Some(round) = &outcome.tick {
                rounds.push((round.order_rows.len(), round.unreplayable_orders));
            }
        },
    )?;
    assert_eq!(rounds.len(), 2, "a round on each of the two cycles");
    assert!(
        rounds
            .iter()
            .all(|(rows, unreplayable)| rows + unreplayable >= held),
        "the run loop handed the desk none of the platform's {held} order(s): {rounds:?}"
    );
    let written = outputs.list(&format!("{OUTPUT_NAMESPACE}/portfolio-outcomes/"))?;
    let path = written
        .first()
        .expect("the run loop journaled a portfolio outcome record");
    let record: qip_deepbrain::tick_book::PortfolioOutcomeRecord =
        serde_json::from_slice(&outputs.get(path)?.expect("listed"))?;
    let split = record
        .counterparties
        .get("obj-ACME")
        .and_then(|split| split.as_ref())
        .expect("the run loop did not pass the venue split the fill built");
    assert!(
        !split.is_empty(),
        "the run loop passed an empty venue split: {split:?}"
    );
    Ok(())
}

/// One quote in the edge node's lake line shape as ADR 0438 writes it:
/// the typed sync record's fields at the top level, beside a clock block.
fn synced_line(
    cell: &str,
    region: &str,
    venue: &str,
    instrument: &str,
    sequence: u64,
    ms: i64,
    uncertainty: Duration,
) -> Result<String> {
    use qip_contracts::sync::{AssetKey, ClockSource, CrossPartition, SyncMetadata};
    let message = MarketMessage::new(
        ObjectId::from_string(instrument),
        Origin::new(VenueId::new(venue), "itch-a", 0, sequence),
        MessageBody::Quote {
            bid: Some((d(99.99), d(5.0))),
            ask: Some((d(100.01), d(5.0))),
        },
        at(ms),
        at(ms),
    );
    let hash = MarketEvent::hash_payload(&message)?;
    let event = MarketEvent::new(
        message,
        at(ms),
        at(ms),
        at(ms),
        uncertainty,
        hash,
        Licence::Granted {
            dataset: "vendor-depth".into(),
            usage: Usage::Trade,
            expires_at: Timestamp::MAX,
        },
    )?;
    let sync = SyncMetadata::new(
        region,
        cell,
        ClockSource::VenueStated,
        AssetKey {
            venue: venue.to_string(),
            feed: "itch-a".to_string(),
            partition: 0,
            instrument: instrument.to_string(),
        },
        CrossPartition::Aligned(Vec::new()),
    )?;
    let mut line = serde_json::to_value(&sync)?;
    let Some(fields) = line.as_object_mut() else {
        return Err(qip_core::error::Error::invalid(
            "a sync record did not serialise as an object",
        ));
    };
    fields.insert("exchange_time_ns".into(), at(ms).as_nanos().into());
    fields.insert("capture_time_ns".into(), at(ms).as_nanos().into());
    fields.insert("sequence".into(), sequence.into());
    fields.insert(
        "clock".into(),
        serde_json::json!({
            "normalized_time_ns": at(ms).as_nanos(),
            "uncertainty_ns": uncertainty.as_nanos(),
        }),
    );
    fields.insert("event".into(), serde_json::to_value(&event)?);
    Ok(qip_core::canonical::canonical_json(&line))
}

/// Seal London's tick at 0 ms and New York's at 1 ms and 10 ms, each known
/// to 100 µs, as two cells' segments.
fn seal_two_regions(store: &MemoryBlobStore) -> Result<()> {
    let doubt = Duration::from_micros(100);
    // Two instruments, because the replay keeps one book per instrument and
    // a reaction across regions is learned between two of them.
    for (cell, region, venue, instrument, ticks) in [
        ("edge-lon", "europe-west2", "XLON", "obj-ACME", vec![(1, 0)]),
        (
            "edge-nyc",
            "us-east4",
            "XNYS",
            "obj-ACME-US",
            vec![(1, 1), (2, 10)],
        ),
    ] {
        let mut body = Vec::new();
        for (sequence, ms) in ticks {
            body.extend_from_slice(
                synced_line(cell, region, venue, instrument, sequence, ms, doubt)?.as_bytes(),
            );
            body.push(b'\n');
        }
        let partition = Partition::new(
            RecordClass::Market,
            venue,
            "2026-10-11",
            instrument,
            Entitlement {
                id: "vendor-depth".into(),
                raw_retention_permitted: false,
            },
        )?;
        Lake::new(store).write_segment(
            &partition,
            &format!("{cell}-o00000000000000000001"),
            body,
            None,
        )?;
    }
    Ok(())
}

/// R12-TICK-2048, ADR 0438: where lake lines from two regions meet, ticks are
/// related across cells and ordered only beyond both ticks' doubt and both
/// cells' stated clock bound. With a 1 ms bound the pair's half-width is
/// 2.2 ms: New York's 1 ms tick is unordered against London's, its 10 ms
/// tick is ordered. With no bound stated, no cross-region order is computed
/// and the round says why.
///
/// Mutation: in `CrossRegionAligner::relate`, drop `+ self.cell_clock_bound`
/// — the 1 ms pair is ordered and `unordered` reads 0.
#[test]
fn the_desk_relates_two_regions_ticks_only_beyond_the_stated_cell_clock_bound() -> Result<()> {
    use qip_deepbrain::tick_desk::CELL_CLOCK_BOUND_VARIABLE;
    let lake = Arc::new(MemoryBlobStore::new());
    seal_two_regions(&lake)?;

    let mut bounded = config();
    bounded.cell_clock_bound = Some(Duration::from_millis(1));
    let mut desk = TickDesk::new(
        bounded,
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(
        round.synced_ticks, 3,
        "premise: every line carried its record"
    );
    let summary = round.cross_region.expect("a bound was stated");
    assert_eq!(summary.ticks, 3);
    assert_eq!(
        summary.pairs, 2,
        "each New York tick against London's latest"
    );
    assert_eq!(summary.cross_region_pairs, 2);
    assert_eq!((summary.ordered, summary.unordered), (1, 1), "{summary:?}");
    assert_eq!(
        summary.regions,
        BTreeSet::from(["europe-west2".to_string(), "us-east4".to_string()])
    );
    assert_eq!(
        summary.assets,
        BTreeSet::from(["XLON/obj-ACME".to_string(), "XNYS/obj-ACME-US".to_string()])
    );

    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    // A later instant: the manifest is named by it, and one input set is
    // described once.
    let round = desk.round(&graph()?, at(400_001), Vec::new())?;
    assert_eq!(round.synced_ticks, 3);
    assert!(
        round.cross_region.is_none(),
        "ordered on a bound nobody stated"
    );
    assert!(
        round
            .cross_region_withheld
            .as_deref()
            .is_some_and(|why| why.contains(CELL_CLOCK_BOUND_VARIABLE)),
        "{:?}",
        round.cross_region_withheld
    );

    let read = |value: Option<&str>| {
        TickDeskConfig::from_lookup(&|name: &str| match name {
            EVERY_VARIABLE => Some("1".to_string()),
            ENTITLEMENTS_VARIABLE => Some("vendor-depth".to_string()),
            CELL_CLOCK_BOUND_VARIABLE => value.map(str::to_string),
            _ => None,
        })
    };
    assert_eq!(read(None)?.cell_clock_bound, None);
    assert_eq!(
        read(Some("250000"))?.cell_clock_bound,
        Some(Duration::from_micros(250))
    );
    assert!(read(Some("-1")).is_err(), "a negative bound was admitted");
    assert!(
        read(Some("1ms")).is_err(),
        "an unparseable bound was admitted"
    );
    Ok(())
}

/// Mutation: in `TickDesk::round`, set the `TracePoint` `depth` or `imbalance`
/// to `None` (or drop the fill) - the fused reaction loses its depth ratio or
/// flow reading and this fails. The desk's fill from the replayed book was
/// otherwise visible only as a count.
#[test]
fn the_desk_fills_depth_and_imbalance_from_the_replayed_book_into_the_fused_reaction() -> Result<()>
{
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(round.fused_events, 1, "premise: the strike was fused");
    assert!(
        !round.reactions.is_empty(),
        "premise: a reaction was measured"
    );
    let reaction = &round.reactions[0];
    assert_eq!(reaction.instrument, "obj-ACME");
    let depth = reaction.depth_ratio.expect("depth came from the book");
    assert!(depth.is_finite() && depth > 0.0, "depth ratio {depth}");
    let flow = reaction
        .flow_imbalance
        .expect("imbalance came from the book");
    assert!(
        flow.abs() > 0.0 && flow.abs() <= 1.0,
        "the quotes are lopsided, so imbalance is nonzero: {flow}"
    );
    Ok(())
}

/// R12-TICK-10121. Mutation: in `TickDesk::round_with_fills`, skip the
/// `portfolio_outcomes` call, or write the record under another prefix; or in
/// `book_weights`, drop the sign (use `abs`) or the division by equity.
#[test]
fn a_book_offered_to_the_desk_is_priced_against_every_live_branch_and_journaled() -> Result<()> {
    use qip_deepbrain::tick_book::PortfolioOutcomeRecord;
    use qip_twin::futures::book_weights;
    // The weight arithmetic first: a short is negative and the figure is a
    // fraction of equity, so ten units at 100 against 5,000 is 0.2 either way.
    let weights = book_weights(
        &BTreeMap::from([
            ("obj-ACME".to_string(), (d(10.0), d(100.0))),
            ("obj-SHORT".to_string(), (d(-10.0), d(100.0))),
        ]),
        d(5_000.0),
    )?;
    assert!((weights["obj-ACME"] - 0.2).abs() < 1e-12);
    assert!((weights["obj-SHORT"] + 0.2).abs() < 1e-12);
    assert!(
        book_weights(
            &BTreeMap::from([("obj-ACME".to_string(), (d(1.0), d(1.0)))]),
            d(0.0)
        )
        .is_err(),
        "an exhausted book is refused, not floored"
    );

    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    desk.set_portfolio_weights(BTreeMap::from([("obj-ACME".to_string(), 0.5)]));
    desk.set_counterparty_splits(BTreeMap::from([(
        "obj-ACME".to_string(),
        Some(BTreeMap::from([("XLON".to_string(), 1.0)])),
    )]));
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert!(
        round.branches_live > 1,
        "premise: a tree with live branches"
    );
    assert_eq!(round.portfolio_outcomes.len(), round.branches_live);
    let mass: f64 = round.portfolio_outcomes.iter().map(|o| o.weight).sum();
    assert!(
        (mass - 1.0).abs() < 1e-9,
        "a distribution sums to one: {mass}"
    );
    assert!(
        round
            .portfolio_outcomes
            .iter()
            .any(|o| o.portfolio_bps != 0.0),
        "premise: some world moves the book"
    );
    let written = outputs.list(&format!("{OUTPUT_NAMESPACE}/portfolio-outcomes/"))?;
    assert_eq!(written.len(), 1);
    let record: PortfolioOutcomeRecord =
        serde_json::from_slice(&outputs.get(&written[0])?.expect("listed"))?;
    assert_eq!(record.outcomes, round.portfolio_outcomes);
    assert!((record.positions["obj-ACME"] - 0.5).abs() < 1e-12);
    assert_eq!(
        record.counterparties.get("obj-ACME"),
        Some(&Some(BTreeMap::from([("XLON".to_string(), 1.0)]))),
        "the venue split from the journaled fills is not in the record"
    );

    // A book that names nothing the twin models is refused with a reason and
    // writes nothing: zero everywhere would read as a hedged book.
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let outputs = Arc::new(MemoryBlobStore::new());
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::clone(&outputs) as Arc<dyn BlobStore>,
    );
    desk.set_portfolio_weights(BTreeMap::from([("obj-ELSEWHERE".to_string(), 0.5)]));
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert!(round.portfolio_outcomes.is_empty());
    assert!(round.portfolio_outcomes_refused.is_some());
    assert!(
        outputs
            .list(&format!("{OUTPUT_NAMESPACE}/portfolio-outcomes/"))?
            .is_empty()
    );
    Ok(())
}

/// R12-TICK-10121 (owner decision 13 of 2026-11-29): the venue split behind
/// each open position comes from the journaled fills that built it, pro rata
/// by quantity filled per venue; a position with no journaled fill is
/// unattributed. The premise is an open paper position built by a venue fill;
/// the assertion is a non-empty venue split.
///
/// Mutation: drop the `fill.side == side` filter, divide by the position count
/// instead of the venue's filled quantity, or return `Some` for an empty
/// venue map: the attribution or unattributed assertion fails.
#[test]
fn an_open_paper_position_with_a_venue_fill_carries_a_non_empty_venue_split() -> Result<()> {
    let start = at(400_000);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock.clone(), platform_config.seed);
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            ObjectId::from_string("obj-ACME"),
            "obj-ACME",
            InstrumentType::CommonStock,
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
        )
        .venue("XLON")
        .sector(Sector::InformationTechnology)
        .price(d(100.0))
        .provenance(Quality::synthetic("tick-desk-test", start))
        .build(start)?,
    )?;
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    for _ in 0..3 {
        platform.run_cycle(start);
    }
    platform.observe_listed_closes(start);
    let order = platform.order_for(
        ObjectId::from_string("obj-ACME"),
        qip_execution_engine::order::Side::Buy,
        d(5.0),
        d(100.0),
        "proposal-split",
        vec!["hypothesis-split".to_string()],
        start,
    )?;
    platform.submit_order(order, start)?;
    let positions = platform.positions_at_cost();
    let position = positions.get("obj-ACME").expect("the open position");
    assert!(position.0.is_positive(), "premise: an open paper position");
    let fills = platform.booked_desk_fills()?;
    let fill = fills
        .iter()
        .find(|fill| fill.object_id.as_str() == "obj-ACME")
        .expect("premise: a journaled venue fill built the position");
    let mut splits = qip_deepbrain::tick_book::counterparty_splits(&positions, &fills);
    let split = splits
        .remove("obj-ACME")
        .expect("the open position is in the split map")
        .expect("a position with a journaled fill is attributed");
    assert!(
        !split.is_empty(),
        "a position with a venue fill has a non-empty venue split"
    );
    assert!(
        (split[fill.venue.as_str()] - 1.0).abs() < 1e-12,
        "the single venue's fill is the whole split: {split:?}"
    );

    let no_fill = BTreeMap::from([("obj-NOFILL".to_string(), (d(1.0), d(100.0)))]);
    let unattributed = qip_deepbrain::tick_book::counterparty_splits(&no_fill, &fills);
    assert_eq!(
        unattributed.get("obj-NOFILL"),
        Some(&None),
        "a position with no journaled fill must be unattributed"
    );

    // The split is pro rata over the fills that built the position's side: a
    // closing sell at a third venue does not attribute the long position.
    let fill_at = |id: &str,
                   venue: &str,
                   side: qip_execution_engine::order::Side,
                   quantity: Decimal|
     -> qip_kernel::platform::FillBooked {
        qip_kernel::platform::FillBooked {
            order_id: format!("order-{id}"),
            fill_id: format!("fill-{id}"),
            object_id: "obj-ACME".to_string(),
            venue: venue.to_string(),
            side,
            quantity,
            price: d(100.0),
            costs: Decimal::ZERO,
            at: start,
            simulated: true,
        }
    };
    let journaled = vec![
        fill_at(
            "buy-1",
            "XLON",
            qip_execution_engine::order::Side::Buy,
            d(5.0),
        ),
        fill_at(
            "buy-2",
            "XNYS",
            qip_execution_engine::order::Side::Buy,
            d(5.0),
        ),
        fill_at(
            "sell-1",
            "XPAR",
            qip_execution_engine::order::Side::Sell,
            d(99.0),
        ),
    ];
    let long = BTreeMap::from([("obj-ACME".to_string(), (d(10.0), d(100.0)))]);
    let splits = qip_deepbrain::tick_book::counterparty_splits(&long, &journaled);
    let split = splits
        .get("obj-ACME")
        .and_then(|split| split.as_ref())
        .expect("the long position is attributed");
    assert_eq!(split.get("XLON"), Some(&0.5), "{split:?}");
    assert_eq!(split.get("XNYS"), Some(&0.5), "{split:?}");
    assert!(
        !split.contains_key("XPAR"),
        "a closing sell does not attribute the open long position: {split:?}"
    );
    Ok(())
}

/// R12-TICK-1176. Mutation: in `plans_of`, drop the `instruments.len() < 2`
/// guard (slices of one instrument become a plan) or skip `set_plans` in
/// `maybe_round_with_orders` (no saga is replayed): the matching assertion
/// below fails.
///
/// The failure this prevents: a proposal that sends legs on two instruments
/// was replayed as two unrelated orders, so the one thing that can go wrong
/// with it, a later leg failing while an earlier leg stands open, was never
/// replayed against the recorded market.
#[test]
fn a_proposal_that_sent_orders_on_two_instruments_replays_as_one_saga_and_a_single_instrument_proposal_does_not()
-> Result<()> {
    use qip_execution_engine::order::OrderType;
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let mut desk = TickDesk::new(
        config(),
        Arc::clone(&lake) as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()),
    );
    let mut leg_a = platform_order("leg-a", OrderType::Market, 150_000, None);
    leg_a.proposal_id = "proposal-pair".to_string();
    let mut leg_b = platform_order("leg-b", OrderType::Market, 152_000, None);
    leg_b.proposal_id = "proposal-pair".to_string();
    // The second instrument has no recorded book: the saga's second leg fails.
    leg_b.object_id = ObjectId::from_string("obj-NOBOOK");
    // Two slices of one instrument under one proposal: not legs.
    let mut slice_a = platform_order("slice-a", OrderType::Market, 160_000, None);
    slice_a.proposal_id = "proposal-slices".to_string();
    let mut slice_b = platform_order("slice-b", OrderType::Market, 161_000, None);
    slice_b.proposal_id = "proposal-slices".to_string();
    let orders = vec![leg_a, leg_b, slice_a, slice_b];

    let round = desk
        .maybe_round_with_orders(&graph()?, 1, at(400_000), &orders, &[])?
        .expect("cadence 1 runs every cycle");

    let replay = round.replay.as_ref().expect("the history was replayed");
    assert_eq!(
        replay.plans.len(),
        1,
        "premise: exactly the two-instrument proposal became a plan: {:?}",
        replay.plans
    );
    let outcome = &replay.plans[0];
    assert_eq!(outcome.plan_id, "proposal-pair");
    assert_eq!(outcome.failed_leg, Some(1), "the book-less leg failed");
    assert!(!outcome.completed);
    let ids: Vec<&str> = round
        .order_rows
        .iter()
        .map(|row| row.order_id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["slice-a", "slice-b"],
        "the legs are replayed as the plan, not also as independent orders"
    );
    Ok(())
}

/// R12-TICK-1177. Mutation: in `order_reactions`, build the move's `Placed`
/// with `Duration::ZERO` instead of the tick's uncertainty (every reaction is
/// ordered as if the clock were exact), or drop the call in `round_with_fills`.
///
/// The failure this prevents: a market move read off a tick whose capture
/// clock was good to fifteen seconds was credited as following an event it
/// preceded by ten seconds, because the subtraction trusted the stamp.
#[test]
fn a_reaction_inside_the_capture_clocks_doubt_is_unordered_and_the_same_reaction_on_a_good_clock_is_not()
-> Result<()> {
    use qip_sequencing::align::Order;
    let run = |uncertainty: Option<Duration>| -> Result<Vec<qip_deepbrain::fusion_clock::ReactionTiming>> {
        let lake = Arc::new(MemoryBlobStore::new());
        match uncertainty {
            Some(doubt) => {
                seal_session_uncertain(&lake, "vendor-depth", doubt)?;
            }
            None => {
                seal_session(&lake, "vendor-depth")?;
            }
        }
        let mut desk = TickDesk::new(
            config(),
            Arc::clone(&lake) as Arc<dyn BlobStore>,
            Arc::new(MemoryBlobStore::new()),
        );
        let round = desk.round(&graph()?, at(400_000), Vec::new())?;
        assert_eq!(round.fused_events, 1, "premise: the event was fused");
        Ok(round.reaction_timing)
    };
    let exact = run(None)?;
    let doubtful = run(Some(Duration::from_secs(15)))?;
    assert!(
        !exact.is_empty() && !doubtful.is_empty(),
        "premise: the event drew a measured reaction ({exact:?} / {doubtful:?})"
    );
    assert!(
        doubtful.iter().all(|t| t.order == Order::Unordered),
        "a move inside fifteen seconds of clock doubt was ordered: {doubtful:?}"
    );
    assert!(
        doubtful
            .iter()
            .all(|t| t.lag_uncertainty >= Duration::from_secs(15)),
        "{doubtful:?}"
    );
    assert!(
        exact.iter().any(|t| t.order == Order::Before),
        "on a good clock a later move is ordered after its event: {exact:?}"
    );
    Ok(())
}

/// R12-TICK-2084, ADR 0609, through the production path: a tick round fuses a
/// recorded episode, the round itself routes its mismatches (nothing seeds
/// them), and `dispatch_mismatches` — the call the run loop makes — charges
/// the proposal to its family's trial budget and journals it.
///
/// Mutation: delete the `self.mismatch_routing = ...route(&fused)` line in
/// `TickDesk::round_with_fills` — the routing is empty and the premise fails.
#[test]
fn a_tick_rounds_own_mismatch_is_charged_and_journaled_through_the_run_loops_dispatch() -> Result<()>
{
    use qip_deepbrain::research::{ResearchConfig, ResearchLoop};
    use qip_deepbrain::tick_desk::dispatch_mismatches;
    use qip_kernel::mismatch::{PROPOSAL_FAMILY, from_log};
    let lake = Arc::new(MemoryBlobStore::new());
    seal_session(&lake, "vendor-depth")?;
    let mut desk = TickDesk::new(
        config(),
        lake as Arc<dyn BlobStore>,
        Arc::new(MemoryBlobStore::new()) as Arc<dyn BlobStore>,
    );
    let round = desk.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(
        round.mismatches, 1,
        "premise: the recorded episode raises one mismatch (the market moved against the strike's expected direction)"
    );
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(at(400_000)));
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock, platform_config.seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )?;
    let mut research = ResearchLoop::new(ResearchConfig::default(), BTreeMap::new())?;
    let before = platform.falsification().ledger().spent(PROPOSAL_FAMILY);
    let done = dispatch_mismatches(&mut desk, &mut platform, Some(&mut research), at(400_000))?;
    assert_eq!(
        done.admission.admitted, 1,
        "the round's own mismatch was not routed to falsification: {done:?}"
    );
    assert_eq!(
        platform.falsification().ledger().spent(PROPOSAL_FAMILY),
        before + 1,
        "the proposal was not charged"
    );
    assert_eq!(
        from_log(platform.event_log())?.len(),
        1,
        "the proposal was not journaled"
    );
    // And the round's routing is taken, not kept.
    let again = dispatch_mismatches(&mut desk, &mut platform, Some(&mut research), at(400_000))?;
    assert_eq!(again.admission.admitted, 0, "a round was dispatched twice");
    Ok(())
}

/// R12-CONTRACT-7072 (ADR 0428 decisions 4-5, owner decision 33.75): a
/// feature digest delivered to the tick desk gates fusion. Premise: without a
/// digest the round measures the strike's reaction; a clean digest keeps that
/// reaction unchanged, while a flagged pack, an unattested pack over applied
/// events, and a later silent pass each remove the instrument's fusion input
/// and never raise a weight.
///
/// Mutations: make `TickDesk::receive_feature_digest` leave the gate
/// unset/empty; skip the `fuse_with_market_state` gate in `round_with_fills`;
/// treat a flagged or unattested digest as clean; or let a flagged pass keep
/// its reaction.
#[test]
fn a_feature_digest_removes_a_flagged_or_unattested_instruments_fusion_input_and_never_raises_it()
-> Result<()> {
    use qip_contracts::replay::{FeatureDigest, InstrumentDigest};
    let digest = |cell: &str, pass: u64, applied: u64, pack: Option<&str>| -> FeatureDigest {
        let market_state = pack.map(|integrity| {
            serde_json::from_value(serde_json::json!({
                "kind": "book",
                "from": at(100_000),
                "to": at(300_000),
                "horizon": Duration::from_secs(200),
                "feature_lineage": ["reflex.market_event.applied@d"],
                "integrity": serde_json::from_str::<serde_json::Value>(integrity)
                    .expect("an integrity fixture parses"),
            }))
            .expect("a pack fixture decodes")
        });
        FeatureDigest {
            cell: cell.to_string(),
            session: "session".to_string(),
            pass,
            now_ns: at(400_000).as_nanos(),
            instruments: vec![InstrumentDigest {
                subject: "obj-ACME".to_string(),
                features: Vec::new(),
            }],
            ticks: 0,
            applied,
            applied_from_ns: if applied > 0 {
                at(100_000).as_nanos()
            } else {
                0
            },
            applied_to_ns: if applied > 0 {
                at(300_000).as_nanos()
            } else {
                0
            },
            applied_digest: "d".to_string(),
            market_state,
        }
    };
    let gap = r#"[{"sequence_gap":{"stream":"XLON/itch-a/0","missing":2}}]"#;
    let new_desk = || -> Result<TickDesk> {
        let lake = Arc::new(MemoryBlobStore::new());
        seal_session(&lake, "vendor-depth")?;
        Ok(TickDesk::new(
            config(),
            lake as Arc<dyn BlobStore>,
            Arc::new(MemoryBlobStore::new()) as Arc<dyn BlobStore>,
        ))
    };

    // Premise: the same round without any digest measures the reaction.
    let control = new_desk()?.round(&graph()?, at(400_000), Vec::new())?;
    assert!(
        !control.reactions.is_empty(),
        "premise: the control round measures ACME's reaction"
    );
    assert_eq!(control.market_state_removed, 0);

    // A clean digest leaves the reaction in place and removes nothing.
    let mut clean = new_desk()?;
    assert!(clean.market_state_gate().is_none(), "premise: no gate yet");
    clean.receive_feature_digest(&digest("cell-a", 1, 4, Some("[]")));
    let clean_round = clean.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(clean_round.market_state_removed, 0);
    assert!(
        !clean_round.reactions.is_empty(),
        "a clean digest removed the instrument"
    );
    assert_eq!(clean_round.reactions, control.reactions);

    // A flagged pack removes the input: the event still fuses, but no
    // reaction, prior or posterior for the flagged instrument survives.
    let mut flagged = new_desk()?;
    flagged.receive_feature_digest(&digest("cell-b", 1, 4, Some(gap)));
    let flagged_round = flagged.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(flagged_round.fused_events, 1, "the event still fused");
    assert_eq!(flagged_round.market_state_removed, 1);
    assert!(
        flagged_round.reactions.is_empty(),
        "a flagged instrument kept its fusion input"
    );
    assert!(flagged.posteriors().is_empty());
    assert!(flagged.outside_priors().is_empty());
    let gate = flagged.market_state_gate().unwrap();
    assert!(
        gate.input_weight("obj-ACME") <= 1.0,
        "the gate raised a weight"
    );

    // An unattested digest (applied events, no pack) is treated as flagged.
    let mut unattested = new_desk()?;
    unattested.receive_feature_digest(&digest("cell-c", 1, 4, None));
    let unattested_round = unattested.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(unattested_round.market_state_removed, 1);
    assert!(
        unattested_round.reactions.is_empty(),
        "an unattested instrument kept its fusion input"
    );

    // A newer silent pass removes the stale clean input too.
    let mut silent = new_desk()?;
    silent.receive_feature_digest(&digest("cell-d", 1, 4, Some("[]")));
    silent.receive_feature_digest(&digest("cell-d", 2, 0, None));
    let silent_round = silent.round(&graph()?, at(400_000), Vec::new())?;
    assert_eq!(silent_round.market_state_removed, 1);
    assert!(
        silent_round.reactions.is_empty(),
        "a stale clean pack survived a silent pass"
    );
    Ok(())
}
