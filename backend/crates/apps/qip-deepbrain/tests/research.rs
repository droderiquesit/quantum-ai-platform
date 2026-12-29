//! The research and operations loops reached from the deep brain's run loop
//! (W1.10, W1.12, W1.15, W3.5): gaps detected over platform state become
//! ambient signals, the attention router decides what wakes, what wakes is
//! queued as research with a priced information request, and the operations
//! loop opens incidents and remediates only through its runbook.
//!
//! Each test asserts its premise first — that the platform holds the state
//! the detector reads — so an empty platform cannot pass for a quiet one.

use qip_capital_fabric::{CapitalLocation, DemandKind, Region};
use qip_core::{Clock, Context, Decimal, Duration, ManualClock, ObjectId, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::operations::{
    CapabilitySwitch, IterationFacts, Operations, RemediationJournal, quantum_outcome,
    record_quantum_routing, runbooks,
};
use qip_deepbrain::research::{ResearchConfig, ResearchLoop, limit_approach_signals};
use qip_deepbrain::status::NodeStatus;
use qip_financial::quality::DataQuality;
use qip_financial::universe::Universe;
use qip_kernel::platform::SolverRoutingJournal;
use qip_kernel::{Platform, PlatformConfig};
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_market_ingestion::synthetic::{EnvironmentConfig, SyntheticEnvironment};
use qip_observability::Telemetry;
use qip_observability::aiops::{
    AuditRecord, AuditSink, Effector, EntityKey, Remediator, SignalClass,
};
use qip_observability::metrics::{labels, names};
use qip_optimization_engine::QuantumDispatch;
use qip_risk::limits::{LimitSet, RiskState};
use qip_storage::{ChainArchive, MemoryKeyValueStore};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn platform() -> Platform {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("the platform assembles: {e}"))
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

fn coverage(pairs: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
    pairs
        .iter()
        .map(|(class, instruments)| ((*class).to_string(), set(instruments)))
        .collect()
}

fn research(coverage: BTreeMap<String, BTreeSet<String>>) -> ResearchLoop {
    ResearchLoop::new(ResearchConfig::default(), coverage)
        .unwrap_or_else(|e| panic!("the research loop assembles: {e}"))
}

fn bar(symbol: &str, at: Timestamp, close: f64) -> SensedRecord {
    let price = |v: f64| Decimal::from_f64(v).unwrap_or_else(|| panic!("a price"));
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string(symbol.to_string()),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at,
        open: price(close),
        high: price(close * 1.001),
        low: price(close * 0.999),
        close: price(close),
        volume: Decimal::from_int(1_000_000),
        trade_count: 5_000,
        vwap: None,
        quality: DataQuality::default(),
    }))
}

/// Sixty quiet days around 100 and then a 25% jump, for each symbol.
fn jumps(symbols: &[&str]) -> Vec<SensedRecord> {
    let mut records = Vec::new();
    for symbol in symbols {
        for day in 0..61i64 {
            let close = if day == 60 {
                125.0
            } else if day % 2 == 0 {
                100.1
            } else {
                99.9
            };
            let at = start().saturating_sub(Duration::from_days(61 - day));
            records.push(bar(symbol, at, close));
        }
    }
    records
}

/// R12-CONTRACT-7086: the research loop `main.rs` builds holds a validated
/// Brain Registry entry for every specialist a NOW surprise can wake, each
/// naming only tools this node registered, and each survives the contract's
/// own decode unchanged.
///
/// The failure this prevents: a wake attributable to a label and nothing
/// else — no tools, no permissions, no abstention rule, no authority — which
/// is what "the risk specialist" was until 2026-10-11.
#[test]
fn every_wakeable_specialist_is_a_registered_brain_spec_naming_only_tools_this_node_has() {
    let loop_ = research(coverage(&[]));
    let brains = loop_.brains();
    let specialists = qip_kernel::now_stage::Specialist::ALL;
    // Premise: there are specialists to cover.
    assert!(!specialists.is_empty());
    assert_eq!(brains.len(), specialists.len(), "{brains:?}");
    let tools = qip_deepbrain::research::registered_tools().unwrap_or_else(|e| panic!("{e}"));
    for specialist in specialists {
        let spec = brains
            .get(specialist.as_str())
            .unwrap_or_else(|| panic!("{} has no BrainSpec", specialist.as_str()));
        spec.validate()
            .unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        for tool in &spec.tools {
            assert!(
                tools
                    .get(
                        &qip_agents::tools::ToolName::parse(tool).unwrap_or_else(|e| panic!("{e}"))
                    )
                    .is_some(),
                "{} names unregistered {tool}",
                spec.id
            );
        }
        assert!(
            spec.authority_envelope.starts_with("advisory_only"),
            "{}: {}",
            spec.id,
            spec.authority_envelope
        );
        let bytes = serde_json::to_vec(spec).unwrap_or_else(|e| panic!("{e}"));
        let decoded = qip_contracts::BrainSpec::decode(&bytes).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(&decoded, spec, "a round trip preserves every field");
    }
}

/// R12-CONTRACT-7078, 7079 and 7085 on the path `qip-deepbrain`'s run loop
/// takes (`main.rs` builds `ResearchLoop` from `ResearchConfig::from_lookup`):
/// the loop *produces* an `AmbientSignal` from a raised gap, the attention
/// router turns it into an `AttentionEvent`, the loop *consumes* that event's
/// feedback link as the advisory's origin, and the desk queues a
/// `CurriculumItem` carrying every §27 field. One test, because the three
/// contracts are only worth anything joined: a curriculum item nobody can
/// trace to the signal that raised it is research with no reason on record.
#[test]
fn a_raised_gap_flows_from_ambient_signal_through_attention_event_to_a_complete_curriculum_item() {
    let platform = platform();
    assert!(platform.price_history().is_empty(), "premise: no history");
    let mut loop_ = research(coverage(&[("Equity", &["obj-A", "obj-B"])]));

    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(round.raised, 1, "premise: one gap raised: {round:?}");
    assert_eq!(loop_.desk().queue().len(), 1, "premise: one item queued");

    // The signal the loop emitted is `ambient-1`; the advisory is filed under
    // the attention event's feedback link, which names it.
    let advisories: Vec<_> = loop_.advisories().collect();
    assert_eq!(advisories.len(), 1, "{advisories:?}");
    assert_eq!(advisories[0].origin_signal(), "ambient-1");

    let ranked = loop_.desk().queue().ranked();
    let item = ranked[0].item();
    assert!(
        advisories[0].view().ends_with(&item.research_question),
        "the advisory and the curriculum item name one question: {:?} / {:?}",
        advisories[0].view(),
        item.research_question
    );
    assert!(!item.research_question.trim().is_empty());
    assert_eq!(item.owner, "qip-deepbrain/research");
    assert!(!item.tools_and_data.is_empty(), "{item:?}");
    assert!(item.budget > Decimal::ZERO, "an uncosted item: {item:?}");
    assert!(!item.evaluation_suite.trim().is_empty(), "{item:?}");
    assert_eq!(item.stop_conditions.len(), 2, "{item:?}");
    assert!(
        ranked[0].origin().is_some(),
        "the queued item keeps the gap that raised it"
    );
}

/// R12-AMBIENT-10175: a raised gap's signal states the urgency of its own
/// deadline rather than zero. The loop stated `urgency_bp: 0` on every
/// signal it emitted while `admit` derived the same gap's urgency from that
/// deadline, so the journaled signal and the information request it became
/// disagreed about how much the gap wanted attention, and the signal said
/// "none". Mutation: restore the literal `urgency_bp: 0` in
/// `ResearchLoop::emit`; the emitted signal's urgency is zero and both
/// assertions fail.
#[test]
fn a_raised_gap_signal_carries_the_urgency_of_its_deadline_not_zero() {
    let platform = platform();
    let mut loop_ = research(coverage(&[("Equity", &["obj-A", "obj-B"])]));
    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(round.raised, 1, "premise: one gap raised: {round:?}");
    let signal = round
        .signals
        .iter()
        .find(|s| s.id() == "ambient-1")
        .unwrap_or_else(|| panic!("premise: the raised gap was emitted: {round:?}"));
    let ttl = ResearchConfig::default().signal_ttl;
    assert_eq!(signal.expiry(), start().saturating_add(ttl), "premise");
    let expected = qip_deepbrain::research::urgency_bp(start(), signal.expiry(), ttl);
    assert!(
        expected > 0,
        "premise: a deadline ahead is not without urgency"
    );
    assert_eq!(signal.urgency_bp(), expected, "{signal:?}");
}

#[test]
fn an_asset_class_with_no_history_becomes_a_queued_research_item_through_the_attention_router() {
    let platform = platform();
    assert!(platform.price_history().is_empty(), "premise: no history");
    let metrics = platform.telemetry().metrics.clone();
    let mut loop_ = research(coverage(&[("Equity", &["obj-A", "obj-B"])]));

    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(round.raised, 1, "{round:?}");
    assert_eq!(round.admissions.get("queued"), Some(&1), "{round:?}");
    assert_eq!(
        round.attention.get(&("reflex_model_update", "activated")),
        Some(&1),
        "an unsupported-request gap is an assumption signal: {round:?}"
    );
    assert_eq!(loop_.desk().queue().len(), 1);
    assert_eq!(
        loop_.advisories().count(),
        1,
        "the mesh's output is an advisory"
    );
    // Full uncertainty and no economic value: the coverage detector measures
    // no money and states zero. This asserted one launch until lane H made
    // the Curiosity Engine's rank §9.10's product (R12-AMBIENT-3106,
    // "zeroing any multiplicative factor zeroes the score"); under the
    // additive rank it replaced, 4000 - 2000 cleared the floor, so the loop
    // would pay 2000 bp to resolve an uncertainty no decision's value rides
    // on. The gap is still research — queued above — and asks for nothing.
    // `research::tests::a_gap_with_economic_value_launches_on_the_product_rank`
    // proves a gap that does carry economic value launches, so this zero is
    // the rank and not a dead path.
    assert_eq!(round.info_launched, 0, "{round:?}");
    assert_eq!(round.info_halted, 0, "{round:?}");
    assert_eq!(
        loop_.info_requests().count(),
        0,
        "a request was recorded for a gap of no economic significance"
    );
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(
            names::RESEARCH_GAPS,
            &labels([("class", "data"), ("outcome", "queued")])
        ),
        1
    );
    assert_eq!(
        snapshot.gauge(names::RESEARCH_QUEUE_ITEMS, &labels([])),
        Some(1.0)
    );
}

#[test]
fn with_no_eligible_jurisdiction_every_admission_is_refused_and_nothing_is_queued() {
    let platform = platform();
    let mut loop_ = research(coverage(&[("Equity", &["obj-A"])]));
    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&[]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(round.raised, 1, "premise: a gap was raised");
    assert_eq!(round.admissions.get("refused"), Some(&1), "{round:?}");
    assert!(loop_.desk().queue().is_empty());
    assert_eq!(round.info_launched, 0, "refused research asks for nothing");
}

#[test]
fn a_gap_worth_less_than_its_cheapest_observation_launches_no_information_request() {
    let platform = platform();
    // One of three instruments covered: a weaker coverage gap than none.
    let mut weak = platform;
    weak.observe(vec![bar("obj-A", start(), 100.0)]);
    assert!(
        weak.price_history().contains_key("obj-A"),
        "premise: the bar reached the price history"
    );
    let mut loop_ = research(coverage(&[("Equity", &["obj-A", "obj-B", "obj-C"])]));
    let round = loop_
        .sweep(&weak, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    // Severity 2/3 and, as for every coverage gap, no economic value: the
    // §9.10 product ranks it zero, below the 1000 bp floor. (Under the
    // additive rank this read "6667 bp of uncertainty is worth 2667 against a
    // 2000 bp acquisition"; the arithmetic changed with lane H, the outcome
    // did not.)
    assert_eq!(round.admissions.get("queued"), Some(&1), "{round:?}");
    assert_eq!(round.info_launched, 0, "{round:?}");
}

#[test]
fn price_jumps_on_several_subjects_reach_the_queue_through_the_anomaly_mapper_as_one_cluster() {
    let mut platform = platform();
    platform.observe(jumps(&["obj-A", "obj-B", "obj-C"]));
    assert_eq!(platform.price_history().len(), 3, "premise: three series");
    let mut loop_ = research(BTreeMap::new());

    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));

    assert!(
        round.anomalies >= 3,
        "premise: the jumps are anomalies: {round:?}"
    );
    let clustered: Vec<String> = loop_
        .desk()
        .queue()
        .ranked()
        .iter()
        .map(|e| e.item().research_question.clone())
        .filter(|q| q.contains("subjects show the same"))
        .collect();
    assert_eq!(
        clustered.len(),
        1,
        "one investigation nobody asked for: {round:?}"
    );
    let lineage = loop_
        .desk()
        .lineage(&clustered[0])
        .unwrap_or_else(|| panic!("the cluster keeps its lineage"));
    assert_eq!(lineage.derivation.rule, "detector:anomaly_cluster");
}

#[test]
fn the_run_loop_sweeps_research_and_observes_operations_every_cycle() {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
    let config = PlatformConfig::default();
    let context = Context::new(clock.clone(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(2),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start()).unwrap_or_else(|e| panic!("{e}"));
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start(),
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut research = research(coverage(&[("Equity", &["obj-A"])]));
    let mut operations = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let mut researched = 0;
    let mut observed = 0;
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
            research: Some(&mut research),
            operations: Some(&mut operations),
            tick: None,
            permissions: None,
            ambient: None,
            agency: None,
            warehouse: None,
            backlog: None,
            scout_records: None,
        },
        |outcome| {
            researched += usize::from(outcome.research.is_some());
            observed += usize::from(outcome.operations.is_some());
            assert!(
                outcome.side_failures.is_empty(),
                "{:?}",
                outcome.side_failures
            );
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((researched, observed), (2, 2));
    let deployment = EntityKey::new("deployment", "qip-deepbrain");
    assert!(
        operations
            .graph()
            .classes_for(&deployment)
            .contains(&SignalClass::Infrastructure)
    );
}

// --- operations -------------------------------------------------------------

fn facts(at: Timestamp, ms: f64, drifted: &[String]) -> IterationFacts<'_> {
    IterationFacts {
        at,
        cycle: 1,
        cycle_started_at: at,
        iteration_ms: ms,
        problems: 0,
        anomalies: Some(2),
        drifted,
        package_promoted: false,
    }
}

#[test]
fn a_level_shift_in_iteration_time_opens_one_incident_and_the_runbook_sheds_research() {
    let platform = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let mut incidents = Vec::new();
    for i in 0..24i64 {
        let ms = if i < 12 {
            10.0 + (i % 2) as f64
        } else {
            1_000.0
        };
        let at = start().saturating_add(Duration::from_secs(i));
        let round = ops
            .observe(&platform, &facts(at, ms, &[]))
            .unwrap_or_else(|e| panic!("{e}"));
        incidents.extend(round.incident);
        if i == 11 {
            // Premise: a steady series opened nothing and shed nothing.
            assert!(incidents.is_empty() && !ops.is_disabled("research"));
        }
    }
    assert_eq!(
        incidents.len(),
        1,
        "one shift is one incident: {incidents:?}"
    );
    let incident = &incidents[0];
    assert!(incident.remediation.is_ok(), "{incident:?}");
    assert!(ops.is_disabled("research"));
    let audit = ops.remediator().audit();
    assert_eq!(audit.records().len(), 1);
    assert!(audit.verify());
    let sources: BTreeSet<_> = incident.timeline.iter().map(|e| e.source).collect();
    assert!(sources.contains(&qip_observability::aiops::TimelineSource::Telemetry));
    assert!(sources.contains(&qip_observability::aiops::TimelineSource::DataAnomaly));
}

/// A platform that knows `AAA`, has filled one buy of it, and has scored
/// that fill against the twin, on a clock the test holds. The fill is read by
/// `Operations::observe` itself; the test never calls `observe_fills`.
fn platform_with_a_scored_fill() -> Platform {
    use qip_execution_engine::order::Side;
    use qip_financial::asset_class::{InstrumentType, Sector};
    use qip_financial::costs::LiquidityProfile;
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA".to_string()),
                "AAA",
                InstrumentType::CommonStock,
                LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .unwrap_or_else(|e| panic!("a valid object: {e}")),
        )
        .unwrap_or_else(|e| panic!("insertable: {e}"));
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("the platform assembles: {e}"));
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    let mut tape = Vec::new();
    let price = |v: f64| Decimal::from_f64(v).unwrap_or_else(|| panic!("a price"));
    for i in 0..90i64 {
        let wiggle = if i % 2 == 0 { 0.3 } else { -0.3 };
        tape.push(SensedRecord::Bar(Box::new(Bar {
            object_id: ObjectId::from_string("obj-AAA".to_string()),
            venue: "XNYS".to_string(),
            interval: Interval::Day,
            open_time: start().saturating_sub(Duration::from_days(90 - i)),
            open: price(100.0 + wiggle),
            high: price((100.0 + wiggle) * 1.001),
            low: price((100.0 + wiggle) * 0.999),
            close: price(100.0 + wiggle),
            volume: Decimal::from_int(1_000_000),
            trade_count: 5_000,
            vwap: Some(price(100.0 + wiggle)),
            quality: DataQuality::default(),
        })));
    }
    for day in 1..=5i64 {
        tape.push(SensedRecord::Bar(Box::new(Bar {
            object_id: ObjectId::from_string("obj-AAA".to_string()),
            venue: "XNYS".to_string(),
            interval: Interval::Day,
            open_time: start().saturating_add(Duration::from_days(day)),
            open: price(130.0),
            high: price(130.0 * 1.001),
            low: price(130.0 * 0.999),
            close: price(130.0),
            volume: Decimal::from_int(1_000_000),
            trade_count: 5_000,
            vwap: Some(price(130.0)),
            quality: DataQuality::default(),
        })));
    }
    platform.observe(tape);
    let order = platform.order_from(
        ObjectId::from_string("obj-AAA".to_string()),
        Side::Buy,
        Decimal::from_int(10),
        Decimal::from_int(100),
        "prop-filled",
        vec!["hyp-prop-filled".to_string()],
        start(),
    );
    platform
        .submit_order(order, start())
        .unwrap_or_else(|e| panic!("the order is accepted: {e}"));
    for day in 2..=4i64 {
        let _ = platform.run_cycle(start().saturating_add(Duration::from_days(day)));
        if platform
            .fill_scores()
            .iter()
            .any(|fill| fill.trade_error_bps.is_some())
        {
            break;
        }
    }
    platform
}

/// All five signal classes reach the shared deployment entity through
/// `Operations::observe` itself, including trading behaviour read from the
/// platform's scored fill; no signal is fed by hand.
///
/// Mutation: delete `self.observe_fills(&fresh, at)?` in `Operations::observe`
/// — trading behaviour is missing and the five-class assertion fails.
#[test]
fn signals_of_all_five_classes_attach_to_the_shared_deployment_entity() {
    let platform = platform_with_a_scored_fill();
    let scored: Vec<&str> = platform
        .fill_scores()
        .iter()
        .filter(|fill| fill.trade_error_bps.is_some())
        .map(|fill| fill.venue.as_str())
        .collect();
    assert!(
        !scored.is_empty(),
        "premise: the platform holds a fill scored against the twin: {:?}",
        platform.fill_scores()
    );
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let deployment = EntityKey::new("deployment", "qip-deepbrain");
    assert!(
        ops.graph().classes_for(&deployment).is_empty(),
        "premise: no signal of any class before the observation"
    );
    let drifted = vec!["model-1".to_string()];
    ops.observe(
        &platform,
        &facts(
            start().saturating_add(Duration::from_days(5)),
            10.0,
            &drifted,
        ),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let classes = ops.graph().classes_for(&deployment);
    assert_eq!(classes.len(), 5, "{classes:?}");
    for class in [
        SignalClass::Infrastructure,
        SignalClass::Application,
        SignalClass::DataQuality,
        SignalClass::ModelHealth,
        SignalClass::TradingBehaviour,
    ] {
        assert!(
            classes.contains(&class),
            "the deployment is missing {class:?}: {classes:?}"
        );
    }
    assert!(
        ops.graph()
            .classes_for(&EntityKey::new("venue", scored[0]))
            .contains(&SignalClass::TradingBehaviour)
    );
}

#[test]
fn the_effector_carries_out_nothing_but_disabling_this_nodes_own_research() {
    let mut switch = CapabilitySwitch::default();
    assert!(switch.apply("restart", "research").is_err());
    assert!(
        switch
            .apply("disable_capability", "execution-engine")
            .is_err()
    );
    assert!(
        !switch.is_disabled("research"),
        "premise: nothing applied yet"
    );
    assert!(switch.apply("disable_capability", "research").is_ok());
    assert!(switch.is_disabled("research"));
}

/// A sink that cannot take a record, as a full disk or a lost file would be.
#[derive(Debug)]
struct UnwritableJournal;

impl AuditSink for UnwritableJournal {
    fn journal(&mut self, _record: &AuditRecord) -> qip_core::error::Result<()> {
        Err(qip_core::error::Error::io("the journal's disk is full"))
    }
}

/// R12-CICD-9081. An effect whose audit record stayed in the process left no
/// account of itself once the restart it was waiting for came.
#[test]
fn an_incident_journals_the_authorising_record_before_the_effect_and_the_outcome_after() {
    let platform = platform();
    let journal = RemediationJournal::open(None, Arc::new(ManualClock::new(start())))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ops =
        Operations::journalled(start(), journal.clone()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        journal.records().unwrap_or_default().is_empty(),
        "premise: nothing is journalled before an incident"
    );
    for i in 0..24i64 {
        let ms = if i < 12 {
            10.0 + (i % 2) as f64
        } else {
            1_000.0
        };
        let at = start().saturating_add(Duration::from_secs(i));
        ops.observe(&platform, &facts(at, ms, &[]))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    assert!(ops.is_disabled("research"), "premise: the runbook ran");
    let records = journal.records().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(records.len(), 2, "authorisation then outcome: {records:?}");
    assert!(
        records[0]
            .result
            .starts_with("authorised by shed-research-on-iteration-shift"),
        "{:?}",
        records[0]
    );
    assert_eq!(
        records[1].result,
        "research disabled until the process restarts"
    );
    assert_eq!(
        records[1].prev_hash, records[0].hash,
        "the two are one chain"
    );
    assert_eq!(&records[..], ops.remediator().audit().records());
}

/// R12-CICD-9081. Mutation: call `apply` before `journal_last` and this
/// fails, because the effector has already switched research off.
#[test]
fn an_effect_whose_audit_record_cannot_be_journalled_is_refused_and_not_applied() {
    let mut remediator = Remediator::journalled(
        runbooks(),
        CapabilitySwitch::default(),
        Box::new(UnwritableJournal),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !remediator.effector().is_disabled("research"),
        "premise: research is on"
    );
    let refusal = remediator
        .remediate("INC-1", "disable_capability", "research")
        .err()
        .unwrap_or_else(|| panic!("an unjournalled action must be refused"));
    assert!(
        refusal.message().contains("could not be journalled"),
        "{}",
        refusal.message()
    );
    assert!(
        !remediator.effector().is_disabled("research"),
        "the effector must not have run"
    );
    assert!(remediator.audit().verify());
}

/// A sink that takes the authorising record and then goes: the disk fills
/// between the record that precedes the effect and the one that follows it.
#[derive(Debug, Default)]
struct FailsAfterTheAuthorisation {
    taken: usize,
}

impl AuditSink for FailsAfterTheAuthorisation {
    fn journal(&mut self, _record: &AuditRecord) -> qip_core::error::Result<()> {
        self.taken += 1;
        if self.taken > 1 {
            return Err(qip_core::error::Error::io("the journal's disk is full"));
        }
        Ok(())
    }
}

/// An action that ran and whose outcome record then failed to journal is an
/// applied action. `open_incident` counted it `refused` and marked the
/// incident's remediation failed while research was in fact switched off, so
/// the series and the incident said the opposite of the node.
///
/// Mutation: in `Operations::open_incident`, label the unjournalled case
/// `applied` instead of `applied_unjournalled` — the count reads 0 and the
/// first assertion fires. Mutation: make `Remediator::remediate_outcome`
/// return `Err` for the unjournalled case — the incident takes the refused
/// arm and the same assertion fires.
#[test]
fn an_action_that_ran_but_could_not_journal_its_outcome_is_counted_applied_not_refused() {
    let platform = platform();
    let metrics = platform.telemetry().metrics.clone();
    let mut ops =
        Operations::journalled_to(start(), Box::new(FailsAfterTheAuthorisation::default()))
            .unwrap_or_else(|e| panic!("{e}"));
    let mut incident = None;
    for i in 0..24i64 {
        let ms = if i < 12 {
            10.0 + (i % 2) as f64
        } else {
            1_000.0
        };
        let at = start().saturating_add(Duration::from_secs(i));
        let round = ops
            .observe(&platform, &facts(at, ms, &[]))
            .unwrap_or_else(|e| panic!("{e}"));
        incident = incident.or(round.incident);
    }
    assert!(ops.is_disabled("research"), "premise: the runbook ran");
    let counted = |outcome: &str| {
        metrics.snapshot().counter(
            names::AIOPS_REMEDIATIONS,
            &labels([("action", "disable_capability"), ("outcome", outcome)]),
        )
    };
    assert_eq!(counted("applied_unjournalled"), 1);
    assert_eq!(
        counted("refused"),
        0,
        "research is off, so the action was not refused"
    );
    let incident = incident.unwrap_or_else(|| panic!("premise: a shift opened an incident"));
    let remediation = incident
        .remediation
        .unwrap_or_else(|why| panic!("the incident marks an applied action failed: {why}"));
    assert!(
        remediation.contains("could not be journalled"),
        "the incident says the outcome was not journalled: {remediation}"
    );
}

/// Drive `levels` through a journalled loop, one level per run of twelve
/// iterations, alternating by one millisecond so the series has a spread.
fn drive_levels(
    platform: &Platform,
    ops: &mut Operations,
    levels: &[f64],
) -> Vec<qip_deepbrain::operations::Incident> {
    let mut incidents = Vec::new();
    for (step, level) in levels.iter().enumerate() {
        for k in 0..12i64 {
            let i = step as i64 * 12 + k;
            let at = start().saturating_add(Duration::from_secs(i));
            let round = ops
                .observe(platform, &facts(at, level + (i % 2) as f64, &[]))
                .unwrap_or_else(|e| panic!("{e}"));
            incidents.extend(round.incident);
        }
    }
    incidents
}

/// R12-OBS-9158 under ADR 0213: a detected anomaly yields an incident record
/// on the hash-chained journal, one runbook action, and nothing else; every
/// action is in the record's audit, and the actions no runbook names are
/// written down for a person rather than attempted.
///
/// Mutations, each fired: build the record's `actions` as an empty vector in
/// `Operations::open_incident` (the audit entry skipped) and the record's
/// actions no longer equal the journal's; make the runbook partition admit
/// every proposal and the scale proposal reaches the remediator, is refused
/// and audited with no runbook, and the record holds three actions.
#[test]
fn a_detected_anomaly_yields_a_journaled_incident_a_runbook_action_and_nothing_else_all_audited() {
    use qip_deepbrain::operations::{OperationsDraft, runbook_for};
    let platform = platform();
    let journal = RemediationJournal::open(None, Arc::new(ManualClock::new(start())))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ops =
        Operations::journalled(start(), journal.clone()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        journal
            .incidents()
            .unwrap_or_else(|e| panic!("{e}"))
            .is_empty()
            && journal
                .drafts()
                .unwrap_or_else(|e| panic!("{e}"))
                .is_empty(),
        "premise: no incident and no draft before an anomaly"
    );

    let incidents = drive_levels(&platform, &mut ops, &[10.0, 1_000.0]);
    assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
    let incident = &incidents[0];

    let records = journal.incidents().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(records.len(), 1, "the incident is journalled: {records:?}");
    let record = &records[0];
    assert_eq!(record.incident, incident.id);
    assert_eq!(record.shift, incident.shift);
    assert!(
        matches!(incident.recorded, Ok((_, _))),
        "{:?}",
        incident.recorded
    );

    // Every action is audited in the record, and the record's audit is the
    // journal's, record for record.
    let audited = journal.records().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        audited.len(),
        2,
        "authorisation then outcome of one action: {audited:?}"
    );
    assert_eq!(
        record.actions, audited,
        "the record carries every audit entry"
    );
    assert_eq!(&record.actions[..], ops.remediator().audit().records());

    // Only a runbook action: every audited action names the runbook that
    // authorised it, and that runbook names this action on this target.
    for action in &record.actions {
        assert_eq!(
            runbook_for(&action.action, &action.target).as_deref(),
            Some(action.runbook.as_str()),
            "an audited action no runbook names: {action:?}"
        );
    }
    assert!(
        ops.is_disabled("research"),
        "the runbook action took effect"
    );
    for other in [
        "qip-deepbrain",
        "model-package",
        "qip-api",
        "execution-engine",
    ] {
        assert!(!ops.is_disabled(other), "{other} was touched");
    }

    // And nothing else: the scaling the diagnosis proposed is left for a
    // person, named in the record, and never reached the remediator.
    assert_eq!(
        record
            .for_a_person
            .iter()
            .map(|a| (a.action.as_str(), a.target.as_str()))
            .collect::<Vec<_>>(),
        vec![("scale", "qip-deepbrain")],
    );
    for person in &record.for_a_person {
        assert!(runbook_for(&person.action, &person.target).is_none());
        assert!(
            !record.actions.iter().any(|a| a.action == person.action),
            "a person's action was attempted: {person:?}"
        );
    }

    // Drafted to the internal outbox, and only there.
    assert_eq!(record.channel, qip_agency::outbox::OUTBOX_CHANNEL);
    let drafts = journal.drafts().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        drafts.len(),
        2,
        "the fixture, then the incident: {drafts:?}"
    );
    assert!(matches!(drafts[0].draft, OperationsDraft::Fixture(_)));
    assert_eq!(drafts[1].draft, OperationsDraft::Incident(record.clone()));
    journal.verify().unwrap_or_else(|e| panic!("{e}"));
}

/// R12-RES-9087 under ADR 0213: each incident record links, by digest, a
/// replay fixture drafted to the outbox, and the fixture's journal window
/// replays through the detector to the incident's own anomaly.
///
/// Mutation, fired: journal the record with `fixture: Err(..)` in place of
/// the drafted link and the first assertion on the link fails.
#[test]
fn each_incident_record_links_a_drafted_replay_fixture_that_reproduces_it() {
    use qip_deepbrain::operations::{SHIFT_HALF, replay_fixture};
    let platform = platform();
    let journal = RemediationJournal::open(None, Arc::new(ManualClock::new(start())))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ops =
        Operations::journalled(start(), journal.clone()).unwrap_or_else(|e| panic!("{e}"));

    // Two shifts, the second much the stronger, so the detector finds each
    // in turn over the one retained series.
    let incidents = drive_levels(&platform, &mut ops, &[10.0, 30.0, 3_000.0]);
    assert_eq!(incidents.len(), 2, "premise: two shifts, two incidents");
    let records = journal.incidents().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(records.len(), 2, "premise: both are journalled");
    assert_ne!(records[0].incident, records[1].incident);
    assert_ne!(records[0].shift, records[1].shift);

    for record in &records {
        let link = record
            .fixture
            .as_ref()
            .unwrap_or_else(|why| panic!("{} links no fixture: {why}", record.incident));
        let fixture = journal
            .linked_fixture(link)
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|| panic!("no drafted fixture has digest {}", link.digest));
        assert_eq!(fixture.incident, record.incident);
        assert_eq!(fixture.expected, record.shift);
        assert!(
            fixture.samples >= 2 * SHIFT_HALF,
            "premise: the window is wide enough to detect in: {fixture:?}"
        );
        let replayed = replay_fixture(&journal, &fixture).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            replayed.as_ref(),
            Some(&record.shift),
            "{}'s window replays to its own anomaly",
            record.incident
        );
        // The replay reads the journal, not the fixture's own claim.
        let mut claimed = fixture.clone();
        claimed.expected.score = 0.0;
        assert_eq!(
            replay_fixture(&journal, &claimed).unwrap_or_else(|e| panic!("{e}")),
            Some(record.shift.clone())
        );
        // And a window that names other records is refused, not replayed.
        let mut shifted = fixture.clone();
        shifted.journal_sequences.0 += 1;
        assert!(replay_fixture(&journal, &shifted).is_err());
    }
}

/// R12-OBS-9164: model package freshness and the research queue's depth are
/// objectives backed by recorded series. A round of the operations loop and
/// a research sweep move both from unmeasured to measured.
///
/// Mutation: delete the `names::MODEL_PACKAGE_FRESHNESS_CHECKS` count in
/// `Operations::observe` or the `names::RESEARCH_QUEUE_CHECKS` count in
/// `sweep_over`; the matching objective stays at zero observations.
#[test]
fn a_round_moves_the_model_freshness_and_research_queue_objectives_from_unmeasured_to_measured() {
    let platform = platform();
    let metrics = platform.telemetry().metrics.clone();
    let statuses = || {
        qip_observability::critical_paths::evaluate_where(&metrics.snapshot(), |path| {
            path.slo.service == "deepbrain"
        })
    };
    let observations = |name: &str| {
        statuses()
            .iter()
            .find(|s| s.slo.name == name)
            .unwrap_or_else(|| panic!("{name} is not a deepbrain objective"))
            .observations
    };
    assert_eq!(
        observations("model-package-freshness"),
        0,
        "premise: nothing measured before the round"
    );
    assert_eq!(observations("research-queue-depth"), 0, "premise");

    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    ops.observe(
        &platform,
        &IterationFacts {
            package_promoted: true,
            ..facts(start(), 10.0, &[])
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let mut loop_ = research(coverage(&[("Equity", &["obj-A"])]));
    loop_
        .sweep(&platform, start(), &set(&["vendor"]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(observations("model-package-freshness"), 1);
    assert_eq!(observations("research-queue-depth"), 1);
    assert!(
        statuses()
            .iter()
            .filter(|s| ["model-package-freshness", "research-queue-depth"]
                .contains(&s.slo.name.as_str()))
            .all(|s| s.is_met),
        "a fresh package and a shallow queue meet both"
    );
}

/// A platform with four days of cash demand at its declared venue, so the
/// planner has a lane to forecast and, over a five-day horizon, a movement
/// that pays for itself.
fn platform_with_a_funding_lane() -> Platform {
    let mut platform = platform();
    let (venue, region) = platform
        .settlement_book()
        .venues()
        .map(|(venue, region)| (venue.clone(), region.as_str().to_string()))
        .next()
        .unwrap_or_else(|| panic!("premise: the platform declares a settling venue"));
    let lane = CapitalLocation::new(Region::new(&region), qip_core::Currency::USD, venue);
    for day in 0..4 {
        platform.record_capital_demand(
            lane.clone(),
            DemandKind::Cash,
            start().saturating_add(Duration::from_days(day)),
            qip_core::dec!("250000"),
        );
    }
    platform
}

fn capital_research(sentinel: bool) -> ResearchLoop {
    let config = ResearchConfig {
        capital_sentinel: sentinel,
        capital_horizon: Duration::from_days(5),
        ..ResearchConfig::default()
    };
    ResearchLoop::new(config, BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"))
}

fn capital_signals(round: &qip_deepbrain::research::ResearchRound) -> usize {
    round
        .signals
        .iter()
        .filter(|s| s.class() == qip_contracts::ambient::SignalClass::Capital)
        .count()
}

/// R12-AMBIENT-3072/3065: the DECIDE stage's pre-positioning plan reaches the
/// attention router as a capital signal that takes the capital-preparation
/// pathway and is dispatched as advice, not offered to the research desk as a
/// gap; with the sentinel off the sweep raises none.
///
/// Mutation: route `SignalClass::Capital` to `Pathway::ResearchTask` in
/// `RoutingPolicy::standard`; the event's pathway is not capital preparation
/// and the advice is never dispatched.
#[test]
fn a_recommended_movement_is_a_capital_preparation_signal_dispatched_as_advice_and_absent_when_the_sentinel_is_off()
 {
    let platform = platform_with_a_funding_lane();
    let at = start().saturating_add(Duration::from_days(4));
    let plan = platform
        .pre_position(at, Duration::from_days(5))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        plan.moves.len(),
        1,
        "premise: the plan recommends one movement: {}",
        plan.describe()
    );

    let mut off = capital_research(false);
    let quiet = off
        .sweep(&platform, at, &set(&["vendor"]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(capital_signals(&quiet), 0, "the sentinel is off");
    assert!(quiet.capital_advice.is_empty());

    let mut on = capital_research(true);
    let round = on
        .sweep(&platform, at, &set(&["vendor"]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(capital_signals(&round), 1, "{round:?}");
    let event = round
        .attention_events
        .iter()
        .find(|e| e.pathway == qip_contracts::ambient::Pathway::CapitalPreparation)
        .unwrap_or_else(|| panic!("no event took the capital pathway: {round:?}"));
    assert_eq!(
        event.disposition,
        qip_contracts::ambient::Disposition::Activated
    );
    assert_eq!(round.capital_advice.len(), 1, "{round:?}");
    assert_eq!(
        round.capital_advice[0].amount_base,
        plan.moves[0].amount_base
    );
    assert!(
        on.advisories()
            .any(|a| a.view().contains("CapitalPreparation")),
        "the advice is filed as an advisory"
    );
    assert!(
        !on.desk()
            .queue()
            .ranked()
            .iter()
            .any(|e| e.item().research_question.contains("capital:")),
        "a capital signal is not a research gap"
    );
}

fn routing(dispatch: QuantumDispatch, ran: &[&str]) -> SolverRoutingJournal {
    SolverRoutingJournal {
        chosen: "classical".into(),
        ran: ran.iter().map(|s| (*s).to_string()).collect(),
        objective: 1.0,
        classical_objective: 1.0,
        improvement_over_classical: 0.0,
        measured_quantum_advantage: None,
        quantum_note: "attempting QAOA on ibm, a simulator".into(),
        quantum_dispatch: dispatch,
        compute: None,
    }
}

/// Since the quantum arm went submit-and-poll, a cycle that submits a job, or
/// finds one still out, has not learned how it went; counting either as a
/// failure would page operations for every job in flight. Mutation: make
/// `quantum_outcome` return `Some("failed")` for a submitted or pending job
/// (the note-reading rule it replaced), and the first two assertions fail.
#[test]
fn only_a_job_that_resolved_this_cycle_is_an_outcome_and_one_that_did_not_run_failed() {
    let submitted = QuantumDispatch {
        submitted: Some(7),
        ..QuantumDispatch::default()
    };
    assert_eq!(
        quantum_outcome(&routing(submitted, &["exact_enumeration"])),
        None
    );
    let pending = QuantumDispatch {
        pending: Some(7),
        ..QuantumDispatch::default()
    };
    assert_eq!(
        quantum_outcome(&routing(pending, &["exact_enumeration"])),
        None
    );

    let harvested = QuantumDispatch {
        harvested: Some(7),
        ..QuantumDispatch::default()
    };
    assert_eq!(
        quantum_outcome(&routing(
            harvested.clone(),
            &["exact_enumeration", "quantum"]
        )),
        Some("succeeded")
    );
    assert_eq!(
        quantum_outcome(&routing(harvested, &["exact_enumeration"])),
        Some("failed"),
        "a harvested answer dropped as stale or refused by the judge is a failed trial"
    );
    for resolved_without_answer in [
        QuantumDispatch {
            abandoned: Some(7),
            ..QuantumDispatch::default()
        },
        QuantumDispatch {
            lost: Some(7),
            ..QuantumDispatch::default()
        },
    ] {
        assert_eq!(
            quantum_outcome(&routing(resolved_without_answer, &["exact_enumeration"])),
            Some("failed")
        );
    }
}
/// AMBIENT-3079 reached from the deep brain: a surprise the kernel's NOW
/// Brain raises during a cycle reaches this loop's attention router as one
/// signal per specialist, and forecast, adversarial, sensing and risk
/// specialists are each woken. Mutation: drop the `surprises_since` read
/// from `ResearchLoop::sweep`, and nothing wakes.
#[test]
fn a_now_surprise_raised_in_the_cycle_wakes_forecast_adversarial_sensing_and_risk_specialists() {
    let mut platform = platform();
    let calm: Vec<SensedRecord> = (0..30_i64)
        .map(|i| {
            let close = if i % 2 == 0 { 100.1 } else { 99.9 };
            bar(
                "obj-N",
                start().saturating_sub(Duration::from_days(30 - i)),
                close,
            )
        })
        .collect();
    platform.observe(calm);
    platform.run_cycle(start());
    let mut loop_ = research(BTreeMap::new());
    let quiet = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        quiet.now_surprises, 0,
        "premise: a calm tape surprises nothing"
    );
    assert!(quiet.now_wakes.is_empty());

    platform.observe(vec![bar("obj-N", start(), 130.0)]);
    let after = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(after);
    let round = loop_
        .sweep(&platform, after, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(round.now_surprises >= 1, "premise: a surprise");
    let woken: BTreeSet<&str> = round.now_wakes.keys().copied().collect();
    assert_eq!(
        woken,
        BTreeSet::from(["adversarial", "forecast", "risk", "sensing"]),
        "the surprise wakes exactly these four"
    );
    // A wake is work (R12-AMBIENT-3079): each of the four specialists was
    // handed the surprise as a research question the desk now holds under
    // its registered brain, not only ticked on a counter. Mutation: restore
    // the bare `continue` after the counter in `ResearchLoop::sweep_over`
    // — `wake_items` stays empty and the first assertion fails.
    let given: BTreeSet<&str> = round.wake_items.keys().copied().collect();
    assert_eq!(given, woken, "every woken specialist was given an item");
    for (specialist, question) in &round.wake_items {
        let entry = loop_
            .desk()
            .queue()
            .entry(question)
            .unwrap_or_else(|| panic!("the {specialist} specialist's question is queued"));
        let brain = &loop_.brains()[specialist];
        assert!(
            entry
                .origin()
                .is_some_and(|gap| gap.signal.evidence.contains(&format!("brain:{}", brain.id))),
            "the item names the brain that owns it: {entry:?}"
        );
    }
    // Read once: a second sweep with no new cycle wakes nothing again.
    let again = loop_
        .sweep(&platform, after, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(again.now_surprises, 0);
}

/// The pre-limit sentinel (R12-AMBIENT-3070): a book at 90% of its leverage
/// limit — inside it, past the conservative set's 85% warning threshold —
/// raises one risk-review signal naming the limit, and the same book at 10%
/// raises nothing. Through the sweep, a fresh platform's empty book raises
/// none while its limits are evaluated, so the quiet case is a measured
/// quiet and not a sentinel that never ran. Mutation: read `check.breaches`
/// filtered to `Severity::Breach` instead of `check.warnings()` — the 90%
/// book raises nothing and the first assertion fails.
#[test]
fn a_book_at_ninety_percent_of_a_limit_raises_a_risk_review_and_at_ten_percent_raises_nothing() {
    let limits = LimitSet::conservative_default();
    let equity = Decimal::from_int(1_000_000);
    let book = |gross: f64| RiskState {
        equity,
        cash: equity,
        gross_exposure: Decimal::from_f64(gross).unwrap_or_else(|| panic!("a decimal")),
        net_exposure: Decimal::ZERO,
        ..RiskState::default()
    };
    // Leverage 1.35 against a limit of 1.5 is 90% in use.
    let near = limits.check(&book(1_350_000.0));
    assert!(near.evaluated > 0, "premise: limits were evaluated");
    assert!(
        !near.is_blocked(),
        "premise: 90% of a limit is not a breach"
    );
    let mut issued = 0;
    let raised = limit_approach_signals(&near, start(), Duration::from_hours(1), &mut issued)
        .unwrap_or_else(|e| panic!("{e}"));
    let leverage: Vec<_> = raised
        .iter()
        .filter(|(signal, _)| signal.subject() == "limit:leverage")
        .collect();
    assert_eq!(
        leverage.len(),
        1,
        "one review for the approached limit: {raised:?}"
    );
    let (signal, utilisation) = leverage[0];
    assert!((utilisation - 0.9).abs() < 1e-9, "{utilisation}");
    assert_eq!(signal.class(), qip_contracts::ambient::SignalClass::Risk);
    assert_eq!(
        signal.wake_targets(),
        &[qip_contracts::ambient::Pathway::RiskReview]
    );
    assert_eq!(signal.severity_bp(), 9_000);

    let far = limits.check(&book(150_000.0));
    let mut issued = 0;
    let quiet = limit_approach_signals(&far, start(), Duration::from_hours(1), &mut issued)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        quiet.iter().all(|(s, _)| s.subject() != "limit:leverage"),
        "10% of a limit is not approaching it: {quiet:?}"
    );

    let platform = platform();
    assert!(
        platform
            .limits()
            .check(&platform.risk_state_from(platform.risk_figures()))
            .evaluated
            > 0
    );
    let round = research(BTreeMap::new())
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        round.limit_warnings.is_empty(),
        "{:?}",
        round.limit_warnings
    );
}

/// The evolution round that ran in a cycle's gap rides on that cycle's
/// sweep record (R12-EXPAND-1117): where the engine turned, the research
/// round names the subject it searched; where it did not, the record says
/// so with `None` rather than a stale trace. Mutation: drop the
/// `round.evolution = Some(..)` wiring in `node::run_with` — the trace is
/// never set and the `traced` count stays at zero.
#[test]
fn a_sweep_record_carries_the_evolution_round_that_preceded_it() {
    let manual = Arc::new(ManualClock::new(start()));
    let clock: Arc<dyn Clock> = manual.clone();
    let config = PlatformConfig::default();
    let seed = config.seed;
    let context = Context::new(clock.clone(), seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // The synthetic feed is read up to the clock, so the clock is advanced
    // a minute per cycle below: one bar per minute, and the search has the
    // two bars it needs within the first cycles. The wall-clock interval is
    // a millisecond so the loop does not wait between them.
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(12),
        ..DeepBrainConfig::default()
    };
    let environment = SyntheticEnvironment::demo(
        start(),
        EnvironmentConfig {
            seed,
            step: Duration::from_mins(1),
            ..EnvironmentConfig::default()
        },
    );
    let mut engine = EvolutionEngine::over_synthetic(
        EvolutionConfig {
            every_cycles: 1,
            minimum_bars: 2,
            candidates: 2,
            challengers: 1,
            ..EvolutionConfig::default()
        },
        environment,
        seed,
        start(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let roster = qip_deepbrain::roster::clear(start()).unwrap_or_else(|e| panic!("{e}"));
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start(),
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut research = research(BTreeMap::new());
    let mut turned = 0;
    let mut traced = 0;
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
            research: Some(&mut research),
            operations: None,
            tick: None,
            permissions: None,
            ambient: None,
            agency: None,
            warehouse: None,
            backlog: None,
            scout_records: None,
        },
        |outcome| {
            manual.advance(Duration::from_mins(1));
            let round = outcome
                .research
                .as_ref()
                .unwrap_or_else(|| panic!("research sweeps every cycle"));
            match &outcome.evolution {
                Some(summary) => {
                    turned += 1;
                    let trace = round
                        .evolution
                        .as_ref()
                        .unwrap_or_else(|| panic!("a turn is on the sweep record"));
                    assert_eq!(trace.subject, summary.subject);
                    assert_eq!(trace.proposed, summary.proposed);
                    assert_eq!(trace.registered, summary.registered);
                    traced += 1;
                }
                None => assert!(round.evolution.is_none(), "no turn, no trace"),
            }
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        turned >= 1,
        "premise: the engine turned at least once in twelve cycles"
    );
    assert_eq!(traced, turned);
}

/// R12-OBS-9151: the central plane carries model freshness. The age of the
/// last promoted model package is absent until one is promoted, grows with
/// every iteration after, and a newer promotion resets it. A gauge written
/// only at a promotion would read zero for ever after it, the stalest model
/// looking the freshest.
///
/// Mutation: drop the `self.package_promoted_at = Some(at)` assignment in
/// `Operations::observe`; the gauge never appears.
#[test]
fn a_promoted_model_package_resets_the_freshness_gauge_and_it_ages_between_promotions() {
    let platform = platform();
    let metrics = platform.telemetry().metrics.clone();
    let age = || {
        metrics
            .snapshot()
            .gauge(names::MODEL_PACKAGE_AGE, &labels([]))
    };
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let at = |hours: i64| start().saturating_add(Duration::from_hours(hours));
    let observe = |ops: &mut Operations, at: Timestamp, promoted: bool| {
        let facts = IterationFacts {
            package_promoted: promoted,
            ..facts(at, 10.0, &[])
        };
        ops.observe(&platform, &facts)
            .unwrap_or_else(|e| panic!("{e}"));
    };

    observe(&mut ops, at(0), false);
    assert_eq!(age(), None, "no package promoted, no freshness figure");

    observe(&mut ops, at(1), true);
    assert_eq!(age(), Some(0.0));
    observe(&mut ops, at(3), false);
    assert_eq!(age(), Some(7_200.0), "the package ages between promotions");

    observe(&mut ops, at(4), true);
    assert_eq!(age(), Some(0.0), "a newer promotion resets the age");
}

/// Launched information requests reach the Scout Fabric (R12-AMBIENT-9033):
/// scout jobs handed to the discovery desk wait in hand-off order and the
/// desk's next pass reads each job's entities as discovery targets after
/// the platform's own, each once, and takes the queue. Mutation: drop the
/// scout loop in `DiscoveryDesk::maybe_run` — the entities are not targeted
/// and the assertion fails.
#[test]
fn a_scout_job_handed_to_the_discovery_desk_becomes_a_target_of_its_next_pass() {
    let mut platform = platform();
    let mut desk = qip_deepbrain::discovery::DiscoveryDesk::new(
        qip_deepbrain::discovery::DiscoveryConfig {
            every_cycles: 1,
            ..qip_deepbrain::discovery::DiscoveryConfig::default()
        },
        vec![],
    );
    let job = |id: &str, rank_bp: u32, entities: &[&str]| qip_deepbrain::research::ScoutRequest {
        request_id: id.to_string(),
        question: format!("question {id}"),
        rank_bp,
        entities: entities.iter().map(|e| (*e).to_string()).collect(),
        kind: qip_contracts::ambient::AcquisitionKind::default(),
    };
    let jobs = vec![
        job("info-b", 6_000, &["venue:XSIM"]),
        job("info-a", 3_000, &["venue:XSIM", "class:Equity"]),
    ];
    desk.hand_off(&jobs);
    let queued: Vec<_> = desk.scout_queue().cloned().collect();
    assert_eq!(queued, jobs, "the desk holds the jobs in hand-off order");

    let before: BTreeSet<String> = platform
        .discovery_targets(start())
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|t| t.entity)
        .collect();
    assert!(
        !before.contains("venue:XSIM") && !before.contains("class:Equity"),
        "premise: the platform does not target them itself: {before:?}"
    );
    let pass = desk
        .maybe_run(&mut platform, 1, start())
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_else(|| panic!("the pass runs on its cadence"));
    let targeted: Vec<&str> = pass
        .targets
        .iter()
        .map(|t| t.entity.as_str())
        .filter(|e| e.starts_with("venue:") || e.starts_with("class:"))
        .collect();
    assert_eq!(
        targeted,
        ["venue:XSIM", "class:Equity"],
        "each once, in order"
    );
    assert_eq!(desk.scout_queue().count(), 0, "the pass took the queue");
}

/// R12-EXPAND-6059: the tools the node registers are the tools its settings
/// say it runs, by the names the acquisition planner resolves them by.
///
/// The failure this prevents: the registry held three desks and the hosted
/// endpoint, so a gap that needed a classical solver or a quantum backend —
/// both of which the process runs — was queued as a tool to build and the
/// sweep spent compute rebuilding what the router already had; and the
/// opposite, a registry that listed a quantum backend on a node whose
/// compute settings attached none, admitting a gap unblocked on a tool that
/// would never answer. `tick-replay` stays unregistered because the node does
/// not hold it (the deployed-sweep test in `expansion_rows.rs` depends on
/// that).
/// R12-EXPAND-6059: the registry the node's composition path builds
/// (`registered_tools_holding`, reached from `ResearchLoop::new_for_node`)
/// refuses a held tool with no name rather than starting with a tool nobody
/// can resolve. The refusal lives in `ToolRegistry::propose`, which is the
/// only way this path adds a tool.
#[test]
fn the_node_refuses_to_start_its_tool_registry_with_a_nameless_tool() {
    use qip_agents::tools::ToolKind;
    use qip_deepbrain::research::registered_tools_holding;

    // Premise: the same held tool with a name is admitted.
    let named = registered_tools_holding(&[("connector/src-a".to_string(), ToolKind::Connector)]);
    assert!(named.is_ok(), "{:?}", named.err());

    let refused = registered_tools_holding(&[("  ".to_string(), ToolKind::Connector)])
        .err()
        .unwrap_or_else(|| panic!("a nameless tool was registered"));
    assert!(
        refused.to_string().contains("a tool needs a name"),
        "{refused}"
    );
}

#[test]
fn the_node_registers_every_tool_kind_it_actually_runs() {
    use qip_agents::tools::ToolKind;
    use qip_deepbrain::research::{node_tools, registered_tools, registered_tools_holding};
    use qip_expansion::plan::AcquisitionAction;
    use qip_kernel::compute_routing::{ComputeSettings, QuantumProviderChoice};

    let off = ComputeSettings::default();
    let simulated = ComputeSettings {
        provider: QuantumProviderChoice::Simulated,
        ..off
    };
    let names = |tools: &qip_agents::tools::ToolRegistry, kind| -> Vec<String> {
        tools
            .by_kind(kind)
            .iter()
            .map(|t| t.name().to_string())
            .collect()
    };

    // Premise: the bare registry holds neither a solver nor a quantum
    // backend, so what follows is added by `node_tools` and nothing else.
    let bare = registered_tools().unwrap_or_else(|e| panic!("{e}"));
    assert!(names(&bare, ToolKind::Solver).is_empty());
    assert!(names(&bare, ToolKind::QuantumBackend).is_empty());

    // Off: the classical router's solver, no quantum backend, no connector.
    let held = registered_tools_holding(&node_tools(&off, &[])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names(&held, ToolKind::Solver), ["classical-solver"]);
    assert!(names(&held, ToolKind::QuantumBackend).is_empty());

    // Simulated and two polled sources: the backend and a connector each.
    let sources = vec!["src-a".to_string(), "src-b".to_string()];
    let held = registered_tools_holding(&node_tools(&simulated, &sources))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names(&held, ToolKind::QuantumBackend), ["quantum-backend"]);
    assert_eq!(
        names(&held, ToolKind::Connector),
        ["connector/src-a", "connector/src-b", "source-discovery"]
    );
    // The names are the planner's: a gap formulating a solver finds both
    // tools it needs registered rather than queued to build.
    for (name, kind) in AcquisitionAction::FormulateSolver.tools() {
        let spec = held
            .get(&qip_agents::tools::ToolName::parse(name).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|| panic!("{name} unregistered"));
        assert_eq!(spec.kind(), *kind);
    }
    assert!(
        held.get(
            &qip_agents::tools::ToolName::parse("tick-replay").unwrap_or_else(|e| panic!("{e}"))
        )
        .is_none()
    );

    // The loop the root builds counts what it holds.
    let loop_ = ResearchLoop::new_for_node(
        ResearchConfig::default(),
        coverage(&[]),
        &simulated,
        &sources,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let round = {
        let mut loop_ = loop_;
        loop_
            .sweep(&platform(), start(), &set(&["src-a"]), &set(&["US"]))
            .unwrap_or_else(|e| panic!("{e}"))
    };
    assert_eq!(
        round.registries.tools,
        qip_deepbrain::research::tool_count(&held),
        "{:?}",
        round.registries
    );
}

// --- regret reaches the sweep (R12-AMBIENT-3071) ---------------------------

/// A platform that knows `AAA`, so a refused order and the twin's pricing of
/// it have an instrument to be about.
fn platform_knowing_aaa() -> Platform {
    use qip_financial::asset_class::{InstrumentType, Sector};
    use qip_financial::costs::LiquidityProfile;
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA".to_string()),
                "AAA",
                InstrumentType::CommonStock,
                LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .unwrap_or_else(|e| panic!("a valid object: {e}")),
        )
        .unwrap_or_else(|e| panic!("insertable: {e}"));
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("the platform assembles: {e}"))
}

/// A flat tape: `count` quiet daily bars ending at `start`, then a flat
/// `level` for `days` after it. The twin marks a declined path at the open of
/// a bar. `Platform::capture_submission` books a buy against the ask, and the
/// twin settles a trade against the ask as the long it is, so the gross for
/// a declined buy is `(exit - entry) * quantity` (see
/// `qip-kernel/tests/learning.rs`, where a *rise* after a declined buy is
/// the regret): a level far above the ~100 entry is what makes each declined
/// buy score as a regret. Until 2026-10-31 this comment and the level below
/// encoded the twin's inverted direction. The premise below asserts the
/// score rather than trusting this reading.
fn tape_stepping_to(level: f64, count: i64, days: i64) -> Vec<SensedRecord> {
    let mut records = Vec::new();
    for i in 0..count {
        let wiggle = if i % 2 == 0 { 0.3 } else { -0.3 };
        records.push(bar(
            "obj-AAA",
            start().saturating_sub(Duration::from_days(count - i)),
            100.0 + wiggle,
        ));
    }
    for day in 1..=days {
        records.push(bar(
            "obj-AAA",
            start().saturating_add(Duration::from_days(day)),
            level,
        ));
    }
    records
}

/// R12-AMBIENT-3071: counterfactual regret reaches the deep brain's sweep.
/// Three declines the twin prices as regrets at one gate (`MIN_REGRETS`) are
/// read by `ResearchLoop::sweep` straight off `Platform::declined_scores`,
/// priced, and routed as an Opportunity-class signal to the research-task
/// pathway naming that gate.
///
/// The failure this prevents: LEARN prices every veto and nothing reads the
/// result, so a gate that keeps refusing what would have earned is a number
/// on a counter and never a learning objective. The pure observation is
/// covered by `a_repeated_veto_gap_carries_the_earnings_its_gate_forwent`;
/// this proves the platform-to-sweep read and the routing, which that test
/// does not touch.
///
/// Mutation: delete `observations.extend(veto_observations(&declines)?)` in
/// `ResearchLoop::sweep_over` — no Opportunity-class signal is raised and the
/// last block fails.
#[test]
fn three_regretted_declines_at_one_gate_reach_the_sweep_as_an_opportunity_class_research_signal() {
    use qip_contracts::ambient::{Pathway, SignalClass};
    use qip_deepbrain::research::MIN_REGRETS;
    use qip_execution_engine::order::Side;

    let mut platform = platform_knowing_aaa();
    platform.observe(tape_stepping_to(300.0, 90, 5));
    for n in 0..MIN_REGRETS {
        let order = platform.order_from(
            ObjectId::from_string("obj-AAA".to_string()),
            Side::Buy,
            Decimal::from_int(1000),
            Decimal::from_int(100),
            &format!("prop-refused-{n}"),
            Vec::new(),
            start(),
        );
        assert!(
            platform.submit_order(order, start()).is_err(),
            "premise: an untraceable order is refused"
        );
    }
    assert_eq!(platform.declined_awaiting_score(), MIN_REGRETS);
    platform.run_cycle(start().saturating_add(Duration::from_days(3)));

    // Premise: LEARN priced all three and every one is a regret at one gate,
    // so the sweep has exactly the evidence the detector asks for.
    let scores = platform.declined_scores();
    assert_eq!(scores.len(), MIN_REGRETS, "{scores:?}");
    assert!(scores.iter().all(|s| s.regret), "{scores:?}");
    let gate = scores[0].gate.clone();
    assert!(scores.iter().all(|s| s.gate == gate), "{scores:?}");

    let mut loop_ = research(coverage(&[]));
    let round = loop_
        .sweep(
            &platform,
            start().saturating_add(Duration::from_days(3)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));

    let evidence = format!("declined_scores:gate:{gate}");
    let signal = round
        .signals
        .iter()
        .find(|s| s.class() == SignalClass::Opportunity && s.evidence_ids().contains(&evidence))
        .unwrap_or_else(|| {
            panic!(
                "no Opportunity-class signal names `{evidence}`: {:?}",
                round.signals
            )
        });
    let event = round
        .attention_events
        .iter()
        .find(|e| e.signal_id == signal.id())
        .unwrap_or_else(|| panic!("the signal was never routed: {:?}", round.attention_events));
    assert_eq!(
        event.pathway,
        Pathway::ResearchTask,
        "the regret gap is routed to the research-task pathway: {event:?}"
    );
}

// --- residual gaps are priced, and ranked by their deadline (R12-EXPAND-6048) ---

/// Fill one buy of `quantity` at 100 on a platform that knows `AAA`, and
/// hand the platform back with its venue's name and the notional it traded.
fn platform_with_a_fill_of(quantity: i64) -> (Platform, String, Decimal) {
    use qip_execution_engine::order::Side;
    let mut platform = platform_knowing_aaa();
    // The book trades below, so it first holds the two returns the shipped
    // tail limits need: three real cycles, each recording the book's own
    // equity (R12-RISK-4095, owner decision 33.286). A book with fewer is
    // refused as unmeasured, which is the control working, not what this
    // test is about.
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    platform.observe(tape_stepping_to(100.0, 90, 5));
    let order = platform.order_from(
        ObjectId::from_string("obj-AAA".to_string()),
        Side::Buy,
        Decimal::from_int(quantity),
        Decimal::from_int(100),
        "prop-filled",
        vec!["hyp-prop-filled".to_string()],
        start(),
    );
    platform
        .submit_order(order, start())
        .unwrap_or_else(|e| panic!("the order is accepted: {e}"));
    let notionals = qip_deepbrain::research::fill_notionals(&platform)
        .unwrap_or_else(|e| panic!("notionals: {e}"));
    let (venue, notional) = notionals
        .iter()
        .next()
        .map(|(v, n)| (v.clone(), *n))
        .unwrap_or_else(|| panic!("premise: the fill is on the outcome record"));
    (platform, venue, notional)
}

/// The sweep's residual gap for `venue`, from fills that each missed the twin
/// by `bps`, and its economic value on the router's basis-point scale.
fn residual_gap_value_bp(platform: &Platform, venue: &str, bps: f64) -> u32 {
    use qip_contracts::ambient::SignalClass;
    use qip_deepbrain::research::FillObservation;
    let fills: Vec<FillObservation> = (0..4)
        .map(|i| FillObservation {
            venue: venue.to_string(),
            object_id: "obj-AAA".to_string(),
            filled_at: start().saturating_add(Duration::from_mins(i)),
            trade_error_bps: Some(bps),
        })
        .collect();
    let mut loop_ = research(coverage(&[]));
    let round = loop_
        .sweep_over(
            platform,
            &fills,
            &[],
            start().saturating_add(Duration::from_days(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let evidence = format!("fill_scores:{venue}");
    round
        .signals
        .iter()
        .find(|s| s.class() == SignalClass::Risk && s.evidence_ids().contains(&evidence))
        .unwrap_or_else(|| panic!("no residual signal for `{venue}`: {:?}", round.signals))
        .economic_value_bp()
}

/// R12-EXPAND-6048: the notional the platform filled at a venue prices that
/// venue's residual gap. Two platforms miss the twin by the same 40 bps; the
/// one that filled three times the size states three times the economic value
/// to the router, and the figure is the mean miss times the notional traded.
///
/// The failure prevented: residual gaps carried no size, so slippage cost was
/// unmeasurable from the fill record and a venue missing on a rounding error's
/// worth ranked level with one missing on the book.
///
/// Mutation: in `sweep_over`, call `unexplained_residuals` (the unpriced
/// detector) instead of `unexplained_residuals_priced`; both gaps state zero
/// and the first assertion on the smaller fill's figure fails.
#[test]
fn a_residual_gap_is_priced_from_the_notional_the_platform_filled() {
    let (small, venue_small, notional_small) = platform_with_a_fill_of(50);
    let (large, venue_large, notional_large) = platform_with_a_fill_of(150);
    assert_eq!(venue_small, venue_large, "premise: one simulated venue");
    assert!(
        notional_large > notional_small && notional_small.is_positive(),
        "premise: {notional_large} against {notional_small}"
    );

    // 40 bps of the notional, in units, then in the scale's hundredths.
    let expected =
        |notional: Decimal| (40.0 * notional.to_f64() / 10_000.0 / 100.0 * 10_000.0).round() as u32;
    let small_bp = residual_gap_value_bp(&small, &venue_small, 40.0);
    let large_bp = residual_gap_value_bp(&large, &venue_large, 40.0);
    assert!(small_bp > 0, "the smaller fills' gap states no value");
    assert_eq!(small_bp, expected(notional_small));
    assert_eq!(large_bp, expected(notional_large));
    assert!(large_bp > small_bp);
}

/// R12-EXPAND-6048: the deadline the research loop holds at admission reaches
/// the desk's ranking. A gap admitted with its whole window ahead is queued at
/// the urgency floor, not at the zero the desk used to state for every gap.
///
/// Mutation: pass `0.0` for the urgency to `offer_by_deadline` in
/// `ResearchLoop::admit`; the queued item's urgency is zero and this fails.
#[test]
fn a_gap_admitted_by_the_research_loop_is_queued_at_the_urgency_its_deadline_gives_it() {
    use qip_deepbrain::research::URGENCY_FLOOR_BP;
    let (platform, venue, _) = platform_with_a_fill_of(50);
    let fills: Vec<qip_deepbrain::research::FillObservation> = (0..4)
        .map(|i| qip_deepbrain::research::FillObservation {
            venue: venue.clone(),
            object_id: "obj-AAA".to_string(),
            filled_at: start().saturating_add(Duration::from_mins(i)),
            trade_error_bps: Some(40.0),
        })
        .collect();
    let mut loop_ = research(coverage(&[]));
    let round = loop_
        .sweep_over(
            &platform,
            &fills,
            &[],
            start().saturating_add(Duration::from_days(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    // Two are queued, not one. The book was warmed with three real cycles
    // before it traded (R12-RISK-4095, owner decision 33.286), and the
    // system-health state the NOW brain wrote in them has expired by this
    // sweep a day later, which the loop rightly raises as a model gap of its
    // own; the round starts both. The premise names that second gap, so any
    // other admission still fails here.
    const WARM_UP_STATE_EXPIRED: &str = "from `now-brain/v1` expired with no newer state";
    const RESIDUAL_GAP: &str = "fills at `simulated-venue` miss the twin";
    assert_eq!(
        round.admissions.get("queued").copied().unwrap_or(0),
        2,
        "premise: the residual gap and the warm-up's expired state were queued: {:?}",
        round.admissions
    );
    let expired_state = loop_
        .desk()
        .queue()
        .ranked()
        .iter()
        .filter(|e| {
            matches!(
                e.state(),
                qip_expansion::curriculum::State::Queued
                    | qip_expansion::curriculum::State::Started
            )
        })
        .filter(|e| e.item().research_question.contains(WARM_UP_STATE_EXPIRED))
        .count();
    assert_eq!(
        expired_state, 1,
        "premise: the second queued gap is the warm-up's expired state"
    );
    let queued = loop_.desk().queue().ranked();
    let floor = f64::from(URGENCY_FLOOR_BP) / 10_000.0;
    // Read the admitted gaps' own urgency. Taking the maximum over the whole
    // queue, as this did before the warm-up, now reads the blocked memory
    // gaps, which the warm-up's dated world-model states put at 0.9, and
    // would let the mutation above survive.
    let residual = queued
        .iter()
        .filter(|e| e.item().research_question.contains(RESIDUAL_GAP))
        .count();
    assert_eq!(
        residual, 1,
        "premise: the residual gap is in the queue once"
    );
    let admitted: Vec<(String, f64)> = queued
        .iter()
        .filter(|e| {
            matches!(
                e.state(),
                qip_expansion::curriculum::State::Queued
                    | qip_expansion::curriculum::State::Started
            )
        })
        .map(|e| (e.item().research_question.clone(), e.score().urgency))
        .collect();
    assert_eq!(
        admitted.len(),
        2,
        "premise: both admitted gaps: {admitted:?}"
    );
    for (question, urgency) in &admitted {
        assert!(
            (urgency - floor).abs() < 1e-9,
            "`{question}` queued at urgency {urgency}, not the floor {floor}"
        );
    }
}

// --- the federation's questions reach the sweep (R12-AMBIENT-10093) ----------

/// A platform whose desk holds AAA, over bars the world models disagree on
/// materially, so its federation pass issues a request.
fn platform_holding_a_disputed_instrument() -> Platform {
    use qip_execution_engine::order::Side;
    use qip_financial::asset_class::{InstrumentType, Sector};
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    use qip_reasoning_engine::redteam::ReviewPolicy;
    use qip_risk::limits::{Limit, LimitKind};

    let object = ObjectId::from_string("obj-AAA");
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                object.clone(),
                "AAA",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .unwrap_or_else(|e| panic!("a valid object: {e}")),
        )
        .unwrap_or_else(|e| panic!("insertable: {e}"));
    let limits = LimitSet::new("research-test")
        .with(Limit::new(
            "max-position-weight",
            LimitKind::MaxPositionWeight { limit: 0.10 },
        ))
        .with(Limit::new(
            "max-leverage",
            LimitKind::MaxLeverage { limit: 2.0 },
        ));
    let config = PlatformConfig {
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits)
        .unwrap_or_else(|e| panic!("the platform assembles: {e}"));
    // The same series the kernel's federation tests feed: noise with one jump.
    let mut price = 100.0_f64;
    let records: Vec<SensedRecord> = (0..120usize)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == 80 { 0.09 } else { 0.0 };
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((120 - i) as i64));
            bar("obj-AAA", at, price)
        })
        .collect();
    platform.observe(records);
    let order = platform.order_from(
        object,
        Side::Buy,
        Decimal::from_int(100),
        Decimal::from_int(100),
        "prop-book",
        vec!["hyp-book".to_string()],
        start(),
    );
    platform
        .submit_order(order, start())
        .unwrap_or_else(|e| panic!("the paper venue takes the order: {e}"));
    platform
}

/// The failure this guards: the federation priced a disagreement over capital
/// at stake and the request went nowhere, because nothing in the deep brain
/// read it — so the question sat on the review and no sweep ever ranked it.
/// Mutation: drop the `admit_federation_requests` call in `sweep_over` — no
/// request launches and the `info_launched` assertion fails.
#[test]
fn a_federation_request_on_a_held_instrument_is_launched_by_the_sweep_and_one_with_no_licensed_source_is_not()
 {
    let mut platform = platform_holding_a_disputed_instrument();
    assert!(
        platform.positions_at_cost().contains_key("obj-AAA"),
        "premise: the desk holds AAA"
    );
    let _ = platform.run_cycle(start());
    let requests = platform.federation_information_requests().to_vec();
    assert_eq!(requests.len(), 1, "premise: the pass issued a request");
    let sources = &requests[0].0.allowed_sources;
    assert!(!sources.is_empty(), "premise: it names a source");

    let mut unlicensed = research(coverage(&[]));
    let round = unlicensed
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        unlicensed
            .info_requests()
            .all(|r| !r.id().starts_with("fed-")),
        "no source is licensed, so nothing is asked: {round:?}"
    );

    let licensed: BTreeSet<String> = sources.iter().cloned().collect();
    let mut licensed_loop = research(coverage(&[]));
    let round = licensed_loop
        .sweep(&platform, start(), &licensed, &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    let federation: Vec<_> = licensed_loop
        .info_requests()
        .filter(|r| r.id().starts_with("fed-"))
        .collect();
    assert_eq!(federation.len(), 1, "{round:?}");
    assert!(round.info_launched >= 1, "{round:?}");
}

/// R12-AMBIENT-3113, ADR 0158 decisions 7-8: the sweep weights a belief
/// class's residual by that class's own exposure, so a class whose hit rate is
/// poor but which holds no instrument of its own proposes no specialist, and
/// one that does hold a position on an open thesis of its own does. Before
/// this every class was weighted by the whole book's equity, so both proposed.
///
/// The book is a real cycle's: a position in `obj-AAA` under an open
/// `price_move` thesis. `momentum` has twelve resolved misses and no position.
/// Mutation: put `platform.equity().abs()` back as every class's exposure in
/// `ResearchLoop::sweep_over` — `momentum` proposes too and the count of two
/// fails the assertion of one.
#[test]
fn a_class_with_no_attributed_exposure_proposes_no_specialist() {
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::costs::LiquidityProfile;
    use qip_financial::object::FinancialObject;
    use qip_financial::quality::Provenance;
    use qip_learning_engine::evaluation::{Outcome, ThesisClaim};
    use qip_reasoning_engine::redteam::ReviewPolicy;

    let config = PlatformConfig {
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA".to_string()),
                "AAA",
                InstrumentType::CommonStock,
                LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .geography("US")
            .sector(qip_financial::asset_class::Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .unwrap_or_else(|e| panic!("{e}")),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::new("research-test").with(
            qip_risk::limits::Limit::new(
                "max-leverage",
                qip_risk::limits::LimitKind::MaxLeverage { limit: 2.0 },
            )
            .with_rationale("gross exposure is capped at 2x equity"),
        ),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // A quiet tape that drops nine percent on its last bar, as the kernel's
    // valuation-seam suite feeds: the cycle approves a long and sizes it.
    let mut price = 100.0_f64;
    let records: Vec<SensedRecord> = (0..120usize)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let drop = if i == 119 { -0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + drop;
            let at = start().saturating_sub(Duration::from_days((120 - i) as i64));
            let mut record = bar("obj-AAA", at, price);
            if let SensedRecord::Bar(b) = &mut record {
                b.open = Decimal::from_f64(open).unwrap_or_else(|| panic!("a price"));
            }
            record
        })
        .collect();
    platform.observe(records);
    platform.run_cycle(start());
    assert!(
        platform.positions_at_cost().contains_key("obj-AAA"),
        "premise: the cycle opened a position in obj-AAA"
    );
    let own = platform.class_exposure();
    assert_eq!(
        own.by_class.len(),
        1,
        "premise: exactly one class holds an open thesis on the book: {own:?}"
    );
    let held_class = own.by_class.keys().next().cloned().unwrap_or_default();
    assert!(
        own.by_class[&held_class] > Decimal::from_int(1_000),
        "premise: the held class's exposure clears the specialist threshold: {own:?}"
    );

    // Twelve resolved, wrong theses per class: a hit rate of zero for the
    // class that holds the book and for one that holds nothing.
    let long_ago = start().saturating_sub(Duration::from_days(30));
    let resolved = start().saturating_sub(Duration::from_days(20));
    let mut claims = Vec::new();
    let mut outcomes = Vec::new();
    for class in [held_class.as_str(), "momentum"] {
        for n in 0..12 {
            let id = format!("hist-{class}-{n}");
            claims.push(ThesisClaim {
                hypothesis_id: id.clone(),
                class: class.to_string(),
                subject: "obj-ZZZ".to_string(),
                formed_at: long_ago,
                resolves_at: resolved,
                direction: 1.0,
                expected_move_bps: 100.0,
                confidence: 0.8,
                falsifiers: Vec::new(),
                contributors: Vec::new(),
            });
            outcomes.push(Outcome {
                hypothesis_id: id,
                observed_at: resolved,
                realised_move_bps: -100.0,
                realised_pnl: -1.0,
                falsifiers_triggered: Vec::new(),
                mechanism_confirmed: Some(false),
            });
        }
    }
    platform
        .learn_from(&claims, &outcomes, start())
        .unwrap_or_else(|e| panic!("{e}"));
    let calibration = platform
        .calibration()
        .unwrap_or_else(|| panic!("premise: the platform holds a calibration"));
    assert!(
        calibration.evaluated >= 20,
        "premise: enough evaluations for the sweep to read: {}",
        calibration.evaluated
    );
    for class in [held_class.as_str(), "momentum"] {
        assert!(
            calibration
                .hit_rate_by_class
                .get(class)
                .is_some_and(|rate| *rate < 0.5),
            "premise: {class} has a hit rate under the floor: {:?}",
            calibration.hit_rate_by_class
        );
    }

    let mut loop_ = research(BTreeMap::new());
    let round = loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        round.specialists_proposed, 1,
        "only the class with money on its own thesis proposes a specialist: {round:?}"
    );
}

/// R12-AMBIENT-3104, blueprint §9.10: a decision DECIDE sized while it was no
/// surer of it than a coin becomes an information request the sweep ranks,
/// at the cheapest observation that discriminates — a re-sweep of the
/// subject's next price, the series its claim resolves against. Before this
/// DECIDE emitted nothing a research intake could read: VOI was priced for
/// research gaps and the federation's questions, never for the platform's own
/// uncertain decisions.
///
/// Mutations: drop the `admit_decision_uncertainties` call in `sweep_over` —
/// no `dec-` request exists; stop assigning `decision_uncertainties` in
/// `stage_decide` — the premise that the cycle handed one over fails.
#[test]
fn an_uncertain_sized_decision_becomes_an_information_request_at_the_cheapest_observation() {
    let mut platform = platform_holding_a_disputed_instrument();
    let report = platform.run_cycle(start());
    let decisions = platform.decision_uncertainties().to_vec();
    assert!(
        !decisions.is_empty(),
        "premise: the cycle sized a decision it was unsure of:\n{}",
        report.summarise()
    );
    let decision = &decisions[0];
    assert!(
        decision.uncertainty >= qip_kernel::platform::DECISION_UNCERTAINTY_FLOOR,
        "premise: only uncertain decisions are handed over: {decision:?}"
    );
    assert!(decision.value_at_stake.is_positive(), "{decision:?}");

    let mut research = research(coverage(&[]));
    let round = research
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(round.decisions_asked >= 1, "{round:?}");
    let id = format!("dec-{}", decision.hypothesis_id);
    let request = research
        .info_requests()
        .find(|r| r.id() == id)
        .unwrap_or_else(|| panic!("no request for the uncertain decision: {round:?}"));
    // The cheapest discriminating observation, the re-sweep, was chosen
    // over the declared acquisition, and the sweep's budget bought it.
    let resweep = qip_deepbrain::research::RESWEEP_COST_BP;
    assert_eq!(request.criteria().acquisition_cost_bp, resweep);
    assert_eq!(
        request.status(),
        qip_contracts::ambient::AcquisitionStatus::InProgress,
        "{round:?}"
    );
    // The uncertainty it reduces is the decision's own, as left after the
    // one purchase (`InfoRequest::record_acquisition` keeps `1 - cost` of it).
    let at_creation = (decision.uncertainty * 10_000.0).round() as u64;
    let after_purchase = at_creation * u64::from(10_000 - resweep) / 10_000;
    assert_eq!(
        u64::from(request.criteria().uncertainty_reduction_bp),
        after_purchase
    );
    assert!(
        round
            .scouted
            .iter()
            .any(|scout| scout.request_id == id && scout.entities == vec![decision.subject.clone()]),
        "the launched request names the decision's subject: {round:?}"
    );
}

/// A platform whose NOW stage tracks AAA and BBB, fed thirty calm days, so
/// the next pass that reads a jump moves a belief and journals the
/// partition's `WorldModelState` (ADR 0227's tests).
fn now_platform() -> Platform {
    // A universe the NOW stage tracks, thirty calm days, then one jump: the
    // pass that reads the jump moves a belief and journals its partition.
    let day = |n: i64| start().saturating_add(Duration::from_days(n));
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                qip_financial::object::FinancialObject::builder(
                    ObjectId::from_string(symbol.to_string()),
                    symbol,
                    qip_financial::asset_class::InstrumentType::CommonStock,
                    qip_financial::costs::LiquidityProfile::listed(
                        Decimal::from_int(5_000_000),
                        3.0,
                    ),
                )
                .venue("XNYS")
                .geography("US")
                .sector(qip_financial::asset_class::Sector::InformationTechnology)
                .price(Decimal::from_int(100))
                .provenance(qip_financial::quality::Provenance::synthetic(
                    "test",
                    start(),
                ))
                .build(start())
                .unwrap_or_else(|e| panic!("{e}")),
            )
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let calm: Vec<SensedRecord> = ["AAA", "BBB"]
        .iter()
        .flat_map(|symbol| {
            (0..30_i64)
                .map(move |i| bar(symbol, day(i - 30), if i % 2 == 0 { 100.2 } else { 99.8 }))
        })
        .collect();
    platform.observe(calm);
    platform
}

/// ADR 0227, R12-CONTRACT-7075: the deep brain's sweep reads the
/// `WorldModelState` the NOW stage journals for each partition it moved,
/// and a partition whose state passes its expiry with no newer one raises a
/// model-drift gap, once. The state moves no size and chooses no action.
///
/// The failure this prevents: the NOW stage journaled a state per moved
/// partition on `world_model.updated` and nothing read it, so a partition
/// whose model had stopped being refreshed looked, to the curriculum, like
/// one still described. Mutation: return no partitions from
/// `ResearchLoop::expired_world_states` (drop the read) — no gap names the
/// partition and the second assertion fails.
#[test]
fn a_partition_whose_world_state_expired_queues_a_model_drift_gap() {
    use qip_contracts::world_model::WorldModelState;
    use qip_kernel::now_stage::NowReview;
    let day = |n: i64| start().saturating_add(Duration::from_days(n));
    let mut platform = now_platform();
    platform.run_cycle(start());
    platform.observe(vec![bar("AAA", start(), 130.0), bar("BBB", start(), 100.1)]);
    platform.run_cycle(day(1));
    let reviews: Vec<(u64, NowReview)> = qip_kernel::now_stage::reviews(platform.event_log());
    let states: Vec<WorldModelState> = reviews
        .iter()
        .flat_map(|(_, review)| review.world_states.clone())
        .map(|fields| WorldModelState::new(fields).unwrap_or_else(|e| panic!("{e}")))
        .collect();
    assert!(
        !states.is_empty(),
        "premise: the NOW stage journaled a world-model state: {:?}",
        reviews
            .iter()
            .map(|(_, r)| (r.cycle, r.deltas.len(), r.refused.clone()))
            .collect::<Vec<_>>()
    );
    let latest_expiry = states
        .iter()
        .map(|s| s.expires_at)
        .max()
        .unwrap_or_else(|| panic!("a state"));
    let scope = states[0].scope.clone();
    let evidence = format!("world_state:{scope}");
    let names_partition = |round: &qip_deepbrain::research::ResearchRound| {
        round
            .signals
            .iter()
            .filter(|s| s.evidence_ids().iter().any(|e| e == &evidence))
            .count()
    };

    let mut loop_ = research(coverage(&[]));
    // Before expiry, nothing.
    let before = loop_
        .sweep(
            &platform,
            start().saturating_add(Duration::from_days(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names_partition(&before), 0, "a live state raised a gap");
    // Past it, one gap names the partition, and only once.
    let after = latest_expiry.saturating_add(Duration::from_secs(1));
    let expired = loop_
        .sweep(&platform, after, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        names_partition(&expired),
        1,
        "an expired world-model state raised no model-drift gap: {:?}",
        expired
            .signals
            .iter()
            .map(|s| s.evidence_ids().to_vec())
            .collect::<Vec<_>>()
    );
    let again = loop_
        .sweep(
            &platform,
            after.saturating_add(Duration::from_secs(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names_partition(&again), 0, "an expiry was reported twice");
}

/// ADR 0227: a partition that receives a newer `WorldModelState` before the
/// old one expires raises no gap at the old expiry. The successor replaces
/// it, and the gap waits for the successor's own expiry. Sweeps run between
/// cycles, so each one reads only the reviews written since the last.
///
/// The failure this prevents: an expiry gap raised for a partition whose
/// model had in fact been refreshed, which queues a re-estimation nobody
/// needed. Mutation: never replace a held state in
/// `ResearchLoop::expired_world_states` (`Some(_) => continue`). The old
/// state expires as if it had no successor, and the first assertion after
/// the second cycle fails.
#[test]
fn a_newer_world_state_clears_the_expiry_of_the_one_it_replaced() {
    use qip_kernel::now_stage::NowReview;
    let day = |n: i64| start().saturating_add(Duration::from_days(n));
    let mut platform = now_platform();
    platform.run_cycle(start());
    platform.observe(vec![bar("AAA", start(), 130.0), bar("BBB", start(), 100.1)]);
    platform.run_cycle(day(1));
    let states = |platform: &Platform| -> Vec<qip_contracts::world_model::WorldModelStateFields> {
        qip_kernel::now_stage::reviews(platform.event_log())
            .into_iter()
            .flat_map(|(_, review): (u64, NowReview)| review.world_states)
            .collect()
    };
    let first = states(&platform);
    assert!(
        !first.is_empty(),
        "premise: the first jump journaled a state"
    );
    let scope = first[0].scope.clone();
    let first_expiry = first
        .iter()
        .filter(|s| s.scope == scope)
        .map(|s| s.expires_at)
        .max()
        .unwrap_or_else(|| panic!("a state"));
    let evidence = format!("world_state:{scope}");
    let names = |round: &qip_deepbrain::research::ResearchRound| {
        round
            .signals
            .iter()
            .filter(|s| s.evidence_ids().iter().any(|e| e == &evidence))
            .count()
    };
    let mut loop_ = research(coverage(&[]));
    let read = loop_
        .sweep(&platform, day(1), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names(&read), 0, "premise: a live state raises nothing");

    // A second jump refreshes the partition before the first state expires.
    let second_at = day(2);
    assert!(
        second_at < first_expiry,
        "premise: the refresh lands before the first expiry"
    );
    platform.observe(vec![bar("AAA", day(1), 170.0), bar("BBB", day(1), 100.2)]);
    platform.run_cycle(second_at);
    let refreshed = states(&platform)
        .into_iter()
        .filter(|s| s.scope == scope)
        .map(|s| s.expires_at)
        .max()
        .unwrap_or_else(|| panic!("a state"));
    assert!(
        refreshed > first_expiry,
        "premise: the partition got a successor: {refreshed} vs {first_expiry}"
    );
    let between = loop_
        .sweep(
            &platform,
            first_expiry.saturating_add(Duration::from_secs(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        names(&between),
        0,
        "a refreshed partition was gapped at its old state's expiry"
    );
    let after = loop_
        .sweep(
            &platform,
            refreshed.saturating_add(Duration::from_secs(1)),
            &set(&[]),
            &set(&["US"]),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(names(&after), 1, "the successor's own expiry raised no gap");
}

/// ADR 0346 (R12-EXPAND-6067): a persistent belief discrepancy queues
/// exactly one item naming its origin. The federation forecast `rates` up
/// three cycles running and the market resolved each against it; the third
/// sweep raises one specialist item whose evidence names the detector and
/// every resolved proposition, and a fourth sweep against it raises nothing
/// more. A subject the federation called right (`fx`) and one where it took
/// no side (`vol`, at one half) raise nothing, so the item is about the
/// belief and not about a resolution existing. No belief price level is
/// read: the watch sees only the arbitrated probability and the outcome.
///
/// Mutation: feed the tracker every resolved subject rather than those
/// resolved against the federation.
#[test]
fn a_persistent_belief_discrepancy_queues_exactly_one_item_naming_its_origin() {
    use qip_deepbrain::research::{BeliefWatch, PERSIST_SWEEPS};
    use qip_expansion::gap::raise;
    use qip_kernel::federation_stage::Resolution;

    let resolved = |proposition: String, ensemble: f64, outcome: bool| Resolution {
        proposition,
        outcome,
        closed: Vec::new(),
        forecasts: Default::default(),
        ensemble: Some(ensemble),
    };
    let cycle = |n: u64| {
        vec![
            resolved(format!("macro:rates:move-persists@{n}"), 0.8, false),
            resolved(format!("macro:fx:move-persists@{n}"), 0.7, true),
            resolved(format!("macro:vol:move-persists@{n}"), 0.5, false),
        ]
    };
    let mut watch = BeliefWatch::new().unwrap();
    let mut log: Vec<Vec<Resolution>> = Vec::new();
    let mut raised = Vec::new();
    for n in 1..=u64::from(PERSIST_SWEEPS) + 1 {
        log.push(cycle(n));
        let read: Vec<&[Resolution]> = log.iter().map(Vec::as_slice).collect();
        let out = watch.feed(&read);
        if n < u64::from(PERSIST_SWEEPS) {
            assert!(
                out.is_empty(),
                "raised before persisting: sweep {n}: {out:?}"
            );
        }
        raised.push(out);
    }
    let items: Vec<_> = raised.into_iter().flatten().collect();
    assert_eq!(items.len(), 1, "{items:#?}");
    let item = &items[0];
    assert_eq!(
        item.evidence,
        [
            "belief-discrepancy",
            "detector:persistent_discrepancy",
            "persistent:macro:rates:move-persists",
            "resolved:macro:rates:move-persists@1",
            "resolved:macro:rates:move-persists@2",
            "resolved:macro:rates:move-persists@3",
        ]
        .map(String::from)
    );
    assert!(
        item.observation.contains("`macro:rates:move-persists`"),
        "{}",
        item.observation
    );
    // It is a research item the desk can queue: one class, a specialist's.
    let gap = raise(item.clone()).unwrap();
    assert_eq!(gap.signal.evidence, item.evidence);
    assert_eq!(watch.tracked(), 1, "only the discrepant subject is tracked");
}

/// ADR 0346: inside one review the latest resolution of a subject is the
/// one of the latest cycle, not the last listed. A review lists resolutions
/// in proposition order, so `@10` comes before `@9`; the federation called
/// `@10` wrong and `@9` right, so the run stands at one after that review,
/// and two more reviews against it make three. And a watch counts reviews
/// read, not cycle numbers: a log whose cycles restart from one (a
/// restarted platform over the same journal) is still read past.
///
/// Mutation: drop the sort in `BeliefWatch::feed`; `@9` then resets the
/// run after `@10` and nothing raises. The restart half has no mutation to
/// run: `BeliefWatch::feed` takes no cycle number, so no cursor can be
/// written on one; the assertion keeps it that way.
#[test]
fn the_latest_cycle_decides_a_belief_discrepancy_and_a_restart_does_not_blind_the_watch() {
    use qip_deepbrain::research::{BeliefWatch, PERSIST_SWEEPS};
    use qip_kernel::federation_stage::Resolution;

    let resolved = |proposition: &str, ensemble: f64, outcome: bool| Resolution {
        proposition: proposition.to_string(),
        outcome,
        closed: Vec::new(),
        forecasts: Default::default(),
        ensemble: Some(ensemble),
    };
    let listed = vec![
        resolved("macro:rates:move-persists@10", 0.8, false),
        resolved("macro:rates:move-persists@9", 0.8, true),
    ];
    assert!(
        listed[0].proposition < listed[1].proposition,
        "premise: proposition order puts @10 first"
    );
    assert_eq!(PERSIST_SWEEPS, 3, "premise: the run below is three long");
    let reviews = [
        listed,
        vec![resolved("macro:rates:move-persists@11", 0.8, false)],
        vec![resolved("macro:rates:move-persists@12", 0.8, false)],
    ];
    let mut watch = BeliefWatch::new().unwrap();
    let mut raised = Vec::new();
    for read in 1..=reviews.len() {
        let slices: Vec<&[Resolution]> = reviews[..read].iter().map(Vec::as_slice).collect();
        raised.extend(watch.feed(&slices));
    }
    assert_eq!(raised.len(), 1, "{raised:#?}");
    assert_eq!(
        raised[0].evidence[3..],
        [
            "resolved:macro:rates:move-persists@10",
            "resolved:macro:rates:move-persists@11",
            "resolved:macro:rates:move-persists@12",
        ]
        .map(String::from)
    );

    // Cycles 7, 8, then a restart numbering from 1 again: three reviews,
    // each against the federation, persist.
    let mut watch = BeliefWatch::new().unwrap();
    let reviews: Vec<Vec<Resolution>> = [7, 8, 1]
        .iter()
        .map(|n| {
            vec![resolved(
                &format!("macro:rates:move-persists@{n}"),
                0.8,
                false,
            )]
        })
        .collect();
    assert_eq!(reviews.len(), PERSIST_SWEEPS as usize, "premise");
    let mut raised = 0;
    for read in 1..=reviews.len() {
        let slices: Vec<&[Resolution]> = reviews[..read].iter().map(Vec::as_slice).collect();
        raised += watch.feed(&slices).len();
    }
    assert_eq!(raised, 1, "the review after the restart was skipped");
}

/// R12-EXPAND-6067, the owner's ruling read exactly: persistence is
/// counted in consecutive **resolutions**, not in sweeps. Two failures the
/// sweep count had, each proven here:
///
/// - Three resolutions against the federation read in one sweep (the deep
///   brain fell behind the log) are three, and raise one item at once; the
///   sweep count read them as one and needed two more sweeps.
/// - A subject the federation resolves less often than the deep brain
///   sweeps still persists: sweeps that resolve nothing about it leave the
///   run standing. The sweep count dropped it on the first empty sweep, so
///   such a subject never raised at all.
///
/// And a resolution on the federation's side ends the run: after it, two
/// more against are two, not five.
///
/// Mutations: end the run on a sweep with no resolution of the subject
/// (retain only subjects resolved this sweep) and the second half fails;
/// count once per sweep (feed each subject to its tracker once per `feed`)
/// and the first half fails.
#[test]
fn persistence_is_counted_in_resolutions_not_in_sweeps() {
    use qip_deepbrain::research::{BeliefWatch, PERSIST_SWEEPS};
    use qip_kernel::federation_stage::Resolution;

    let resolved = |cycle: u64, outcome: bool| Resolution {
        proposition: format!("macro:rates:move-persists@{cycle}"),
        outcome,
        closed: Vec::new(),
        forecasts: Default::default(),
        ensemble: Some(0.8),
    };
    assert_eq!(PERSIST_SWEEPS, 3, "premise: the runs below are three long");

    // One sweep reading three reviews, each resolving against.
    let mut watch = BeliefWatch::new().unwrap();
    let three: Vec<Vec<Resolution>> = (1..=3).map(|n| vec![resolved(n, false)]).collect();
    let slices: Vec<&[Resolution]> = three.iter().map(Vec::as_slice).collect();
    let out = watch.feed(&slices);
    assert_eq!(out.len(), 1, "three resolutions in one sweep: {out:#?}");
    assert!(
        out[0].observation.ends_with("on 3 consecutive resolutions"),
        "{}",
        out[0].observation
    );

    // A subject resolved every other sweep: reviews that resolve nothing
    // about it in between.
    let mut watch = BeliefWatch::new().unwrap();
    let sparse: Vec<Vec<Resolution>> = vec![
        vec![resolved(1, false)],
        Vec::new(),
        vec![resolved(3, false)],
        Vec::new(),
        vec![resolved(5, false)],
    ];
    let mut raised = Vec::new();
    for read in 1..=sparse.len() {
        let slices: Vec<&[Resolution]> = sparse[..read].iter().map(Vec::as_slice).collect();
        let out = watch.feed(&slices);
        assert!(
            read == sparse.len() || out.is_empty(),
            "raised early at sweep {read}"
        );
        raised.extend(out);
    }
    assert_eq!(raised.len(), 1, "the sparse subject persisted: {raised:#?}");
    assert_eq!(watch.tracked(), 1);

    // A resolution the federation's way ends the run.
    let mut watch = BeliefWatch::new().unwrap();
    let broken: Vec<Vec<Resolution>> = vec![
        vec![resolved(1, false)],
        vec![resolved(2, false)],
        vec![resolved(3, true)],
        vec![resolved(4, false)],
        vec![resolved(5, false)],
    ];
    let slices: Vec<&[Resolution]> = broken.iter().map(Vec::as_slice).collect();
    assert!(
        watch.feed(&slices).is_empty(),
        "a run the federation broke was carried over"
    );
    assert_eq!(watch.tracked(), 1, "the new run of two stands");
}

/// Sixty quiet days of one product listed twice, the second listing a
/// basis point or so from the first, from `start()` onward.
fn two_listings() -> Vec<SensedRecord> {
    let noise = [0.0, 0.001, 0.002, 0.0015, 0.0005];
    let mut records = Vec::new();
    for day in 0..60i64 {
        let at = start().saturating_add(Duration::from_days(day));
        let a = 100.0 + (day % 3) as f64 * 0.2;
        records.push(bar("AAA", at, a));
        records.push(bar("AAA.EU", at, a * (1.0 - noise[(day % 5) as usize])));
    }
    records
}

/// One more day of both listings, the second `discount` below the first.
fn listing_day(day: i64, discount: f64) -> (Vec<SensedRecord>, Timestamp) {
    let at = start().saturating_add(Duration::from_days(day));
    let a = 100.0 + (day % 3) as f64 * 0.2;
    (
        vec![bar("AAA", at, a), bar("AAA.EU", at, a * (1.0 - discount))],
        at,
    )
}

fn sentinel_research(on: bool) -> ResearchLoop {
    let config = ResearchConfig {
        opportunity_sentinel: on,
        ..ResearchConfig::default()
    };
    ResearchLoop::new(config, BTreeMap::new())
        .and_then(|l| {
            l.with_precursors(qip_opportunity_engine::PrecursorConfig {
                regional_pairs: BTreeSet::from([("AAA".to_string(), "AAA.EU".to_string())]),
                ..qip_opportunity_engine::PrecursorConfig::default()
            })
        })
        .unwrap_or_else(|e| panic!("the research loop assembles: {e}"))
}

/// Sweep once per new day, each day's discount from `discounts`.
fn sweep_listings(
    loop_: &mut ResearchLoop,
    discounts: &[f64],
) -> Vec<qip_deepbrain::research::ResearchRound> {
    let mut platform = platform();
    platform.observe(two_listings());
    assert_eq!(platform.price_history().len(), 2, "premise: two listings");
    discounts
        .iter()
        .enumerate()
        .map(|(k, discount)| {
            let (records, at) = listing_day(60 + k as i64, *discount);
            platform.observe(records);
            loop_
                .sweep(&platform, at, &set(&[]), &set(&["US"]))
                .unwrap_or_else(|e| panic!("{e}"))
        })
        .collect()
}

fn precursor_events(round: &qip_deepbrain::research::ResearchRound) -> Vec<String> {
    round
        .signals
        .iter()
        .filter(|s| s.subject().starts_with("precursor:"))
        .filter(|s| round.attention_events.iter().any(|e| e.signal_id == s.id()))
        .map(|s| s.subject().to_string())
        .collect()
}

/// R12-AMBIENT-3069: a price gap between two listings of one product,
/// widening across three sweeps while still inside the band an anomaly
/// would need, reaches the attention router as one research-task
/// opportunity signal on the third — before any detector fires — and with
/// the sentinel switched off the same tape routes nothing of the kind.
///
/// The failure this prevents: a dislocation noticed only once it is one,
/// after it has cost money. Mutation: drop the `precursors_now` routing
/// loop in `sweep_over` — the routed-signal assertion fails; read the
/// switch as always on — the disabled half fails.
#[test]
fn a_widening_regional_gap_routes_one_precursor_before_any_anomaly_and_none_when_the_sentinel_is_off()
 {
    let widening = [0.0021, 0.0024, 0.0027];
    let mut on = sentinel_research(true);
    let rounds = sweep_listings(&mut on, &widening);
    for round in &rounds {
        assert!(
            round
                .signals
                .iter()
                .all(|s| !s.subject().contains("AAA") || s.subject().starts_with("precursor:")),
            "premise: no detector flagged either listing: {:?}",
            round.signals
        );
    }
    assert!(rounds[0].precursors.is_empty() && rounds[1].precursors.is_empty());
    assert_eq!(rounds[2].precursors.len(), 1, "{:?}", rounds[2].precursors);
    let found = &rounds[2].precursors[0];
    assert_eq!(
        found.family,
        qip_opportunity_engine::PrecursorFamily::CrossRegion
    );
    assert!(
        found.scores.iter().all(|s| *s < found.threshold),
        "a precursor is below the threshold: {found:?}"
    );
    assert_eq!(
        precursor_events(&rounds[2]),
        vec!["precursor:cross_region:AAA|AAA.EU".to_string()],
        "the precursor reaches the attention router"
    );
    let signal = rounds[2]
        .signals
        .iter()
        .find(|s| s.subject().starts_with("precursor:"))
        .unwrap_or_else(|| panic!("a precursor signal"));
    assert_eq!(
        signal.class(),
        qip_contracts::ambient::SignalClass::Opportunity
    );
    assert_eq!(
        signal.wake_targets(),
        &[qip_contracts::ambient::Pathway::ResearchTask]
    );

    let mut off = sentinel_research(false);
    let quiet = sweep_listings(&mut off, &widening);
    assert!(
        quiet
            .iter()
            .all(|r| r.precursors.is_empty() && precursor_events(r).is_empty()),
        "a disabled sentinel raises nothing: {:?}",
        quiet.iter().map(|r| &r.precursors).collect::<Vec<_>>()
    );
}

/// R12-AMBIENT-3069: the multi-leg family is driven through the sweep, not
/// only the scorer. A two-leg structure (long one listing, short the other)
/// whose weighted log spread widens across three sweeps below its threshold
/// reaches the attention router as one multi-leg precursor on the third;
/// with the sentinel off the same tape routes none.
///
/// The failure this prevents: four of five families proven only at the
/// scoring seam, so a break in the sweep's wiring of the leg sets would pass.
/// Mutation: drop the leg-set loop in the scorer (precursor.rs) - no multi-leg
/// precursor appears and the first assertion fails.
#[test]
fn a_widening_leg_spread_routes_one_multi_leg_precursor_and_none_when_the_sentinel_is_off() {
    let widening = [0.0021, 0.0024, 0.0027];
    let build = |on: bool| {
        let config = ResearchConfig {
            opportunity_sentinel: on,
            ..ResearchConfig::default()
        };
        ResearchLoop::new(config, BTreeMap::new())
            .and_then(|l| {
                l.with_precursors(qip_opportunity_engine::PrecursorConfig {
                    leg_sets: vec![qip_opportunity_engine::LegSet {
                        name: "AAA-spread".to_string(),
                        legs: vec![("AAA".to_string(), 1.0), ("AAA.EU".to_string(), -1.0)],
                    }],
                    ..qip_opportunity_engine::PrecursorConfig::default()
                })
            })
            .unwrap_or_else(|e| panic!("the research loop assembles: {e}"))
    };
    let multi_leg = |round: &qip_deepbrain::research::ResearchRound| {
        round
            .precursors
            .iter()
            .filter(|p| p.family == qip_opportunity_engine::PrecursorFamily::MultiLeg)
            .count()
    };

    let mut on = build(true);
    let rounds = sweep_listings(&mut on, &widening);
    assert_eq!(rounds.len(), 3, "premise: three sweeps");
    assert_eq!(multi_leg(&rounds[0]) + multi_leg(&rounds[1]), 0);
    assert_eq!(multi_leg(&rounds[2]), 1, "{:?}", rounds[2].precursors);
    assert!(
        precursor_events(&rounds[2]).contains(&"precursor:multi_leg:AAA-spread".to_string()),
        "the multi-leg precursor reaches the attention router: {:?}",
        precursor_events(&rounds[2])
    );

    let mut off = build(false);
    let quiet = sweep_listings(&mut off, &widening);
    assert!(
        quiet
            .iter()
            .all(|r| r.precursors.is_empty() && precursor_events(r).is_empty()),
        "a disabled sentinel raises nothing"
    );
}

/// The other half of the bar: a gap that holds still is no precursor, and
/// one that jumps past the threshold is the anomaly path's and not a
/// precursor. Mutation: drop the `reading.score >= reading.threshold` arm
/// in `PrecursorScanner::observe` — the jump raises one.
#[test]
fn a_steady_regional_gap_raises_no_precursor_and_one_already_past_its_threshold_is_not_one() {
    let mut steady = sentinel_research(true);
    let flat = sweep_listings(&mut steady, &[0.0024, 0.0024, 0.0024]);
    assert!(
        flat.iter().all(|r| r.precursors.is_empty()),
        "{:?}",
        flat.iter().map(|r| &r.precursors).collect::<Vec<_>>()
    );

    let mut jumping = sentinel_research(true);
    let jumped = sweep_listings(&mut jumping, &[0.0021, 0.0024, 0.02]);
    assert!(
        jumped.iter().all(|r| r.precursors.is_empty()),
        "{:?}",
        jumped.iter().map(|r| &r.precursors).collect::<Vec<_>>()
    );
}

/// The switch reads `on` and `off` and refuses anything else, so a typo
/// cannot quietly turn the sentinel off.
#[test]
fn the_opportunity_sentinel_switch_reads_on_and_off_and_refuses_anything_else() {
    let read = |value: &'static str| {
        ResearchConfig::from_lookup(&move |name: &str| {
            (name == qip_deepbrain::research::OPPORTUNITY_SENTINEL_VARIABLE)
                .then(|| value.to_string())
        })
    };
    let unset = ResearchConfig::from_lookup(&|_: &str| None).unwrap_or_else(|e| panic!("{e}"));
    assert!(unset.opportunity_sentinel, "on by default");
    assert!(
        !read("off")
            .unwrap_or_else(|e| panic!("{e}"))
            .opportunity_sentinel
    );
    assert!(
        read("on")
            .unwrap_or_else(|e| panic!("{e}"))
            .opportunity_sentinel
    );
    assert!(read("of").is_err(), "a typo is refused");
}

/// R12-AMBIENT-10175: a signal's stated urgency is read, not discarded. A NOW
/// surprise states its urgency as its severity (`now::surprise_signals`); the
/// specialist it wakes is queued at that urgency, not at the half-scale floor
/// the expiry alone gives a signal admitted the instant it was raised.
///
/// The failure prevented: `ResearchLoop::admit` recomputed urgency from the
/// signal's expiry and ignored the field, so a ten-sigma surprise and a
/// one-sigma one queued their specialists at the same urgency and
/// `AmbientSignal::urgency_bp` had no production reader.
///
/// Mutation (2026-11-13): drop `.max(stated_urgency)` in `ResearchLoop::admit`
/// — every woken item queues at the floor and the equality fails.
#[test]
fn a_woken_specialist_is_queued_at_the_urgency_its_surprise_stated_not_the_floor() {
    use qip_deepbrain::research::URGENCY_FLOOR_BP;
    let mut platform = platform();
    let calm: Vec<SensedRecord> = (0..30_i64)
        .map(|i| {
            let close = if i % 2 == 0 { 100.1 } else { 99.9 };
            bar(
                "obj-N",
                start().saturating_sub(Duration::from_days(30 - i)),
                close,
            )
        })
        .collect();
    platform.observe(calm);
    platform.run_cycle(start());
    let mut loop_ = research(BTreeMap::new());
    loop_
        .sweep(&platform, start(), &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    platform.observe(vec![bar("obj-N", start(), 130.0)]);
    let after = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(after);
    let round = loop_
        .sweep(&platform, after, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(!round.woken.is_empty(), "premise: a surprise woke someone");
    for (signal_id, specialist) in &round.woken {
        let signal = round
            .signals
            .iter()
            .find(|s| s.id() == signal_id)
            .unwrap_or_else(|| panic!("the woken signal {signal_id} is on the round"));
        assert!(
            signal.urgency_bp() > URGENCY_FLOOR_BP,
            "premise: the surprise states more than the floor: {signal:?}"
        );
        let question = &round.wake_items[specialist];
        let entry = loop_
            .desk()
            .queue()
            .entry(question)
            .unwrap_or_else(|| panic!("the {specialist} item is queued"));
        let stated = f64::from(signal.urgency_bp()) / 10_000.0;
        assert!(
            (entry.score().urgency - stated).abs() < 1e-9,
            "{specialist} queued at urgency {}, not the {stated} its surprise stated",
            entry.score().urgency
        );
    }
}

// --- R12-OBS-1172: triage and the autonomous test loop ----------------------

/// A contained shift with nothing trading-facing in its window is minor and
/// is the deep brain's own, and the journalled record carries the same
/// triage the round reported. Mutation: pass `false` for `contained` in
/// `open_incident` — the severity reads `major` and the first assertion
/// fires. Mutation: write `triage: None` into the record — the last fires.
#[test]
fn a_contained_shift_with_nothing_trading_facing_is_minor_and_owned_by_the_deep_brain() {
    use qip_observability::aiops::Severity;
    let platform = platform();
    let journal = RemediationJournal::open(None, Arc::new(ManualClock::new(start())))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut ops =
        Operations::journalled(start(), journal.clone()).unwrap_or_else(|e| panic!("{e}"));
    let incidents = drive_levels(&platform, &mut ops, &[10.0, 1_000.0]);
    assert_eq!(incidents.len(), 1, "premise: one shift: {incidents:?}");
    let incident = &incidents[0];
    assert!(incident.remediation.is_ok(), "premise: the runbook ran");
    assert_eq!(
        incident.triage.severity,
        Severity::Minor,
        "{:?}",
        incident.triage
    );
    assert_eq!(
        incident.triage.owner,
        EntityKey::new("deployment", "qip-deepbrain")
    );
    let records = journal.incidents().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].triage.as_ref(), Some(&incident.triage));
    let counted = platform.telemetry().metrics.snapshot().counter(
        names::AIOPS_INCIDENTS_TRIAGED,
        &labels([("severity", "minor")]),
    );
    assert_eq!(counted, 1);
}

/// A venue filling far from the twin inside the incident's window makes the
/// incident critical and that venue its owner; a venue filling within the
/// residual threshold is not implicated at all. Mutation: make
/// `is_abnormal` accept every `fill_error_bps` — the quiet venue is
/// implicated and the last assertion fires. Mutation: drop the
/// trading-behaviour arm of `triage`'s severity — it reads `minor`.
#[test]
fn a_venue_misbehaving_in_the_window_makes_the_incident_critical_and_owns_it() {
    use qip_observability::aiops::Severity;
    let platform = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let loud = 4.0 * qip_deepbrain::operations::VENUE_BEHAVIOUR_BPS;
    let quiet = 0.5 * qip_deepbrain::operations::VENUE_BEHAVIOUR_BPS;
    ops.observe_fills(
        &[
            ("XLON".to_string(), loud, start()),
            ("XNYS".to_string(), quiet, start()),
        ],
        start(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let incidents = drive_levels(&platform, &mut ops, &[10.0, 1_000.0]);
    assert_eq!(incidents.len(), 1, "premise: one shift: {incidents:?}");
    let triage = &incidents[0].triage;
    assert_eq!(triage.severity, Severity::Critical, "{triage:?}");
    assert_eq!(triage.owner, EntityKey::new("venue", "XLON"));
    assert!(
        triage
            .implicated
            .iter()
            .all(|i| i.entity != EntityKey::new("venue", "XNYS")),
        "a fill inside the threshold implicates nothing: {triage:?}"
    );
}

/// The autonomous test loop re-runs the drafted fixture every detector half:
/// it waits for samples, says the shift is still running while the level
/// stays up, and says it cleared once the level is back at the pre-shift
/// baseline; and a fixture replayed against a journal that is not its own
/// no longer reproduces. Mutation: in `check_fixture`, take the baseline
/// from the window's *last* half instead of the half from the shift's start
/// — the shifted level is compared with itself, `still_shifted` reads
/// `cleared` and the second assertion fires. Mutation: make the replay
/// check accept any result — the foreign-journal assertion fires.
#[test]
fn the_test_loop_re_runs_each_fixture_and_reports_whether_its_shift_has_cleared() {
    use qip_deepbrain::operations::{FixtureOutcome, OperationsDraft, SHIFT_HALF, check_fixture};
    let platform = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let mut first = None;
    let mut outcomes = Vec::new();
    // Twelve at 10 ms, twenty-four at 1000 ms, twenty-four back at 10 ms.
    for i in 0..60i64 {
        let level = if (12..36).contains(&i) { 1_000.0 } else { 10.0 };
        let at = start().saturating_add(Duration::from_secs(i));
        let round = ops
            .observe(&platform, &facts(at, level + (i % 2) as f64, &[]))
            .unwrap_or_else(|e| panic!("{e}"));
        if let Some(incident) = round.incident {
            first.get_or_insert(incident.id);
        }
        let id = first.clone();
        if let (Some(id), Some(checks)) = (id, round.fixture_checks)
            && let Some(check) = checks.iter().find(|c| c.incident == id)
        {
            outcomes.push((i, check.outcome));
        }
    }
    let id = first.unwrap_or_else(|| panic!("premise: the shift opened an incident"));
    assert!(
        outcomes
            .iter()
            .any(|(_, o)| *o == FixtureOutcome::AwaitingSamples)
            || outcomes
                .first()
                .is_some_and(|(_, o)| *o == FixtureOutcome::StillShifted),
        "premise: the loop ran on the fixture: {outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .any(|(i, o)| *i < 36 && *o == FixtureOutcome::StillShifted),
        "the level is still up after the fixture's window: {outcomes:?}"
    );
    assert_eq!(
        outcomes.last().map(|(_, o)| *o),
        Some(FixtureOutcome::Cleared),
        "the level is back at baseline: {outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .all(|(_, o)| *o != FixtureOutcome::NoLongerReproduces),
        "{outcomes:?}"
    );
    let counted = |outcome: &str| {
        platform
            .telemetry()
            .metrics
            .snapshot()
            .counter(names::AIOPS_FIXTURE_CHECKS, &labels([("outcome", outcome)]))
    };
    assert!(counted("cleared") >= 1 && counted("still_shifted") >= 1);
    assert_eq!(SHIFT_HALF, 6, "premise: the loop runs every six iterations");

    let fixture = ops
        .book()
        .drafts()
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .find_map(|d| match d.draft {
            OperationsDraft::Fixture(f) if f.incident == id => Some(f),
            _ => None,
        })
        .unwrap_or_else(|| panic!("premise: the fixture was drafted"));
    let foreign = RemediationJournal::open(None, Arc::new(ManualClock::new(start())))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        check_fixture(&foreign, &fixture).unwrap_or_else(|e| panic!("{e}")),
        FixtureOutcome::NoLongerReproduces
    );
}

/// R12-EXPAND-6067: the deployed sweep reads the federation's reviews off
/// the platform's own journal. A real platform runs eight cycles over a
/// tape the federation arbitrates on, the research loop sweeps after each
/// as `node.rs`'s research pass does, and after every sweep the belief
/// watch has read exactly the reviews the journal holds, none refused.
/// Until this test nothing proved `sweep_over` fed the watch at all: the
/// tests handed `BeliefWatch::feed` resolutions directly.
///
/// Mutation: hand `sweep_with_beliefs` an empty read in `sweep_over`
/// (`Ok(Vec::new())`) and the watch reads nothing.
#[test]
fn the_deployed_sweep_reads_every_federation_review_the_journal_holds() {
    use qip_kernel::federation_stage;
    let mut platform = platform_knowing_aaa();
    let cycles = 8usize;
    let total = 120 + cycles;
    let end = start().saturating_add(Duration::from_days(cycles as i64));
    let mut price = 100.0_f64;
    let mut tape = Vec::new();
    for i in 0..total {
        let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
        let jump = if i % 17 == 0 { 0.02 } else { 0.0 };
        price *= 1.0 + noise + jump;
        let at = end.saturating_sub(Duration::from_days((total - i) as i64));
        tape.push(bar("obj-AAA", at, price));
    }
    let later = tape.split_off(120);
    platform.observe(tape);
    let mut loop_ = research(BTreeMap::new());
    for (step, a) in later.into_iter().enumerate() {
        let at = start().saturating_add(Duration::from_days(step as i64 + 1));
        platform.observe(vec![a]);
        platform.run_cycle(at);
        let round = loop_
            .sweep(&platform, at, &set(&[]), &set(&["US"]))
            .unwrap_or_else(|e| panic!("sweep {step}: {e}"));
        let journal = federation_stage::replay_each(&platform)
            .unwrap_or_else(|e| panic!("the journal reads: {e}"));
        assert!(
            journal.len() > step && journal.iter().all(Result::is_ok),
            "premise: the cycle journaled a trusted review"
        );
        assert!(
            journal
                .iter()
                .flatten()
                .any(|review| !review.arbitrations.is_empty()),
            "premise: the federation arbitrated"
        );
        assert_eq!(round.belief_reviews_refused, None);
        assert_eq!(round.belief_reviews_untrusted, 0);
        assert_eq!(
            loop_.belief_watch().read(),
            journal.len(),
            "sweep {step} read every review the journal holds"
        );
    }
    // The read is not vacuous: the cycle the deployed node runs resolves
    // federation propositions with an arbitrated number, so the watch the
    // sweep fed was handed sided resolutions and not only empty reviews.
    let journal = federation_stage::replay_each(&platform)
        .unwrap_or_else(|e| panic!("the journal reads: {e}"));
    assert!(
        journal
            .iter()
            .flatten()
            .flat_map(|review| review.resolved.iter())
            .any(|resolution| resolution.ensemble.is_some()),
        "the federation resolved a proposition it had arbitrated: {journal:?}"
    );
}

// --- R12-AMBIENT-3106: urgency is the deferred gap's own deadline -------------

/// The failure this prevents: urgency read from a deadline the sweep invents
/// rather than the one the gap was raised under. A gap the router defers
/// keeps, in the loop's pending map, the expiry of the signal that raised it;
/// when a later sweep activates it, `admit` must rank it by how close *that*
/// deadline now is. Re-deriving the deadline as `now + signal_ttl` at the
/// activation would rank every deferred gap as if raised this instant — the
/// whole window ahead, urgency at the floor — so deferral would cost a gap
/// its place instead of moving it up. The earlier test handed `admit` a
/// deadline of its own choosing and could not see this; this one goes through
/// two sweeps.
///
/// One attention unit an hour holds back every gap but one in the first
/// sweep; an hour and a second later the router drains the most valuable held
/// signal. Its queue entry must carry `urgency_bp(t2, its own expiry, ttl)`,
/// which is above both the floor and the urgency the signal stated when it
/// was raised.
///
/// Mutation: at the `Disposition::Activated` call to `admit` in
/// `ResearchLoop::sweep_with_beliefs`, pass `now.saturating_add(self.config.
/// signal_ttl)` instead of the pending deadline — the entry sits at the floor
/// and the assertion fails.
#[test]
fn a_gap_the_router_deferred_is_queued_at_the_urgency_of_its_own_deadline_when_a_later_sweep_activates_it()
 {
    use qip_contracts::ambient::Disposition;
    use qip_deepbrain::research::{URGENCY_FLOOR_BP, urgency_bp};
    let ttl = Duration::from_hours(4);
    let mut platform = platform();
    platform.observe(jumps(&["obj-A", "obj-B", "obj-C"]));
    let mut loop_ = ResearchLoop::new(
        ResearchConfig {
            attention_budget_per_hour: 1,
            // Longer than the router's hour, so a held signal is alive when
            // the window rolls (as in the drain-order test).
            signal_ttl: ttl,
            ..ResearchConfig::default()
        },
        coverage(&[
            ("Equity", &["obj-A", "obj-B", "obj-C", "obj-D"]),
            ("Bond", &["bond-1"]),
        ]),
    )
    .unwrap_or_else(|e| panic!("{e}"));

    let t1 = start();
    let first = loop_
        .sweep(&platform, t1, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    let deferred: BTreeSet<&str> = first
        .attention_events
        .iter()
        .filter(|e| e.disposition == Disposition::Deferred)
        .map(|e| e.signal_id.as_str())
        .collect();
    assert!(
        !deferred.is_empty(),
        "premise: one attention unit an hour holds a gap back: {:?}",
        first.attention_events
    );

    let t2 = t1.saturating_add(Duration::from_hours(1) + Duration::from_secs(1));
    let second = loop_
        .sweep(&platform, t2, &set(&[]), &set(&["US"]))
        .unwrap_or_else(|e| panic!("{e}"));
    let drained: Vec<&str> = second
        .attention_events
        .iter()
        .filter(|e| e.disposition == Disposition::Activated)
        .map(|e| e.signal_id.as_str())
        .filter(|id| deferred.contains(id))
        .collect();
    let [drained] = drained.as_slice() else {
        panic!(
            "premise: the rolled window drains exactly one held gap: {:?}",
            second.attention_events
        );
    };
    let signal = first
        .signals
        .iter()
        .find(|s| s.id() == *drained)
        .expect("the drained signal was raised in the first sweep");
    let own = urgency_bp(t2, signal.expiry(), ttl);
    let fresh = urgency_bp(t2, t2.saturating_add(ttl), ttl);
    assert_eq!(
        fresh, URGENCY_FLOOR_BP,
        "premise: a fresh deadline is the floor"
    );
    assert!(
        own > fresh.max(signal.urgency_bp()),
        "premise: the gap's own deadline ranks it above the floor and above what it stated \
         ({own} against {fresh} and {})",
        signal.urgency_bp()
    );
    let want = f64::from(own) / f64::from(qip_contracts::ambient::MAX_SEVERITY_BP);
    let urgencies: Vec<f64> = loop_
        .desk()
        .queue()
        .ranked()
        .iter()
        .map(|e| e.score().urgency)
        .collect();
    assert!(
        urgencies.iter().any(|u| (u - want).abs() < 1e-12),
        "no queued gap carries the drained gap's own urgency {want}: {urgencies:?}"
    );
}

/// R12-OBS-9164, owner decisions 33.209 and 33.210: a production cycle's
/// quantum routing records only the job outcome on `QUANTUM_JOBS`. The
/// quantum/classical delta is sourced from the outside-production benchmark
/// lane on a fixed committed instance set, so a routing - better or worse
/// than its baseline - must leave the quantum-classical-delta objective
/// reading its true unmeasured value.
///
/// Mutation: restore a `QUANTUM_CLASSICAL_CHECKS` count in
/// `record_quantum_routing` and the objective becomes observed here.
#[test]
fn a_production_quantum_routing_counts_job_success_and_leaves_the_benchmark_delta_unmeasured() {
    use qip_observability::critical_paths::evaluate_ai;
    let metrics = qip_observability::metrics::Metrics::new("deepbrain");
    let harvested = QuantumDispatch {
        harvested: Some(7),
        ..QuantumDispatch::default()
    };
    let mut better = routing(harvested.clone(), &["exact_enumeration", "quantum"]);
    better.improvement_over_classical = 0.02;
    let mut worse = routing(harvested, &["exact_enumeration", "quantum"]);
    worse.improvement_over_classical = -0.01;
    // Premise: both are succeeded quantum answers.
    assert_eq!(quantum_outcome(&better), Some("succeeded"));
    assert_eq!(quantum_outcome(&worse), Some("succeeded"));
    assert!(
        !evaluate_ai(&metrics.snapshot())
            .iter()
            .any(|status| status.slo.name == "quantum-classical-delta" && status.is_observed()),
        "premise: nothing is measured before a routing is recorded"
    );

    assert_eq!(record_quantum_routing(&metrics, &better), Some("succeeded"));
    assert_eq!(record_quantum_routing(&metrics, &worse), Some("succeeded"));
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(names::QUANTUM_JOBS, &labels([("outcome", "succeeded")])),
        2,
        "the production routing still records job outcomes"
    );
    assert_eq!(
        snapshot.counter_total(names::QUANTUM_CLASSICAL_CHECKS),
        0,
        "the production cycle recorded a benchmark delta check"
    );
    let delta = evaluate_ai(&snapshot)
        .into_iter()
        .find(|status| status.slo.name == "quantum-classical-delta")
        .expect("the delta objective is declared");
    assert!(
        !delta.is_observed(),
        "the delta objective read measured from a production routing; decision 33.210 sources it from the benchmark lane"
    );
    assert!(
        (delta.slo.target - 1.0).abs() < 1e-12,
        "{}",
        delta.slo.target
    );
}

/// R12-OBS-7127: the operations round evaluates the `reconciliation` critical
/// path against the platform's own registry, and a wallet the LEARN stage
/// halted is among the objectives the round reports missed. The readers
/// removed the path from this round's evaluation and no test failed: every
/// test of the path called `critical_paths::evaluate` itself.
///
/// What this does not show, and the record says so: no deployed deep brain
/// is handed a statement, so on every committed configuration the reading
/// here is the cold one below.
///
/// Mutation: make the round's `evaluate_where` filter skip the path named
/// `reconciliation`.
#[test]
fn a_round_reports_a_halted_wallet_as_a_missed_reconciliation_objective_and_a_cold_one_as_unmeasured()
 {
    let observed = |platform: &Platform| {
        platform.telemetry().metrics.snapshot().gauge(
            names::SLO_OBSERVATIONS,
            &labels([("objective", "reconciliation")]),
        )
    };
    let round = |platform: &Platform| {
        let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
        ops.observe(platform, &facts(start(), 10.0, &[]))
            .unwrap_or_else(|e| panic!("{e}"))
    };

    // Cold: a cycle with no statement judged nothing, and the round reads the
    // path unmeasured rather than met or missed.
    let mut cold = platform();
    cold.run_cycle(start().saturating_add(Duration::from_secs(60)));
    let cold_round = round(&cold);
    assert!(
        !cold_round
            .objectives_missed
            .iter()
            .any(|name| name == "reconciliation"),
        "a cold start missed the reconciliation objective: {:?}",
        cold_round.objectives_missed
    );
    assert_eq!(
        observed(&cold),
        Some(0.0),
        "the round evaluated the path and found nothing observed"
    );

    // A statement eleven dollars from the book against a ten-dollar floor:
    // the LEARN stage halts the venue-asset.
    let mut halted = platform();
    let equity = halted.config().initial_equity;
    halted
        .observe_statement(
            qip_contracts::venue::VenueId::new("simulated-venue"),
            "USD",
            equity + Decimal::from_int(11),
            Decimal::from_int(10),
            start(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    halted.run_cycle(start().saturating_add(Duration::from_secs(60)));
    // Premise: the cycle counted one break, so the round has something to
    // read.
    assert_eq!(
        halted.telemetry().metrics.snapshot().counter(
            names::CENTRAL_RECONCILIATIONS,
            &labels([("outcome", "break")])
        ),
        1,
        "premise: the LEARN stage counted the halt"
    );
    let halted_round = round(&halted);
    assert!(
        halted_round
            .objectives_missed
            .iter()
            .any(|name| name == "reconciliation"),
        "the round did not report the halted wallet: {:?}",
        halted_round.objectives_missed
    );
    assert_eq!(observed(&halted), Some(1.0));
}
