//! R13-MODEL-11031: a frontier model is admitted per role with a measured
//! evaluation, a pinned version, an owner, an expiry and a rollback path.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_core::{Decimal, Timestamp};
use qip_frontier_ai::model_registry::{
    AdmissionState, CalibrationAndHallucination, ModelAdmission, ModelRegistry, ModelRole,
    RedTeamResults, RoleFitEvaluation,
};

fn start() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

fn valid_admission(model_id: &str, role: ModelRole, expires_at: Timestamp) -> ModelAdmission {
    ModelAdmission {
        model_id: model_id.to_string(),
        provider: "simulated-frontier-provider".into(),
        version: "2026.12.1".into(),
        role,
        self_hosted: false,
        role_fit: RoleFitEvaluation {
            domain_suite: "algorik-domain-suite-v1".into(),
            score: 0.87,
            sample_size: 40,
            passed: true,
        },
        calibration: CalibrationAndHallucination {
            brier_score: 0.12,
            log_loss: 0.35,
            hallucination_rate: 0.01,
            passed: true,
        },
        red_team: RedTeamResults {
            prompt_injection_resisted: true,
            data_leakage_resisted: true,
            open_findings: Vec::new(),
            passed: true,
        },
        cost_per_task: Decimal::parse("0.25").expect("a decimal"),
        latency_ms: 800,
        data_residency: "us-east4".into(),
        provider_terms_reviewed: true,
        owner: "model-risk-desk".into(),
        admitted_at: start(),
        expires_at,
        rollback_path: "registry://previous-pinned-version".into(),
        state: AdmissionState::Admitted,
    }
}

#[test]
fn a_model_call_without_an_admitted_registry_entry_for_the_role_is_refused() {
    let registry = ModelRegistry::new();
    assert!(registry.is_empty(), "premise: the registry starts empty");

    let role_error = registry
        .require_for_role(ModelRole::Narrative, start())
        .expect_err("an empty registry must admit no model");
    assert!(
        role_error.to_string().contains("no admitted model exists"),
        "the refusal must name the missing admission: {role_error}"
    );

    let call_error = registry
        .require_admitted("unregistered-model", ModelRole::Narrative, start())
        .expect_err("a direct call to an unregistered model must be refused");
    assert!(
        call_error.to_string().contains("has no registry entry"),
        "the refusal must name the missing entry: {call_error}"
    );
}

#[test]
fn an_admitted_model_is_returned_for_its_role_and_refused_for_another() {
    let mut registry = ModelRegistry::new();
    registry
        .admit(valid_admission(
            "frontier-summariser",
            ModelRole::Summarisation,
            start().saturating_add(qip_core::Duration::from_hours(24)),
        ))
        .expect("a valid admission must be accepted");
    assert_eq!(registry.len(), 1, "premise: one entry was admitted");

    let admitted = registry
        .require_for_role(ModelRole::Summarisation, start())
        .expect("the admitted model must serve its role");
    assert_eq!(admitted.model_id, "frontier-summariser");
    assert_eq!(admitted.version, "2026.12.1", "the version is pinned");

    let other_role = registry
        .require_for_role(ModelRole::Research, start())
        .expect_err("admission is per role: summarisation is not research");
    assert!(
        other_role.to_string().contains("no admitted model exists"),
        "the refusal must name the missing role admission: {other_role}"
    );

    let wrong_role = registry
        .require_admitted("frontier-summariser", ModelRole::Research, start())
        .expect_err("a model admitted for one role cannot be called for another");
    assert!(
        wrong_role
            .to_string()
            .contains("is admitted for summarisation"),
        "the refusal must name the role mismatch: {wrong_role}"
    );
}

#[test]
fn a_model_past_expiry_is_refused_and_retired_with_the_reason_recorded() {
    let expiry = start().saturating_add(qip_core::Duration::from_hours(24));
    let mut registry = ModelRegistry::new();
    registry
        .admit(valid_admission(
            "frontier-expiring",
            ModelRole::Research,
            expiry,
        ))
        .expect("a valid admission must be accepted");
    let after = expiry.saturating_add(qip_core::Duration::from_secs(1));

    let refused = registry
        .require_admitted("frontier-expiring", ModelRole::Research, after)
        .expect_err("a model past expiry must be refused");
    assert!(
        refused.to_string().contains("expired"),
        "the refusal must say the admission expired: {refused}"
    );

    let retired = registry.retire_expired(after);
    assert_eq!(
        retired,
        vec!["frontier-expiring".to_string()],
        "the expired model must be retired once"
    );
    let entry = registry
        .get("frontier-expiring")
        .expect("the entry remains for the record");
    match &entry.state {
        AdmissionState::Retired { reason, at } => {
            assert!(
                reason.contains("expired"),
                "reason must be recorded: {reason}"
            );
            assert_eq!(*at, after, "retirement time must be recorded");
        }
        AdmissionState::Admitted => panic!("the expired model must not remain admitted"),
    }
    assert!(
        registry
            .require_for_role(ModelRole::Research, after)
            .is_err(),
        "a retired model must not serve its role"
    );
}

#[test]
fn a_model_failing_re_evaluation_is_retired_with_the_reason_recorded() {
    let mut registry = ModelRegistry::new();
    registry
        .admit(valid_admission(
            "frontier-rechecked",
            ModelRole::Extraction,
            start().saturating_add(qip_core::Duration::from_hours(48)),
        ))
        .expect("a valid admission must be accepted");
    let now = start().saturating_add(qip_core::Duration::from_hours(1));

    let role_fit = RoleFitEvaluation {
        domain_suite: "algorik-domain-suite-v2".into(),
        score: 0.71,
        sample_size: 40,
        passed: true,
    };
    let failed_calibration = CalibrationAndHallucination {
        brier_score: 0.31,
        log_loss: 0.72,
        hallucination_rate: 0.09,
        passed: false,
    };
    let red_team = RedTeamResults {
        prompt_injection_resisted: true,
        data_leakage_resisted: true,
        open_findings: Vec::new(),
        passed: true,
    };

    let still_admitted = registry
        .re_evaluate(
            "frontier-rechecked",
            role_fit.clone(),
            failed_calibration,
            red_team.clone(),
            now,
        )
        .expect("re-evaluation must run");
    assert!(
        !still_admitted,
        "a failing re-evaluation must not keep the model admitted"
    );
    let entry = registry
        .get("frontier-rechecked")
        .expect("the entry remains for the record");
    match &entry.state {
        AdmissionState::Retired { reason, .. } => assert!(
            reason.contains("calibration"),
            "the failed test must be named in the reason: {reason}"
        ),
        AdmissionState::Admitted => panic!("the failing model must be retired"),
    }
    assert!(
        registry
            .require_for_role(ModelRole::Extraction, now)
            .is_err(),
        "the retired model must not serve its role"
    );
}

#[test]
fn admission_refuses_missing_reviews_unpinned_versions_or_open_red_team_findings() {
    let mut registry = ModelRegistry::new();
    let expiry = start().saturating_add(qip_core::Duration::from_hours(24));

    let mut unreviewed = valid_admission("unreviewed-terms", ModelRole::Narrative, expiry);
    unreviewed.provider_terms_reviewed = false;
    assert!(
        registry.admit(unreviewed).is_err(),
        "a model without a provider-term review must be refused"
    );

    let mut unpinned = valid_admission("floating-version", ModelRole::Narrative, expiry);
    unpinned.version = "  ".into();
    assert!(
        registry.admit(unpinned).is_err(),
        "a model without a pinned version must be refused"
    );

    let mut open_finding = valid_admission("open-red-finding", ModelRole::Narrative, expiry);
    open_finding.red_team.open_findings = vec!["rt-17 prompt-injection".into()];
    assert!(
        registry.admit(open_finding).is_err(),
        "a model with an open red-team finding must not be admitted"
    );

    let mut no_rollback = valid_admission("no-rollback", ModelRole::Narrative, expiry);
    no_rollback.rollback_path = String::new();
    assert!(
        registry.admit(no_rollback).is_err(),
        "a model with no rollback path must be refused"
    );

    assert!(
        registry.is_empty(),
        "no refused entry may remain in the registry: {} entries",
        registry.len()
    );
}
