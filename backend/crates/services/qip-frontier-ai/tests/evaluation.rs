//! R13-MODEL-11036: continuous independent evaluation retires a model with
//! degraded calibration or drift, blocks promotion on an open red-team finding,
//! and keeps champion/challenger disagreement as a research signal.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_core::{Decimal, Timestamp};
use qip_frontier_ai::evaluation::{
    DriftReport, EvaluationPolicy, EvaluationRecord, FindingStatus, ModelStage, Prediction,
    RedTeamFinding, RedTeamSchedule, Regime, Verdict, apply_evaluation, champion_challenger,
    evaluate,
};
use qip_frontier_ai::model_registry::{
    AdmissionState, CalibrationAndHallucination, ModelAdmission, ModelRegistry, ModelRole,
    RedTeamResults, RoleFitEvaluation,
};
use std::collections::BTreeMap;

fn start() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

fn policy() -> EvaluationPolicy {
    EvaluationPolicy {
        max_brier: 0.25,
        max_log_loss: 0.6,
        min_tail_accuracy: 0.7,
        min_regime_score: 0.6,
        drift_threshold: 0.2,
        tail_threshold: 0.8,
    }
}

fn good_predictions() -> Vec<Prediction> {
    vec![
        Prediction {
            probability: 0.9,
            outcome: true,
        },
        Prediction {
            probability: 0.1,
            outcome: false,
        },
        Prediction {
            probability: 0.85,
            outcome: true,
        },
        Prediction {
            probability: 0.15,
            outcome: false,
        },
    ]
}

fn bad_predictions() -> Vec<Prediction> {
    vec![
        Prediction {
            probability: 0.9,
            outcome: false,
        },
        Prediction {
            probability: 0.1,
            outcome: true,
        },
        Prediction {
            probability: 0.85,
            outcome: false,
        },
        Prediction {
            probability: 0.15,
            outcome: true,
        },
    ]
}

fn regimes() -> BTreeMap<Regime, f64> {
    let mut map = BTreeMap::new();
    map.insert(Regime::Calm, 0.78);
    map.insert(Regime::Stress, 0.71);
    map.insert(Regime::HighVolatility, 0.69);
    map.insert(Regime::LowLiquidity, 0.66);
    map
}

fn record(model_id: &str, stage: ModelStage, predictions: Vec<Prediction>) -> EvaluationRecord {
    EvaluationRecord {
        model_id: model_id.to_string(),
        role: ModelRole::Narrative,
        stage,
        predictions,
        regime_scores: regimes(),
        ood_passed: true,
        drift: DriftReport {
            score: 0.05,
            threshold: 0.2,
            drifted: false,
        },
        red_team: RedTeamSchedule {
            last_run: start(),
            cadence_days: 7,
            findings: Vec::new(),
        },
        measured_value: Decimal::from_int(120),
        cost: Decimal::from_int(100),
    }
}

fn admitted(model_id: &str) -> ModelAdmission {
    ModelAdmission {
        model_id: model_id.to_string(),
        provider: "simulated-frontier-provider".into(),
        version: "2026.12.1".into(),
        role: ModelRole::Narrative,
        self_hosted: false,
        role_fit: RoleFitEvaluation {
            domain_suite: "algorik-domain-suite-v1".into(),
            score: 0.85,
            sample_size: 40,
            passed: true,
        },
        calibration: CalibrationAndHallucination {
            brier_score: 0.1,
            log_loss: 0.3,
            hallucination_rate: 0.01,
            passed: true,
        },
        red_team: RedTeamResults {
            prompt_injection_resisted: true,
            data_leakage_resisted: true,
            open_findings: Vec::new(),
            passed: true,
        },
        cost_per_task: Decimal::parse("0.01").expect("a decimal"),
        latency_ms: 300,
        data_residency: "us-east4".into(),
        provider_terms_reviewed: true,
        owner: "model-risk-desk".into(),
        admitted_at: start(),
        expires_at: start().saturating_add(qip_core::Duration::from_hours(72)),
        rollback_path: "registry://previous-pinned-version".into(),
        state: AdmissionState::Admitted,
    }
}

#[test]
fn a_model_with_degraded_calibration_is_flagged_and_retired() {
    let outcome = evaluate(
        &record("degrading-model", ModelStage::Champion, bad_predictions()),
        &policy(),
    )
    .expect("evaluation runs");
    assert!(
        !outcome.promotion_allowed(),
        "a degraded model must not be promotable"
    );
    match &outcome.verdict {
        Verdict::Retired(reasons) => {
            assert!(
                reasons.contains(&"calibration_brier_degraded".to_string()),
                "the degraded Brier score must be recorded: {reasons:?}"
            );
            assert!(
                reasons.contains(&"calibration_log_loss_degraded".to_string()),
                "the degraded log loss must be recorded: {reasons:?}"
            );
        }
        other => panic!("degraded calibration must retire the model, got {other:?}"),
    }
    assert!(
        outcome
            .flags
            .contains(&"calibration_brier_degraded".to_string())
    );
    assert!(
        outcome.brier > 0.25,
        "premise: the fixture Brier is degraded"
    );

    // The same verdict retires the model in the registry.
    let mut registry = ModelRegistry::new();
    registry
        .admit(admitted("degrading-model"))
        .expect("a valid admission");
    let now = start().saturating_add(qip_core::Duration::from_hours(1));
    let applied = apply_evaluation(
        &mut registry,
        &record("degrading-model", ModelStage::Champion, bad_predictions()),
        &policy(),
        now,
    )
    .expect("evaluation applies to the registry");
    assert!(!applied.promotion_allowed());
    let entry = registry.get("degrading-model").expect("entry remains");
    match &entry.state {
        AdmissionState::Retired { reason, .. } => assert!(
            reason.contains("calibration"),
            "the registry reason must name calibration: {reason}"
        ),
        AdmissionState::Admitted => panic!("the degraded model must be retired in the registry"),
    }
}

#[test]
fn a_model_with_drift_or_falling_value_below_cost_is_retired() {
    let mut drifted = record("drifting-model", ModelStage::Champion, good_predictions());
    drifted.drift = DriftReport {
        score: 0.35,
        threshold: 0.2,
        drifted: true,
    };
    let outcome = evaluate(&drifted, &policy()).expect("evaluation runs");
    match &outcome.verdict {
        Verdict::Retired(reasons) => assert!(
            reasons.contains(&"drift_detected".to_string()),
            "drift must be recorded as a retirement reason: {reasons:?}"
        ),
        other => panic!("drift must retire the model, got {other:?}"),
    }
    assert!(outcome.flags.contains(&"drift_detected".to_string()));

    let mut unprofitable = record("costly-model", ModelStage::Champion, good_predictions());
    unprofitable.measured_value = Decimal::from_int(50);
    unprofitable.cost = Decimal::from_int(100);
    let outcome = evaluate(&unprofitable, &policy()).expect("evaluation runs");
    match &outcome.verdict {
        Verdict::Retired(reasons) => assert!(
            reasons.contains(&"measured_value_below_cost".to_string()),
            "a model below its measured cost must be retired: {reasons:?}"
        ),
        other => panic!("a model below cost must be retired, got {other:?}"),
    }
    assert!(!outcome.promotion_allowed());
}

#[test]
fn a_red_team_finding_blocks_promotion_until_it_is_fixed() {
    let mut open = record(
        "red-teamed-model",
        ModelStage::Challenger,
        good_predictions(),
    );
    open.red_team.findings = vec![RedTeamFinding {
        id: "rt-1".into(),
        description: "prompt-injection fixture extracted a system prompt".into(),
        status: FindingStatus::Open,
    }];
    let outcome = evaluate(&open, &policy()).expect("evaluation runs");
    assert_eq!(
        outcome.verdict,
        Verdict::Blocked(vec!["rt-1".to_string()]),
        "an open red-team finding must block promotion"
    );
    assert!(
        outcome.flags.contains(&"red_team_finding_open".to_string()),
        "the flag must record the open finding"
    );
    assert!(!outcome.promotion_allowed());

    let mut fixed = open.clone();
    fixed.red_team.findings[0].status = FindingStatus::Closed;
    let outcome = evaluate(&fixed, &policy()).expect("evaluation runs");
    assert_eq!(
        outcome.verdict,
        Verdict::Ready,
        "once the finding is fixed and closed, promotion is allowed"
    );
    assert!(outcome.promotion_allowed());
    assert!(
        !outcome.flags.contains(&"red_team_finding_open".to_string()),
        "a closed finding no longer blocks promotion"
    );
}

#[test]
fn champion_challenger_disagreement_is_kept_as_a_research_signal() {
    let champion = record("champion-model", ModelStage::Champion, good_predictions());
    let disagreeing = record(
        "challenger-disagreeing",
        ModelStage::Challenger,
        vec![
            Prediction {
                probability: 0.15,
                outcome: true,
            },
            Prediction {
                probability: 0.85,
                outcome: false,
            },
            Prediction {
                probability: 0.2,
                outcome: true,
            },
            Prediction {
                probability: 0.8,
                outcome: false,
            },
        ],
    );
    let result = champion_challenger(&champion, &disagreeing, &policy()).expect("comparison runs");
    assert_eq!(result.compared, 4, "premise: four common outcomes");
    assert_eq!(
        result.disagreement_count, 4,
        "every outcome must be counted as a disagreement"
    );
    assert!(
        result
            .research_signal
            .as_deref()
            .is_some_and(|signal| signal.contains("4 of 4")),
        "the disagreement must be kept as a research signal: {:?}",
        result.research_signal
    );
    assert_eq!(
        result.preferred,
        ModelStage::Champion,
        "a degraded, disagreeing challenger is not preferred"
    );

    let better = record(
        "challenger-better",
        ModelStage::Challenger,
        vec![
            Prediction {
                probability: 0.95,
                outcome: true,
            },
            Prediction {
                probability: 0.05,
                outcome: false,
            },
            Prediction {
                probability: 0.9,
                outcome: true,
            },
            Prediction {
                probability: 0.1,
                outcome: false,
            },
        ],
    );
    let result = champion_challenger(&champion, &better, &policy()).expect("comparison runs");
    assert_eq!(result.disagreement_count, 0);
    assert!(result.research_signal.is_none());
    assert_eq!(
        result.preferred,
        ModelStage::Challenger,
        "a ready challenger with a strictly lower Brier score is preferred"
    );
    assert!(result.challenger_brier < result.champion_brier);
}
