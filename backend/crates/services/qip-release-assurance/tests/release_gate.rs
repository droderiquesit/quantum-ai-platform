//! R13-CICD-11043: the v13.0 release gate runs every required check and
//! blocks on failure or omission.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_release_assurance::gate::{
    GateOutcome, GateReport, GateResult, ReleaseGateCheck, validate_gate_report,
};

#[test]
fn a_complete_passing_gate_report_is_accepted() {
    let report = GateReport::passing("v13.0-rc1");
    validate_gate_report(&report).expect("a report where every required check passed is accepted");
    assert_eq!(report.results.len(), ReleaseGateCheck::ALL.len());
}

#[test]
fn the_required_gate_list_names_every_check_the_blueprint_requires() {
    let ids: Vec<&str> = ReleaseGateCheck::ALL
        .iter()
        .map(|check| check.id())
        .collect();
    for required in [
        "cargo_fmt",
        "cargo_clippy",
        "workspace_tests",
        "dependency_allow_list",
        "secret_scan",
        "mutation_evidence",
        "readme_source_hashes",
        "qip_blueprint_check",
        "internal_documentation_links",
        "v13_capability_switches",
    ] {
        assert!(
            ids.contains(&required),
            "the required gate list must contain {required}: {ids:?}"
        );
    }
    let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "gate check ids must be unique");
    for check in ReleaseGateCheck::ALL {
        assert!(
            !check.requirement().trim().is_empty(),
            "gate {} must state what it proves",
            check.id()
        );
    }
}

#[test]
fn dropping_any_required_check_from_the_gate_report_refuses_it() {
    for (index, dropped) in ReleaseGateCheck::ALL.iter().enumerate() {
        let mut report = GateReport::passing("v13.0-rc1");
        report.results.remove(index);
        let refusal = match validate_gate_report(&report) {
            Ok(()) => panic!("dropping {} was accepted", dropped.id()),
            Err(err) => format!("{err}"),
        };
        assert!(
            refusal_matches(&refusal, dropped.id()),
            "the refusal should name the missing check {}: {refusal}",
            dropped.id()
        );
    }
}

fn refusal_matches(message: &str, check_id: &str) -> bool {
    message.contains(check_id) || message.contains("missing required check")
}

#[test]
fn a_failed_check_blocks_the_release() {
    let mut report = GateReport::passing("v13.0-rc1");
    report.results[0].outcome = GateOutcome::Failed {
        reason: "two tests failed".to_string(),
    };
    let refusal = validate_gate_report(&report).expect_err("a failed check blocks the release");
    let text = format!("{refusal}");
    assert!(text.contains(ReleaseGateCheck::ALL[0].id()), "{text}");
    assert!(text.contains("blocked"), "{text}");

    report.results[0].outcome = GateOutcome::Failed {
        reason: String::new(),
    };
    assert!(
        validate_gate_report(&report).is_err(),
        "a failed check with no reason is still refused"
    );
}

#[test]
fn a_check_that_did_not_run_blocks_the_release() {
    let mut report = GateReport::passing("v13.0-rc1");
    report.results[3].outcome = GateOutcome::NotRun {
        reason: "terraform is not installed in this environment".to_string(),
    };
    let refusal =
        validate_gate_report(&report).expect_err("a gate that did not run blocks the release");
    let text = format!("{refusal}");
    assert!(text.contains(ReleaseGateCheck::ALL[3].id()), "{text}");
    assert!(text.contains("did not run"), "{text}");
}

#[test]
fn duplicate_checks_or_an_empty_candidate_id_are_refused() {
    let mut report = GateReport::passing("v13.0-rc1");
    report.results.push(GateResult {
        check: ReleaseGateCheck::BlueprintCheck,
        outcome: GateOutcome::Passed,
    });
    assert!(
        validate_gate_report(&report).is_err(),
        "a duplicated gate check is refused"
    );

    let mut no_id = GateReport::passing("   ");
    assert!(
        validate_gate_report(&no_id).is_err(),
        "a gate report with no candidate id is refused"
    );
    no_id.candidate_id = "v13.0-rc1".to_string();
    validate_gate_report(&no_id).expect("restoring the candidate id makes the report valid");
}

#[test]
fn gate_reports_round_trip_through_json() {
    let mut report = GateReport::passing("v13.0-rc1");
    report.results[0].outcome = GateOutcome::Failed {
        reason: "formatting drift".to_string(),
    };
    let json = serde_json::to_string(&report).expect("gate reports serialise");
    assert!(json.contains("\"outcome\":\"failed\""), "{json}");
    let parsed: GateReport = serde_json::from_str(&json).expect("gate reports deserialise");
    assert_eq!(parsed, report);
    assert!(validate_gate_report(&parsed).is_err());
}
