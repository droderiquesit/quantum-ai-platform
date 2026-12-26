//! R13-OBS-11045: the four v13.0 planes declare SLOs, export them and alert
//! on breach; unmeasured is never green.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_release_assurance::slo::{Comparator, Measurement, OBJECTIVES, Plane, SloStatus, evaluate};

fn compliant_measurements() -> Vec<Measurement> {
    OBJECTIVES
        .iter()
        .map(|objective| Measurement::observed(objective.plane, objective.metric, objective.target))
        .collect()
}

fn breaching_value(objective: &qip_release_assurance::slo::Objective) -> Decimal {
    match objective.comparator {
        Comparator::AtMost => objective.target + Decimal::ONE,
        Comparator::AtLeast => {
            let step = Decimal::parse("0.01").unwrap();
            objective.target - step
        }
    }
}

#[test]
fn all_four_planes_declare_the_objectives_the_blueprint_names() {
    let required: [(Plane, &[&str]); 4] = [
        (
            Plane::Ingestion,
            &[
                "coverage_ratio",
                "freshness_lag_seconds",
                "fetch_parse_error_rate",
                "quarantine_count",
                "cost_per_useful_evidence_usd",
            ],
        ),
        (
            Plane::MoneyEngine,
            &[
                "subledger_ledger_reconciliation_breaks",
                "attribution_residual_usd",
                "reporting_lag_seconds",
                "cost_to_income_accuracy_ratio",
                "loss_budget_stop_latency_ms",
            ],
        ),
        (
            Plane::Quantum,
            &[
                "queue_wait_seconds",
                "timeout_cancel_rate",
                "cost_per_verified_candidate_usd",
                "candidates_beating_classical_share",
            ],
        ),
        (
            Plane::FrontierAi,
            &[
                "role_call_latency_ms",
                "cost_per_call_usd",
                "cost_per_task_usd",
                "refusal_error_rate",
                "prompt_injection_suite_pass_ratio",
                "registry_expiry_count",
            ],
        ),
    ];

    assert_eq!(
        OBJECTIVES.len(),
        20,
        "the declared objective list is the one the tests enumerate"
    );
    let mut seen: std::collections::BTreeSet<(Plane, &str)> = std::collections::BTreeSet::new();
    for objective in &OBJECTIVES {
        assert!(
            seen.insert((objective.plane, objective.metric)),
            "duplicate objective {}/{}",
            objective.plane.as_str(),
            objective.metric
        );
        assert!(!objective.window.trim().is_empty());
        assert!(!objective.description.trim().is_empty());
        assert!(objective.target >= Decimal::ZERO);
        assert!(objective.error_budget >= Decimal::ZERO);
        assert!(objective.error_budget <= Decimal::ONE);
    }
    for (plane, metrics) in required {
        for metric in metrics {
            assert!(
                OBJECTIVES
                    .iter()
                    .any(|objective| objective.plane == plane && objective.metric == *metric),
                "plane {} is missing objective {metric}",
                plane.as_str()
            );
            assert_eq!(
                Plane::ALL.iter().filter(|p| **p == plane).count(),
                1,
                "plane {} is declared once",
                plane.as_str()
            );
        }
    }
    for plane in Plane::ALL {
        assert!(
            OBJECTIVES.iter().any(|objective| objective.plane == plane),
            "every plane declares at least one objective"
        );
        assert!(!plane.as_str().is_empty());
    }
}

#[test]
fn each_declared_objective_is_exported_with_status_and_alert_series() {
    let report = evaluate(&compliant_measurements()).expect("compliant measurements evaluate");
    assert_eq!(report.evaluations().len(), OBJECTIVES.len());
    let exported = report.export();
    assert_eq!(
        exported.matches("qip_slo{").count(),
        OBJECTIVES.len(),
        "every objective has one value series"
    );

    for objective in &OBJECTIVES {
        let plane = objective.plane.as_str();
        let metric = objective.metric;
        let evaluation = report
            .get(objective.plane, metric)
            .unwrap_or_else(|| panic!("{plane}/{metric} was evaluated"));
        assert_eq!(evaluation.status, SloStatus::Met);
        assert!(!evaluation.alert_fired);

        assert!(
            exported.contains(&format!("qip_slo{{plane=\"{plane}\",metric=\"{metric}\"")),
            "export is missing the {plane}/{metric} value series"
        );
        assert!(
            exported.contains(&format!(
                "qip_slo_status{{plane=\"{plane}\",metric=\"{metric}\",status=\"met\"}} 1"
            )),
            "export is missing the {plane}/{metric} status series"
        );
        assert!(
            exported.contains(&format!(
                "qip_slo_alert{{plane=\"{plane}\",metric=\"{metric}\"}} 0"
            )),
            "export is missing the {plane}/{metric} alert series"
        );
    }
    assert!(!report.release_blocked());
    assert!(report.release_blockers().is_empty());
    assert_eq!(report.for_plane(Plane::Ingestion).len(), 5);
    assert_eq!(report.for_plane(Plane::MoneyEngine).len(), 5);
    assert_eq!(report.for_plane(Plane::Quantum).len(), 4);
    assert_eq!(report.for_plane(Plane::FrontierAi).len(), 6);
}

#[test]
fn an_objective_with_no_data_is_unmeasured_and_never_reported_as_green() {
    let report = evaluate(&[]).expect("an empty observation set still evaluates every objective");
    assert_eq!(report.evaluations().len(), OBJECTIVES.len());
    for evaluation in report.evaluations() {
        assert_eq!(
            evaluation.status,
            SloStatus::Unmeasured,
            "{}/{} must be unmeasured, not green",
            evaluation.plane.as_str(),
            evaluation.metric
        );
        assert!(!evaluation.alert_fired);
        assert!(evaluation.error_budget_remaining.is_none());
        assert!(evaluation.value.is_none());
    }
    let exported = report.export();
    assert!(
        exported.contains("qip_slo{plane=\"ingestion\",metric=\"coverage_ratio\""),
        "unmeasured objectives are still exported"
    );
    assert!(
        exported.contains("] NaN") || exported.contains("} NaN"),
        "an unmeasured objective exports NaN, never a fabricated value"
    );
    assert!(
        !exported.contains("status=\"met\""),
        "an unmeasured objective must never export as green"
    );
    assert!(exported.contains("status=\"unmeasured\""));
    assert!(
        report.release_blocked(),
        "unmeasured objectives block release; absent data is not green"
    );
    assert_eq!(report.release_blockers().len(), OBJECTIVES.len());

    let mut measurements = compliant_measurements();
    measurements.retain(|m| m.metric != "quarantine_count");
    measurements.push(Measurement::unmeasured(
        Plane::Ingestion,
        "quarantine_count",
    ));
    let partial = evaluate(&measurements).unwrap();
    assert_eq!(
        partial
            .get(Plane::Ingestion, "quarantine_count")
            .unwrap()
            .status,
        SloStatus::Unmeasured
    );
    assert!(
        partial
            .evaluations()
            .iter()
            .filter(|e| e.metric != "quarantine_count")
            .all(|e| e.status == SloStatus::Met)
    );
    assert!(
        partial.release_blocked(),
        "one explicitly unmeasured objective blocks release"
    );
}

#[test]
fn a_breach_fires_the_alert_and_blocks_release_for_every_objective() {
    for (index, objective) in OBJECTIVES.iter().enumerate() {
        let mut measurements = compliant_measurements();
        let breach = breaching_value(objective);
        measurements[index] = Measurement::observed(objective.plane, objective.metric, breach);
        let report = evaluate(&measurements).expect("a breaching measurement still evaluates");
        let evaluation = report
            .get(objective.plane, objective.metric)
            .expect("the breached objective is present");
        assert_eq!(
            evaluation.status,
            SloStatus::Breached,
            "{}: value {breach} should breach target {}",
            objective.metric,
            objective.target
        );
        assert!(
            evaluation.alert_fired,
            "{}: a breach must fire its alert",
            objective.metric
        );
        let plane = objective.plane.as_str();
        let metric = objective.metric;
        assert!(
            report.export().contains(&format!(
                "qip_slo_alert{{plane=\"{plane}\",metric=\"{metric}\"}} 1"
            )),
            "{}: the exported alert gauge must be 1",
            objective.metric
        );
        assert!(
            report.release_blocked(),
            "{}: a breached objective blocks release",
            objective.metric
        );
        assert_eq!(report.release_blockers().len(), 1);
    }
}

#[test]
fn an_exhausted_error_budget_breaches_even_when_the_value_meets_target() {
    let objective = OBJECTIVES
        .iter()
        .find(|o| o.plane == Plane::Ingestion && o.metric == "freshness_lag_seconds")
        .expect("the freshness objective exists");
    let budget = objective.error_budget;
    let over = budget + Decimal::parse("0.001").unwrap();

    let mut measurements = compliant_measurements();
    let index = OBJECTIVES
        .iter()
        .position(|o| o.plane == objective.plane && o.metric == objective.metric)
        .unwrap();
    measurements[index] =
        Measurement::observed(objective.plane, objective.metric, objective.target)
            .with_out_of_slo_fraction(over);
    let report = evaluate(&measurements).unwrap();
    let evaluation = report.get(objective.plane, objective.metric).unwrap();
    assert_eq!(evaluation.status, SloStatus::Breached);
    assert!(evaluation.alert_fired);
    assert_eq!(evaluation.error_budget_remaining, Some(Decimal::ZERO));
    assert!(report.release_blocked());

    measurements[index] =
        Measurement::observed(objective.plane, objective.metric, objective.target)
            .with_out_of_slo_fraction(Decimal::ZERO);
    let report = evaluate(&measurements).unwrap();
    let evaluation = report.get(objective.plane, objective.metric).unwrap();
    assert_eq!(evaluation.status, SloStatus::Met);
    assert!(!evaluation.alert_fired);
    assert_eq!(evaluation.error_budget_remaining, Some(budget));
    assert!(!report.release_blocked());
}

#[test]
fn unknown_duplicate_or_out_of_range_measurements_are_refused() {
    let unknown = vec![Measurement::observed(
        Plane::Ingestion,
        "not_a_metric",
        Decimal::ZERO,
    )];
    let error = evaluate(&unknown).expect_err("an undeclared objective is refused");
    assert!(format!("{error}").contains("undeclared"), "{error}");

    let mut duplicate = compliant_measurements();
    duplicate.push(Measurement::observed(
        Plane::Quantum,
        "queue_wait_seconds",
        Decimal::ZERO,
    ));
    let error = evaluate(&duplicate).expect_err("a duplicate measurement is refused");
    assert!(format!("{error}").contains("two measurements"), "{error}");

    let mut negative = compliant_measurements();
    negative[0] = negative[0]
        .clone()
        .with_out_of_slo_fraction(Decimal::parse("-0.01").unwrap());
    assert!(
        evaluate(&negative).is_err(),
        "a negative fraction is refused"
    );

    let mut too_large = compliant_measurements();
    too_large[0] = too_large[0]
        .clone()
        .with_out_of_slo_fraction(Decimal::parse("1.01").unwrap());
    assert!(
        evaluate(&too_large).is_err(),
        "a fraction above 1 is refused"
    );
}
