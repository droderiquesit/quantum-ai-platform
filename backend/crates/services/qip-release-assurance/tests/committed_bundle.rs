//! The committed v13.0 release candidate must trace every changed requirement
//! to a code path, a named test that exists, its register status and its
//! mutation evidence.
//!
//! The unit tests in `evidence_bundle.rs` prove the validator; this test
//! proves the repository's actual candidate satisfies it, so a stale bundle
//! or a renamed test is caught before a release is promoted.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_release_assurance::{
    RegisterStatus, ReleaseCandidate, ready_requirements, validate_bundle,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

#[test]
fn the_committed_v13_release_candidate_bundle_is_valid_and_traceable() {
    let candidate: ReleaseCandidate = serde_json::from_str(&read(
        "docs/archive/blueprint/release-candidates/v13.0-rc1.json",
    ))
    .expect("the committed release candidate is valid JSON in the bundle schema");
    validate_bundle(&candidate).expect("the committed release candidate passes its own validator");
    assert_eq!(candidate.candidate_id, "v13.0-rc1");
    assert_eq!(candidate.edition, "v13.0");

    let requirements: Vec<Value> =
        serde_json::from_str(&read("docs/archive/blueprint/requirements/R13-M1.json"))
            .expect("the R13-M1 catalogue parses");
    let requirement_ids: BTreeSet<String> = requirements
        .iter()
        .map(|row| {
            row["id"]
                .as_str()
                .expect("every requirement has an id string")
                .to_string()
        })
        .collect();
    let candidate_ids: BTreeSet<String> = candidate
        .rows
        .iter()
        .map(|row| row.requirement_id.clone())
        .collect();
    assert_eq!(
        candidate_ids, requirement_ids,
        "the release candidate must list every R13-M1 requirement exactly once"
    );
    assert_eq!(candidate.rows.len(), 66, "the slice has 66 requirements");

    let ready = ready_requirements(&candidate).expect("ready rows are readable");
    assert_eq!(
        ready.len(),
        63,
        "every requirement that can be built is ready; the three live-capital or external-action rows stay blocked"
    );
    let blocked: Vec<&str> = candidate
        .rows
        .iter()
        .filter(|row| row.register_status == RegisterStatus::Blocked)
        .map(|row| row.requirement_id.as_str())
        .collect();
    assert_eq!(
        blocked,
        vec!["R13-GOV-11008", "R13-COMMERCE-11009", "R13-EXEC-11010"],
        "the blocked rows are the three the register refuses under the paper-trading boundary"
    );

    let matrix = read("docs/archive/blueprint/traceability-matrix.md");
    let root = repo_root();
    // The sealed bundle names documents where they were before they moved to
    // `docs/archive/`; code is looked for only where the row says.
    let exists = |path: &str| {
        root.join(path).exists()
            || path
                .strip_prefix("docs/")
                .is_some_and(|rest| root.join("docs/archive").join(rest).exists())
    };
    for row in &candidate.rows {
        assert!(
            matrix.contains(&format!("| {} |", row.requirement_id)),
            "{} is not rendered in the traceability matrix",
            row.requirement_id
        );
        assert!(
            exists(&row.rendered_view),
            "{} names a missing rendered view {}",
            row.requirement_id,
            row.rendered_view
        );
        if row.register_status.is_ready() {
            assert!(
                exists(&row.code_path),
                "{} names a code path that does not exist: {}",
                row.requirement_id,
                row.code_path
            );
            let test = row
                .test_name
                .as_ref()
                .unwrap_or_else(|| panic!("{} is ready without a test name", row.requirement_id));
            let (path, name) = test.rsplit_once("::").unwrap_or_else(|| {
                panic!(
                    "{} test name {test} is not path::function",
                    row.requirement_id
                )
            });
            let source = std::fs::read_to_string(root.join(path)).unwrap_or_else(|error| {
                panic!(
                    "{} test file {path} is missing: {error}",
                    row.requirement_id
                )
            });
            assert!(
                source.contains(&format!("fn {name}(")),
                "{} names test {name} which is not defined in {path}",
                row.requirement_id
            );
            let mutation = row.mutation_evidence.as_ref().unwrap_or_else(|| {
                panic!("{} is ready without mutation evidence", row.requirement_id)
            });
            assert!(
                mutation.restored_byte_for_byte,
                "{} does not record a byte-for-byte restore",
                row.requirement_id
            );
            assert!(
                !mutation.what_broke.trim().is_empty() && !mutation.test_failure.trim().is_empty(),
                "{} mutation evidence is incomplete",
                row.requirement_id
            );
            assert!(
                row.blocker.is_none(),
                "{} is ready and must not name a blocker",
                row.requirement_id
            );
        } else {
            assert!(
                row.blocker.as_deref().is_some_and(|b| !b.trim().is_empty()),
                "{} is blocked without a blocker",
                row.requirement_id
            );
            assert!(
                row.owner_decision_owed
                    .as_deref()
                    .is_some_and(|d| !d.trim().is_empty()),
                "{} is blocked without the owner decision owed",
                row.requirement_id
            );
        }
    }
}
