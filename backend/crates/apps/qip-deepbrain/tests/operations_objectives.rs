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

use qip_core::{Context, Duration, Timestamp};
use qip_deepbrain::operations::{Incident, IterationFacts, Operations};
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_observability::aiops::Severity;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::LimitSet;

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
