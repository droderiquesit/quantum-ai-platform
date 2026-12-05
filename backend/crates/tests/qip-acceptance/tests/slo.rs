//! §49.1's targets, checked against the values that claim to carry them.
//!
//! This suite exists because the objectives were prose. `slo.rs` shipped a
//! `Slo` type, eight default objectives and an `evaluate`, and
//! `grep -rln 'Slo::availability\|Slo::latency\|default_slos' backend/crates
//! --include=*.rs` printed exactly two paths — the module and its own unit
//! test. None of the eight was a §49.1 target. So the section stating what the
//! platform must achieve had nothing asserting it and nothing able to
//! contradict it, which is indistinguishable from not having targets.
//!
//! What this file can and cannot do is worth stating plainly, because the
//! difference is the whole value of it.
//!
//! * It **can** assert that the declared set is §49.1's set, that each target
//!   is the blueprint's own figure, and that an objective nothing measured is
//!   never reported as achieved. Those are properties of the declaration and
//!   hold on any machine.
//! * It **cannot** measure most of the targets. Four are ratios over
//!   wall-clock time on a node that does not exist. The rest need a driven
//!   system this suite does not stand up, and the two latency percentiles are
//!   deliberately not asserted here at all — see the note on that below.
//!
//! An honest partial is the point. A suite that evaluated fifteen objectives
//! against no observations would report all fifteen met, which is worse than
//! reporting none.

// See the note in `acceptance.rs`: in a test the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]

use qip_observability::slo::{
    BLUEPRINT_SLOS_NEEDING_A_DEPLOYMENT, Slo, SloWindow, blueprint_slos, default_slos,
};

/// §49.1's rows, as the blueprint states them, paired with the objective name
/// that must carry each and the target that must be on it.
///
/// Transcribed from
/// `awk '/^49\.1 /{f=1} f&&/^49\.2 /{exit} f'
/// docs/architecture/algorik-blueprint-v10.1-source.md`.
/// Fifteen entries for fourteen rows: "Cycle completion — Path 1 / Path 2"
/// states two targets and is two objectives here.
const BLUEPRINT_ROWS: &[(&str, f64)] = &[
    ("node-availability-market-hours", 0.999),
    ("strategy-evaluation-p99", 0.99),
    ("wire-to-first-order-p99", 0.99),
    ("belief-calibration-within-tolerance", 1.0),
    ("netting-ratio", 1.0),
    ("cycle-completion-path-1", 0.97),
    ("cycle-completion-path-2", 0.93),
    ("arrival-dispersion-p99", 0.99),
    ("quote-message-to-trade-within-venue-requirement", 1.0),
    ("mirror-drift-inside-soft-band", 0.95),
    ("live-versus-holdout-consistency", 0.80),
    ("mark-staleness-zero-past-limit", 1.0),
    ("effective-breadth-above-floor", 1.0),
    ("reconciliation-breaks-zero-unexplained", 1.0),
    ("unauthorised-transfers-reaching-execution-zero", 1.0),
];

fn named<'a>(slos: &'a [Slo], name: &str) -> &'a Slo {
    slos.iter()
        .find(|slo| slo.name == name)
        .unwrap_or_else(|| panic!("§49.1 declares no objective named {name}"))
}

#[test]
fn every_row_of_section_49_1_is_declared_as_an_objective_with_its_own_target() {
    let declared = blueprint_slos();
    // Premise: the set is non-empty and is not the eight that shipped before.
    // Without this the loop below would pass vacuously on an empty vector,
    // which is the exact failure mode this suite was written to end.
    assert!(!declared.is_empty(), "§49.1 declares no objectives at all");
    assert_eq!(
        declared.len(),
        BLUEPRINT_ROWS.len(),
        "§49.1 has {} objectives across its fourteen rows; the declaration has {}. \
         A row dropped from the declaration is a target nothing can miss",
        BLUEPRINT_ROWS.len(),
        declared.len()
    );

    for (name, target) in BLUEPRINT_ROWS {
        let slo = named(&declared, name);
        assert!(
            (slo.target - target).abs() < 1e-12,
            "{name} must carry §49.1's own figure of {target}, not {}. A target \
             loosened in the declaration is a target loosened everywhere, and \
             nothing outside this assertion would notice",
            slo.target
        );
    }
}

#[test]
fn the_percentile_rows_carry_their_thresholds_in_the_unit_the_blueprint_states() {
    // §49.1 states three percentile bounds, in two different units: 90 µs for
    // strategy evaluation, 1.3 ms and 1.5 ms for the other two. `Slo` holds
    // milliseconds, so 90 µs is 0.09. The conversion is the thing most likely
    // to be got wrong by a factor of a thousand, and a factor of a thousand on
    // a latency ceiling is a ceiling that can never fire.
    let declared = blueprint_slos();
    for (name, threshold_ms) in [
        ("strategy-evaluation-p99", 0.09),
        ("wire-to-first-order-p99", 1.3),
        ("arrival-dispersion-p99", 1.5),
    ] {
        let slo = named(&declared, name);
        let got = slo
            .latency_threshold_ms
            .unwrap_or_else(|| panic!("{name} is a percentile bound and carries no threshold"));
        assert!(
            (got - threshold_ms).abs() < 1e-12,
            "{name} must bound at {threshold_ms}ms, not {got}ms"
        );
        assert!(
            (slo.target - 0.99).abs() < 1e-12,
            "{name} is a p99, so its target is 0.99 and not {}",
            slo.target
        );
    }
}

#[test]
fn the_netting_ratio_objective_carries_the_floor_as_a_number() {
    // "Netting ratio — above 1.5". Held as a number rather than in the
    // description, because a figure that lives only in prose is a figure
    // nothing can check and an edit can move it without a test noticing.
    let declared = blueprint_slos();
    let slo = named(&declared, "netting-ratio");
    let floor = slo
        .ratio_floor
        .expect("the netting-ratio objective must carry §49.1's floor as a value");
    assert!(
        (floor - 1.5).abs() < 1e-12,
        "§49.1 puts the netting ratio above 1.5, not {floor}"
    );
    // The premise that makes the assertion above mean something: no other
    // objective carries a ratio floor, so this one is not passing because the
    // field happens to be populated everywhere.
    let carrying: Vec<&str> = declared
        .iter()
        .filter(|s| s.ratio_floor.is_some())
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(carrying, vec!["netting-ratio"]);
}

#[test]
fn an_objective_nothing_measured_is_never_reported_as_achieved() {
    // The defect this guards is the one `MaxExpectedShortfall` already shipped
    // here once: a control that reads as protection while the state it
    // consults is always empty. `evaluate(0, 0)` reports `is_met`, on purpose,
    // so a quiet window does not page — which means `is_met` alone cannot
    // distinguish an objective achieved from one never measured. Four of these
    // fifteen have no way to be measured at all until something is deployed.
    let declared = blueprint_slos();
    let mut checked = 0;
    for slo in &declared {
        let status = slo.evaluate(0, 0);
        assert!(
            status.is_met,
            "{}: the no-data arm still reports met, and a change to that would \
             page on every quiet window",
            slo.name
        );
        assert!(
            !status.is_observed(),
            "{}: nothing was measured, so nothing may say it was",
            slo.name
        );
        assert!(
            !status.is_page_worthy(),
            "{}: no data must not page",
            slo.name
        );
        checked += 1;
    }
    assert_eq!(checked, BLUEPRINT_ROWS.len(), "every objective was checked");

    // And the discriminator is real rather than always false: an objective
    // that *was* measured reports observed.
    let measured = named(&declared, "netting-ratio").evaluate(100, 100);
    assert!(
        measured.is_observed(),
        "a measured objective must read observed"
    );
    assert!(measured.is_met);
}

#[test]
fn the_objectives_needing_a_deployment_are_named_and_are_a_strict_subset() {
    // Naming the gap as a value rather than a sentence. These four are ratios
    // over wall-clock time on a node that does not exist — `execution_nodes =
    // {}` in every environment — so no fixture produces one, and a summary
    // that folded them in with the rest would report four objectives met
    // having measured none of them.
    let declared = blueprint_slos();
    assert!(
        !BLUEPRINT_SLOS_NEEDING_A_DEPLOYMENT.is_empty(),
        "the premise: there is a gap, and it is named"
    );
    for name in BLUEPRINT_SLOS_NEEDING_A_DEPLOYMENT {
        assert!(
            declared.iter().any(|slo| slo.name == *name),
            "{name} is listed as needing a deployment but is not a declared objective; \
             a gap naming something that does not exist is not a record of anything"
        );
    }
    // Strict subset: if every objective needed a deployment, the list would be
    // a restatement of the set rather than a finding about part of it.
    assert!(
        BLUEPRINT_SLOS_NEEDING_A_DEPLOYMENT.len() < declared.len(),
        "every objective cannot need a deployment, or the distinction says nothing"
    );
}

#[test]
fn the_shipped_service_objectives_and_the_blueprint_objectives_stay_distinct() {
    // `default_slos()` is the platform's own per-service set and predates
    // §49.1 being written down. They are different things with different
    // windows, and merging them would let a §49.1 target be satisfied by an
    // unrelated service objective that happens to share a name.
    let shipped = default_slos();
    let blueprint = blueprint_slos();
    assert!(
        !shipped.is_empty() && !blueprint.is_empty(),
        "both sets exist"
    );
    for slo in &blueprint {
        assert!(
            !shipped.iter().any(|other| other.name == slo.name),
            "{} appears in both sets; a §49.1 target must not be met by a \
             service objective wearing the same name",
            slo.name
        );
    }
}

#[test]
fn a_missed_blueprint_target_is_actually_reported_as_missed() {
    // The assertions above are about the declaration. This one is about the
    // arithmetic: a target that cannot be missed is not a target. §49.1's
    // zero-tolerance rows are the sharpest case — one reconciliation break
    // must miss an objective whose target is 1.0.
    let declared = blueprint_slos();
    let zero_tolerance = named(&declared, "reconciliation-breaks-zero-unexplained");
    assert!(
        (zero_tolerance.target - 1.0).abs() < 1e-12,
        "the premise: this objective admits no failures at all"
    );

    let clean = zero_tolerance.evaluate(1_000, 1_000);
    assert!(clean.is_met, "a window with no breaks meets the objective");

    let one_break = zero_tolerance.evaluate(999, 1_000);
    assert!(
        !one_break.is_met,
        "one unexplained reconciliation break is severity one in §49.1, and an \
         objective that survived it would be measuring nothing"
    );
    // Exactly 1.0, not more: a target of 1.0 leaves no budget to divide by, so
    // `evaluate` saturates rather than reporting a ratio against zero. The
    // assertion is written `>=` deliberately — asserting `> 1.0` here failed,
    // and the failure was this test being wrong about the arithmetic, not the
    // arithmetic being wrong.
    assert!(
        one_break.budget_consumed >= 1.0,
        "a zero-tolerance objective has no error budget to spend, consumed {}",
        one_break.budget_consumed
    );
    assert!(
        clean.budget_consumed < 1.0,
        "the premise for the line above: a clean window has not exhausted it"
    );

    // And a target below 1.0 tolerates what this one does not, so the
    // strictness above belongs to the target and not to `evaluate`.
    let tolerant = named(&declared, "live-versus-holdout-consistency");
    assert!(
        tolerant.evaluate(850, 1_000).is_met,
        "§49.1 asks 80 percent of funded strategies to sit within band, so 85 \
         percent meets it"
    );
}

#[test]
fn every_blueprint_objective_names_a_window_and_a_service() {
    // An objective with no window is a rate over an unstated period, and an
    // objective with no service is a target nobody owns. Both read as
    // measurement and neither can be acted on.
    let declared = blueprint_slos();
    assert!(!declared.is_empty(), "the premise: there are objectives");
    for slo in &declared {
        assert!(!slo.service.is_empty(), "{} names no service", slo.name);
        assert!(
            !slo.description.is_empty(),
            "{} has no description",
            slo.name
        );
        assert!(
            slo.window.hours() > 0.0,
            "{} has a window of no length",
            slo.name
        );
        assert!(
            (0.0..=1.0).contains(&slo.target),
            "{} has a target of {}, which is not a fraction",
            slo.name,
            slo.target
        );
    }
    // The windows actually differ: percentile objectives are hourly and the
    // slower ones are not, so `SloWindow` is carrying information rather than
    // being the same value fifteen times.
    assert!(
        declared.iter().any(|s| s.window == SloWindow::Hour),
        "no objective is measured hourly"
    );
    assert!(
        declared.iter().any(|s| s.window != SloWindow::Hour),
        "every objective is hourly, so the window distinguishes nothing"
    );
}

#[test]
fn reflex_component_slos_are_declared_with_correct_targets() {
    // OBS-031: Five Reflex critical-path SLOs are formally declared:
    // decision latency p99 and p99.9, venue round-trip time, stale-book age,
    // and risk-gate latency. Additionally, dropped feed messages are tracked.
    use qip_observability::slo::default_slos;

    let declared = default_slos();
    let reflex_slos = [
        ("decision-latency-p99", 0.99, Some(10.0)),
        ("decision-latency-p99.9", 0.999, Some(20.0)),
        ("venue-round-trip-time-p99", 0.99, Some(50.0)),
        ("stale-book-age-max", 1.0, Some(5000.0)),
        ("risk-gate-latency-p99", 0.99, Some(1.0)),
        ("dropped-feed-messages-zero", 1.0, None),
    ];

    for (name, target, threshold_ms) in &reflex_slos {
        let slo = declared
            .iter()
            .find(|s| s.name == *name && s.service == "reflex")
            .unwrap_or_else(|| panic!("OBS-031 requires {name} to be declared for reflex"));
        assert!(
            (slo.target - target).abs() < 1e-12,
            "{name} must carry target {target}, not {}",
            slo.target
        );
        if let Some(threshold) = threshold_ms {
            let got = slo
                .latency_threshold_ms
                .unwrap_or_else(|| panic!("{name} must carry latency threshold {threshold}ms"));
            assert!(
                (got - threshold).abs() < 1e-12,
                "{name} must bound at {threshold}ms, not {got}ms"
            );
        }
    }
}

/// Code lines of a Rust source, with `//` prose dropped, so a recording site
/// named in a comment is not mistaken for one that runs.
fn code_of(relative: &str) -> String {
    qip_acceptance::read(relative)
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn fabric_backlog_and_ledger_reconciliation_are_product_objectives_backed_by_recorded_series() {
    // OBS-9157: both were infrastructure metrics only — an archive-lag gauge
    // and a break counter — with no target anything could be measured
    // against. Each objective must be declared with its target, and the
    // series behind it must have a production recording site; a declared
    // objective over a series nothing writes is a target that can never be
    // missed.
    let shipped = default_slos();
    let fabric = shipped
        .iter()
        .find(|s| s.name == "fabric-archive-backlog")
        .unwrap_or_else(|| panic!("the Fabric backlog must be a declared objective"));
    assert_eq!(fabric.service, "fabric");
    assert!((fabric.target - 0.99).abs() < 1e-12, "{}", fabric.target);
    assert_eq!(
        fabric.backlog_ceiling,
        Some(2.0),
        "the ceiling must be a number on the objective, not a word in its description"
    );
    // A whole statement, not a substring: `contains` also matched the call
    // inside a comment or a longer identifier, so a deleted recording site
    // that left a mention behind still passed.
    assert!(
        code_of("backend/crates/apps/qip-fabricd/src/archiver.rs")
            .lines()
            .any(|line| line.trim() == "telemetry.archive_lag(unarchived);"),
        "nothing in qip-fabricd's archiver records the archive backlog the objective reads"
    );
    // And the objective is evaluated, by the recorder that measures the lag,
    // from the one constructor the declaration also uses.
    assert_eq!(fabric, &qip_observability::slo::fabric_archive_backlog());
    //
    // Since R12-OBS-9160 the backlog is one of the fabric's seven objectives:
    // recording the lag evaluates them all (`archive_lag` calls
    // `evaluate_objectives`, which records every `fabric_objectives()`
    // status), and that list seats this same constructor. Each link is held
    // as a whole statement, so deleting any one of them fails here.
    let telemetry = code_of("backend/crates/apps/qip-fabricd/src/telemetry.rs");
    let archive_lag = telemetry
        .split("pub fn archive_lag(")
        .nth(1)
        .and_then(|rest| rest.split("\n    pub fn ").next())
        .unwrap_or_else(|| panic!("qip-fabricd's telemetry has no archive_lag"));
    assert!(
        archive_lag
            .lines()
            .any(|line| line.trim() == "self.evaluate_objectives();"),
        "qip-fabricd records the lag and evaluates no objective from it"
    );
    assert!(
        telemetry
            .lines()
            .any(|line| line.trim() == "critical_paths::record(&self.metrics, &statuses);")
            && telemetry
                .lines()
                .any(|line| line.trim()
                    == "let statuses: Vec<_> = critical_paths::fabric_objectives()"),
        "qip-fabricd evaluates objectives other than the fabric's declared ones"
    );
    assert!(
        code_of("backend/crates/libs/qip-observability/src/critical_paths.rs")
            .lines()
            .any(|line| line.trim() == "crate::slo::fabric_archive_backlog(),"),
        "the fabric's objectives no longer seat the archive-backlog constructor"
    );

    let ledger = named(&blueprint_slos(), "reconciliation-breaks-zero-unexplained").clone();
    assert!((ledger.target - 1.0).abs() < 1e-12);
    assert!(
        code_of("backend/crates/runtime/qip-kernel/src/platform.rs")
            .contains("crate::blueprint_objectives::RECONCILIATION_BREAKS_ZERO,"),
        "nothing in the kernel feeds the reconciliation objective"
    );
}

#[test]
fn order_fill_integrity_is_a_declared_objective_the_kernel_feeds() {
    // OBS-7125: fills on orders nobody sent were a halt and a counter, never
    // an objective. It is declared with a zero-tolerance target and fed where
    // a cell's report is settled.
    let shipped = default_slos();
    let integrity = shipped
        .iter()
        .find(|s| s.name == "order-fill-integrity")
        .unwrap_or_else(|| panic!("order/fill integrity must be a declared objective"));
    assert!(
        (integrity.target - 1.0).abs() < 1e-12,
        "{}",
        integrity.target
    );
    assert!(
        code_of("backend/crates/runtime/qip-kernel/src/platform.rs")
            .contains("crate::blueprint_objectives::ORDER_FILL_INTEGRITY,"),
        "nothing in the kernel feeds the order/fill integrity objective"
    );
}

/// R12-OBS-9161: the service objectives are declared against the golden
/// signals the deep brain records, and each reads measured the moment its
/// series moves. Before them the golden names were recorded and charted and
/// no objective was declared on any of them, so a service could be slow,
/// failing and saturated with every objective unmeasured and met.
///
/// Mutation: change the error-rate rule to `CounterExcluding` on the
/// requests series (so errors are never subtracted) - the error-rate
/// assertion reads 1.0 and fails. Mutation: delete the
/// `SERVICE_SATURATION_CHECKS` count in `GoldenSignals::saturation` - the
/// saturation objective stays unmeasured and the observation assertion fails.
#[test]
fn the_service_objectives_are_declared_on_the_golden_signals_and_measured_when_their_series_move() {
    use qip_observability::Metrics;
    use qip_observability::critical_paths::{
        NOT_APPLICABLE_SERVICE_OBJECTIVES, SERVICE_ERROR_OBJECTIVE, SERVICE_LATENCY_OBJECTIVE,
        SERVICE_SATURATION_OBJECTIVE, evaluate_where, service_objectives,
    };
    use qip_observability::golden::{GoldenSignals, Outcome};
    use std::sync::Arc;

    let declared = service_objectives();
    for name in [
        SERVICE_LATENCY_OBJECTIVE,
        SERVICE_ERROR_OBJECTIVE,
        SERVICE_SATURATION_OBJECTIVE,
    ] {
        assert!(
            declared
                .iter()
                .any(|path| path.slo.name == name && path.slo.service == "deepbrain"),
            "{name} is not a declared deep-brain objective"
        );
    }
    assert!(
        NOT_APPLICABLE_SERVICE_OBJECTIVES
            .iter()
            .any(|(name, why)| *name == "pod-disruption" && why.contains("Cloud Run")),
        "pod disruption is not marked not applicable to Cloud Run by name"
    );

    let metrics = Arc::new(Metrics::new("deepbrain"));
    let read = || {
        evaluate_where(&metrics.snapshot(), |path| {
            path.slo.service == "deepbrain" && declared.iter().any(|d| d.slo.name == path.slo.name)
        })
    };
    let status = |name: &str| {
        read()
            .into_iter()
            .find(|s| s.slo.name == name)
            .unwrap_or_else(|| panic!("{name} was not evaluated"))
    };
    for name in [
        SERVICE_LATENCY_OBJECTIVE,
        SERVICE_ERROR_OBJECTIVE,
        SERVICE_SATURATION_OBJECTIVE,
    ] {
        assert_eq!(
            status(name).observations,
            0,
            "premise: {name} is unmeasured"
        );
    }

    let golden = GoldenSignals::new(Arc::clone(&metrics));
    golden.finished(10.0, Outcome::Served);
    golden.finished(20.0, Outcome::Served);
    golden.finished(30.0, Outcome::Served);
    golden.finished(5_000.0, Outcome::Failed);
    golden
        .saturation(0.5, 1.0)
        .unwrap_or_else(|e| panic!("{e}"));
    golden
        .saturation(1.5, 1.0)
        .unwrap_or_else(|e| panic!("{e}"));

    let latency = status(SERVICE_LATENCY_OBJECTIVE);
    assert_eq!(latency.observations, 4);
    assert!((latency.achieved - 0.75).abs() < 1e-12, "{latency:?}");
    let errors = status(SERVICE_ERROR_OBJECTIVE);
    assert_eq!(errors.observations, 4);
    assert!((errors.achieved - 0.75).abs() < 1e-12, "{errors:?}");
    assert!(!errors.is_met);
    let saturation = status(SERVICE_SATURATION_OBJECTIVE);
    assert_eq!(saturation.observations, 2);
    assert!((saturation.achieved - 0.5).abs() < 1e-12, "{saturation:?}");
}

/// Mutations fired 2026-12-04 (R12-OBS-7127), each against
/// `blueprint_slos`: the objective removed (left 0, right 1), declared twice
/// (left 2), its window stretched to a month (left `Month`, right `Day`) and
/// its target eased to 0.99 ("any break is severity one").
#[test]
fn the_reconciliation_objective_is_declared_once_with_a_daily_window_and_a_zero_tolerance_target() {
    // Premise: the set is non-empty, so the filter below cannot pass on an
    // empty vector.
    let declared = blueprint_slos();
    assert!(!declared.is_empty(), "§49.1 declares no objectives at all");

    // Exact-name match, not `contains`: "reconciliation" is a substring of
    // other names and a loose match would let a renamed objective stand in.
    let matching: Vec<&Slo> = declared
        .iter()
        .filter(|slo| slo.name == "reconciliation-breaks-zero-unexplained")
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "exactly one reconciliation objective must be declared; none means a \
         target nothing can miss, two means one of them is unreviewed"
    );
    let slo = matching[0];
    assert!(
        (slo.target - 1.0).abs() < 1e-12,
        "any break is severity one"
    );
    assert_eq!(
        slo.window,
        SloWindow::Day,
        "a window stretched to a month lets a day of breaks average away"
    );
}
