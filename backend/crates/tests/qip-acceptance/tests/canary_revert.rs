//! R12-CICD-9115, ADR 0763: a canary whose SLO gate refuses it, finds no
//! data, cannot be read or does not finish its soak is reverted by the
//! promotion itself, which routes all traffic back to stable and commits an
//! incident record for a person.
//!
//! Read from the committed text, like `cloud_run_canary`: the control plane
//! is suspended (ADR 0093), so no Kargo has evaluated these steps. What the
//! suite holds is that every step of the revert runs only on failure, that
//! the revert only moves percentages and never picks a revision, that it ends
//! failed, and that `releasetask.yaml`'s spent-budget refusal is untouched.
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use std::fs;
use std::path::PathBuf;

fn read(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The promotion's steps, each as its lines, split at the `    - uses:` markers
/// of the `steps:` list, with whole-line comments removed.
fn steps(task: &str) -> Vec<Vec<String>> {
    let body = task
        .split("\n  steps:\n")
        .nth(1)
        .unwrap_or_else(|| panic!("premise: the task has a steps list"));
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with("    - uses:") {
            out.push(vec![line.to_string()]);
        } else if let Some(last) = out.last_mut() {
            last.push(line.to_string());
        }
    }
    out
}

fn alias(step: &[String]) -> Option<String> {
    step.iter()
        .find_map(|l| l.trim().strip_prefix("as: "))
        .map(str::to_string)
}

fn condition(step: &[String]) -> String {
    step.iter()
        .find_map(|l| l.trim().strip_prefix("if: "))
        .unwrap_or("")
        .to_string()
}

fn find<'a>(steps: &'a [Vec<String>], name: &str) -> &'a Vec<String> {
    steps
        .iter()
        .find(|s| alias(s).as_deref() == Some(name))
        .unwrap_or_else(|| panic!("the promotion has no step aliased `{name}`"))
}

fn position(steps: &[Vec<String>], name: &str) -> usize {
    steps
        .iter()
        .position(|s| alias(s).as_deref() == Some(name))
        .unwrap_or_else(|| panic!("the promotion has no step aliased `{name}`"))
}

/// The failure this prevents: ADR 0452 left a refused canary at its share of
/// traffic until a person noticed, and the revert it deferred to this row was
/// nowhere. Every step after the sync runs on failure only (a revert step
/// that ran on success would undo a good canary), the first of them needs the
/// canary to have been both written and pushed (a promotion that failed
/// earlier has nothing to revert), and the chain is ordered
/// sync, revert, record, commit, push, sync, fail.
///
/// Mutation: drop `failure() &&` from `api_revert` (the guard assertion
/// fails); reorder the incident copy before the revert (the order assertion
/// fails); delete the final `fail` (the last assertion fails).
#[test]
fn every_step_after_the_sync_runs_only_on_failure_and_in_the_order_the_revert_needs() {
    let task = read("infrastructure/gitops/kargo/base/promotiontask.yaml");
    let steps = steps(&task);
    let sync = position(&steps, "sync");
    let after = &steps[sync + 1..];
    assert_eq!(
        after.len(),
        7,
        "revert, copy, fill, commit, push, sync, fail"
    );
    for step in after {
        assert!(
            condition(step).contains("failure()"),
            "a step after the sync can run on success: {step:?}"
        );
    }
    let revert = condition(find(&steps, "api_revert"));
    assert!(
        revert.contains("status(\"api_canary\") == \"Succeeded\"")
            && revert.contains("status(\"push\") == \"Succeeded\""),
        "the revert does not require a written and pushed canary: {revert}"
    );
    let order = [
        "api_revert",
        "incident_file",
        "incident_fill",
        "revert_commit",
        "revert_push",
    ]
    .map(|name| position(&steps, name));
    assert!(
        order.windows(2).all(|w| w[0] < w[1]) && order[0] > sync,
        "the revert chain is out of order: {order:?}"
    );
    // Each later step is gated on the one before it succeeding.
    for (step, previous) in [
        ("incident_file", "api_revert"),
        ("incident_fill", "incident_file"),
        ("revert_commit", "incident_fill"),
        ("revert_push", "revert_commit"),
    ] {
        assert!(
            condition(find(&steps, step))
                .contains(&format!("status(\"{previous}\") == \"Succeeded\"")),
            "{step} does not wait for {previous}"
        );
    }
    let last = after.last().unwrap();
    assert!(
        last[0].contains("uses: fail") && condition(last).contains("status(\"api_revert\")"),
        "the promotion does not end failed after a revert: {last:?}"
    );
}

/// The revert moves percentages and nothing else: stable is index 0 as it was
/// before the canary, so it goes to 100 and the canary to 0, and no
/// `revision` or `type` key is written, because a revert that chose a
/// revision could route to one that never served. The two percentages sum to
/// the whole of the traffic.
///
/// Mutation: set the stable percent to 90 (the sum assertion fails) or add a
/// `spec.traffic.0.revision` update (the no-revision assertion fails).
#[test]
fn the_revert_routes_everything_to_stable_and_never_chooses_a_revision() {
    let task = read("infrastructure/gitops/kargo/base/promotiontask.yaml");
    let steps = steps(&task);
    let revert = find(&steps, "api_revert");
    let keys: Vec<(String, String)> = revert
        .windows(2)
        .filter_map(|w| {
            let key = w[0].trim().strip_prefix("- key: ")?;
            let value = w[1].trim().strip_prefix("value: ")?;
            Some((key.to_string(), value.to_string()))
        })
        .collect();
    assert_eq!(
        keys.len(),
        2,
        "the revert writes more than two keys: {keys:?}"
    );
    let percent = |key: &str| -> u32 {
        let value = &keys
            .iter()
            .find(|(k, _)| k == key)
            .unwrap_or_else(|| panic!("no update of {key}: {keys:?}"))
            .1;
        value
            .trim_start_matches("${{ ")
            .trim_end_matches(" }}")
            .parse()
            .unwrap_or_else(|_| panic!("{key} is not a literal percent: {value}"))
    };
    assert_eq!(
        percent("spec.traffic.0.percent"),
        100,
        "stable is not given everything"
    );
    assert_eq!(
        percent("spec.traffic.1.percent"),
        0,
        "the canary keeps a share"
    );
    assert!(
        keys.iter().all(|(k, _)| k.ends_with(".percent")),
        "the revert writes something other than a percent: {keys:?}"
    );
    // The record it commits has a template, and the task fills it from the
    // promotion's own context.
    let template = read("infrastructure/gitops/incidents/_template.yaml");
    assert!(template.contains("state: open"), "{template}");
    let copy = find(&steps, "incident_file").join("\n");
    assert!(
        copy.contains("_template.yaml") && copy.contains("${{ ctx.promotion }}"),
        "the record is not copied from the template under the promotion's name: {copy}"
    );
}

/// The spent-budget refusal of `releasetask.yaml` is the other half of this
/// row and is kept as it was: a 200 passes and any other answer fails, so a
/// spent budget, a typo, a timeout and an unreadable answer all refuse.
///
/// Mutation: change `response.status != 200` to `response.status == 409` (an
/// unreadable answer then no longer fails the step).
#[test]
fn the_release_standing_check_still_refuses_anything_but_an_explicit_200() {
    let release = read("infrastructure/gitops/kargo/base/releasetask.yaml");
    assert!(release.contains("successExpression: response.status == 200"));
    assert!(release.contains("failureExpression: response.status != 200"));
    assert!(
        release.contains("a standing that cannot be read refuses the promotion"),
        "the unconfigured-address refusal is gone"
    );
}
