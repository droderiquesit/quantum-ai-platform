//! The critical-path objectives read from a snapshot and recorded as
//! fixed-label series (OBS-7115/7121/7122's SLO half), and the entity
//! graph's bound.
//!
//! The failure prevented: an objective that names a series and is evaluated
//! by nothing. Before this, `critical_path_slos` was read by one test that
//! checked its length, and a quantum job failing every time moved no number.

use qip_core::Timestamp;
use qip_observability::Metrics;
use qip_observability::aiops::{EntityGraph, EntityKey, Signal, SignalClass};
use qip_observability::critical_paths::{
    critical_path_slos, evaluate, record, reflex_objectives, service_objectives,
};
use qip_observability::metrics::{labels, names};

fn status_of<'a>(
    statuses: &'a [qip_observability::SloStatus],
    name: &str,
) -> &'a qip_observability::SloStatus {
    statuses
        .iter()
        .find(|s| s.slo.name == name)
        .unwrap_or_else(|| panic!("{name} is not in the catalogue"))
}

#[test]
fn quantum_and_model_package_outcomes_become_measured_objectives_and_an_absent_series_stays_unmeasured()
 {
    let metrics = Metrics::new("test");
    // Premise: before anything is recorded, both read unmeasured.
    let before = evaluate(&metrics.snapshot());
    assert!(!status_of(&before, "quantum-job-success").is_observed());
    assert!(!status_of(&before, "model-serving-package").is_observed());

    metrics.increment(names::QUANTUM_JOBS, labels([("outcome", "succeeded")]), 3);
    metrics.count(names::QUANTUM_JOBS, labels([("outcome", "failed")]));
    metrics.count(names::MODEL_PACKAGES, labels([("outcome", "written")]));

    let after = evaluate(&metrics.snapshot());
    let quantum = status_of(&after, "quantum-job-success");
    assert_eq!(quantum.observations, 4);
    assert!((quantum.achieved - 0.75).abs() < 1e-12);
    assert!(!quantum.is_met, "0.75 is below the 0.95 target");
    assert!(status_of(&after, "model-serving-package").is_met);
    assert!(!status_of(&after, "reconciliation").is_observed());
}

/// R12-OBS-7127: the reconciliation path reads a clean/break counter. It
/// named a breaks-only counter under `NotCountable` until 2026-12-04 and so
/// evaluated unmeasured whatever was recorded. Mutation: put `NotCountable`
/// back on the path and the second block reads unobserved.
#[test]
fn reconciliations_counted_clean_or_break_become_a_measured_objective_and_breaks_alone_do_not() {
    let metrics = Metrics::new("test");
    // Premise: nothing recorded reads unmeasured, and so does the old
    // breaks-only series, which carries no denominator.
    assert!(!status_of(&evaluate(&metrics.snapshot()), "reconciliation").is_observed());
    metrics.count(
        names::CENTRAL_RECONCILIATION_BREAKS,
        labels([("direction", "cell_over_venue")]),
    );
    assert!(!status_of(&evaluate(&metrics.snapshot()), "reconciliation").is_observed());

    metrics.increment(
        names::CENTRAL_RECONCILIATIONS,
        labels([("outcome", "clean")]),
        3,
    );
    let clean = evaluate(&metrics.snapshot());
    let path = status_of(&clean, "reconciliation");
    assert!(path.is_observed() && path.is_met, "{path:?}");
    assert_eq!(path.observations, 3);

    metrics.count(
        names::CENTRAL_RECONCILIATIONS,
        labels([("outcome", "break")]),
    );
    let broken = evaluate(&metrics.snapshot());
    let path = status_of(&broken, "reconciliation");
    assert_eq!(path.observations, 4);
    assert!((path.achieved - 0.75).abs() < 1e-12, "{path:?}");
    assert!(!path.is_met, "one break misses a target of one");
    assert_eq!(path.slo.window, qip_observability::slo::SloWindow::Month);
    assert!((path.slo.target - 1.0).abs() < 1e-12);
}

#[test]
fn a_ledger_commit_in_a_bucket_straddling_the_threshold_counts_against_the_objective() {
    let metrics = Metrics::new("test");
    // 100 ms is a bucket bound: at or under it is good.
    metrics.observe_latency_ms(names::LEDGER_COMMIT_LATENCY_MS, labels([]), 90.0);
    // 120 ms lands in the (100, 250] bucket, bad.
    metrics.observe_latency_ms(names::LEDGER_COMMIT_LATENCY_MS, labels([]), 120.0);
    let statuses = evaluate(&metrics.snapshot());
    let ledger = status_of(&statuses, "ledger-commit");
    assert_eq!(ledger.observations, 2);
    assert!((ledger.achieved - 0.5).abs() < 1e-12, "{ledger:?}");
}

#[test]
fn recording_writes_observations_for_every_objective_and_a_budget_only_for_a_measured_one() {
    let source = Metrics::new("source");
    source.count(names::QUANTUM_JOBS, labels([("outcome", "failed")]));
    let statuses = evaluate(&source.snapshot());
    // The eight critical paths, the service objectives and the reflex
    // objectives beside them, and the six data-plane objectives (ADR 0683).
    assert_eq!(
        statuses.len(),
        critical_path_slos().len()
            + service_objectives().len()
            + reflex_objectives().len()
            + qip_observability::data_plane::data_plane_objectives().len()
    );

    let sink = Metrics::new("sink");
    record(&sink, &statuses);
    let snapshot = sink.snapshot();
    for path in critical_path_slos()
        .into_iter()
        .chain(service_objectives())
        .chain(reflex_objectives())
        .chain(qip_observability::data_plane::data_plane_objectives())
    {
        assert!(
            snapshot
                .gauge(
                    names::SLO_OBSERVATIONS,
                    &labels([("objective", path.slo.name.as_str())])
                )
                .is_some(),
            "{} has no observations gauge",
            path.slo.name
        );
    }
    assert!(
        snapshot
            .gauge(
                names::SLO_BUDGET_CONSUMED,
                &labels([("objective", "quantum-job-success")])
            )
            .is_some_and(|b| b >= 1.0)
    );
    assert_eq!(
        snapshot.gauge(
            names::SLO_BUDGET_CONSUMED,
            &labels([("objective", "ledger-commit")])
        ),
        None,
        "an unmeasured objective has no budget to report"
    );
}

#[test]
fn an_entity_graph_with_retention_keeps_the_newest_signals_and_refuses_zero() {
    let mut graph = EntityGraph::with_retention(2).unwrap_or_else(|e| panic!("{e}"));
    let entity = EntityKey::new("deployment", "qip-deepbrain");
    for i in 0..5 {
        let signal = Signal {
            class: SignalClass::Infrastructure,
            name: "cycle_ms".into(),
            value: f64::from(i),
            at: Timestamp::from_secs(i64::from(i)),
        };
        graph
            .record(&signal, std::slice::from_ref(&entity))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let values: Vec<f64> = graph.signals_for(&entity).iter().map(|s| s.value).collect();
    assert_eq!(values, vec![3.0, 4.0]);
    assert!(EntityGraph::with_retention(0).is_err());
}

#[test]
fn the_catalogue_holds_a_model_serving_objective_on_the_serving_series_at_the_package_target() {
    // R12-OBS-7128: "removing it fails the check". Both targets are asserted
    // because the objective beside it is the package-written one, and the two
    // must not collapse into one name or drift to different targets.
    let slos = critical_path_slos();
    let serving = slos
        .iter()
        .find(|path| path.slo.name == "model-serving")
        .expect("the catalogue has a model-serving objective");
    let package = slos
        .iter()
        .find(|path| path.slo.name == "model-serving-package")
        .expect("the catalogue keeps the package objective");
    assert_eq!(serving.source_series, names::MODEL_SERVES);
    assert_ne!(serving.source_series, package.source_series);
    assert!((serving.slo.target - package.slo.target).abs() < 1e-12);
    assert!((serving.slo.target - 0.99).abs() < 1e-12);
}

/// R12-OBS-9159: every objective `default_slos` declares for the reflex is
/// bound to a series, evaluated where the node records it, and carries the
/// declaration's own threshold and target rather than a restated one.
///
/// The failure this prevents: six objectives declared and read by nothing, so
/// the reflex was held to a target no code evaluated.
///
/// Mutation: rename the `risk-gate-latency-p99` binding in
/// `reflex_objectives` - the declared name has no path and the first
/// assertion fires.
#[test]
fn every_declared_reflex_objective_is_bound_to_a_series_the_node_records() {
    use qip_observability::critical_paths::{EDGE_NODE_SERVICE, REFLEX_SERVICE};
    use qip_observability::slo::default_slos;

    let declared: Vec<_> = default_slos()
        .into_iter()
        .filter(|slo| slo.service == REFLEX_SERVICE)
        .collect();
    assert_eq!(
        declared.len(),
        6,
        "premise: six reflex objectives are declared"
    );
    let bound = reflex_objectives();
    for slo in &declared {
        let path = bound
            .iter()
            .find(|path| path.slo.name == slo.name)
            .unwrap_or_else(|| panic!("{} is declared and bound to no series", slo.name));
        assert_eq!(path.slo.service, EDGE_NODE_SERVICE, "{}", slo.name);
        assert!(
            (path.slo.target - slo.target).abs() < f64::EPSILON,
            "{} target moved: {} against {}",
            slo.name,
            path.slo.target,
            slo.target
        );
        assert_eq!(
            path.slo.latency_threshold_ms, slo.latency_threshold_ms,
            "{}",
            slo.name
        );
    }
    assert_eq!(
        bound.len(),
        declared.len(),
        "a binding names no declaration"
    );
}

/// Every fabric objective evaluated against `snapshot`, by name.
fn fabric_statuses(
    snapshot: &qip_observability::metrics::Snapshot,
) -> std::collections::BTreeMap<String, qip_observability::SloStatus> {
    qip_observability::critical_paths::fabric_objectives()
        .iter()
        .map(|path| {
            let (good, total) = path.counts(snapshot);
            (path.slo.name.clone(), path.evaluate(good, total))
        })
        .collect()
}

/// What `record` publishes for `status`: its observations gauge and its
/// budget gauge. `SloStatus::is_met` is `true` at zero observations, so it
/// cannot say "unmeasured"; the absent budget is what does.
fn published(status: &qip_observability::SloStatus) -> (Option<f64>, Option<f64>) {
    let sink = Metrics::new("sink");
    record(&sink, std::slice::from_ref(status));
    let snapshot = sink.snapshot();
    let objective = labels([("objective", status.slo.name.as_str())]);
    (
        snapshot.gauge(names::SLO_OBSERVATIONS, &objective),
        snapshot.gauge(names::SLO_BUDGET_CONSUMED, &objective),
    )
}

/// The fabric objectives and the series each reads. Seven since
/// R12-OBS-9160 (decisions 33.174, 33.208): the last two are written by the
/// second-region mirror and are the pair `FABRIC_MIRROR_FED` names.
const FABRIC_MEASURABLE: [(&str, &str); 7] = [
    (
        "fabric-publish-quorum-p99",
        names::EVENT_FABRIC_QUORUM_ACK_MS,
    ),
    (
        "fabric-broker-availability",
        names::EVENT_FABRIC_SERVING_CHECKS,
    ),
    ("fabric-consumer-lag", names::EVENT_FABRIC_GROUP_LAG_CHECKS),
    (
        "fabric-archive-backlog",
        names::EVENT_FABRIC_ARCHIVE_BACKLOG_CHECKS,
    ),
    ("fabric-schema-reject-rate", names::EVENT_FABRIC_APPEND),
    (
        "fabric-partition-under-replication",
        names::FABRIC_UNDER_REPLICATION_CHECKS,
    ),
    ("fabric-mirror-lag", names::FABRIC_MIRROR_LAG_CHECKS),
];

/// The two objectives only a running mirror feeds: a broker that runs none
/// (every broker today) records neither series.
const FABRIC_MIRROR_FED: [&str; 2] = ["fabric-partition-under-replication", "fabric-mirror-lag"];

/// A registry holding one good reading of every series the seven fabric
/// objectives read, as `qip-fabricd` and its mirror write them.
fn fabric_registry() -> Metrics {
    let metrics = fabric_registry_without_a_mirror();
    for series in [
        names::FABRIC_UNDER_REPLICATION_CHECKS,
        names::FABRIC_MIRROR_LAG_CHECKS,
    ] {
        metrics.count(series, labels([("outcome", "within")]));
    }
    metrics
}

/// The registry of a broker that runs no mirror: one good reading of the five
/// series `qip-fabricd` writes on its default path.
fn fabric_registry_without_a_mirror() -> Metrics {
    let metrics = Metrics::new("qip-fabricd");
    metrics.observe_latency_ms(
        names::EVENT_FABRIC_QUORUM_ACK_MS,
        labels([("class", "p1_outcomes"), ("outcome", "committed")]),
        4.0,
    );
    metrics.count(
        names::EVENT_FABRIC_SERVING_CHECKS,
        labels([("outcome", "serving")]),
    );
    metrics.count(
        names::EVENT_FABRIC_GROUP_LAG_CHECKS,
        labels([("outcome", "within")]),
    );
    metrics.count(
        names::EVENT_FABRIC_ARCHIVE_BACKLOG_CHECKS,
        labels([("outcome", "within")]),
    );
    metrics.count(
        names::EVENT_FABRIC_APPEND,
        labels([
            ("stream", "outcomes"),
            ("class", "p1_outcomes"),
            ("outcome", "success"),
        ]),
    );
    metrics
}

/// R12-OBS-9160: the seven objectives the requirement names are declared,
/// each with a target in (0, 1] and each naming the series it reads. None is
/// declared unbuilt any more: under-replication and mirror lag read what the
/// second-region mirror writes (decisions 33.174 and 33.208).
///
/// The failure this prevents: a requirement listing seven objectives with a
/// declaration behind one of them, which reads as covered to anyone counting
/// names and is measured by nothing.
///
/// Mutation: delete the `fabric-consumer-lag` entry from
/// `fabric_objectives` - the length assertion fires.
#[test]
fn the_fabric_declares_seven_objectives_each_with_a_target_and_a_series() {
    use qip_observability::critical_paths::{FABRIC_SERVICE, SourceRule, fabric_objectives};

    let declared = fabric_objectives();
    assert_eq!(
        declared.len(),
        FABRIC_MEASURABLE.len(),
        "the requirement names seven objectives"
    );
    let find = |name: &str| {
        declared
            .iter()
            .find(|path| path.slo.name == name)
            .unwrap_or_else(|| panic!("{name} is not declared"))
    };
    for path in &declared {
        assert_eq!(path.slo.service, FABRIC_SERVICE, "{}", path.slo.name);
        assert!(
            path.slo.target > 0.0 && path.slo.target <= 1.0,
            "{} has no usable target: {}",
            path.slo.name,
            path.slo.target
        );
    }
    for (name, series) in FABRIC_MEASURABLE {
        let path = find(name);
        assert_eq!(path.source_series, series, "{name} reads the wrong series");
        assert!(
            !matches!(path.rule, SourceRule::Unbuilt { .. }),
            "{name} is measurable"
        );
    }
    // Under-replication is the records the mirror has not acknowledged: a
    // ceiling of none, so any outstanding record is the miss.
    let under = find("fabric-partition-under-replication");
    assert_eq!(under.slo.backlog_ceiling, Some(0.0));
    assert!(matches!(
        under.rule,
        SourceRule::CounterOutcome { good: "within" }
    ));
    let mirror = find("fabric-mirror-lag");
    assert!(
        mirror
            .slo
            .backlog_ceiling
            .is_some_and(|ceiling| ceiling > 0.0),
        "mirror lag is judged against a declared ceiling"
    );
    assert_ne!(
        under.source_series, mirror.source_series,
        "two objectives reading one series would be one objective twice"
    );
    let quorum = find("fabric-publish-quorum-p99");
    assert_eq!(quorum.slo.latency_threshold_ms, Some(100.0));
    assert!(
        (quorum.slo.target - 0.99).abs() < 1e-12,
        "a p99 is a 0.99 target"
    );
}

/// R12-OBS-9160's check: each measurable fabric objective reads observed
/// once its series has moved, and the same registry with that one series
/// removed - a deleted recording site - reads it unmeasured: zero
/// observations, and no budget published for a dashboard to read as healthy.
///
/// Mutation: in `CriticalPath::counts`, make the `TotalLessLabelled` arm
/// return `(0, 0)` - the schema reject objective reads unmeasured with its
/// series present and the observed assertion fires.
#[test]
fn each_measurable_fabric_objective_is_observed_and_reads_unmeasured_once_its_series_is_gone() {
    let snapshot = fabric_registry().snapshot();
    let measured = fabric_statuses(&snapshot);
    for (name, series) in FABRIC_MEASURABLE {
        let status = &measured[name];
        assert!(
            status.is_observed(),
            "{name} is unmeasured with {series} recorded"
        );
        assert!(
            status.is_met,
            "{name}: one good reading meets it: {status:?}"
        );

        let mut without = snapshot.clone();
        let before = without.series.len();
        without.series.retain(|s| s.name != series);
        assert!(
            without.series.len() < before,
            "premise: {series} was in the registry"
        );
        let status = &fabric_statuses(&without)[name];
        assert!(
            !status.is_observed(),
            "{name} still reads measured with {series} gone: {status:?}"
        );
        assert_eq!(
            published(status),
            (Some(0.0), None),
            "{name} publishes a budget with no series"
        );
    }
}

/// The schema reject objective is charged for `schema_refused` and for no
/// other refusal on the shared refusal series: a quota refusal is the
/// producer narrowing, not a batch the stream's schema does not admit.
///
/// Mutation: change `values: &["schema_refused"]` in `fabric_objectives` to
/// `&["quota"]` - the quota refusal is charged and the first `is_met`
/// assertion fires.
#[test]
fn the_schema_reject_objective_counts_schema_refusals_and_no_other_reason() {
    let metrics = Metrics::new("qip-fabricd");
    for outcome in ["success", "refused", "refused", "success"] {
        metrics.count(
            names::EVENT_FABRIC_APPEND,
            labels([
                ("stream", "outcomes"),
                ("class", "p1_outcomes"),
                ("outcome", outcome),
            ]),
        );
    }
    metrics.count(
        names::EVENT_FABRIC_REFUSALS,
        labels([("class", "p1_outcomes"), ("reason", "quota")]),
    );
    let status = &fabric_statuses(&metrics.snapshot())["fabric-schema-reject-rate"];
    assert_eq!(status.observations, 4);
    assert!(status.is_met, "a quota refusal is not a schema reject");

    metrics.count(
        names::EVENT_FABRIC_REFUSALS,
        labels([("class", "p1_outcomes"), ("reason", "schema_refused")]),
    );
    metrics.count(
        names::EVENT_FABRIC_REFUSALS,
        labels([("class", "p0_control"), ("reason", "schema_refused")]),
    );
    let status = &fabric_statuses(&metrics.snapshot())["fabric-schema-reject-rate"];
    assert!(
        (status.achieved - 0.5).abs() < 1e-12,
        "two schema refusals in four produces, across classes: {status:?}"
    );
    assert!(!status.is_met);
}

/// Partition under-replication and mirror lag are read from what the
/// second-region mirror writes. A broker that runs no mirror records neither
/// series, so both read unmeasured on it - while every other fabric objective
/// is measured - and read observed once a mirror pass has recorded. A reading
/// with records still unacknowledged is the miss: it is observed and burns
/// the under-replication budget, and a reading with none is met.
///
/// Mutation: in `fabric_objectives`, point `fabric-mirror-lag` at
/// `names::EVENT_FABRIC_APPEND` under `CounterExcluding { bad: &[] }` -
/// inventing a series for it - and the no-mirror observations assertion
/// fires; swap `good: "within"` for `good: "over"` on under-replication and
/// the met/missed assertions fire.
#[test]
fn the_mirror_fed_fabric_objectives_read_unmeasured_without_a_mirror_and_observed_with_one() {
    let without = fabric_statuses(&fabric_registry_without_a_mirror().snapshot());
    for (name, _) in FABRIC_MEASURABLE {
        if FABRIC_MIRROR_FED.contains(&name) {
            continue;
        }
        assert!(
            without[name].is_observed(),
            "premise: the registry measures {name}"
        );
    }
    for name in FABRIC_MIRROR_FED {
        let status = &without[name];
        assert_eq!(status.observations, 0, "{name} has a reading");
        assert_eq!(
            published(status),
            (Some(0.0), None),
            "{name} publishes a budget with nothing to measure it"
        );
    }
    let with = fabric_statuses(&fabric_registry().snapshot());
    for name in FABRIC_MIRROR_FED {
        assert!(with[name].is_observed(), "{name} unmeasured with a mirror");
        assert!(with[name].is_met, "{name}: one good reading meets it");
    }

    // One reading with records outstanding, beside one with none: half the
    // under-replication readings missed, against a 99.9% target.
    let behind = fabric_registry();
    behind.count(
        names::FABRIC_UNDER_REPLICATION_CHECKS,
        labels([("outcome", "over")]),
    );
    let status = &fabric_statuses(&behind.snapshot())["fabric-partition-under-replication"];
    assert_eq!(status.observations, 2);
    assert!(
        !status.is_met,
        "a reading with unacknowledged records did not count against the objective: {status:?}"
    );
}

/// R12-OBS-9164: the three AI objectives beyond freshness and the queue.
/// Failure prevented: an objective declared with a target and a series that
/// nothing reads, so it evaluates met on zero observations. Owner decisions
/// 33.209/33.210 set calibration drift's target at 0.99 per week and make
/// quantum/classical delta a 1.00 ratio of harvested quantum results that
/// carry their classical baseline (`with_baseline`), with the signed delta
/// reported and not required to be positive. Until 2026-11-29 the agent
/// tool-failure objective was declared unbuilt and this test asserted it
/// stayed unmeasured; owner decision 11 names its source, the access records
/// of journaled agent runs, so it is read like the others: `granted` is good,
/// `denied` and `budget_refused` are bad.
#[test]
fn the_ai_objectives_read_unmeasured_until_their_series_is_recorded() {
    use qip_observability::critical_paths::{SourceRule, ai_objectives, evaluate_ai};
    let declared = ai_objectives();
    let calibration_path = declared
        .iter()
        .find(|path| path.slo.name == "calibration-drift")
        .expect("the calibration objective is declared");
    assert!((calibration_path.slo.target - 0.99).abs() < 1e-12);
    assert_eq!(calibration_path.source_series, names::CALIBRATION_CHECKS);
    assert!(matches!(
        calibration_path.rule,
        SourceRule::CounterOutcome { good: "within" }
    ));
    let delta_path = declared
        .iter()
        .find(|path| path.slo.name == "quantum-classical-delta")
        .expect("the delta objective is declared");
    assert!((delta_path.slo.target - 1.0).abs() < 1e-12);
    assert_eq!(delta_path.slo.ratio_floor, Some(1.0));
    assert_eq!(delta_path.source_series, names::QUANTUM_CLASSICAL_CHECKS);
    assert!(matches!(
        delta_path.rule,
        SourceRule::CounterOutcome {
            good: "with_baseline"
        }
    ));

    let metrics = Metrics::new("test");
    let before = evaluate_ai(&metrics.snapshot());
    assert_eq!(before.len(), declared.len());
    assert!(before.iter().all(|s| !s.is_observed()), "premise");

    metrics.increment(
        names::CALIBRATION_CHECKS,
        labels([("outcome", "within")]),
        3,
    );
    metrics.count(names::CALIBRATION_CHECKS, labels([("outcome", "breached")]));
    metrics.count(
        names::QUANTUM_CLASSICAL_CHECKS,
        labels([("outcome", "missing_baseline")]),
    );
    metrics.increment(
        names::QUANTUM_CLASSICAL_CHECKS,
        labels([("outcome", "with_baseline")]),
        3,
    );

    let after = evaluate_ai(&metrics.snapshot());
    let calibration = status_of(&after, "calibration-drift");
    assert_eq!(calibration.observations, 4);
    assert!((calibration.achieved - 0.75).abs() < 1e-12);
    assert!(!calibration.is_met);
    let delta = status_of(&after, "quantum-classical-delta");
    assert_eq!(delta.observations, 4);
    assert!((delta.achieved - 0.75).abs() < 1e-12);
    assert!(!delta.is_met, "a missing baseline must miss ratio 1.00");
    // Premise: nothing has recorded a tool call yet, so the objective is
    // unmeasured rather than met.
    assert!(!status_of(&after, "agent-tool-failure").is_observed());

    metrics.increment(
        names::AGENT_TOOL_CALLS,
        labels([("outcome", "granted")]),
        98,
    );
    metrics.count(names::AGENT_TOOL_CALLS, labels([("outcome", "denied")]));
    metrics.count(
        names::AGENT_TOOL_CALLS,
        labels([("outcome", "budget_refused")]),
    );
    let tools = evaluate_ai(&metrics.snapshot());
    let failure = status_of(&tools, "agent-tool-failure");
    assert_eq!(failure.observations, 100);
    assert!(
        (failure.achieved - 0.98).abs() < 1e-12,
        "{}",
        failure.achieved
    );
    assert!(!failure.is_met, "0.98 is under the 0.99 target");
}

/// R12-OBS-9164, owner decisions 33.209/33.210: the calibration target is
/// 0.99 per week (0.96 misses it even though it cleared the borrowed 0.95),
/// and the delta objective meets its 1.00 ratio only when every harvested
/// quantum result carries its baseline; a reported negative delta is not a
/// missing baseline.
#[test]
fn the_ai_objective_targets_are_the_owner_set_figures() {
    use qip_observability::critical_paths::evaluate_ai;

    let calibration_with = |within: u64, breached: u64| {
        let metrics = Metrics::new("test");
        metrics.increment(
            names::CALIBRATION_CHECKS,
            labels([("outcome", "within")]),
            within,
        );
        metrics.increment(
            names::CALIBRATION_CHECKS,
            labels([("outcome", "breached")]),
            breached,
        );
        evaluate_ai(&metrics.snapshot())
            .into_iter()
            .find(|status| status.slo.name == "calibration-drift")
            .expect("the calibration objective is declared")
    };
    let at_target = calibration_with(99, 1);
    assert!((at_target.achieved - 0.99).abs() < 1e-12);
    assert!(at_target.is_met, "0.99 must meet the owner target");
    let above_borrowed = calibration_with(96, 4);
    assert!((above_borrowed.achieved - 0.96).abs() < 1e-12);
    assert!(
        !above_borrowed.is_met,
        "0.96 cleared the borrowed 0.95 target but must miss 0.99"
    );

    let delta_with = |with_baseline: u64, missing_baseline: u64| {
        let metrics = Metrics::new("test");
        metrics.increment(
            names::QUANTUM_CLASSICAL_CHECKS,
            labels([("outcome", "with_baseline")]),
            with_baseline,
        );
        metrics.increment(
            names::QUANTUM_CLASSICAL_CHECKS,
            labels([("outcome", "missing_baseline")]),
            missing_baseline,
        );
        evaluate_ai(&metrics.snapshot())
            .into_iter()
            .find(|status| status.slo.name == "quantum-classical-delta")
            .expect("the delta objective is declared")
    };
    let all_baselined = delta_with(4, 0);
    assert!((all_baselined.achieved - 1.0).abs() < 1e-12);
    assert!(all_baselined.is_met);
    let one_missing = delta_with(3, 1);
    assert!((one_missing.achieved - 0.75).abs() < 1e-12);
    assert!(
        !one_missing.is_met,
        "one harvested result without a baseline must miss ratio 1.00"
    );
}

/// R12-OBS-7123: the fast brain evaluates the market-data-freshness objective
/// on its own observe-minus-event age series, at the same ceiling the edge node
/// evaluates. The failure this prevents: the objective bound only to
/// `EDGE_BOOK_AGE_MS` on edge-node, so the fast brain's age fed no objective
/// and a stalled feed there breached nothing.
///
/// Mutation: point `fastbrain_objectives` at `EDGE_BOOK_AGE_MS` or change its
/// rule from `LatencyUnder`; the source-series or ceiling assertion fails.
#[test]
fn the_fast_brains_market_data_freshness_objective_reads_its_own_series_at_the_same_ceiling() {
    use qip_observability::critical_paths::{
        FASTBRAIN_SERVICE, SourceRule, critical_path_slos, evaluate_fastbrain, fastbrain_objectives,
    };
    let paths = fastbrain_objectives();
    assert_eq!(paths.len(), 1, "one fast-brain objective");
    let fast = &paths[0];
    let edge = critical_path_slos()
        .into_iter()
        .find(|path| path.slo.name == "market-data-freshness")
        .expect("the edge node's market-data-freshness path");
    assert_eq!(fast.slo.name, "market-data-freshness");
    assert_eq!(fast.slo.service, FASTBRAIN_SERVICE);
    assert_eq!(fast.source_series, names::FASTBRAIN_MARKET_DATA_AGE_MS);
    assert_eq!(fast.rule, SourceRule::LatencyUnder);
    assert_eq!(
        fast.slo.latency_threshold_ms, edge.slo.latency_threshold_ms,
        "the fast brain evaluates the same 1000 ms ceiling as the edge node"
    );
    assert_eq!(fast.slo.latency_threshold_ms, Some(1000.0));
    assert!((fast.slo.target - edge.slo.target).abs() < 1e-12);
    assert_eq!(fast.slo.window, edge.slo.window);

    let metrics = Metrics::new("fastbrain");
    assert!(
        !status_of(
            &evaluate_fastbrain(&metrics.snapshot()),
            "market-data-freshness"
        )
        .is_observed(),
        "premise: nothing recorded reads unmeasured"
    );
    metrics.observe_latency_ms(names::FASTBRAIN_MARKET_DATA_AGE_MS, labels([]), 900.0);
    metrics.observe_latency_ms(names::FASTBRAIN_MARKET_DATA_AGE_MS, labels([]), 1200.0);
    let evaluated = evaluate_fastbrain(&metrics.snapshot());
    let status = status_of(&evaluated, "market-data-freshness");
    assert_eq!(status.observations, 2);
    assert!((status.achieved - 0.5).abs() < 1e-12, "{}", status.achieved);
    assert!(!status.is_met, "a reading over 1000 ms was reported met");
}
