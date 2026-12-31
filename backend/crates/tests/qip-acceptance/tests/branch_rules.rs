//! main's rulesets, committed and checked (R12-CICD-9095).
//!
//! Branch protection was a repository setting no file held, so nothing could
//! say whether `main` was protected or notice it being switched off.
//! `.github/rulesets/` now holds the rules as GitHub's API takes them. These
//! tests pin the committed half: what the rulesets refuse, that no one
//! bypasses the integrity ruleset, and that every required check is a job
//! this repository runs (a required check nobody runs blocks every merge).
//! The workflow that read the live half, `rules.yml`, is archived.

// The workspace denies `panic_in_result_fn` for production code. In a test
// the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::read;
use serde_json::{Value, json};

const INTEGRITY: &str = ".github/rulesets/main-integrity.json";
const REVIEW: &str = ".github/rulesets/main-review.json";
fn ruleset(path: &str) -> Value {
    let value: Value = serde_json::from_str(&read(path)).expect("a ruleset is JSON");
    assert_eq!(value["target"], "branch", "{path} does not target a branch");
    assert_eq!(value["enforcement"], "active", "{path} is not enforced");
    assert!(
        value["conditions"]["ref_name"]["include"]
            .as_array()
            .is_some_and(|refs| refs.iter().any(|r| r == "~DEFAULT_BRANCH")),
        "{path} does not apply to the default branch"
    );
    value
}

fn rule<'a>(set: &'a Value, kind: &str) -> Option<&'a Value> {
    set["rules"]
        .as_array()
        .and_then(|rules| rules.iter().find(|rule| rule["type"] == kind))
}

fn required_contexts() -> Vec<String> {
    let set = ruleset(INTEGRITY);
    rule(&set, "required_status_checks").expect("the integrity ruleset requires checks")
        ["parameters"]["required_status_checks"]
        .as_array()
        .expect("a list of checks")
        .iter()
        .filter_map(|check| check["context"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn main_cannot_be_deleted_force_pushed_or_merged_red_and_nobody_bypasses_that() {
    let set = ruleset(INTEGRITY);
    for kind in ["deletion", "non_fast_forward", "required_status_checks"] {
        assert!(
            rule(&set, kind).is_some(),
            "{INTEGRITY} has no `{kind}` rule"
        );
    }
    assert_eq!(
        set["bypass_actors"],
        json!([]),
        "{INTEGRITY} names a bypass actor, so somebody can force-push main or merge it red"
    );
    // One name stands for every CI job: `algorik-verify` fails when any
    // selected job failed, was cancelled or never reported.
    assert_eq!(
        required_contexts(),
        ["algorik-verify", "agent boundary"],
        "{INTEGRITY} does not require the gate and the agent boundary"
    );
}

#[test]
fn every_required_check_is_a_job_this_repository_runs() {
    // A required context that matches no job is a check that never reports,
    // and a check that never reports blocks every merge. The job has to run on
    // a pull request too: one that only a push starts never reports on it.
    let mut names = Vec::new();
    for file in ["algorik-ci.yml", "algorik-boundary.yml"] {
        let text = read(&format!(".github/workflows/{file}"));
        assert!(
            text.lines().any(|line| line == "  pull_request:"),
            "{file} does not run on a pull request"
        );
        names.extend(
            text.lines()
                .filter_map(|line| line.strip_prefix("    name: "))
                .map(|name| name.trim().trim_matches('"').to_string()),
        );
    }
    let required = required_contexts();
    assert!(!required.is_empty(), "premise: the ruleset requires checks");
    for context in required {
        assert!(
            names.contains(&context),
            "{INTEGRITY} requires `{context}`, and no pull-request job is named that: {names:?}"
        );
    }
}

#[test]
fn a_code_owner_reviews_every_change_and_only_an_admin_bypasses_it_and_only_through_a_pr() {
    let set = ruleset(REVIEW);
    let pr = rule(&set, "pull_request").expect("the review ruleset has a pull_request rule");
    assert_eq!(
        pr["parameters"]["require_code_owner_review"], true,
        "{REVIEW} does not require a code owner's review"
    );
    assert!(
        pr["parameters"]["required_approving_review_count"]
            .as_u64()
            .is_some_and(|n| n >= 1),
        "{REVIEW} requires no approving review"
    );
    let bypass = set["bypass_actors"].as_array().expect("a list");
    for actor in bypass {
        assert_eq!(
            (
                &actor["actor_type"],
                &actor["actor_id"],
                &actor["bypass_mode"]
            ),
            (&json!("RepositoryRole"), &json!(5), &json!("pull_request")),
            "{REVIEW} lets {actor} bypass review other than as the admin role through a pull \
             request"
        );
    }
}

#[test]
fn the_gate_checks_stay_required_on_main_when_the_committed_ruleset_is_edited() {
    let required = required_contexts();
    for gate in ["algorik-verify", "agent boundary"] {
        assert!(
            required.iter().any(|context| context == gate),
            "{INTEGRITY} no longer requires `{gate}`, so main can be merged without it"
        );
    }
    // `algorik-verify` stands for every other check, so it has to wait for
    // each job and run when one of them failed. A job missing from its
    // `needs` is a check main can be merged without.
    let ci = read(".github/workflows/algorik-ci.yml");
    let jobs: Vec<&str> = ci
        .lines()
        .skip_while(|line| *line != "jobs:")
        .filter_map(|line| line.strip_prefix("  "))
        .filter(|line| !line.starts_with([' ', '#']))
        .filter_map(|line| line.strip_suffix(':'))
        .collect();
    assert!(jobs.len() >= 11, "premise: the jobs were read: {jobs:?}");
    let verify: Vec<&str> = ci.lines().skip_while(|line| *line != "  verify:").collect();
    let needs: Vec<&str> = verify
        .iter()
        .find_map(|line| line.trim().strip_prefix("needs: ["))
        .and_then(|list| list.strip_suffix(']'))
        .expect("the verify job names what it waits for")
        .split(", ")
        .collect();
    for job in jobs.iter().filter(|job| **job != "verify") {
        assert!(
            needs.contains(job),
            "`algorik-verify` does not wait for `{job}`: {needs:?}"
        );
    }
    assert!(
        verify.contains(&"    if: ${{ always() }}"),
        "`algorik-verify` is skipped when a job fails, and a skipped check is not a failed one"
    );
}
