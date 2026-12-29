//! R12-OBS-1172, the SLO scope item on the deep brain's own loop: every
//! iteration `Operations::observe` evaluates this node's critical-path
//! objectives, records each as a series, and hands the ones measured and
//! missed to the triage of any incident opened in that iteration.
//!
//! The evaluation was in the loop and nothing asserted it. Deleting both
//! `critical_paths::record` calls from `Operations::observe` left every test
//! in `research.rs` passing (found by mutation on 2026-12-05), so the node
//! could stop charting its objectives, and stop reading them at triage, with
//! no test the wiser. The objectives' declarations are held by
//! `qip-acceptance`'s `slo` suite and their arithmetic by
//! `qip-observability`'s own tests; this file holds the seam where the
//! running node evaluates them.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Clock, Context, Decimal, Duration, ManualClock, ObjectId, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::operations::{
    INCIDENT_LOOKBACK, Incident, IterationFacts, Operations, RemediationJournal,
    VENUE_BEHAVIOUR_BPS,
};
use qip_deepbrain::research::{ResearchConfig, ResearchLoop};
use qip_deepbrain::status::NodeStatus;
use qip_financial::quality::DataQuality;
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::aiops::{EntityKey, Severity, SignalClass};
use qip_observability::metrics::{labels, names};
use qip_risk::limits::LimitSet;
use qip_storage::{ChainArchive, MemoryKeyValueStore};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

const FRESHNESS: &str = "model-package-freshness";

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

fn facts(at: Timestamp, ms: f64, package_promoted: bool) -> IterationFacts<'static> {
    IterationFacts {
        at,
        cycle: 1,
        cycle_started_at: at,
        iteration_ms: ms,
        problems: 0,
        anomalies: Some(0),
        drifted: &[],
        package_promoted,
    }
}

/// Twelve iterations at ten milliseconds and twelve at a thousand, one a
/// second from `from`: the level shift the detector opens one incident on.
/// Returns the incidents and every iteration's missed objectives.
fn shift_from(
    platform: &Platform,
    ops: &mut Operations,
    from: Timestamp,
) -> (Vec<Incident>, Vec<Vec<String>>) {
    let mut incidents = Vec::new();
    let mut missed = Vec::new();
    for i in 0..24i64 {
        let ms = if i < 12 {
            10.0 + (i % 2) as f64
        } else {
            1_000.0
        };
        let round = ops
            .observe(
                platform,
                &facts(from.saturating_add(Duration::from_secs(i)), ms, false),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        missed.push(round.objectives_missed.clone());
        incidents.extend(round.incident);
    }
    (incidents, missed)
}

/// One iteration writes the observation series for this node's objectives,
/// and writes the budget series only for an objective it measured.
///
/// Mutation: delete the two `critical_paths::record` calls in
/// `Operations::observe` — the freshness objective's observation series is
/// never written and the first assertion after the iteration fails.
#[test]
fn an_iteration_records_each_of_the_nodes_objectives_as_a_series() {
    let platform = platform();
    let metrics = platform.telemetry().metrics.clone();
    let observations = || {
        metrics
            .snapshot()
            .gauge(names::SLO_OBSERVATIONS, &labels([("objective", FRESHNESS)]))
    };
    let budget = || {
        metrics.snapshot().gauge(
            names::SLO_BUDGET_CONSUMED,
            &labels([("objective", FRESHNESS)]),
        )
    };
    assert_eq!(
        (observations(), budget()),
        (None, None),
        "premise: nothing is charted before the node observes an iteration"
    );

    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    // No package has been promoted: the objective is evaluated and is
    // unmeasured, charted at zero observations with no budget figure.
    ops.observe(&platform, &facts(start(), 10.0, false))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        observations(),
        Some(0.0),
        "an unmeasured objective is charted at zero observations, not left absent"
    );
    assert_eq!(
        budget(),
        None,
        "an unmeasured objective has no budget figure"
    );

    // A promotion this iteration: one fresh check, measured and inside budget.
    ops.observe(
        &platform,
        &facts(start().saturating_add(Duration::from_secs(1)), 10.0, true),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(observations(), Some(1.0));
    assert_eq!(
        budget(),
        Some(0.0),
        "one fresh check consumes none of the budget"
    );
}

/// A committed objective measured and missed when an incident opens makes
/// that incident critical and is named in its triage; the same shift with
/// every objective unmeasured is contained and minor.
///
/// The missed objective is real: a model package promoted once and then
/// eight days old on every later check is past the seven-day ceiling.
///
/// Mutations: in `Operations::observe`, collect `round.objectives_missed`
/// from an empty list — the stale run's missed list is empty and its
/// incident reads minor; in `aiops::triage`, drop the
/// `objectives_missed` term from the severity — the incident reads minor.
#[test]
fn an_objective_missed_when_an_incident_opens_makes_it_critical_and_is_named() {
    // The control: nothing promoted, so the freshness objective is never
    // measured and cannot be missed.
    let quiet = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let (incidents, missed) = shift_from(&quiet, &mut ops, start());
    assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
    assert!(
        missed.iter().all(Vec::is_empty),
        "premise: with nothing measured, nothing is missed: {missed:?}"
    );
    assert_eq!(
        incidents[0].triage.severity,
        Severity::Minor,
        "premise: a contained shift with no objective missed is minor: {:?}",
        incidents[0].triage
    );

    // The same shift, eight days after the one promotion.
    let stale = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    ops.observe(&stale, &facts(start(), 10.0, true))
        .unwrap_or_else(|e| panic!("{e}"));
    let later = start().saturating_add(Duration::from_days(8));
    let (incidents, missed) = shift_from(&stale, &mut ops, later);
    assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
    assert!(
        missed
            .last()
            .is_some_and(|names| names.iter().any(|name| name == FRESHNESS)),
        "the stale package's objective is not reported missed: {missed:?}"
    );
    let triage = &incidents[0].triage;
    assert_eq!(triage.severity, Severity::Critical, "{triage:?}");
    assert!(
        triage.reasons.iter().any(|reason| reason
            .contains(&format!("committed objective(s) missed: {FRESHNESS}"))
            || (reason.contains("committed objective(s) missed") && reason.contains(FRESHNESS))),
        "the triage does not name the missed objective: {:?}",
        triage.reasons
    );
}

// --- the rest of the loop's seams, each found untested by review -----------
//
// The independent review of 2026-12-05 deleted or widened five things in the
// deep brain's operations loop and every test stayed green: the scored fills
// feeding the entity graph, the AI objectives' recording, the triage's time
// window, the gate that withholds a runbook when no replay fixture could be
// drafted, and the facts the run loop hands the loop. The tests below hold
// each. Every one drives `Operations::observe` or `node::run_with`; none
// calls `observe_fills` or feeds a signal by hand where the seam under test
// is the one that should have fed it.

fn deployment() -> EntityKey {
    EntityKey::new("deployment", "qip-deepbrain")
}

/// One iteration charts every objective this node evaluates: each critical
/// path that is not the edge node's, and each AI objective.
///
/// The test above asserts one objective; this one asserts the list, so
/// deleting either `critical_paths::record` call fails here by name.
///
/// Mutation: delete the second `critical_paths::record` call in
/// `Operations::observe` (the AI objectives') — the first AI objective's
/// series is absent and the assertion names it.
#[test]
fn an_iteration_charts_every_critical_path_and_every_ai_objective_the_node_evaluates() {
    use qip_observability::critical_paths;
    let platform = platform();
    let metrics = platform.telemetry().metrics.clone();
    let node_paths: Vec<String> = critical_paths::evaluate_where(&metrics.snapshot(), |path| {
        path.slo.service != critical_paths::EDGE_NODE_SERVICE
    })
    .into_iter()
    .map(|status| status.slo.name)
    .collect();
    let ai: Vec<String> = critical_paths::ai_objectives()
        .into_iter()
        .map(|path| path.slo.name)
        .collect();
    assert!(
        node_paths.len() >= 2 && !ai.is_empty(),
        "premise: the node has critical paths and AI objectives to chart: {node_paths:?} {ai:?}"
    );
    let charted = |name: &str| {
        metrics
            .snapshot()
            .gauge(names::SLO_OBSERVATIONS, &labels([("objective", name)]))
    };
    for name in node_paths.iter().chain(&ai) {
        assert_eq!(charted(name), None, "premise: {name} is uncharted before");
    }
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    ops.observe(&platform, &facts(start(), 10.0, false))
        .unwrap_or_else(|e| panic!("{e}"));
    for name in &node_paths {
        assert!(
            charted(name).is_some(),
            "the critical path {name} is not charted after an iteration"
        );
    }
    for name in &ai {
        assert!(
            charted(name).is_some(),
            "the AI objective {name} is not charted after an iteration"
        );
    }
}

fn bar(at: Timestamp, close: f64) -> SensedRecord {
    let price = |v: f64| Decimal::from_f64(v).unwrap_or_else(|| panic!("a price"));
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string("obj-AAA".to_string()),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at,
        open: price(close),
        high: price(close * 1.001),
        low: price(close * 0.999),
        close: price(close),
        volume: Decimal::from_int(1_000_000),
        trade_count: 5_000,
        vwap: Some(price(close)),
        quality: DataQuality::default(),
    }))
}

/// A platform that knows `AAA`, has filled one buy of it, and has scored
/// that fill against the twin, on a clock the test holds.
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
    // The book trades below, so it first holds the two returns the shipped
    // tail limits need: three real cycles, each recording the book's own
    // equity (R12-RISK-4095, owner decision 33.286). A book with fewer is
    // refused as unmeasured, which is the control working, not what this
    // test is about.
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    let mut tape = Vec::new();
    for i in 0..90i64 {
        let wiggle = if i % 2 == 0 { 0.3 } else { -0.3 };
        tape.push(bar(
            start().saturating_sub(Duration::from_days(90 - i)),
            100.0 + wiggle,
        ));
    }
    for day in 1..=5i64 {
        tape.push(bar(start().saturating_add(Duration::from_days(day)), 130.0));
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
    // LEARN scores a fill once the tape has a bar after it.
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

/// A fill the platform scored reaches the entity graph through
/// `Operations::observe` itself, as trading behaviour on its venue.
///
/// Mutation: in `Operations::observe`, replace
/// `self.observe_fills(&fresh, at)?` with nothing — the venue never appears
/// in the graph and the assertion fails.
#[test]
fn a_fill_the_platform_scored_reaches_the_graph_through_the_iteration_itself() {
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
    let venue = EntityKey::new("venue", scored[0]);
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        ops.graph().classes_for(&venue).is_empty(),
        "premise: the venue is unknown to the graph before the iteration"
    );
    ops.observe(
        &platform,
        &facts(start().saturating_add(Duration::from_days(5)), 10.0, false),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        ops.graph()
            .classes_for(&venue)
            .contains(&SignalClass::TradingBehaviour),
        "the scored fill did not reach the graph: {:?}",
        ops.graph().classes_for(&venue)
    );
    assert!(
        ops.graph()
            .classes_for(&deployment())
            .contains(&SignalClass::TradingBehaviour),
        "the fill is not attached to the deployment either"
    );
}

/// A venue that misbehaved before the incident's lookback is not implicated
/// in it; the same misbehaviour inside the lookback is, and makes the
/// incident critical.
///
/// Mutation: in `Operations::open_incident`, widen the triage window to
/// `Timestamp::from_secs(0)..=Timestamp::MAX` — the old fill is implicated,
/// the first incident reads critical and its assertion fails.
#[test]
fn a_venue_that_misbehaved_before_the_lookback_is_not_implicated_in_the_incident() {
    let loud = 4.0 * VENUE_BEHAVIOUR_BPS;
    let run = |fill_at: Timestamp, shift_from_at: Timestamp| -> Incident {
        let platform = platform();
        let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
        ops.observe_fills(&[("XLON".to_string(), loud, fill_at)], fill_at)
            .unwrap_or_else(|e| panic!("{e}"));
        let (incidents, _) = shift_from(&platform, &mut ops, shift_from_at);
        assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
        incidents
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("one"))
    };
    let xlon = EntityKey::new("venue", "XLON");

    // The fill is three lookbacks before the shift begins.
    let long_after = start()
        .saturating_add(INCIDENT_LOOKBACK)
        .saturating_add(INCIDENT_LOOKBACK)
        .saturating_add(INCIDENT_LOOKBACK);
    let old = run(start(), long_after);
    assert!(
        old.triage.implicated.iter().all(|i| i.entity != xlon),
        "a fill three lookbacks old is implicated: {:?}",
        old.triage
    );
    assert_eq!(old.triage.severity, Severity::Minor, "{:?}", old.triage);

    // The control: the same fill, a minute before the same shift.
    let recent = run(
        long_after.saturating_sub(Duration::from_mins(1)),
        long_after,
    );
    assert!(
        recent.triage.implicated.iter().any(|i| i.entity == xlon),
        "premise: the same fill inside the lookback is implicated: {:?}",
        recent.triage
    );
    assert_eq!(recent.triage.severity, Severity::Critical);
}

fn journal_in(directory: &std::path::Path) -> (RemediationJournal, std::path::PathBuf) {
    let outbox = directory.join("outbox.jsonl");
    let journal = RemediationJournal::open_pair(
        Some(directory.join("journal.jsonl")),
        Some(outbox.clone()),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
    )
    .unwrap_or_else(|e| panic!("the journal opens: {e}"));
    (journal, outbox)
}

fn scratch(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "qip-operations-objectives-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap_or_else(|e| panic!("a scratch directory: {e}"));
    directory
}

/// An incident whose replay fixture cannot be drafted applies no runbook
/// action: research stays on, the remediation says it was withheld and why,
/// and the withheld action is counted. With the outbox writable the same
/// shift sheds research.
///
/// The fixture is the regression test the incident leaves behind; a runbook
/// that acted without one would change the node with nothing to replay the
/// cause from.
///
/// Mutation: in `Operations::open_incident`, make the `if let Err(why) =
/// &fixture` gate unreachable — the runbook runs, research is shed and the
/// first assertion fails.
#[test]
fn an_incident_with_no_replay_fixture_withholds_the_runbook_and_counts_it() {
    let withheld = |metrics: &qip_observability::metrics::Metrics| {
        metrics.snapshot().counter(
            names::AIOPS_REMEDIATIONS,
            &labels([
                ("action", "disable_capability"),
                ("outcome", "withheld_no_fixture"),
            ]),
        )
    };

    // The control: the outbox takes the draft, and the runbook sheds research.
    let directory = scratch("control");
    let (journal, _outbox) = journal_in(&directory);
    let platform_ok = platform();
    let mut ops = Operations::journalled(start(), journal).unwrap_or_else(|e| panic!("{e}"));
    let (incidents, _) = shift_from(&platform_ok, &mut ops, start());
    assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
    assert!(
        incidents[0].remediation.is_ok() && ops.is_disabled("research"),
        "premise: with a fixture drafted the runbook sheds research: {:?}",
        incidents[0].remediation
    );
    assert_eq!(withheld(&platform_ok.telemetry().metrics), 0);

    // The same shift, with the outbox turned into a directory before the
    // shift begins, so the draft cannot be appended.
    let directory = scratch("withheld");
    let (journal, outbox) = journal_in(&directory);
    let platform = platform();
    let mut ops = Operations::journalled(start(), journal).unwrap_or_else(|e| panic!("{e}"));
    let _ = std::fs::remove_file(&outbox);
    std::fs::create_dir_all(&outbox).unwrap_or_else(|e| panic!("the outbox is blocked: {e}"));
    let (incidents, _) = shift_from(&platform, &mut ops, start());
    assert_eq!(
        incidents.len(),
        1,
        "premise: the shift still opens an incident"
    );
    assert!(
        !ops.is_disabled("research"),
        "the runbook acted with no replay fixture drafted"
    );
    let refusal = incidents[0]
        .remediation
        .as_ref()
        .expect_err("a withheld runbook is not a successful remediation");
    assert!(
        refusal.starts_with("withheld: no replay fixture could be drafted"),
        "{refusal}"
    );
    assert_eq!(
        withheld(&platform.telemetry().metrics),
        1,
        "the withheld action is not counted"
    );
    let _ = std::fs::remove_dir_all(scratch("control"));
    let _ = std::fs::remove_dir_all(scratch("withheld"));
}

/// The run loop hands the operations loop the research sweep's own anomaly
/// count, so a data-quality signal reaches the graph from `node::run_with`
/// with no fact built by a test. The model-drift half of the same facts is
/// held by `the_run_loop_hands_a_drifting_models_reference_from_a_learning_round_to_the_operations_graph`
/// below.
///
/// Mutation: in `node::run_with`, build the facts with `anomalies: None` —
/// no data-quality signal is recorded and the assertion fails.
#[test]
fn the_run_loop_hands_the_sweeps_anomaly_count_to_the_operations_loop() {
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
    let coverage: BTreeMap<String, BTreeSet<String>> = [(
        "Equity".to_string(),
        ["obj-A".to_string()].into_iter().collect(),
    )]
    .into_iter()
    .collect();
    let mut research = ResearchLoop::new(ResearchConfig::default(), coverage)
        .unwrap_or_else(|e| panic!("the research loop assembles: {e}"));
    let mut operations = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        operations.graph().classes_for(&deployment()).is_empty(),
        "premise: no signal of any class before the loop runs"
    );
    let mut swept = 0;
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
        |outcome| swept += usize::from(outcome.research.is_some()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(swept >= 1, "premise: a research sweep ran in the loop");
    let classes = operations.graph().classes_for(&deployment());
    assert!(
        classes.contains(&SignalClass::DataQuality),
        "the sweep's anomaly count did not reach the operations loop: {classes:?}"
    );
    assert!(classes.contains(&SignalClass::Infrastructure));
    assert!(classes.contains(&SignalClass::Application));
}

fn model_bars(calm: bool, from: Timestamp) -> Vec<Bar> {
    use qip_core::rng::{Rng, Xoshiro256};
    let price = |v: f64| Decimal::from_f64(v).unwrap_or(Decimal::ONE);
    let object = ObjectId::from_string("OBJ0000000000000000000AAA".to_string());
    let mut bars = Vec::with_capacity(400);
    if calm {
        let mut rng = Xoshiro256::seeded(0x1EA2);
        let mut level = 100.0_f64;
        let mut previous = 0.0_f64;
        for i in 0..400i64 {
            let shock = rng.uniform(-0.004, 0.004);
            let ret = 0.6 * previous + shock;
            previous = ret;
            level *= 1.0 + ret;
            bars.push(Bar {
                object_id: object.clone(),
                venue: "XNYS".to_string(),
                interval: Interval::Minute,
                open_time: from.saturating_add(Duration::from_mins(i)),
                open: price(level * (1.0 - ret / 2.0)),
                high: price(level * 1.001),
                low: price(level * 0.999),
                close: price(level),
                volume: price(1_000.0 * (1.0 + rng.uniform(-0.2, 0.2))),
                trade_count: 100,
                vwap: Some(price(level)),
                quality: DataQuality::default(),
            });
        }
    } else {
        let mut level = 100.0_f64;
        for i in 0..400i64 {
            level *= if i % 2 == 0 { 1.06 } else { 0.945 };
            bars.push(Bar {
                object_id: object.clone(),
                venue: "XNYS".to_string(),
                interval: Interval::Minute,
                open_time: from
                    .saturating_add(Duration::from_mins(400))
                    .saturating_add(Duration::from_mins(i)),
                open: price(level * 0.99),
                high: price(level * 1.05),
                low: price(level * 0.95),
                close: price(level),
                volume: price(if i % 2 == 0 { 40_000.0 } else { 120.0 }),
                trade_count: 100,
                vwap: Some(price(level)),
                quality: DataQuality::default(),
            });
        }
    }
    bars
}

#[derive(Debug)]
struct TwoRegimeAdapter {
    calm: Vec<Bar>,
    shocked: Vec<Bar>,
    polls: usize,
}

impl qip_market_ingestion::adapter::DataAdapter for TwoRegimeAdapter {
    fn descriptor(&self) -> qip_market_ingestion::adapter::SourceDescriptor {
        qip_market_ingestion::adapter::SourceDescriptor {
            name: "two-regime-test".to_string(),
            provider: "test".to_string(),
            licensing: qip_financial::quality::LicensingClass::Synthetic,
            topics: Vec::new(),
            expected_latency: Duration::ZERO,
            production_requirement: None,
        }
    }

    fn poll(&mut self, _until: Timestamp) -> qip_core::error::Result<Vec<SensedRecord>> {
        let bars = match self.polls {
            0 => &self.calm,
            1 => &self.shocked,
            _ => return Ok(Vec::new()),
        };
        self.polls += 1;
        Ok(bars
            .iter()
            .cloned()
            .map(|bar| SensedRecord::Bar(Box::new(bar)))
            .collect())
    }
}

/// The model-drift half of the run-loop facts: a learning round registers a
/// model on calm bars, the next round measures it past its drift threshold
/// on shocked bars, and `node::run_with` hands the reference through
/// `drifted_references` to `Operations::observe`, which records model health
/// on the model and on the deployment. No fact is built by the test inside
/// the operations loop.
///
/// Mutation: in `Operations::observe`, skip the `for reference in facts.drifted`
/// loop — the model health signal is never recorded and the assertions fail;
/// in `node::run_with` emptying `drifted` would fail the same way.
#[test]
fn the_run_loop_hands_a_drifting_models_reference_from_a_learning_round_to_the_operations_graph() {
    use qip_deepbrain::evolution::{CardProvenance, EvolutionConfig, EvolutionEngine};
    use qip_deepbrain::learning::LearningConfig;

    let now = start().saturating_add(Duration::from_days(2));
    let manual = Arc::new(ManualClock::new(now));
    let clock: Arc<dyn Clock> = manual.clone();
    let platform_config = PlatformConfig::default();
    let context = Context::new(clock.clone(), platform_config.seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let engine_config = EvolutionConfig {
        every_cycles: 0,
        history_cap: 400,
        learning: LearningConfig {
            every_cycles: 1,
            minimum_bars: 64,
            ..LearningConfig::default()
        },
        ..EvolutionConfig::default()
    };
    let adapter = TwoRegimeAdapter {
        calm: model_bars(true, now.saturating_sub(Duration::from_mins(1_500))),
        shocked: model_bars(false, now.saturating_sub(Duration::from_mins(1_500))),
        polls: 0,
    };
    let mut engine = EvolutionEngine::new(
        engine_config,
        Box::new(adapter),
        CardProvenance::Synthetic,
        7,
        Universe::new(),
    )
    .unwrap_or_else(|e| panic!("the two-regime engine assembles: {e}"));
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
    let mut operations = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        operations.graph().classes_for(&deployment()).is_empty(),
        "premise: no signal of any class before the loop runs"
    );
    let mut registered = None;
    let mut drift_above = Vec::new();
    let mut cycles = 0;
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
            operations: Some(&mut operations),
            ..Loops::default()
        },
        |outcome| {
            if let Some(round) = outcome.learning.as_ref() {
                if registered.is_none()
                    && let Some(registration) = round.registration.as_ref()
                {
                    registered = Some(registration.reference.clone());
                }
                for observation in &round.drift {
                    if observation.above_threshold {
                        drift_above.push(observation.reference.clone());
                    }
                }
            }
            cycles += 1;
            manual.advance(Duration::from_mins(5));
        },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cycles, 2, "premise: two cycles ran");
    let reference = registered.expect("premise: the first learning round registered a model");
    assert!(
        drift_above.contains(&reference),
        "premise: the second round measured the registered model past its drift threshold: \
         drifted={drift_above:?}, registered={reference}"
    );
    let model = EntityKey::new("model", reference.as_str());
    let classes = operations.graph().classes_for(&model);
    assert!(
        classes.contains(&SignalClass::ModelHealth),
        "the drifted model did not reach the operations graph: {classes:?}"
    );
    let deployment_classes = operations.graph().classes_for(&deployment());
    assert!(
        deployment_classes.contains(&SignalClass::ModelHealth),
        "model health is not attached to the deployment: {deployment_classes:?}"
    );
}

/// Two implicated venues inside the incident window: the owner is the most
/// implicated one, not the last one in the ranking. With one venue the
/// `implicated.first()`/`.last()` choice is unobservable.
///
/// Mutation: in `qip_observability::aiops::triage`, replace `implicated.first()`
/// with `implicated.last()` — the owner becomes XNYS and this fails.
#[test]
fn the_owner_is_the_most_implicated_entity_when_two_venues_are_implicated() {
    let platform = platform();
    let mut ops = Operations::new(start()).unwrap_or_else(|e| panic!("{e}"));
    let loud = 4.0 * VENUE_BEHAVIOUR_BPS;
    let xlon = EntityKey::new("venue", "XLON");
    let xnys = EntityKey::new("venue", "XNYS");
    assert!(
        ops.graph().classes_for(&xlon).is_empty() && ops.graph().classes_for(&xnys).is_empty(),
        "premise: neither venue is known to the graph before the fills"
    );
    ops.observe_fills(
        &[
            ("XLON".to_string(), loud, start()),
            ("XLON".to_string(), loud, start()),
            ("XNYS".to_string(), loud, start()),
        ],
        start(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let (incidents, _) = shift_from(&platform, &mut ops, start());
    assert_eq!(incidents.len(), 1, "premise: one shift, one incident");
    let triage = &incidents[0].triage;
    assert_eq!(
        triage.implicated.len(),
        2,
        "premise: both venues are implicated: {triage:?}"
    );
    assert_eq!(triage.implicated[0].entity, xlon);
    assert_eq!(triage.implicated[0].signals, 2);
    assert_eq!(triage.implicated[1].entity, xnys);
    assert_eq!(
        triage.owner, xlon,
        "the owner is not the most implicated entity: {triage:?}"
    );
}
