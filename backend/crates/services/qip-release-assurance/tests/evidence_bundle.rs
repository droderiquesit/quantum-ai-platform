//! R13-GOV-11042: a release candidate carries a traceable evidence bundle.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_release_assurance::bundle::{
    BUNDLE_SCHEMA, EvidenceRow, GateNotRun, MutationEvidence, RegisterStatus, ReleaseCandidate,
    ready_requirements, validate_bundle, validate_ready_to_release,
};

fn mutation() -> MutationEvidence {
    MutationEvidence {
        what_broke: "removed the named-test check from validate_row".to_string(),
        test_failure: "a_complete_row_without_a_named_test_is_refused failed: status COMPLETE \
                       was accepted without a test"
            .to_string(),
        restored_byte_for_byte: true,
    }
}

fn complete_row(id: &str) -> EvidenceRow {
    EvidenceRow {
        requirement_id: id.to_string(),
        code_path: "backend/crates/services/qip-release-assurance/src/bundle.rs".to_string(),
        test_name: Some("tests/evidence_bundle.rs::a_complete_row_is_valid".to_string()),
        register_status: RegisterStatus::Complete,
        rendered_view: "docs/archive/blueprint/traceability-matrix.md".to_string(),
        mutation_evidence: Some(mutation()),
        governing_adrs: vec!["ADR 0099".to_string()],
        open_risks: vec![],
        owner_decision_owed: None,
        blocker: None,
        gates_run: vec!["cargo test -p qip-release-assurance".to_string()],
        gates_not_run: vec![],
    }
}

fn blocked_row(id: &str) -> EvidenceRow {
    EvidenceRow {
        requirement_id: id.to_string(),
        code_path: "not built: live capital".to_string(),
        test_name: None,
        register_status: RegisterStatus::Blocked,
        rendered_view: "docs/archive/blueprint/traceability-matrix.md".to_string(),
        mutation_evidence: None,
        governing_adrs: vec!["ADR 0003".to_string()],
        open_risks: vec!["live customer money is refused".to_string()],
        owner_decision_owed: Some("owner decision on licensed entity".to_string()),
        blocker: Some("LIVE_CAPITAL and EXTERNAL_ACTION (ADR 0003/0021)".to_string()),
        gates_run: vec!["paper boundary suite".to_string()],
        gates_not_run: vec![GateNotRun {
            gate: "live order suite".to_string(),
            reason: "no live order path exists under the paper-trading boundary".to_string(),
        }],
    }
}

fn candidate(rows: Vec<EvidenceRow>) -> ReleaseCandidate {
    ReleaseCandidate {
        schema: BUNDLE_SCHEMA.to_string(),
        candidate_id: "v13.0-rc1".to_string(),
        edition: "v13.0".to_string(),
        rows,
    }
}

#[test]
fn a_complete_row_with_a_named_test_mutation_evidence_and_gates_is_valid_and_ready() {
    let bundle = candidate(vec![complete_row("R13-GOV-11042")]);
    validate_bundle(&bundle).expect("a complete row carries all required evidence");
    assert_eq!(
        ready_requirements(&bundle).unwrap(),
        vec!["R13-GOV-11042".to_string()]
    );
    validate_ready_to_release(&bundle).expect("a candidate of ready rows may release");
}

#[test]
fn a_deploy_ready_and_complete_row_are_ready_and_a_partial_row_is_not() {
    let mut deploy_ready = complete_row("R13-CICD-11043");
    deploy_ready.register_status = RegisterStatus::DeployReady;
    let mut partial = complete_row("R13-RES-11047");
    partial.register_status = RegisterStatus::Partial;
    partial.test_name = None;
    partial.mutation_evidence = None;
    let complete = complete_row("R13-OBS-11045");

    let bundle = candidate(vec![deploy_ready, partial, complete]);
    validate_bundle(&bundle).expect("a partial row is structurally valid to record");
    assert_eq!(
        ready_requirements(&bundle).unwrap(),
        vec!["R13-CICD-11043".to_string(), "R13-OBS-11045".to_string()],
        "only COMPLETE and DEPLOY-READY rows count as ready"
    );
    assert!(
        validate_ready_to_release(&bundle).is_err(),
        "a candidate with a PARTIAL row cannot be ready to release"
    );
}

#[test]
fn a_complete_row_without_a_named_test_is_refused() {
    let mut bundle = candidate(vec![complete_row("R13-GOV-11042")]);
    bundle.rows[0].test_name = None;
    assert!(
        validate_bundle(&bundle).is_err(),
        "a COMPLETE row with no named test is refused"
    );
    bundle.rows[0].test_name = Some("   ".to_string());
    assert!(
        validate_bundle(&bundle).is_err(),
        "a COMPLETE row with a blank test name is refused"
    );
    assert!(
        ready_requirements(&bundle).is_err(),
        "a malformed ready row must not be counted as ready"
    );
    bundle.rows[0].test_name = Some("tests/evidence_bundle.rs::real_test".to_string());
    validate_bundle(&bundle).expect("restoring the test name makes the row valid again");
}

#[test]
fn a_complete_row_without_mutation_evidence_or_restore_is_refused() {
    let mut bundle = candidate(vec![complete_row("R13-GOV-11042")]);
    bundle.rows[0].mutation_evidence = None;
    assert!(
        validate_bundle(&bundle).is_err(),
        "a COMPLETE row without mutation evidence is refused"
    );

    bundle.rows[0].mutation_evidence = Some(MutationEvidence {
        what_broke: "   ".to_string(),
        test_failure: "the guard was removed".to_string(),
        restored_byte_for_byte: true,
    });
    assert!(
        validate_bundle(&bundle).is_err(),
        "mutation evidence with a blank what_broke is refused"
    );

    bundle.rows[0].mutation_evidence = Some(mutation());
    bundle.rows[0]
        .mutation_evidence
        .as_mut()
        .unwrap()
        .test_failure = String::new();
    assert!(
        validate_bundle(&bundle).is_err(),
        "mutation evidence without the failure is refused"
    );

    bundle.rows[0].mutation_evidence = Some(MutationEvidence {
        what_broke: "removed the readiness check".to_string(),
        test_failure: "the ready test failed".to_string(),
        restored_byte_for_byte: false,
    });
    assert!(
        validate_bundle(&bundle).is_err(),
        "mutation evidence without a byte-for-byte restore is refused"
    );
}

#[test]
fn a_blocked_row_without_a_blocker_or_owner_decision_is_refused() {
    let mut bundle = candidate(vec![blocked_row("R13-GOV-11008")]);
    bundle.rows[0].blocker = None;
    assert!(
        validate_bundle(&bundle).is_err(),
        "a BLOCKED row without a blocker is refused"
    );
    bundle.rows[0].blocker = Some("LIVE_CAPITAL".to_string());
    bundle.rows[0].owner_decision_owed = None;
    assert!(
        validate_bundle(&bundle).is_err(),
        "a BLOCKED row without the owner decision it waits for is refused"
    );
    bundle.rows[0].owner_decision_owed = Some("   ".to_string());
    assert!(
        validate_bundle(&bundle).is_err(),
        "a BLOCKED row with a blank owner decision is refused"
    );
    bundle.rows[0].owner_decision_owed = Some("owner decision on licensed entity".to_string());
    validate_bundle(&bundle).expect("a blocked row with blocker and owner decision is valid");
}

#[test]
fn a_blocked_row_cannot_count_as_ready_and_blocks_ready_to_release() {
    let bundle = candidate(vec![
        complete_row("R13-GOV-11042"),
        blocked_row("R13-GOV-11008"),
    ]);
    validate_bundle(&bundle).expect("the blocked row is recorded, not hidden");
    assert_eq!(
        ready_requirements(&bundle).unwrap(),
        vec!["R13-GOV-11042".to_string()],
        "a BLOCKED row never appears in the ready list"
    );
    let refusal = validate_ready_to_release(&bundle)
        .expect_err("a candidate with a blocked row is not ready to release");
    assert!(
        format!("{refusal}").contains("R13-GOV-11008"),
        "the refusal names the blocked row: {refusal}"
    );
}

#[test]
fn a_ready_row_that_also_names_a_blocker_is_refused() {
    let mut bundle = candidate(vec![complete_row("R13-GOV-11042")]);
    bundle.rows[0].blocker = Some("open blocker".to_string());
    assert!(
        validate_bundle(&bundle).is_err(),
        "a COMPLETE row with a blocker is a contradictory record"
    );
}

#[test]
fn a_row_missing_code_view_adrs_or_gates_is_refused() {
    let base = complete_row("R13-GOV-11042");

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].code_path = String::new();
    assert!(validate_bundle(&bundle).is_err(), "empty code_path refused");

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].rendered_view = "  ".to_string();
    assert!(
        validate_bundle(&bundle).is_err(),
        "empty rendered_view refused"
    );

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].governing_adrs.clear();
    assert!(
        validate_bundle(&bundle).is_err(),
        "empty governing ADRs refused"
    );

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].gates_run.clear();
    assert!(validate_bundle(&bundle).is_err(), "empty gates_run refused");

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].gates_not_run = vec![GateNotRun {
        gate: "qip blueprint check".to_string(),
        reason: String::new(),
    }];
    assert!(
        validate_bundle(&bundle).is_err(),
        "a not-run gate with no reason is refused"
    );

    let mut bundle = candidate(vec![base.clone()]);
    bundle.rows[0].open_risks = vec!["  ".to_string()];
    assert!(validate_bundle(&bundle).is_err(), "blank open risk refused");
}

#[test]
fn duplicate_requirement_ids_and_empty_candidates_are_refused() {
    let bundle = candidate(vec![
        complete_row("R13-GOV-11042"),
        complete_row("R13-GOV-11042"),
    ]);
    assert!(
        validate_bundle(&bundle).is_err(),
        "one row per requirement is required"
    );

    let empty = candidate(vec![]);
    assert!(
        validate_bundle(&empty).is_err(),
        "an empty candidate is refused"
    );

    let mut wrong_schema = candidate(vec![complete_row("R13-GOV-11042")]);
    wrong_schema.schema = "something-else/v1".to_string();
    assert!(
        validate_bundle(&wrong_schema).is_err(),
        "wrong schema refused"
    );
}

#[test]
fn unknown_register_status_and_missing_required_fields_fail_deserialisation() {
    let bundle = candidate(vec![complete_row("R13-GOV-11042")]);
    let value = serde_json::to_value(&bundle).unwrap();

    let mut unknown = value.clone();
    unknown["rows"][0]["register_status"] = serde_json::json!("READY");
    assert!(
        serde_json::from_value::<ReleaseCandidate>(unknown).is_err(),
        "an unknown register status must be refused, not guessed"
    );

    let mut no_code = value.clone();
    no_code["rows"][0]
        .as_object_mut()
        .unwrap()
        .remove("code_path");
    assert!(
        serde_json::from_value::<ReleaseCandidate>(no_code).is_err(),
        "a missing code_path must fail deserialisation"
    );

    let mut no_gates = value.clone();
    no_gates["rows"][0]
        .as_object_mut()
        .unwrap()
        .remove("gates_run");
    assert!(
        serde_json::from_value::<ReleaseCandidate>(no_gates).is_err(),
        "a missing gates_run must fail deserialisation"
    );

    let mut no_adrs = value.clone();
    no_adrs["rows"][0]
        .as_object_mut()
        .unwrap()
        .remove("governing_adrs");
    assert!(
        serde_json::from_value::<ReleaseCandidate>(no_adrs).is_err(),
        "a missing governing_adrs field must fail deserialisation"
    );

    let mut no_mutation = value;
    no_mutation["rows"][0]["test_name"] = serde_json::Value::Null;
    no_mutation["rows"][0]["mutation_evidence"] = serde_json::Value::Null;
    let parsed: ReleaseCandidate = serde_json::from_value(no_mutation)
        .expect("null optional fields deserialise for the validator to judge");
    assert!(
        validate_bundle(&parsed).is_err(),
        "a COMPLETE row deserialised with no test or mutation evidence is refused by the validator"
    );

    let mut round_trip = serde_json::to_value(&bundle).unwrap();
    let output: ReleaseCandidate = serde_json::from_value(round_trip.take()).unwrap();
    validate_bundle(&output).expect("a valid bundle round-trips");
    assert_eq!(output.rows[0].register_status, RegisterStatus::Complete);
    assert_eq!(
        RegisterStatus::parse("DEPLOY-READY").unwrap(),
        RegisterStatus::DeployReady
    );
    assert!(RegisterStatus::parse("DEPLOY_READY").is_err());
}
