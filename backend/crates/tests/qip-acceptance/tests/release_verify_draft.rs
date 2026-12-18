//! The release-standing verification draft and its Secret step (R12-OBS-9156,
//! decision 33.386, lane B133).
//!
//! The check must carry two credentials, because two layers check two things:
//! Cloud Run's front end wants the caller's Google identity token in
//! `X-Serverless-Authorization`, and qip-api's route wants the Monitor bearer
//! in `Authorization`. A step that sends only the bearer is refused at the
//! front end and reads as a missing deployment. This suite holds the draft Job,
//! the runbook and `base/releasetask.yaml` to that.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const DRAFT: &str = "docs/blueprint/lanes/wave1204-B133-R12-OBS-9156-release-verify-draft.yaml";

/// The header names a request script or step sends toward qip-api.
fn header_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches("- ");
        for candidate in ["X-Serverless-Authorization", "Authorization"] {
            let quoted = format!("\"{candidate}: ");
            let flagged = format!("-H \"{candidate}: ");
            let step = format!("name: {candidate}");
            if (line.contains(&quoted) || line.contains(&flagged) || line == step)
                && !names.contains(&candidate.to_string())
            {
                names.push(candidate.to_string());
            }
        }
    }
    names
}

/// Both headers or the front end refuses.
fn satisfies_the_front_end(text: &str) -> bool {
    let names = header_names(text);
    names.iter().any(|n| n == "X-Serverless-Authorization")
        && names.iter().any(|n| n == "Authorization")
}

/// Mutation: remove the `X-Serverless-Authorization` line from the draft Job —
/// the first assertion fails; the fixture proves the checker itself refuses a
/// bearer-only step, so it cannot pass by always answering true.
#[test]
fn a_bearer_only_step_fails_the_front_end_requirement_and_the_draft_job_meets_it() {
    let bearer_only = "headers:\n  - name: Authorization\n    value: Bearer x\n";
    assert!(
        !satisfies_the_front_end(bearer_only),
        "a bearer-only step must fail"
    );
    let both = "-H \"X-Serverless-Authorization: Bearer a\" -H \"Authorization: Bearer b\"";
    assert!(
        satisfies_the_front_end(both),
        "premise: the checker admits both"
    );
    assert!(
        satisfies_the_front_end(&read(DRAFT)),
        "the draft Job sends both headers"
    );
}

/// The committed promotion step is bearer-only today and says it is
/// unproven: that is recorded here as a fact rather than papered over, and the
/// test fails the day someone adds the identity header to a step that cannot
/// mint one.
///
/// Mutation: add a `name: X-Serverless-Authorization` header to
/// `base/releasetask.yaml` — this fails, pointing at the draft's reason.
#[test]
fn the_committed_http_step_is_bearer_only_and_so_fails_closed_until_the_verification_replaces_it() {
    let task = read("infrastructure/gitops/kargo/base/releasetask.yaml");
    assert!(
        task.contains("secret('qip-release-standing').token"),
        "premise: it reads the Secret's token"
    );
    assert!(
        !satisfies_the_front_end(&task),
        "a Kargo http step cannot mint an identity token, so it must not claim to send one; \
         the Job in the draft is the path (decision 33.386)"
    );
}

/// The Secret's name and key are the ones the Job mounts and the committed
/// step reads, and the value is the credential qip-api's `_FILE` variable
/// accepts. No anonymous principal appears in the draft.
///
/// Mutation: rename the Secret in the runbook, the key in the draft, or add
/// `allUsers` to the draft — one assertion each fails.
#[test]
fn the_secret_glue_is_pinned_and_no_anonymous_principal_is_granted() {
    let runbook = read("docs/ops/runbooks/release-standing-secret.md");
    let draft = read(DRAFT);
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(catalogue.contains("env_file_variable = \"QIP_TOKEN_MONITOR_FILE\""));
    for text in [&runbook, &draft] {
        assert!(text.contains("qip-release-standing"));
    }
    assert!(
        runbook.contains("--from-file=token="),
        "the Secret's key is `token`"
    );
    assert!(draft.contains("/var/run/secrets/qip-release-standing/token"));
    assert!(draft.contains("secretName: qip-release-standing"));
    assert!(
        !draft.contains("secretKeyRef"),
        "the credential is a file, never an environment value"
    );
    for anonymous in ["allUsers", "allAuthenticatedUsers"] {
        assert!(!draft.contains(anonymous), "the draft grants {anonymous}");
        assert!(!runbook.contains(anonymous));
    }
}
