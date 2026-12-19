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

// --- every status combination -------------------------------------------

/// What a step ended as in a simulated promotion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Succeeded,
    Failed,
    Skipped,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Succeeded => "Succeeded",
            Status::Failed => "Failed",
            Status::Skipped => "Skipped",
        }
    }
}

/// The `if:` of a step as the text between `${{` and `}}`, or none.
fn expression(step: &[String]) -> Option<String> {
    let raw = condition(step);
    if raw.is_empty() {
        return None;
    }
    Some(
        raw.trim()
            .strip_prefix("${{")
            .and_then(|r| r.strip_suffix("}}"))
            .unwrap_or_else(|| panic!("an `if` that is not a ${{{{ }}}} expression: {raw}"))
            .trim()
            .to_string(),
    )
}

/// Evaluate the expressions the promotion's tail uses: `&&`-joined clauses of
/// `failure()`, `success()`, `status("alias") == "Word"` and
/// `vars.argocdApplication != ""`. Anything else panics, so an expression grown
/// beyond what this reading covers is noticed rather than guessed at. A
/// condition that names no status function is read as `success() && <it>`, as
/// Kargo's expression documentation describes for `if` (docs.kargo.io,
/// reference-docs/expressions); that reading is an assumption of this suite and
/// no Kargo has confirmed it here.
fn evaluate(
    text: &str,
    failed_before: bool,
    statuses: &std::collections::BTreeMap<String, Status>,
    app_set: bool,
) -> bool {
    let names_status =
        text.contains("failure()") || text.contains("success()") || text.contains("always()");
    let mut result = if names_status { true } else { !failed_before };
    for clause in text.split("&&").map(str::trim) {
        let value = if clause == "failure()" {
            failed_before
        } else if clause == "success()" {
            !failed_before
        } else if clause == "always()" {
            true
        } else if let Some(rest) = clause.strip_prefix("status(\"") {
            let (alias, word) = rest.split_once("\") == \"").unwrap_or_else(|| {
                panic!("a status clause this reading cannot evaluate: {clause}")
            });
            let word = word.trim_end_matches('"');
            statuses
                .get(alias)
                .copied()
                .unwrap_or(Status::Skipped)
                .word()
                == word
        } else if clause == "vars.argocdApplication != \"\"" {
            app_set
        } else {
            panic!("a clause this reading cannot evaluate: {clause}")
        };
        result &= value;
    }
    result
}

/// The failure this prevents, in every combination rather than the ones a
/// reader thought of: a revert that runs when the canary was never pushed
/// (nothing to revert, and the revert would write a state nobody asked for), a
/// revert that does not run when the sync failed, a revert chain whose later
/// steps run after an earlier one failed, a revert's Argo CD notice sent for an
/// Argo CD application that is not configured, and a revert that runs on a
/// promotion that succeeded.
///
/// The promotion is simulated step by step from `api_canary` on, with each
/// fallible step's outcome taken from the scenario, a step with no `if` read as
/// `success()`, and every step's `if` evaluated by the exact text in
/// `promotiontask.yaml`. For every combination of: the canary step skipped,
/// succeeded or failed; the push succeeding or failing; the sync succeeding or
/// failing, or Argo CD not being configured; a step added between push and sync
/// failing; and each of the revert's own steps failing in turn, the revert's
/// steps ran exactly when the independent rule says they should.
///
/// Mutation: drop `status("push") == "Succeeded"` from `api_revert` (the push-
/// failed scenario now reverts); drop `vars.argocdApplication != ""` from the
/// revert's own Argo CD update (the unconfigured-application scenario now sends
/// a notice); drop `failure() &&` from any tail step (a success now reverts).
#[test]
fn the_revert_runs_in_exactly_the_combinations_a_pushed_failed_canary_calls_for() {
    use std::collections::BTreeMap;
    let task = read("infrastructure/gitops/kargo/base/promotiontask.yaml");
    let steps = steps(&task);
    let canary_at = position(&steps, "api_canary");
    let tail = &steps[canary_at..];
    // The tail's aliases, in order; a step with none is named by its place.
    let named: Vec<String> = tail
        .iter()
        .enumerate()
        .map(|(i, s)| alias(s).unwrap_or_else(|| format!("#{i}")))
        .collect();
    let revert_chain = [
        "api_revert",
        "incident_file",
        "incident_fill",
        "revert_commit",
        "revert_push",
    ];

    let mut scenarios = 0usize;
    for canary in [Status::Skipped, Status::Succeeded, Status::Failed] {
        for push in [Status::Succeeded, Status::Failed] {
            for sync in [Status::Succeeded, Status::Failed] {
                for app_set in [true, false] {
                    for external in [false, true] {
                        for chain_failure in
                            std::iter::once(None).chain((0..revert_chain.len()).map(Some))
                        {
                            scenarios += 1;
                            let mut statuses: BTreeMap<String, Status> = BTreeMap::new();
                            let mut failed = false;
                            let mut ran: Vec<String> = Vec::new();
                            for (index, step) in tail.iter().enumerate() {
                                let name = named[index].clone();
                                let runs = match expression(step) {
                                    // `api_canary`'s own condition reads outputs of earlier
                                    // steps, taken as the scenario's canary status.
                                    _ if name == "api_canary" => canary != Status::Skipped,
                                    Some(text) => evaluate(&text, failed, &statuses, app_set),
                                    None => !failed,
                                };
                                let mut status = if runs {
                                    Status::Succeeded
                                } else {
                                    Status::Skipped
                                };
                                if runs {
                                    let fails = match name.as_str() {
                                        "api_canary" => canary == Status::Failed,
                                        "push" => push == Status::Failed,
                                        "sync" => sync == Status::Failed,
                                        n => chain_failure.is_some_and(|c| revert_chain[c] == n),
                                    };
                                    if fails {
                                        status = Status::Failed;
                                    }
                                    ran.push(name.clone());
                                }
                                statuses.insert(name.clone(), status);
                                if status == Status::Failed {
                                    failed = true;
                                }
                                // A step a later commit adds between the push and the sync.
                                if name == "push" && status == Status::Succeeded && external {
                                    failed = true;
                                }
                            }
                            let ran = |n: &str| ran.iter().any(|r| r == n);
                            let canary_written = canary == Status::Succeeded;
                            let pushed = canary_written && push == Status::Succeeded;
                            let sync_ran = pushed && app_set;
                            let broke =
                                (sync_ran && sync == Status::Failed && !external) || external;
                            // The independent rule.
                            let revert_expected = pushed && broke;
                            let context = format!(
                                "canary {canary:?}, push {push:?}, sync {sync:?}, app set {app_set}, \
                                 external failure {external}, chain failure {chain_failure:?}"
                            );
                            assert_eq!(
                                ran("api_revert"),
                                revert_expected,
                                "the revert's first step ran or not against the rule: {context}"
                            );
                            let mut upstream_ok = revert_expected;
                            for (i, name) in revert_chain.iter().enumerate() {
                                assert_eq!(
                                    ran(name),
                                    upstream_ok,
                                    "{name} ran or not against the chain's rule: {context}"
                                );
                                upstream_ok = upstream_ok && chain_failure != Some(i);
                            }
                            // The revert's own Argo CD notice: the chain reached its push
                            // and Argo CD is configured.
                            let notice = tail
                                .iter()
                                .enumerate()
                                .find(|(i, s)| {
                                    s[0].contains("uses: argocd-update")
                                        && *i > position(tail, "revert_push")
                                })
                                .map(|(i, _)| named[i].clone())
                                .unwrap_or_else(|| panic!("the revert has no Argo CD update"));
                            assert_eq!(
                                ran(&notice),
                                upstream_ok && app_set,
                                "the revert's Argo CD notice ran or not against the rule: {context}"
                            );
                            // The promotion ends failed after a revert, and only then.
                            let last = named.last().unwrap();
                            assert_eq!(
                                ran(last),
                                ran("api_revert") && chain_failure != Some(0),
                                "the final fail ran or not against the rule: {context}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(
        scenarios > 250,
        "premise: the combinations were enumerated, {scenarios}"
    );
}

// --- the dev fault-injection drill ---------------------------------------

/// The gate's Python, from its `python3 - <<'PY'` heredoc.
fn gate_python(path: &str) -> String {
    let text = read(path);
    let start = text
        .find("python3 - <<'PY'\n")
        .expect("the gate runs a heredoc")
        + "python3 - <<'PY'\n".len();
    let body = &text[start..];
    let end = body.find("\n          PY\n").expect("the heredoc closes");
    body[..end]
        .lines()
        .map(|l| l.get(10..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Run the gate with a stub `gcloud` that reports `traffic` for the service.
fn run_gate(tag: &str, traffic: &str, drill: Option<&str>) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("qip-gate-drill-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = dir.join("gcloud");
    std::fs::write(
        &stub,
        format!("#!/bin/bash\ncase \"$*\" in\n  *'run services describe'*) echo '{{\"status\":{{\"traffic\":{traffic}}}}}' ;;\n  *) exit 1 ;;\nesac\n"),
    )
    .unwrap();
    std::process::Command::new("chmod")
        .arg("+x")
        .arg(&stub)
        .status()
        .unwrap();
    let script = dir.join("gate.py");
    std::fs::write(
        &script,
        gate_python("infrastructure/gitops/envs/dev/slo-gate.yaml"),
    )
    .unwrap();
    // Bounded: a gate that did not refuse goes on to soak for 600 seconds, and
    // a test that waited for that would turn a mutation into a hang.
    let mut command = std::process::Command::new("timeout");
    command
        .arg("20")
        .arg("python3")
        .arg(&script)
        .env(
            "PATH",
            format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
        )
        .env_remove("QIP_SLO_GATE_DRILL");
    if let Some(value) = drill {
        command.env("QIP_SLO_GATE_DRILL", value);
    }
    let out = command.output().unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The drill is a committed input and a branch of the dev gate that refuses a
/// canary that exists, before the soak, only when the input sets the variable;
/// with no canary it changes nothing; the other environments carry neither the
/// branch nor an input. The failure this prevents: the revert is exercised for
/// the first time by a bad canary nobody planned, or the drill left on refuses
/// every canary silently.
///
/// Mutation: delete the `QIP_SLO_GATE_DRILL` branch from the dev gate (the
/// drill assertion fails); move it after the soak sleep (the ordering
/// assertion fails); copy the branch into the test environment's gate (the
/// last assertion fails); make the input set another value (the input
/// assertion fails).
#[test]
fn the_dev_drill_refuses_a_canary_before_the_soak_and_only_when_asked_and_only_in_dev() {
    let canary = r#"[{"tag":"standby","percent":10,"revisionName":"qip-dev-api-aaaaaaaaaaaa"}]"#;
    let none = r#"[{"tag":"stable","percent":100,"revisionName":"r"}]"#;

    // With the drill set and a canary, the gate refuses at once (a soak is 600
    // seconds, so a test that returned means it did not wait).
    let (code, out) = run_gate("drill", canary, Some("refuse"));
    assert_ne!(code, Some(0), "the drill did not refuse a canary: {out}");
    assert!(
        out.contains("drill: a refusal of canary qip-dev-api-aaaaaaaaaaaa is injected"),
        "{out}"
    );
    assert!(
        !out.contains("soaking"),
        "the drill refused only after announcing a soak: {out}"
    );
    // With the drill set and no canary there is nothing to refuse.
    let (code, out) = run_gate("drill-none", none, Some("refuse"));
    assert_eq!(
        code,
        Some(0),
        "the drill refused a promotion with no canary: {out}"
    );
    // Any other value is no drill: the branch compares for exactly `refuse`
    // (a run with another value would go on to soak for 600 seconds, which
    // this test does not wait for).
    assert!(
        gate_python("infrastructure/gitops/envs/dev/slo-gate.yaml")
            .contains("os.environ.get(\"QIP_SLO_GATE_DRILL\", \"\") == \"refuse\""),
        "the drill branch does not compare the variable with exactly `refuse`"
    );

    // The branch sits before the sleep.
    let python = gate_python("infrastructure/gitops/envs/dev/slo-gate.yaml");
    assert!(
        python.find("QIP_SLO_GATE_DRILL").unwrap()
            < python.find("time.sleep(SOAK_SECONDS)").unwrap(),
        "the drill branch is after the soak"
    );

    // The committed input sets exactly that variable, and is not listed in the
    // kustomization, so nothing runs it until a person adds it.
    let input = read("infrastructure/gitops/envs/dev/drills/refuse-canary.yaml");
    assert!(
        input
            .lines()
            .any(|l| l.trim() == "- name: QIP_SLO_GATE_DRILL")
            && input.lines().any(|l| l.trim() == "value: refuse"),
        "the drill input does not set the variable to refuse"
    );
    assert!(
        !read("infrastructure/gitops/envs/dev/kustomization.yaml").contains("refuse-canary"),
        "the drill input is wired in by default"
    );
    // No other environment has the branch or an input.
    for environment in ["test", "stage", "prod"] {
        assert!(
            !read(&format!(
                "infrastructure/gitops/envs/{environment}/slo-gate.yaml"
            ))
            .contains("QIP_SLO_GATE_DRILL"),
            "{environment}'s gate carries the drill branch"
        );
        assert!(
            !std::path::Path::new(&format!(
                "{}/../../../../infrastructure/gitops/envs/{environment}/drills",
                env!("CARGO_MANIFEST_DIR")
            ))
            .exists(),
            "{environment} has a drills directory"
        );
    }
}
