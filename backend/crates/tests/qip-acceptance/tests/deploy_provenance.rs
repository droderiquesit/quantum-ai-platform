//! What `deploy.yml` will sign, proven by running its own gate steps.
//!
//! R12-CICD-9066: agent-produced code goes through Git, tests, attestation
//! and deployment policy like any other change, and a fork or pull-request
//! commit cannot be signed. The workflow's attestor holds the one key Binary
//! Authorization admits an image on, so the property that matters is which
//! commits reach the step that uses it.
//!
//! The automatic path's refusal is a shell step; it is extracted from the
//! committed workflow and executed under each event shape, rather than read,
//! because a script that reads correctly and exits 0 on every input is the
//! failure a text check cannot see.
#![allow(clippy::panic_in_result_fn)]

use std::process::Command;

use qip_acceptance::read;

const DEPLOY: &str = ".github/workflows/deploy.yml";

/// The `run: |` body of the step named `name`, dedented.
fn step_script(workflow: &str, name: &str) -> String {
    let marker = format!("- name: {name}\n");
    let at = workflow
        .find(&marker)
        .unwrap_or_else(|| panic!("{DEPLOY} has no step named {name:?}"));
    let rest = &workflow[at + marker.len()..];
    let step_indent = workflow[..at]
        .rsplit('\n')
        .next()
        .map_or(0, |line| line.len());
    let mut lines = rest.lines();
    // Up to the `run: |` key of this step and no further than the next step.
    let mut found = false;
    for line in lines.by_ref() {
        let indent = line.len() - line.trim_start().len();
        if line.trim_start().starts_with("- name:") && indent <= step_indent {
            break;
        }
        if line.trim() == "run: |" {
            found = true;
            break;
        }
    }
    assert!(found, "{DEPLOY}: step {name:?} has no `run: |` block");
    let body: Vec<&str> = lines
        .take_while(|line| {
            line.trim().is_empty() || line.len() - line.trim_start().len() > step_indent + 2
        })
        .collect();
    let indent = body
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    body.iter()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Run `script` under bash with exactly `env` and report its exit code.
fn run(script: &str, env: &[(&str, &str)]) -> i32 {
    let mut command = Command::new("bash");
    command.arg("-c").arg(script).env_clear();
    command.env("PATH", "/usr/bin:/bin");
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("cannot run bash: {error}"));
    output.status.code().unwrap_or(-1)
}

#[test]
fn a_ci_run_started_by_a_pull_request_or_from_a_fork_cannot_start_a_deployment() {
    // Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with
    // `cmp` identical: the event test `!= "push"` made `!= "pull_request"`
    // failed at the admitting half ("a push to this repository was refused");
    // `exit 1` turned `exit 0` in the two refusal arms failed at the
    // per-case refusal ("a pull request ... reached the images job");
    // the repository test inverted to `==`, and weakened to `!= ""`, failed
    // the same way. Not a mutation that fires: dropping the `''|` empty-event
    // arm passes, because the later `!= "push"` refuses an empty event too;
    // the arm is redundant defence, not the control.
    let workflow = read(DEPLOY);
    let script = step_script(&workflow, "the triggering ci run is this repository's own");
    let this = "droderiquesit/quantum-ai-platform";

    // The admitting half first: a push to this repository proceeds. Without
    // it, a script that refused everything would pass every case below.
    assert_eq!(
        run(
            &script,
            &[
                ("TRIGGER_EVENT", "push"),
                ("TRIGGER_REPOSITORY", this),
                ("THIS_REPOSITORY", this)
            ]
        ),
        0,
        "a push to this repository was refused, so the gate refuses everything"
    );

    for (case, event, repository) in [
        ("a pull request from this repository", "pull_request", this),
        (
            "a pull request from a fork",
            "pull_request",
            "someone/quantum-ai-platform",
        ),
        ("a pull_request_target run", "pull_request_target", this),
        (
            "a push to a fork whose branch is called main",
            "push",
            "someone/quantum-ai-platform",
        ),
        ("a run naming no event", "", this),
        ("a run naming no repository", "push", ""),
    ] {
        assert_ne!(
            run(
                &script,
                &[
                    ("TRIGGER_EVENT", event),
                    ("TRIGGER_REPOSITORY", repository),
                    ("THIS_REPOSITORY", this),
                ]
            ),
            0,
            "{case} reached the images job, which builds that commit and has the \
             environment's attestor sign it"
        );
    }

    // And the step runs on the automatic path at all.
    let marker = "- name: the triggering ci run is this repository's own\n";
    let header = &workflow[workflow.find(marker).unwrap_or(0)..];
    assert!(
        header
            .lines()
            .nth(1)
            .is_some_and(|line| line.trim() == "if: github.event_name == 'workflow_run'"),
        "the provenance step is not bound to the workflow_run path it guards"
    );
}

#[test]
fn a_dispatched_deployment_trusts_only_a_ci_run_started_by_a_push() {
    // On the manual path the commit's ci history is asked for. A pull
    // request's ci run carries the pull request's head as its `head_sha` and
    // succeeds like any other, so a query without `event=push` finds it and
    // a dispatch naming a fork's commit signs the fork's code.
    let workflow = read(DEPLOY);
    for step in [
        "ci succeeded for this commit",
        "static analysis passed in that ci run",
    ] {
        let script = step_script(&workflow, step);
        let queries: Vec<&str> = script
            .lines()
            .filter(|line| line.contains("actions/workflows/ci.yml/runs?"))
            .collect();
        assert!(
            !queries.is_empty(),
            "premise: step {step:?} no longer asks for the commit's ci runs"
        );
        for query in queries {
            assert!(
                query.contains("head_sha=${DEPLOY_SHA}")
                    && query.contains("&status=success")
                    && query.contains("&event=push"),
                "step {step:?} trusts a ci run not started by a push: {query}"
            );
        }
    }
}

#[test]
fn only_a_branch_of_this_repository_can_obtain_the_signing_identity() {
    // Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with
    // `cmp` identical, each failing the assertion below: dropping the
    // `startsWith('refs/heads/')` clause; widening it to `refs/`; dropping
    // the `attribute.repository ==` clause.
    // The workflow's checks are the first line; the identity federation is
    // the second, and holds even against an edited workflow. A pull request
    // authenticates as `refs/pull/<n>/merge` and a tag as `refs/tags/<t>`;
    // the provider admits neither.
    let cicd: String = read("infrastructure/terraform/modules/cicd/main.tf")
        .split_whitespace()
        .collect();
    // Since ADR 0718 decision 2 the agent actor terms follow these two;
    // both terms stay, first, and unchanged.
    assert!(
        cicd.contains(
            "attribute_condition=join(\"&&\",concat([\"attribute.repository=='${var.github_repository}'\",\"attribute.ref.startsWith('refs/heads/')\",],local.agent_actor_terms,))"
        ),
        "the GitHub provider admits a token from a pull-request or tag ref, so a run that is \
         not a branch of this repository can impersonate the account that signs"
    );
}

/// The `- name: <name>` step's own text, up to the next step of its job.
fn step_text<'a>(workflow: &'a str, name: &str) -> &'a str {
    let marker = format!("      - name: {name}\n");
    let at = workflow
        .find(&marker)
        .unwrap_or_else(|| panic!("{DEPLOY} has no step named {name:?}"));
    let rest = &workflow[at + marker.len()..];
    let end = rest
        .find("\n      - name:")
        .or_else(|| rest.find("\n  # "))
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn a_high_or_critical_finding_stops_an_image_before_it_is_signed_on_every_path() {
    // R12-SEC-9070: security findings are triaged by a severity policy that
    // controls promotion. The policy is two committed bars that agree — the
    // image scan's `--severity CRITICAL,HIGH` and CodeQL's
    // `min_security_severity` 7.0, the bottom of its "high" band — and what
    // makes either control promotion is where it runs: before the attestor
    // signs, with nothing able to skip it. A scan that warns, or that runs
    // only when the job built (and not when it promotes a digest built
    // earlier), would leave the policy written and the promotion unchanged.
    let workflow = read(DEPLOY);
    let scan = step_text(&workflow, "scan image");
    for flag in ["--severity CRITICAL,HIGH", "--exit-code 1", "trivy image"] {
        assert!(
            scan.contains(flag),
            "the image scan does not carry `{flag}`, so a high or critical finding does not \
             stop the image"
        );
    }
    let header: Vec<&str> = scan
        .lines()
        .take_while(|line| line.trim() != "run: |")
        .collect();
    assert!(
        !header.iter().any(|line| {
            let line = line.trim();
            line.starts_with("if:") || line.starts_with("continue-on-error:")
        }),
        "the image scan is conditional or allowed to fail ({header:?}); a promotion that \
         skips it signs an image nobody scanned"
    );

    let scanned = workflow.find("      - name: scan image\n");
    let signed = workflow.find("      - name: sign the pushed image\n");
    let pushed = workflow.find("      - name: push\n");
    assert!(
        matches!((scanned, pushed, signed), (Some(s), Some(p), Some(g)) if s < p && p < g),
        "the image is not scanned before it is pushed and signed; the attestation would \
         admit bytes the severity bar never saw"
    );

    // The images job between the scan and the signature holds no step that
    // may fail without failing the job.
    let images_job = &workflow[scanned.unwrap_or(0)..signed.unwrap_or(0)];
    assert!(
        !images_job.contains("continue-on-error: true"),
        "a step between the scan and the signature may fail without failing the job"
    );

    // And the two bars are one policy, not two that drifted.
    let policy: serde_json::Value = serde_json::from_str(&read("scripts/sast-policy.json"))
        .unwrap_or_else(|error| panic!("scripts/sast-policy.json does not parse: {error}"));
    assert_eq!(
        policy["min_security_severity"].as_f64(),
        Some(7.0),
        "CodeQL's blocking bar is no longer the bottom of the high band the image scan stops on"
    );
    assert_eq!(policy["band"].as_str(), Some("high"));
    let ci = read(".github/workflows/ci.yml");
    assert!(
        ci.contains("--severity CRITICAL,HIGH \\\n            --exit-code 1"),
        "ci's filesystem scan no longer stops on the same high and critical bar"
    );
}

/// The text of the `gate` job: from its key to the next job's key.
fn gate_job(workflow: &str) -> &str {
    let at = workflow
        .find("\n  gate:\n")
        .unwrap_or_else(|| panic!("{DEPLOY} has no `gate` job"));
    let rest = &workflow[at + 1..];
    let end = rest[1..]
        .lines()
        .scan(1usize, |offset, line| {
            let start = *offset;
            *offset += line.len() + 1;
            Some((start, line))
        })
        .find(|(_, line)| {
            line.starts_with("  ")
                && !line.starts_with("   ")
                && !line.trim_start().starts_with('#')
                && line.trim_end().ends_with(':')
        })
        .map_or(rest.len(), |(start, _)| start);
    &rest[..end]
}

#[test]
fn a_deployment_whose_ci_run_did_not_succeed_is_refused_on_both_paths() {
    // R12-CICD-9106: the deploy gates on ci. `deploy.yml` holds that in two
    // steps of its `gate` job, one per trigger. Until 2026-10-24 either
    // could be deleted and no acceptance suite failed. AUDIT-3 found it:
    // the row was COMPLETE on a test that reads neither workflow. Each
    // script is extracted from the committed workflow and run under bash,
    // admitting case first, because a script that exits 1 on every input
    // passes every refusal below.
    let workflow = read(DEPLOY);
    let gate = gate_job(&workflow);

    // The automatic path: the conclusion of the ci run that triggered this.
    let step = "the triggering ci run succeeded";
    assert!(
        gate.contains(&format!(
            "      - name: {step}\n        if: github.event_name == 'workflow_run'\n"
        )),
        "step {step:?} is not in the gate job bound to the workflow_run path it guards"
    );
    assert!(
        step_text(&workflow, step)
            .contains("CI_CONCLUSION: ${{ github.event.workflow_run.conclusion }}"),
        "step {step:?} no longer reads the triggering run's conclusion"
    );
    let script = step_script(&workflow, step);
    assert_eq!(
        run(&script, &[("CI_CONCLUSION", "success")]),
        0,
        "a successful ci run was refused, so the automatic path refuses everything"
    );
    for conclusion in [
        "failure",
        "cancelled",
        "timed_out",
        "skipped",
        "neutral",
        "action_required",
        "stale",
        "startup_failure",
        "",
    ] {
        assert_ne!(
            run(&script, &[("CI_CONCLUSION", conclusion)]),
            0,
            "a ci run that concluded {conclusion:?} started a deployment"
        );
    }

    // The manual path: the commit's own push-event ci history, through `gh`.
    // A stand-in `gh` on PATH answers the `--jq '.total_count'` query with a
    // fixed count, or fails the way an unreachable API does.
    let step = "ci succeeded for this commit";
    assert!(
        gate.contains(&format!(
            "      - name: {step}\n        if: github.event_name == 'workflow_dispatch'\n"
        )),
        "step {step:?} is not in the gate job bound to the workflow_dispatch path it guards"
    );
    let script = step_script(&workflow, step);
    let bin = std::env::temp_dir().join(format!("qip-deploy-gate-gh-{}", std::process::id()));
    std::fs::create_dir_all(&bin).unwrap_or_else(|error| panic!("{bin:?}: {error}"));
    let gh = bin.join("gh");
    std::fs::write(
        &gh,
        "#!/bin/bash\n[ \"$FAKE_GH_FAIL\" = 1 ] && exit 1\necho \"$FAKE_GH_COUNT\"\n",
    )
    .unwrap_or_else(|error| panic!("{gh:?}: {error}"));
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|error| panic!("{gh:?}: {error}"));
    }
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let manual = |count: &str, fail: &str| {
        run(
            &script,
            &[
                ("PATH", path.as_str()),
                ("FAKE_GH_COUNT", count),
                ("FAKE_GH_FAIL", fail),
                ("GH_TOKEN", "unused"),
                ("THIS_REPOSITORY", "droderiquesit/quantum-ai-platform"),
                ("DEPLOY_SHA", "0123456789abcdef0123456789abcdef01234567"),
            ],
        )
    };
    assert_eq!(
        manual("1", "0"),
        0,
        "a commit with a successful push-event ci run was refused, so the manual path \
         refuses everything"
    );
    // An empty or `null` count is a bash error in `[ "$runs" -lt 1 ]`, and
    // an `if` condition is exempt from `set -e`: before the step checked the
    // count was a number, either fell through to "ci succeeded".
    for (case, count, fail) in [
        ("no successful ci run", "0", "0"),
        ("an unreachable API", "", "1"),
        ("an empty answer", "", "0"),
        ("a null answer", "null", "0"),
        ("a non-numeric answer", "1; true", "0"),
    ] {
        assert_ne!(
            manual(count, fail),
            0,
            "a dispatch with {case} for its commit started a deployment"
        );
    }
    let _ = std::fs::remove_dir_all(&bin);
}

/// R12-CICD-9066: infrastructure goes through the same tests as code. The
/// apply actions of `infra.yml` run the same refusal deploy.yml does: a
/// commit with no successful push-started ci run is not applied. The step is
/// executed against a stub `gh` that reports each count, because a step that
/// reads correctly and exits 0 on every input is what a text check misses.
#[test]
fn an_infrastructure_apply_of_a_commit_ci_has_not_passed_is_refused() {
    let workflow = read(".github/workflows/infra.yml");
    let marker = "- name: ci succeeded for this commit\n";
    let at = workflow
        .find(marker)
        .unwrap_or_else(|| panic!("infra.yml has no ci gate step"));
    let condition = workflow[at + marker.len()..]
        .lines()
        .next()
        .unwrap_or_default()
        .trim();
    assert_eq!(
        condition, "if: inputs.action == 'up' || inputs.action == 'apps'",
        "the ci gate must cover both apply actions"
    );
    let apply = workflow
        .find("- name: up\n")
        .unwrap_or_else(|| panic!("premise: infra.yml has an up step"));
    assert!(at < apply, "the ci gate must run before the apply");

    let script = step_script(&workflow, "ci succeeded for this commit");
    assert!(
        script.contains("head_sha=${THIS_SHA}&status=success&event=push"),
        "the gate trusts a ci run not started by a push: {script}"
    );
    let dir = std::env::temp_dir().join(format!("qip-infra-gate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("scratch dir: {e}"));
    let gh = dir.join("gh");
    let path = format!("{}:/usr/bin:/bin", dir.display());
    for (count, expected) in [("0", 1), ("", 1), ("null", 1), ("1", 0), ("3", 0)] {
        std::fs::write(&gh, format!("#!/bin/bash\necho '{count}'\n"))
            .unwrap_or_else(|e| panic!("stub gh: {e}"));
        let status = Command::new("chmod")
            .arg("+x")
            .arg(&gh)
            .status()
            .unwrap_or_else(|e| panic!("chmod: {e}"));
        assert!(status.success());
        let code = {
            let mut command = Command::new("bash");
            command.arg("-c").arg(&script).env_clear();
            command.env("PATH", &path);
            command.env("THIS_REPOSITORY", "owner/repo");
            command.env("THIS_SHA", "abc123");
            command
                .output()
                .map_or(-1, |o| o.status.code().unwrap_or(-1))
        };
        assert_eq!(code, expected, "ci run count {count:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// R12-CICD-7116 and R12-CICD-7119: a deploy is not promoted unless the
/// simulation gate and the performance gate succeeded in the ci run it
/// trusts. ci.yml must define both jobs under the names the deploy step reads,
/// and the step is executed against a stub `gh` that runs the step's own
/// `--jq` filter with real jq over fixture JSON, because a step that exits 0
/// on every answer, or a filter reading the wrong field or picking the wrong
/// jobs, is what a text check misses. Mutation-verified 2026-12-23, each
/// restored byte-for-byte with `cmp`: the runs filter `.workflow_runs[0].id`
/// changed to `.run_number` failed at the dispatched case (the fixture's
/// run_number is 12345 and the stub refuses that run, exit 2 against the
/// expected 0); `select(.name == ...)` changed to `!=` failed at the both-gates
/// case (the unrelated successful job makes the conclusion more than
/// `success`, exit 1 against 0); and ` // empty` dropped from the runs filter
/// failed the recorded query assertion.
#[test]
fn a_deployment_whose_simulation_or_performance_gate_did_not_succeed_is_refused() {
    let ci = read(".github/workflows/ci.yml");
    for (job, name) in [
        ("simulation-gate", "simulation gate"),
        ("performance-gate", "performance gate"),
    ] {
        assert!(
            ci.contains(&format!("\n  {job}:\n    name: {name}\n")),
            "ci.yml does not define the {name} job the deploy gate requires"
        );
    }
    assert!(
        ci.contains("--test performance") && ci.contains("--test arch_056_simulation_engine"),
        "a gate job no longer runs its suite"
    );
    // The performance gate's flags, read inside its own job block, not
    // anywhere in ci.yml (reader 2026-12-11): a `--release` in another job
    // would satisfy a file-wide check while this gate timed debug builds.
    let start = ci
        .find("\n  performance-gate:\n")
        .expect("premise: ci.yml has the performance-gate job");
    let block: String = ci[start + 1..]
        .lines()
        .enumerate()
        .take_while(|(index, line)| {
            *index == 0 || !line.starts_with("  ") || line.starts_with("   ")
        })
        .map(|(_, line)| format!("{line}\n"))
        .collect();
    assert!(
        block.contains("cargo test") && block.lines().count() > 3,
        "premise: the performance-gate block was read: {block}"
    );
    for flag in [
        "--release",
        "--test-threads=1",
        "--test performance",
        "--test m5_performance",
    ] {
        assert!(
            block.contains(flag),
            "ci.yml's performance-gate job does not pass {flag}; its timings are not the gate's"
        );
    }

    // The step is run, and the stub `gh` runs the `--jq` filter it is
    // handed with real jq over fixture JSON. A stub that echoes an answer
    // cannot tell a filter that reads the run id from one that reads the run
    // number, or a `select(.name == ...)` that picks the named gate from one
    // that picks every other job.
    if Command::new("jq").arg("--version").output().is_err() {
        eprintln!(
            "premise: jq is not installed, so the step's --jq filters cannot be run on \
             fixtures; this test skips"
        );
        return;
    }
    let workflow = read(DEPLOY);
    let script = step_script(
        &workflow,
        "the simulation and performance gates passed in that ci run",
    );
    let dir = std::env::temp_dir().join(format!("qip-gates-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("scratch dir: {e}"));
    let gh = dir.join("gh");
    std::fs::write(
        &gh,
        r#"#!/bin/bash
printf '%s\n' "$*" >> "$GH_LOG"
jq_expr=""
previous=""
for argument in "$@"; do
  if [ "$previous" = "--jq" ]; then jq_expr="$argument"; fi
  previous="$argument"
done
if [ -z "$jq_expr" ]; then
  echo "gh stub: call without --jq: $*" >&2
  exit 2
fi
case "$*" in
  *'actions/workflows/ci.yml/runs'*)
    printf '%s' "$RUNS_JSON" > "$GH_TMP/runs.json"
    exec jq -r "$jq_expr" "$GH_TMP/runs.json"
    ;;
  *'actions/runs/'*'/jobs'*)
    case "$*" in
      *"/actions/runs/${EXPECTED_RUN}/jobs"*) ;;
      *) echo "gh stub: unexpected run id: $*" >&2; exit 2 ;;
    esac
    printf '%s' "$JOBS_JSON" > "$GH_TMP/jobs.json"
    exec jq -r "$jq_expr" "$GH_TMP/jobs.json"
    ;;
  *)
    echo "unexpected gh call: $*" >&2
    exit 2
    ;;
esac
"#,
    )
    .unwrap_or_else(|e| panic!("stub gh: {e}"));
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&gh)
        .status()
        .unwrap_or_else(|e| panic!("chmod: {e}"));
    assert!(status.success());
    let path = format!("{}:/usr/bin:/bin", dir.display());
    let log = dir.join("gh.log");

    // Run the step with `trigger_run_id` as the triggering run (empty for
    // the workflow_dispatch path), `expected_run` as the only run whose jobs
    // the stub answers, and the two fixtures as the API answers.
    let run = |trigger_run_id: &str,
               expected_run: &str,
               runs_json: &str,
               jobs_json: &str|
     -> (i32, String) {
        let _ = std::fs::remove_file(&log);
        let mut command = Command::new("bash");
        command.arg("-c").arg(&script).env_clear();
        command.env("PATH", &path);
        command.env("THIS_REPOSITORY", "owner/repo");
        command.env("DEPLOY_SHA", "abc123");
        command.env("TRIGGER_RUN_ID", trigger_run_id);
        command.env("RUNS_JSON", runs_json);
        command.env("JOBS_JSON", jobs_json);
        command.env("EXPECTED_RUN", expected_run);
        command.env("GH_LOG", &log);
        command.env("GH_TMP", &dir);
        let code = command
            .output()
            .map_or(-1, |o| o.status.code().unwrap_or(-1));
        (code, std::fs::read_to_string(&log).unwrap_or_default())
    };

    // A jobs list with an unrelated successful job beside the gates, so a
    // select that took every *other* job would read more than one conclusion.
    const BOTH_GATES: &str = r#"{"total_count":3,"jobs":[
        {"name":"format","conclusion":"success"},
        {"name":"simulation gate","conclusion":"success"},
        {"name":"performance gate","conclusion":"success"}]}"#;
    let jobs = |simulation: &str, performance: &str| -> String {
        let mut entries = vec![r#"{"name":"format","conclusion":"success"}"#.to_string()];
        if !simulation.is_empty() {
            entries.push(format!(
                r#"{{"name":"simulation gate","conclusion":"{}"}}"#,
                simulation
            ));
        }
        if !performance.is_empty() {
            entries.push(format!(
                r#"{{"name":"performance gate","conclusion":"{}"}}"#,
                performance
            ));
        }
        format!(
            r#"{{"total_count":{},"jobs":[{}]}}"#,
            entries.len(),
            entries.join(",")
        )
    };

    // The workflow_run path: the triggering run is known, so only the jobs
    // list is read, through the step's own --jq filter.
    let direct = |simulation: &str, performance: &str| -> (i32, String) {
        let fixture = jobs(simulation, performance);
        run("42", "42", r#"{"workflow_runs":[]}"#, &fixture)
    };
    let (status, calls) = direct("success", "success");
    assert_eq!(
        status, 0,
        "both gates passed and the deploy was refused: {calls}"
    );
    for (case, simulation, performance) in [
        ("no simulation gate", "", "success"),
        ("no performance gate", "success", ""),
        ("a failed simulation gate", "failure", "success"),
        ("a cancelled performance gate", "success", "cancelled"),
    ] {
        let (status, calls) = direct(simulation, performance);
        assert_eq!(status, 1, "a deploy with {case} was admitted: {calls}");
    }
    // A job whose name only contains the gate's name is not the gate.
    let others = r#"{"total_count":2,"jobs":[
        {"name":"simulation gate shadow","conclusion":"success"},
        {"name":"performance gate","conclusion":"success"}]}"#;
    let (status, calls) = run("42", "42", r#"{"workflow_runs":[]}"#, others);
    assert_eq!(
        status, 1,
        "a differently named job was read as the simulation gate: {calls}"
    );

    // The workflow_dispatch path: no triggering run id, so the step asks gh
    // for the commit's last successful push-started ci run and reads that
    // run's gates (reader 2026-12-11). The fixture's run_number differs from
    // its id, so a filter reading `.run_number` asks for another run and the
    // stub refuses it.
    let runs_one = r#"{"total_count":1,"workflow_runs":[{"id":77,"run_number":12345}]}"#;
    let (status, calls) = run("", "77", runs_one, BOTH_GATES);
    assert_eq!(
        status, 0,
        "a dispatched deploy with a ci run id was refused: {calls}"
    );
    assert!(
        calls.contains("actions/workflows/ci.yml/runs?head_sha=abc123&status=success&event=push")
            && calls.contains("--jq .workflow_runs[0].id // empty")
            && calls.contains("actions/runs/77/jobs")
            && calls.contains("--jq .jobs[] | select(.name == \"simulation gate\") | .conclusion")
            && calls.contains("--jq .jobs[] | select(.name == \"performance gate\") | .conclusion"),
        "the dispatched path did not look the run up and read its gates through their own \
         filters: {calls}"
    );
    let (status, calls) = run(
        "",
        "77",
        r#"{"total_count":0,"workflow_runs":[]}"#,
        BOTH_GATES,
    );
    assert_eq!(
        status, 1,
        "a dispatched deploy with an empty runs list was admitted: {calls}"
    );
    let (status, calls) = run(
        "",
        "77",
        r#"{"total_count":1,"workflow_runs":[{}]}"#,
        BOTH_GATES,
    );
    assert_eq!(
        status, 1,
        "a run with no id was admitted as a ci run to read: {calls}"
    );
    let (status, calls) = run("", "77", runs_one, &jobs("failure", "success"));
    assert_eq!(
        status, 1,
        "a dispatched deploy trusted a ci run whose simulation gate failed: {calls}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A scratch directory holding executable stubs, unique to one test.
fn stub_dir(test: &str, stubs: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("scratch dir: {e}"));
    for (name, body) in stubs {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap_or_else(|e| panic!("stub {name}: {e}"));
        let status = Command::new("chmod")
            .arg("+x")
            .arg(&path)
            .status()
            .unwrap_or_else(|e| panic!("chmod: {e}"));
        assert!(status.success(), "chmod +x {name} failed");
    }
    dir
}

const COPY_STEP: &str = "copy the signed digest to the secondary registry";

/// R12-RES-9177: the signed digest reaches the secondary registry, or the run
/// fails.
///
/// The step is executed, not read: a copy that "succeeded" while the replica
/// held nothing, or held other bytes, is precisely what a region loss would
/// discover too late. A stub `gcloud` answers each `describe` from the
/// environment the case sets, and a stub `docker` records the copy it was
/// asked to make, so each case says what the registry reported and what the
/// step concluded.
///
/// Mutation: drop the read-back comparison (`if [ "$copied" != "$digest" ]`
/// made `if false`). The different-digest and nothing-resolved cases are
/// admitted and this fails naming them.
#[test]
fn the_signed_digest_is_copied_to_the_secondary_registry_and_refused_unless_it_reads_back_identical()
 {
    let workflow = read(DEPLOY);
    let script = step_script(&workflow, COPY_STEP);
    let dir = stub_dir(
        "secondary-copy",
        &[
            (
                "gcloud",
                r#"#!/bin/bash
case "$1 $2" in
  'auth configure-docker') echo "$3" >> "$LOG.auth"; exit 0 ;;
  'artifacts docker') ;;
  *) echo "unexpected gcloud call: $*" >&2; exit 2 ;;
esac
ref="$5"
case "$ref" in
  "$PRIMARY_PREFIX"/*) value="$PRIMARY" ;;
  "$SECONDARY_PREFIX"/*@*) value="$SECONDARY_BY_DIGEST" ;;
  "$SECONDARY_PREFIX"/*) value="$SECONDARY_BY_TAG" ;;
  *) echo "unexpected image: $ref" >&2; exit 2 ;;
esac
[ -n "$value" ] || { echo "ERROR: image not found: $ref" >&2; exit 1; }
echo "$value"
"#,
            ),
            ("docker", "#!/bin/bash\necho \"$*\" >> \"$LOG\"\n"),
        ],
    );
    let path = format!("{}:/usr/bin:/bin", dir.display());
    let log = dir.join("calls");
    let primary = "us-east4-docker.pkg.dev/build-project/qip-dev";
    let secondary = "us-west1-docker.pkg.dev/build-project/qip-dev-secondary";
    let signed = "sha256:aaaa";
    // (by tag, by digest) -> (exit code, docker calls)
    let case = |by_tag: &str, by_digest: &str| -> (i32, String) {
        let _ = std::fs::remove_file(&log);
        let mut command = Command::new("bash");
        command.arg("-c").arg(&script).env_clear();
        command.env("PATH", &path);
        command.env("LOG", &log);
        command.env("DEPLOY_SHA", "abc123");
        command.env("BINARY", "qip-api");
        command.env("BUILD_REGISTRY", primary);
        command.env("BUILD_REGISTRY_HOST", "us-east4-docker.pkg.dev");
        command.env("SECONDARY_REGISTRY", secondary);
        command.env("PRIMARY_PREFIX", primary);
        command.env("SECONDARY_PREFIX", secondary);
        command.env("PRIMARY", signed);
        command.env("SECONDARY_BY_TAG", by_tag);
        command.env("SECONDARY_BY_DIGEST", by_digest);
        let code = command
            .output()
            .map_or(-1, |o| o.status.code().unwrap_or(-1));
        (code, std::fs::read_to_string(&log).unwrap_or_default())
    };

    // The copy lands with the signed digest: success, and the copy was made
    // from the primary's digest to the replica's commit tag.
    let (code, calls) = case("", signed);
    assert_eq!(
        code, 0,
        "a copy that read back the signed digest was refused"
    );
    assert_eq!(
        calls.trim(),
        format!(
            "buildx imagetools create --tag {secondary}/qip-api:abc123 {primary}/qip-api@{signed}"
        ),
        "the step did not copy the signed digest by digest to the replica's commit tag"
    );
    let auth = std::fs::read_to_string(format!("{}.auth", log.display())).unwrap_or_default();
    assert!(
        auth.trim()
            .split(',')
            .any(|host| host == "us-west1-docker.pkg.dev"),
        "docker was not given credentials for the secondary registry's host: {auth:?}"
    );

    // The replica answers with other bytes for the digest: refused.
    let (code, _) = case("", "sha256:bbbb");
    assert_ne!(
        code, 0,
        "the secondary resolved a different digest and the run was admitted"
    );

    // The replica answers nothing for the digest: refused.
    let (code, _) = case("", "");
    assert_ne!(
        code, 0,
        "the secondary resolved nothing and the run was admitted, so a copy that never \
         landed would read as a release kept in two regions"
    );

    // A re-run finds the tag already holding the signed digest: no second
    // copy, and success.
    let (code, calls) = case(signed, signed);
    assert_eq!(code, 0, "a re-run for a commit already copied was refused");
    assert!(
        calls.is_empty(),
        "a re-run copied again onto an immutable tag: {calls:?}"
    );

    // The replica's tag already holds other bytes: refused, not overwritten.
    let (code, calls) = case("sha256:cccc", signed);
    assert_ne!(
        code, 0,
        "the replica's commit tag held other bytes and the run was admitted"
    );
    assert!(
        calls.is_empty(),
        "the step tried to copy over a tag holding other bytes: {calls:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The copy runs only when a secondary registry is declared, and directly
/// after the signature, so what is copied is what was signed and an
/// environment with none declared — every one today — never reaches it.
///
/// Mutation: delete the step's `if:` line. This fails.
#[test]
fn the_copy_to_the_secondary_registry_runs_only_when_one_is_declared_and_only_after_signing() {
    let workflow = read(DEPLOY);
    let step = step_text(&workflow, COPY_STEP);
    let header: Vec<&str> = step
        .lines()
        .take_while(|line| line.trim() != "run: |")
        .map(str::trim)
        .collect();
    assert!(
        header.contains(&"if: steps.identity.outputs.secondary_registry != ''"),
        "the copy is not gated on the build tfvars declaring a secondary registry ({header:?}); \
         it would run against a repository no environment has"
    );
    assert!(
        !header
            .iter()
            .any(|line| line.starts_with("continue-on-error:")),
        "the copy may fail without failing the job"
    );
    let signed = workflow.find("      - name: sign the pushed image\n");
    let copied = workflow.find(&format!("      - name: {COPY_STEP}\n"));
    let next = signed.and_then(|at| {
        workflow[at + 1..]
            .find("      - name: ")
            .map(|offset| at + 1 + offset)
    });
    assert!(
        matches!((signed, copied), (Some(s), Some(c)) if s < c) && next == copied,
        "the copy is not the step directly after the signature"
    );
}

/// The identity step reads the secondary region from the build
/// environment's tfvars under the region's own refusals.
///
/// Executed in a scratch tree holding one tfvars, because the parse is shell
/// and a `sed` that reads correctly and never matches is the failure a text
/// check cannot see.
///
/// Mutation: make the character-class arm admit anything (`''|*[!a-z0-9-]*`
/// to `''`). The upper-case and command-substitution cases are admitted and
/// this fails naming them.
#[test]
fn the_identity_step_derives_the_secondary_registry_from_the_build_tfvars_and_refuses_a_malformed_one()
 {
    let workflow = read(DEPLOY);
    let script = step_script(&workflow, "derive the identity from the tfvars");
    assert!(
        !script.contains("${{"),
        "premise: the identity step substitutes no expression, so it can be run as written"
    );
    let root = std::env::temp_dir().join(format!("qip-secondary-identity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let environment = root.join("infrastructure/environments/dev");
    std::fs::create_dir_all(&environment).unwrap_or_else(|e| panic!("scratch tree: {e}"));
    let output = root.join("github-output");
    let derive = |line: &str| -> (i32, String) {
        std::fs::write(
            environment.join("terraform.tfvars"),
            format!(
                "project_id     = \"build-project\"\nproject_number = 123456789012\nregion         = \"us-east4\"\n{line}\n"
            ),
        )
        .unwrap_or_else(|e| panic!("tfvars: {e}"));
        let _ = std::fs::remove_file(&output);
        let mut command = Command::new("bash");
        command
            .arg("-c")
            .arg(&script)
            .env_clear()
            .current_dir(&root);
        command.env("PATH", "/usr/bin:/bin");
        command.env("TARGET_ENVIRONMENT", "dev");
        command.env("BUILD_ENVIRONMENT", "dev");
        command.env("GITHUB_OUTPUT", &output);
        let code = command
            .output()
            .map_or(-1, |o| o.status.code().unwrap_or(-1));
        let written = std::fs::read_to_string(&output).unwrap_or_default();
        let secondary = written
            .lines()
            .find_map(|l| l.strip_prefix("secondary_registry="))
            .map(str::to_string)
            .unwrap_or_else(|| format!("<no secondary_registry line in {written:?}>"));
        (code, secondary)
    };

    // Premise: the step runs to the end on this tree, or every refusal below
    // would be a refusal of something else.
    let (code, secondary) = derive("");
    assert_eq!(code, 0, "the identity step failed on a well-formed tfvars");
    assert_eq!(secondary, "", "no secondary_region line declared a replica");

    for line in ["secondary_region = null", "secondary_region = null # off"] {
        assert_eq!(
            derive(line),
            (0, String::new()),
            "`{line}` declared a replica"
        );
    }
    assert_eq!(
        derive("secondary_region = \"us-west1\""),
        (
            0,
            "us-west1-docker.pkg.dev/build-project/qip-dev-secondary".to_string()
        ),
        "a named secondary region did not produce the repository modules/registry declares"
    );

    for line in [
        "secondary_region = \"US-WEST1\"",
        "secondary_region = \"$(id)\"",
        "secondary_region = \"us-west1;true\"",
        "secondary_region = \"\"",
        "secondary_region = us-west1",
        "secondary_region = nul",
        "secondary_region = \"us-east4\"",
    ] {
        let (code, _) = derive(line);
        assert_ne!(
            code, 0,
            "`{line}` was admitted; a malformed or same-region secondary must stop the run \
             rather than be read as none or pasted into a registry host"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_portal_build_id_follows_the_commit_epoch_deploy_passes_and_is_never_a_constant() {
    // R12-CICD-10117. Next names `/_next/static/<id>/` and writes `BUILD_ID`
    // from a random id unless `generateBuildId` is pinned, so two builds of
    // one commit differed in 453 of 2,921 output files (measured
    // 2026-10-25). deploy.yml already passes the commit's epoch as
    // `SOURCE_DATE_EPOCH`. The id is useful only if the config reads it and
    // the Dockerfile's build stage declares it, because an undeclared build
    // arg never reaches `npm run build`. A constant id would also be
    // reproducible, and wrong: every path is served `immutable` for a year,
    // so a constant pins browsers to the first deploy's manifests.
    let config = read("frontend/portal/next.config.ts");
    let code: String = config
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            !line.starts_with("//") && !line.starts_with('*') && !line.starts_with("/*")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let pinned = code
        .split("generateBuildId:")
        .nth(1)
        .unwrap_or_else(|| panic!("frontend/portal/next.config.ts does not set generateBuildId"));
    let body: String = pinned.chars().take(200).collect();
    assert!(
        body.contains("process.env.SOURCE_DATE_EPOCH"),
        "the portal's generateBuildId does not read SOURCE_DATE_EPOCH, so its build id does not \
         follow the commit: {body}"
    );
    assert!(
        body.contains("${process.env.SOURCE_DATE_EPOCH}"),
        "the portal's build id is not derived from SOURCE_DATE_EPOCH's value, so it is the same \
         for every commit: {body}"
    );

    let dockerfile = read("infrastructure/docker/portal.Dockerfile");
    let build_stage: Vec<&str> = dockerfile
        .lines()
        .skip_while(|line| !(line.starts_with("FROM ") && line.ends_with(" AS build")))
        .skip(1)
        .take_while(|line| !line.starts_with("FROM "))
        .collect();
    // Premise: the build stage was found and runs the build.
    assert!(
        build_stage
            .iter()
            .any(|line| line.trim() == "RUN npm run build"),
        "premise: portal.Dockerfile's build stage was not read"
    );
    let declared = build_stage
        .iter()
        .position(|line| line.trim() == "ARG SOURCE_DATE_EPOCH");
    let builds = build_stage
        .iter()
        .position(|line| line.trim() == "RUN npm run build");
    assert!(
        matches!((declared, builds), (Some(d), Some(b)) if d < b),
        "portal.Dockerfile's build stage does not declare ARG SOURCE_DATE_EPOCH before \
         `npm run build`, so deploy.yml's --build-arg never reaches next.config.ts"
    );

    // And deploy.yml does pass it on the portal's path, the custom-Dockerfile
    // branch of the build step.
    let deploy = read(".github/workflows/deploy.yml");
    assert!(
        deploy.contains("recipe=(--build-arg \"SOURCE_DATE_EPOCH=${epoch}\")"),
        "deploy.yml's build recipe no longer starts from SOURCE_DATE_EPOCH, so the portal's build \
         id has nothing to follow"
    );
}

// --- R12-CICD-10117: the portal's second build, compared file by file ------
//
// Two `next build`s of one tree with one epoch differ in four files, each a
// per-build secret Next generates afresh. Owner decision 13: exclude them,
// do not inject a shared secret. deploy.yml rebuilds the portal uncached,
// exports both filesystems and runs `compare-image-trees.sh` over them with
// the committed exceptions list. The tests below execute that same script on
// trees they build, because a comparison that reads correctly and exits 0 on
// every input is the failure only running it can show.

const COMPARE_SCRIPT: &str = ".github/reproducibility/compare-image-trees.sh";
const PORTAL_EXCEPTIONS: &str = ".github/reproducibility/portal-exceptions.txt";
const PORTAL_DOCKERFILE: &str = "infrastructure/docker/portal.Dockerfile";

/// The four image paths decision 13 excuses, and nothing else.
const PER_BUILD_SECRETS: [&str; 4] = [
    "/app/portal/.next/prerender-manifest.json",
    "/app/portal/.next/server/preview-props.json",
    "/app/portal/.next/server/server-reference-manifest.js",
    "/app/portal/.next/server/server-reference-manifest.json",
];

/// The exceptions file's paths: every line that is neither blank nor a
/// comment, trimmed, in file order.
fn listed_exceptions() -> Vec<String> {
    read(PORTAL_EXCEPTIONS)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// A fresh, empty scratch directory for one test.
fn scratch_dir(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "qip-portal-reproducibility-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
    path
}

/// Write `contents` at the image path `path` under `root`.
fn put(root: &std::path::Path, path: &str, contents: &str) {
    let file = root.join(path.trim_start_matches('/'));
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::fs::write(&file, contents)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", file.display()));
}

/// One build's filesystem: an ordinary part every build shares, a symlink,
/// and the four secret files carrying a value unique to `build`.
fn portal_tree(root: &std::path::Path, build: &str) {
    put(
        root,
        "/app/portal/server.js",
        "require('./.next/server');\n",
    );
    put(root, "/app/portal/.next/BUILD_ID", "qip-1761868800");
    put(
        root,
        "/app/portal/.next/static/qip-1761868800/_buildManifest.js",
        "self.__BUILD_MANIFEST={};\n",
    );
    put(root, "/etc/alpine-release", "3.22.2\n");
    for secret in PER_BUILD_SECRETS {
        put(root, secret, &format!("{{\"key\":\"{build}-{secret}\"}}"));
    }
    let link = root.join("usr/bin/node-link");
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::os::unix::fs::symlink("/usr/local/bin/node", &link)
        .unwrap_or_else(|error| panic!("cannot link {}: {error}", link.display()));
}

/// Two builds of one commit as the measurement found them: identical except
/// for the four per-build secrets. The premise every case below starts from,
/// asserted rather than assumed, so a fixture that wrote the same secret
/// twice cannot make the admitting case pass for the wrong reason.
fn two_builds(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let scratch = scratch_dir(name);
    let first = scratch.join("first");
    let second = scratch.join("second");
    portal_tree(&first, "first");
    portal_tree(&second, "second");
    for (index, secret) in PER_BUILD_SECRETS.iter().enumerate() {
        let relative = secret.trim_start_matches('/');
        let a = std::fs::read(first.join(relative)).unwrap_or_default();
        let b = std::fs::read(second.join(relative)).unwrap_or_default();
        // The message names the entry by its position in PER_BUILD_SECRETS
        // and prints nothing read from it. It used to interpolate the entry,
        // and main's static analysis refused that as a secret written to a
        // log (rust/cleartext-logging, severity 7.5); that one finding kept
        // main's ci red, and infra.yml applies nothing on a red commit.
        assert!(
            !a.is_empty() && a != b,
            "premise: the fixture's two builds must differ in entry {index} of \
             PER_BUILD_SECRETS, or the admitting case proves nothing about the exceptions"
        );
    }
    (scratch, first, second)
}

/// Run the committed comparison over `first` and `second` with the
/// committed exceptions list; its exit code and its stderr.
fn compare(first: &std::path::Path, second: &std::path::Path) -> (i32, String) {
    let root = qip_acceptance::repository_root();
    let script = root.join(COMPARE_SCRIPT);
    assert!(
        script.is_file(),
        "{COMPARE_SCRIPT} does not exist; deploy.yml's portal comparison has nothing to run"
    );
    let output = Command::new("bash")
        .arg(&script)
        .arg(root.join(PORTAL_EXCEPTIONS))
        .arg(first)
        .arg(second)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap_or_else(|error| panic!("cannot run bash: {error}"));
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The portal image keeps no package-manager log. `apk add` writes
/// `/var/log/apk.log` with the wall clock in it, so two builds of one commit
/// differ there and the reproducibility comparison refuses to push: deploy
/// runs 299 to 301 each ended "/var/log/apk.log differs between the two
/// builds; nothing is pushed", and no portal image was pushed for three
/// merges. The removal has to be in the instruction that runs `apk`, because
/// a later `RUN rm` hides the file in the final filesystem and leaves it in
/// the layer beneath.
///
/// This reads the Dockerfile; only a build proves the image. What it holds
/// is that the removal is not dropped from, or moved out of, that layer.
///
/// Mutation: delete the `rm -f /var/log/apk.log; \` line and this fails on
/// the removal; move the two lines to a `RUN` of their own and it fails the
/// same way, because that instruction no longer runs `apk`.
#[test]
fn every_portal_layer_that_runs_apk_removes_the_log_apk_leaves() {
    let dockerfile = read(PORTAL_DOCKERFILE);
    // One entry per instruction, continuation lines joined, comments dropped.
    let mut instructions: Vec<String> = Vec::new();
    let mut open = false;
    for line in dockerfile.lines() {
        let text = line.trim();
        if text.starts_with('#') || text.is_empty() {
            continue;
        }
        let body = text.trim_end_matches('\\').trim_end();
        if open {
            let last = instructions.last_mut().expect("an instruction is open");
            last.push(' ');
            last.push_str(body);
        } else {
            instructions.push(body.to_string());
        }
        open = text.ends_with('\\');
    }
    let with_apk: Vec<&String> = instructions
        .iter()
        .filter(|instruction| {
            instruction.starts_with("RUN ")
                && instruction
                    .split(|c: char| c.is_whitespace() || c == ';')
                    .any(|word| word == "apk")
                && instruction.contains("apk add")
        })
        .collect();
    assert!(
        !with_apk.is_empty(),
        "premise: no RUN instruction of portal.Dockerfile installs with apk, so this test \
         reads nothing; the upgrade moved and the scan is stale"
    );
    for instruction in with_apk {
        let install = instruction.find("apk add").expect("filtered on it");
        let removal = instruction.find("rm -f /var/log/apk.log;");
        assert!(
            removal.is_some_and(|at| at > install),
            "a portal layer installs with apk and does not remove /var/log/apk.log after it, \
             so two builds of one commit differ and nothing is pushed: {instruction}"
        );
        assert!(
            instruction.ends_with("test ! -e /var/log/apk.log"),
            "the layer removes apk's log and does not check that it is gone: {instruction}"
        );
    }
}

#[test]
fn the_portal_exceptions_list_names_exactly_the_four_per_build_secret_files() {
    // The list is what makes the check a check. A fifth line excuses a
    // difference nobody has explained; a list that lost one of the four
    // fails every portal build for a known reason and invites somebody to
    // switch the step off.
    let listed = listed_exceptions();
    assert_eq!(
        listed.len(),
        4,
        "{PORTAL_EXCEPTIONS} lists {} paths, {listed:?}; decision 13 excuses exactly four",
        listed.len()
    );
    let mut sorted = listed.clone();
    sorted.sort();
    let mut expected: Vec<String> = PER_BUILD_SECRETS.iter().map(|p| (*p).to_owned()).collect();
    expected.sort();
    assert_eq!(
        sorted, expected,
        "{PORTAL_EXCEPTIONS} does not name exactly the four per-build secret files"
    );
}

#[test]
fn deploy_rebuilds_the_portal_uncached_and_compares_it_with_the_committed_script_and_list() {
    // The script's tests prove nothing about a step that does not run it,
    // or runs it on a build that is not the portal's recipe.
    let workflow = read(DEPLOY);
    let step = step_text(
        &workflow,
        "a second build of the portal differs only in its per-build secrets",
    );
    for needle in [
        "if: steps.build.outcome == 'success' && matrix.binary == 'qip-portal' && steps.build.outputs.where == 'runner'",
        "--no-cache",
        "--build-arg \"SOURCE_DATE_EPOCH=${{ steps.build.outputs.epoch }}\"",
        "--file \"${{ matrix.dockerfile }}\"",
        "\"${{ matrix.context }}\"",
        "docker export \"$container\"",
        "sudo bash .github/reproducibility/compare-image-trees.sh",
        ".github/reproducibility/portal-exceptions.txt",
        "\"$trees/first\" \"$trees/second\"",
    ] {
        assert!(
            step.contains(needle),
            "deploy.yml's portal comparison step no longer carries `{needle}`"
        );
    }
    // The existing step no longer claims the portal is unmeasured.
    assert!(
        !workflow.contains("its reproducibility is recorded as open work"),
        "deploy.yml still says the portal's reproducibility is unmeasured"
    );
    // And the epoch reaches `next build` inside the image, or the build id
    // is random and the comparison fails on every page that names it.
    let dockerfile = read(PORTAL_DOCKERFILE);
    let declared = dockerfile
        .find("\nARG SOURCE_DATE_EPOCH\n")
        .unwrap_or_else(|| panic!("{PORTAL_DOCKERFILE} does not declare SOURCE_DATE_EPOCH"));
    let builds = dockerfile
        .find("\nRUN npm run build\n")
        .unwrap_or_else(|| panic!("{PORTAL_DOCKERFILE} no longer runs `npm run build`"));
    assert!(
        declared < builds,
        "{PORTAL_DOCKERFILE} declares SOURCE_DATE_EPOCH after `next build` has run"
    );
}

#[test]
fn two_portal_builds_differing_only_in_the_four_listed_secrets_are_admitted() {
    let (scratch, first, second) = two_builds("admitted");
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 0,
        "two builds differing only in the listed secrets were refused, so the check refuses \
         every portal build: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn a_portal_build_differing_in_an_unlisted_file_is_refused_and_the_file_is_named() {
    let (scratch, first, second) = two_builds("unlisted");
    put(
        &second,
        "/app/portal/server.js",
        "require('./.next/elsewhere');\n",
    );
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a build differing in server.js was not refused: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/server.js differs between the two builds"),
        "the refusal does not name the file that differed: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn a_listed_secret_file_missing_from_either_build_is_refused() {
    for (which, missing) in [
        ("first", "/app/portal/.next/server/preview-props.json"),
        (
            "second",
            "/app/portal/.next/server/server-reference-manifest.js",
        ),
    ] {
        let (scratch, first, second) = two_builds(&format!("missing-{which}"));
        let tree = if which == "first" { &first } else { &second };
        std::fs::remove_file(tree.join(missing.trim_start_matches('/')))
            .unwrap_or_else(|error| panic!("cannot remove {missing}: {error}"));
        let (code, stderr) = compare(&first, &second);
        assert_eq!(
            code, 1,
            "{missing} gone from the {which} build was not refused: {stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "listed exception {missing} is not a file in the {which} build"
            )),
            "the refusal does not name the listed file gone from the {which} build: {stderr}"
        );
        let _ = std::fs::remove_dir_all(&scratch);
    }
}

#[test]
fn a_file_present_in_only_one_portal_build_is_refused_and_named() {
    let (scratch, first, second) = two_builds("extra");
    put(&second, "/app/portal/.next/server/extra-chunk.js", "0\n");
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a file only the second build holds was not refused: {stderr}"
    );
    assert!(
        stderr.contains(
            "/app/portal/.next/server/extra-chunk.js is in the second build and missing from the first"
        ),
        "the refusal does not name the extra file: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

// ---- R12-CICD-9066: a non-default-branch dispatch cannot sign ----------
//
// `.github/**` is a protected path, so the guard is committed as
// `docs/blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch` for a
// person to apply. This test holds the patch to its purpose in both states:
// before it is applied the patch is applied to a scratch copy of the files it
// touches; after, the committed files are read directly. Either way the guard
// step is extracted and executed under each ref, so a patch that reads right
// and admits every ref fails here.

const GUARD_PATCH: &str = "docs/blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch";
const GUARD_STEP: &str = "a dispatch runs only from the default branch";
// Every file the patch touches, or `git apply` refuses the scratch copy. The
// first two are read by position below; the root module passes the default
// branch the cicd module no longer defaults, and the two test files pin the
// provider condition the patch rewrites. The last is the guard job's pin
// (decision 33.316): the patch carries its hunk, because the step it adds
// sits in deploy.yml's pinned gate job.
const GUARDED_FILES: [&str; 9] = [
    ".github/workflows/deploy.yml",
    "infrastructure/terraform/modules/cicd/main.tf",
    "infrastructure/terraform/modules/cicd/variables.tf",
    "backend/crates/tests/qip-acceptance/tests/deploy_provenance.rs",
    "infrastructure/terraform/main.tf",
    "infrastructure/terraform/modules/cicd/tests/plan-identity.tftest.hcl",
    "infrastructure/terraform/tests/deploy-identity.tftest.hcl",
    "infrastructure/terraform/modules/cicd/tests/agent-actor.tftest.hcl",
    "scripts/agent-guard-pins/deploy.yml.txt",
];

/// The guarded files as they read once the patch is applied: the committed
/// text when it already is, a scratch application otherwise.
fn guarded_files_with_patch() -> Vec<(String, String)> {
    let root = qip_acceptance::repository_root();
    let patch = root.join(GUARD_PATCH);
    assert!(
        patch.is_file(),
        "premise: the protected patch exists at {GUARD_PATCH}"
    );
    let git = |dir: &std::path::Path, args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap_or_else(|error| panic!("git runs: {error}"))
            .status
            .success()
    };
    // One directory per call, not per process: the tests of this binary run
    // on parallel threads, and with one directory each call's
    // `remove_dir_all` could empty it under another call mid-apply, which
    // reads as a stale patch rather than as the race it is.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = std::env::temp_dir().join(format!("qip-9066-{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    for file in GUARDED_FILES {
        let to = scratch.join(file);
        std::fs::create_dir_all(to.parent().unwrap_or_else(|| panic!("a parent")))
            .unwrap_or_else(|error| panic!("scratch dir: {error}"));
        std::fs::copy(root.join(file), &to).unwrap_or_else(|error| panic!("copy {file}: {error}"));
    }
    let patch_arg = patch.to_string_lossy().into_owned();
    let patch_text = std::fs::read_to_string(&patch)
        .unwrap_or_else(|error| panic!("read the protected patch: {error}"));
    let landed = qip_acceptance::patch_added_lines_hold(&patch_text, None, |file| {
        std::fs::read_to_string(scratch.join(file)).ok()
    });
    if landed || git(&scratch, &["apply", "--check", "-R", &patch_arg]) {
        // Already applied: the scratch copy is the committed text.
    } else {
        assert!(
            git(&scratch, &["apply", "--check", &patch_arg]),
            "the protected patch applies neither forwards nor backwards to the tree: it has gone stale"
        );
        assert!(git(&scratch, &["apply", &patch_arg]), "applying the patch");
    }
    GUARDED_FILES
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(scratch.join(file))
                .unwrap_or_else(|error| panic!("read {file}: {error}"));
            ((*file).to_string(), text)
        })
        .collect()
}

/// The guard step, read from deploy.yml with the 9066 patch applied, run
/// under every ref that must be refused and the one that must not.
///
/// Mutations, each made in the applied deploy.yml, carried back into the
/// patch with `git diff`, run, and the patch restored byte-for-byte (checked
/// with `cmp`) — wave1204 lane B82, 2026-12-12:
///
/// - delete the step: fails, "deploy.yml has no step named \"a dispatch runs
///   only from the default branch\"";
/// - `!=` to `==` in the ref comparison: fails, "premise: the default branch
///   is admitted";
/// - drop the `if: github.event_name == 'workflow_dispatch'` line: fails,
///   "the guard must run on a dispatch, the only trigger that names its own
///   ref";
/// - `if:` to `github.event_name != 'workflow_dispatch'`: fails, the same
///   assertion;
/// - weaken the branch-name pattern `''|*[!A-Za-z0-9._/-]*)` to `''|*)`:
///   fails, "premise: the default branch is admitted";
/// - replace `DISPATCH_REF: ${{ github.ref }}` with a literal
///   `refs/heads/main`: fails, "the guard's input `DISPATCH_REF: ${{
///   github.ref }}` is not read from the event";
/// - give the guard step `continue-on-error: true`: fails, "the guard step
///   carries continue-on-error, so its refusal does not stop the job";
/// - give the gate job `continue-on-error: true`: fails, "the gate job
///   carries continue-on-error, so a refused guard still lets every job that
///   needs it run".
///
/// The provider's mutations are recorded on
/// `the_provider_binds_deploy_yml_to_the_default_branch_once_the_patch_is_applied`.
#[test]
fn a_dispatch_from_any_branch_but_the_default_is_refused_before_signing_once_the_patch_is_applied()
{
    let files = guarded_files_with_patch();
    let workflow = &files[0].1;
    let script = step_script(workflow, GUARD_STEP);
    assert!(
        script.contains("exit 1"),
        "premise: the guard step refuses something:\n{script}"
    );
    let step = step_text(workflow, GUARD_STEP);
    assert!(
        step.contains("if: github.event_name == 'workflow_dispatch'"),
        "the guard must run on a dispatch, the only trigger that names its own ref:\n{step}"
    );
    for mapping in [
        "DISPATCH_REF: ${{ github.ref }}",
        "DEFAULT_BRANCH: ${{ github.event.repository.default_branch }}",
    ] {
        assert!(
            step.lines().any(|l| l.trim() == mapping),
            "the guard's input `{mapping}` is not read from the event:\n{step}"
        );
    }
    let on = |reference: &str, default: &str| {
        run(
            &script,
            &[("DISPATCH_REF", reference), ("DEFAULT_BRANCH", default)],
        )
    };
    assert_eq!(
        on("refs/heads/main", "main"),
        0,
        "premise: the default branch is admitted"
    );
    for reference in [
        "refs/heads/feature",
        "refs/heads/main2",
        "refs/heads/xmain",
        "refs/heads/main/x",
        "refs/pull/7/merge",
        "refs/tags/main",
        "main",
        "",
    ] {
        assert_ne!(
            on(reference, "main"),
            0,
            "a dispatch from `{reference}` was admitted"
        );
    }
    assert_ne!(
        on("refs/heads/main", ""),
        0,
        "an empty default branch name was admitted"
    );
    // Equal to the ref, so only the character check refuses it.
    assert_ne!(
        on("refs/heads/main$(id)", "main$(id)"),
        0,
        "a default branch name carrying a substitution was admitted"
    );
    // A refusal the runner is told to ignore is not a refusal: with
    // `continue-on-error: true` the step's `exit 1` is recorded and the job
    // succeeds, so every job that needs `gate` starts as if it had passed.
    assert!(
        !code_of(step)
            .lines()
            .any(|l| l.trim_start().starts_with("continue-on-error:")),
        "the guard step carries continue-on-error, so its refusal does not stop the job:\n{step}"
    );
    // The guard is in the gate job every other job needs, so nothing is
    // signed past a refusal.
    let gate = gate_job(workflow);
    assert!(
        gate.contains(GUARD_STEP),
        "the guard is not in the gate job every job needs"
    );
    let header = job_header(gate);
    assert!(
        !header
            .lines()
            .any(|l| l.trim_start().starts_with("continue-on-error:")),
        "the gate job carries continue-on-error, so a refused guard still lets every job \
         that needs it run:\n{header}"
    );
}

/// A job's own keys, with comment lines and the `steps:` list dropped: where
/// `if:`, `needs:` and `continue-on-error:` live for the job as a whole.
///
/// Every key at the job's indent is kept wherever it sits, not only those
/// above `steps:`. YAML does not order a mapping's keys, so an `if:` or a
/// `continue-on-error:` written after the steps binds the job exactly as one
/// written before them, and this header stopped at `steps:` until round 50.
fn job_header(body: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut in_steps = false;
    for line in body.lines() {
        let code = line.trim_start();
        if !code.is_empty() && !code.starts_with('#') && line.len() - code.len() <= 4 {
            // A line at the key indent that opens no readable key (a step
            // written at four spaces) leaves the state as it was; `job_keys`
            // refuses it outright.
            if let Some((key, _)) = key_of(code) {
                in_steps = key == "steps";
            }
        }
        if !in_steps {
            kept.push(line);
        }
    }
    code_of(&kept.join("\n"))
}

/// The key a mapping line opens, unquoted, with the text after its colon;
/// `None` when the line opens no key this scan can read — a sequence item,
/// a flow mapping, a complex key, or `if:always()`, which YAML reads as a
/// plain scalar rather than a key because no space follows the colon.
fn key_of(code: &str) -> Option<(String, &str)> {
    let at = code
        .match_indices(':')
        .map(|(at, _)| at)
        .find(|&at| matches!(code.as_bytes().get(at + 1), None | Some(b' ')))?;
    let key = code[..at].trim();
    let key = key
        .strip_prefix('"')
        .and_then(|key| key.strip_suffix('"'))
        .or_else(|| {
            key.strip_prefix('\'')
                .and_then(|key| key.strip_suffix('\''))
        })
        .unwrap_or(key);
    let readable = !key.is_empty()
        && !key.starts_with('-')
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    readable.then(|| (key.to_string(), code[at + 1..].trim()))
}

/// One job-level key: its name, the text after its colon on its own line,
/// and every line after that up to the next job-level key, as written —
/// continuation lines, block-scalar content, comments and blank lines alike.
/// `indent` is the key's own: four for a job's keys, none for the
/// workflow's top level, whose `permissions:` applies to every job that
/// declares none.
struct JobKey {
    name: String,
    inline: String,
    rest: Vec<String>,
    indent: usize,
}

/// A job's keys at its own indent (four spaces), wherever they sit in its
/// body, each with what follows it.
///
/// A line this cannot place is an error rather than skipped, because a
/// skipped line is a key nobody checked: a line at the key indent that opens
/// no readable key (a step or a `needs:` item written at four spaces, a flow
/// mapping), a key declared twice, content before any key, or anything
/// shallower than a key — a line at no, one or three spaces, such as a
/// flow collection's closing `}` written at three, which YAML reads as
/// closing the collection and so takes the keys before it as the
/// collection's content.
///
/// Until round 52 this comment said a whole job written in flow style
/// (`  publish: {uses: ..., secrets: inherit}`) lands here too, because
/// `workflow_jobs` "folds this one into the job before it". It did only
/// when a job came before it; first under `jobs:` it was discarded unread.
/// `workflow_jobs` now refuses every two-space line that opens no job
/// itself, so no such line reaches this function.
fn job_keys(job: &str, body: &str) -> Result<Vec<JobKey>, String> {
    keys_at(job, body, 4)
}

/// The keys at indent `at` in `body`, as `job_keys` reads a job's: run at
/// no indent over the whole workflow, it reads the top level the same way.
///
/// A key whose value opens a quoted scalar on its own line and does not
/// close it there is refused too, since round 51. YAML carries such a value
/// onto the lines below, and a libyaml-derived parser does not hold those
/// lines to the indent YAML 1.2 asks for, so
///
/// ```text
///     name: "build and push ${{ matrix.binary }}
///     needs: [gate, simulation-gate, paper-gate]
///     x-close: "
/// ```
///
/// is one `name:` to PyYAML and a job with no `needs:` at all, while this
/// scan read three keys and found `images` waiting for `gate`. The quote may
/// follow a `!tag` or an `&anchor`, or sit inside a flow mapping
/// (`env: {A: "x`), and still swallow the lines; a double-quoted scalar's
/// `\"` and a single-quoted one's `''` do not close it.
fn keys_at(job: &str, body: &str, at: usize) -> Result<Vec<JobKey>, String> {
    let mut keys: Vec<JobKey> = Vec::new();
    for line in body.lines() {
        let code = line.trim_start();
        let indent = line.len() - code.len();
        if code.is_empty() || code.starts_with('#') || indent > at {
            match keys.last_mut() {
                Some(key) => key.rest.push(line.to_string()),
                None if code.is_empty() || code.starts_with('#') => {}
                None => return Err(format!("`{job}` has `{code}` before any key of its own")),
            }
            continue;
        }
        if indent < at {
            return Err(format!(
                "`{job}` has `{code}` shallower than its keys, which this scan cannot read"
            ));
        }
        let Some((name, inline)) = key_of(code) else {
            return Err(format!(
                "`{job}` has `{code}` at its key indent, which this scan cannot read as a key"
            ));
        };
        if keys.iter().any(|key| key.name == name) {
            return Err(format!("`{job}` declares `{name}:` twice"));
        }
        if let Some(open) = left_open(inline) {
            return Err(format!(
                "`{job}`'s `{name}:` opens {open} that does not close on its own line \
                 (`{inline}`), so YAML may read the lines below it, keys among them, as its \
                 content while this scan reads them as keys; it is refused rather than read \
                 either way"
            ));
        }
        keys.push(JobKey {
            name,
            inline: inline.to_string(),
            rest: Vec::new(),
            indent: at,
        });
    }
    Ok(keys)
}

/// The quoted scalar a key's value leaves open at the end of its own line:
/// a double- or single-quoted one begun there, after any `!tag` or
/// `&anchor` or inside a flow collection, and not closed there. `None` for
/// a value whose quotes close, and for a plain or block scalar, whose
/// quotes are content.
///
/// A quote inside a flow collection is counted as opening a scalar even
/// where YAML would read it as part of a plain one (`{note: it's}`): that
/// refuses a form the committed file does not use, and is the fail-closed
/// side of not parsing flow content. A flow collection left open with no
/// quote in it is not refused here: `job_needs` already refuses, for its
/// own reason, the one such form a `needs:` can take (`needs: [gate,`
/// continued below), and a `needs:` swallowed into another key's open `{`
/// or `[` would need a `,` or a closing bracket after its value, which
/// `job_needs` refuses on its line or below it and `keys_at` refuses at the
/// key indent.
///
/// The reading itself is `flow_state`'s, shared since round 52 with
/// `quote_left_open`, which applies it to every line of the file rather
/// than to a key's own line alone.
fn left_open(value: &str) -> Option<&'static str> {
    let value = past_properties(value)?;
    if !value.starts_with(['"', '\'', '[', '{']) {
        return None;
    }
    match flow_state(value, 0) {
        Flow::Quote(open) => Some(open),
        Flow::Closed(_) | Flow::Collection(_) => None,
    }
}

/// A value from its node on, past any `!tag` and `&anchor` written before
/// it; `None` when a property is all the value holds.
fn past_properties(value: &str) -> Option<&str> {
    let mut value = value.trim_start();
    while value.starts_with(['!', '&']) {
        let (_, after) = value.split_once([' ', '\t'])?;
        value = after.trim_start();
    }
    Some(value)
}

/// What a line's text leaves open, read from inside `depth` flow
/// collections.
enum Flow<'a> {
    /// No quote and no collection: the rest of the line after the point
    /// where the last one closed.
    Closed(&'a str),
    /// This many flow collections, and no quote.
    Collection(usize),
    /// A quoted scalar, named for the refusal.
    Quote(&'static str),
}

/// Reads `text` from inside `depth` flow collections to the first point
/// where no quote and no collection is open, or to the line's end if none
/// comes. A double-quoted scalar's `\"` and a single-quoted one's `''` do
/// not close it, and inside a collection every quote opens a scalar.
fn flow_state(text: &str, mut depth: usize) -> Flow<'_> {
    let mut quote: Option<char> = None;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match (quote, c) {
            (Some('"'), '\\') => {
                chars.next();
            }
            (Some('\''), '\'') if chars.peek().map(|&(_, next)| next) == Some('\'') => {
                chars.next();
            }
            (Some(open), c) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[' | '{') => depth += 1,
            (None, ']' | '}') => depth = depth.saturating_sub(1),
            (None, _) => {}
        }
        if quote.is_none() && depth == 0 {
            return Flow::Closed(&text[at + c.len_utf8()..]);
        }
    }
    match quote {
        Some('"') => Flow::Quote("a double-quoted scalar"),
        Some(_) => Flow::Quote("a single-quoted scalar"),
        None if depth == 0 => Flow::Closed(""),
        None => Flow::Collection(depth),
    }
}

/// What a line outside every block scalar and flow collection leaves open
/// at its end.
enum LineEnd {
    Nothing,
    Quote(&'static str),
    /// Flow collections, this many deep, that the next lines continue.
    Collection(usize),
    /// A block scalar's header (`|`, `>-`, `|2` and the rest): every
    /// following line indented deeper than this is its body.
    BlockScalar(usize),
}

/// Reads one line as YAML places its nodes: past any `- `, `? ` or `: `
/// marker, past each key (plain, or quoted or a flow collection, closed
/// and followed by its colon), to the value the line ends on. A plain
/// scalar's quotes are content; a quoted scalar or a flow collection is
/// read by `flow_state`; a block scalar's header, with at most a comment
/// after it, names the indent its body is deeper than — the key's column,
/// a bare item's dash, or the line's own indent.
fn line_end(line: &str) -> LineEnd {
    let mut rest = line.trim_start();
    let mut parent = line.len() - rest.len();
    while let Some(after) = ["- ", "? ", ": "]
        .iter()
        .find_map(|marker| rest.strip_prefix(marker))
    {
        parent = line.len() - rest.len();
        rest = after.trim_start();
    }
    loop {
        let Some(node) = past_properties(rest) else {
            return LineEnd::Nothing;
        };
        let column = line.len() - node.len();
        if node.starts_with(['"', '\'', '[', '{']) {
            // Closed on this line, it is a quoted scalar or a flow
            // collection, or a key written as one, whose value follows its
            // colon. The colon is taken with or without a space after it,
            // which reads more lines as keys, not fewer.
            let after = match flow_state(node, 0) {
                Flow::Quote(open) => return LineEnd::Quote(open),
                Flow::Collection(depth) => return LineEnd::Collection(depth),
                Flow::Closed(after) => after,
            };
            let Some(value) = after.trim_start().strip_prefix(':') else {
                return LineEnd::Nothing;
            };
            parent = column;
            rest = value.trim_start();
            continue;
        }
        let (header, comment) = node.split_once([' ', '\t']).unwrap_or((node, ""));
        if header.starts_with(['|', '>'])
            && header[1..]
                .chars()
                .all(|c| matches!(c, '+' | '-' | '1'..='9'))
            && (comment.trim().is_empty() || comment.trim_start().starts_with('#'))
        {
            return LineEnd::BlockScalar(parent);
        }
        // A plain key ends at the first `:` followed by a space or the
        // line's end, unless a comment begins first; anything else is a
        // plain scalar.
        let mut value = None;
        let mut previous = ' ';
        for (at, c) in node.char_indices() {
            if c == '#' && matches!(previous, ' ' | '\t') {
                break;
            }
            if c == ':' && matches!(node[at + 1..].chars().next(), None | Some(' ' | '\t')) {
                value = Some(&node[at + 1..]);
                break;
            }
            previous = c;
        }
        let Some(value) = value else {
            return LineEnd::Nothing;
        };
        parent = column;
        rest = value.trim_start();
    }
}

/// The first line of the workflow, outside a block scalar's body, that
/// leaves a single- or double-quoted scalar open at its end — wherever it
/// sits, not only on a job's or the top level's own key line, where
/// `keys_at` refuses it first and names the key.
///
/// Round 51 refused a quote left open on a job key's own line and said
/// what it left: a quote opened on a line below its key. YAML carries such
/// a scalar onto the lines after it as readily, and PyYAML and libyaml
/// both read
///
/// ```text
///     name: build and push ${{ matrix.binary }}
///     env:
///       A: "open
///     needs: [gate, simulation-gate, paper-gate]
///     x-close: y"
/// ```
///
/// as `images` with one `env:` value and no `needs:` at all, while this
/// scan read the `needs:`. The scalar may close on a comment line (`#
/// "`), which this scan skipped as a comment and YAML reads as content; on
/// a single-quoted value under `deploy`; behind a quoted key (`"A":
/// "open`) or a flow-mapping one (`{k: v}: "open`, which PyYAML and libyaml
/// refuse to construct, so that one is only the fail-closed side); on a
/// later line of a flow collection the key's own line left
/// open (`env: {A: x,` over `B: "y", C: "open`); or in a list item two
/// levels from any job, `- "stage` among `on.workflow_dispatch`'s options,
/// closed by `# "` under the top-level `permissions:` — which YAML then
/// reads as no top-level `permissions:` at all, so a new job naming none
/// carries the repository's default token while this scan read
/// `contents: read`. So every line is read here, as `line_end` places its
/// nodes, and the first that leaves a quote open is refused on that line:
/// a comment line inside the scalar is never reached.
///
/// A block scalar's body is skipped, since there a quote is content: the
/// committed file's `run: |` scripts hold lines such as `' "$catalogue")"`
/// that leave a quote open by this reading. A header is `|` or `>` with its
/// chomping and indent indicators, and at most a comment after it, as
/// YAML allows; its body is every following line deeper than the key. A plain scalar's quotes are
/// content too, so `run: echo "x` is read; a plain line continuing one
/// above it that begins with an unclosed quote is refused, which is the
/// fail-closed side of not tracking plain scalars across lines.
fn quote_left_open(workflow: &str) -> Result<(), String> {
    let mut block: Option<usize> = None;
    let mut depth = 0usize;
    for (number, line) in workflow.lines().enumerate() {
        let code = line.trim_start();
        let indent = line.len() - code.len();
        if let Some(parent) = block {
            if code.is_empty() || indent > parent {
                continue;
            }
            block = None;
        }
        if code.is_empty() || code.starts_with('#') {
            continue;
        }
        let end = if depth > 0 {
            match flow_state(code, depth) {
                Flow::Quote(open) => LineEnd::Quote(open),
                Flow::Collection(still) => LineEnd::Collection(still),
                Flow::Closed(_) => LineEnd::Nothing,
            }
        } else {
            line_end(line)
        };
        depth = 0;
        match end {
            LineEnd::Quote(open) => {
                return Err(format!(
                    "{DEPLOY} line {}, `{}`, opens {open} that does not close on that line, so \
                     YAML may read the lines below it, keys among them, as its content while \
                     this scan reads them as keys; it is refused rather than read either way",
                    number + 1,
                    line.trim()
                ));
            }
            LineEnd::Collection(still) => depth = still,
            LineEnd::BlockScalar(parent) => block = Some(parent),
            LineEnd::Nothing => {}
        }
    }
    Ok(())
}

/// Every scope GitHub documents for a workflow token's `permissions:`, as
/// of 2026-12-12. A scope outside it is refused rather than read: a
/// misspelt `id-tokens: write` grants nothing GitHub knows of, and a scope
/// GitHub adds later should be read on purpose, not by accident.
const TOKEN_SCOPES: [&str; 15] = [
    "actions",
    "attestations",
    "checks",
    "contents",
    "deployments",
    "id-token",
    "issues",
    "discussions",
    "packages",
    "pages",
    "pull-requests",
    "repository-projects",
    "security-events",
    "statuses",
    "models",
];

/// What a `permissions:` key grants a job's token, read only from the forms
/// this scan can read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Grant {
    /// Every scope it names reads `read` or `none`: a plain block mapping
    /// with no scope at `write`, `read-all`, or `{}`.
    ReadOnly,
    /// A plain block mapping naming one or more scopes at `write`, in the
    /// order written: `id-token` for the OIDC token, and since round 52 any
    /// other documented scope too. Any of them makes its job privileged.
    Writes(Vec<String>),
    /// `write-all`, however it is spelled: every scope at write, `id-token`
    /// among them, without naming it. Carries the key's own text, for the
    /// refusal.
    WriteAll(String),
}

/// The grant one `permissions:` key makes, or a refusal naming the form.
///
/// Round 50 read permissions as whitespace-stripped substrings of the whole
/// job, `id-token:write` and `permissions:write-all`, so a grant spelled any
/// other way was read as no grant: `"id-token": write`, `id-token:
/// 'write'`, `{"id-token": write}`, `permissions: "write-all"` and
/// `permissions: >-` over `write-all` were all admitted on a job with no
/// `needs:`. Since round 51 the value is read through `key_value` with one
/// pair of quotes stripped, so `write-all` is recognised however it is
/// written; and beside it only a plain block mapping, `read-all` and `{}`
/// are read. Any other quoted value, a quoted key, a flow mapping, any
/// other block scalar and a mapping naming nothing are refused here: a
/// grant this scan cannot read is not read as granting nothing. Round 51
/// also refused a scope granted `write` other than `id-token` and an entry
/// with a comment after it; round 52 reads both, below. `write-all` is
/// returned rather than refused, so its job is privileged first; the scan
/// refuses it afterwards, for its own reason.
///
/// Round 52 widened the block mapping to what GitHub documents, because
/// the round-51 form refused two edits a reviewer would make on purpose:
/// `attestations: write` on `images`, and `id-token: write # the OIDC
/// token`, both reported as "not a plain ... entry", which for the first
/// was not even the reason. An entry is now any scope in `TOKEN_SCOPES` at
/// `read`, `write` or `none`, with at most a `# comment` after it, and
/// every scope at `write` is carried in `Grant::Writes`, so the job is
/// privileged whichever scope it writes, not only for `id-token`; and a
/// comment after `permissions:` itself, over the mapping, is read as the
/// comment it is. A scope GitHub does not document, a quoted key or value,
/// `write#x` and any other form are still refused, naming what was written.
fn permissions_grant(owner: &str, key: &JobKey) -> Result<Grant, String> {
    let inline = key.inline.trim();
    let value = key_value(key);
    let unquoted = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(&value);
    if unquoted == "write-all" {
        return Ok(Grant::WriteAll(inline.to_string()));
    }
    if matches!(inline, "read-all" | "{}") && value == inline {
        return Ok(Grant::ReadOnly);
    }
    // A comment after the key's colon, over a block mapping, is the key
    // with nothing after it.
    if !inline.is_empty() && !inline.starts_with('#') {
        return Err(format!(
            "{owner} `permissions:` is in a form this scan cannot read (`{inline}`, read as \
             `{value}`), so it is refused rather than read as granting nothing: only a plain \
             block mapping, `read-all` or `{{}}` is read"
        ));
    }
    let plain =
        |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    let mut writes: Vec<String> = Vec::new();
    let mut entries: Option<usize> = None;
    for line in &key.rest {
        let code = line.trim();
        if code.is_empty() || code.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let aligned = *entries.get_or_insert(indent) == indent;
        // `<scope>: <level>`, then nothing or whitespace and a comment.
        let entry = code.split_once(": ").and_then(|(scope, rest)| {
            let rest = rest.trim_start();
            let (level, after) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
            let after = after.trim_start();
            (after.is_empty() || after.starts_with('#')).then_some((scope, level))
        });
        match entry {
            Some((scope, level @ ("read" | "write" | "none"))) if aligned && plain(scope) => {
                if !TOKEN_SCOPES.contains(&scope) {
                    return Err(format!(
                        "{owner} `permissions:` names `{code}`, whose scope `{scope}` is not one \
                         GitHub documents for a workflow token ({}), so it is refused rather \
                         than read as granting nothing",
                        TOKEN_SCOPES.join(", ")
                    ));
                }
                if level == "write" {
                    writes.push(scope.to_string());
                }
            }
            _ => {
                return Err(format!(
                    "{owner} `permissions:` names `{code}`, which is not a plain `<scope>: read`, \
                     `<scope>: write` or `<scope>: none` entry at the mapping's indent with at \
                     most a `# comment` after it, so it is refused rather than read as granting \
                     nothing"
                ));
            }
        }
    }
    if entries.is_none() {
        return Err(format!(
            "{owner} `permissions:` names no scope, which this scan cannot read as granting \
             nothing or as granting what the repository's default does"
        ));
    }
    Ok(if writes.is_empty() {
        Grant::ReadOnly
    } else {
        Grant::Writes(writes)
    })
}

/// A job's own `permissions:` grant; `None` when it declares none and the
/// workflow's top-level grant is the one its token carries.
fn own_grant(job: &str, body: &str) -> Result<Option<Grant>, String> {
    job_keys(job, body)?
        .iter()
        .find(|key| key.name == "permissions")
        .map(|key| permissions_grant(&format!("`{job}`'s"), key))
        .transpose()
}

/// The workflow's top-level `permissions:` grant, which every job without
/// its own carries; `None` when the workflow declares none, and every such
/// job carries the repository's default, which this file does not state.
fn top_level_grant(workflow: &str) -> Result<Option<Grant>, String> {
    keys_at(DEPLOY, workflow, 0)?
        .iter()
        .find(|key| key.name == "permissions")
        .map(|key| permissions_grant("the top level's", key))
        .transpose()
}

/// The first character in the workflow that YAML may read as a line break
/// and `str::lines` does not, or that no workflow line should hold: a
/// carriage return, U+0085, U+2028, U+2029, or any other control character
/// but a line feed or a tab — refused with its line and byte offset.
///
/// Every reader in this scan splits on line feeds alone. YAML breaks a line
/// on a lone carriage return too, and YAML 1.1 parsers such as PyYAML on
/// U+0085, U+2028 and U+2029, so `    name: x\r    if: always()` is two keys
/// to them and one `name:` here: until round 51 an `if:`, a
/// `continue-on-error:` or a `uses:` written after such a character was
/// invisible to this scan on `images`, `simulation-gate`, `paper-gate`,
/// `gate` and a new job alike. A carriage return before a line feed is
/// refused as well rather than normalised: the committed file holds none
/// (`grep -c $'\r'` printed 0 on it, applied, on 2026-12-12), so there is no
/// pair to keep.
fn line_break_this_scan_cannot_see(workflow: &str) -> Result<(), String> {
    let Some((at, c)) = workflow.char_indices().find(|&(_, c)| {
        (c.is_control() && c != '\n' && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}')
    }) else {
        return Ok(());
    };
    let what = match c {
        '\r' => "a carriage return".to_string(),
        '\u{85}' => "a next-line character (U+0085)".to_string(),
        '\u{2028}' => "a line separator (U+2028)".to_string(),
        '\u{2029}' => "a paragraph separator (U+2029)".to_string(),
        other => format!("a control character (U+{:04X})", u32::from(other)),
    };
    let line = workflow[..at].matches('\n').count() + 1;
    Err(format!(
        "{DEPLOY} holds {what} at line {line}, byte {at}, which YAML may read as a line break \
         and this scan, splitting on line feeds alone, does not; a key after it would go \
         unread, so the file is refused rather than scanned"
    ))
}

/// A job-level key's value on one line: the text after its colon, with a
/// block-scalar indicator (`>`, `>-`, `|`, `|-` and the rest) dropped,
/// joined to every more-indented line after it — comment-looking ones too,
/// since inside a block scalar a `#` is content. A folded or literal `if:`
/// puts its whole expression on the lines below the key, and a plain scalar
/// may continue there, so a check of the key's own line reads `>-` and
/// nothing it opens. That is how `if: >-` over `always()` passed until
/// round 50.
fn key_value(key: &JobKey) -> String {
    let inline = key.inline.trim();
    let block = inline.starts_with(['|', '>'])
        && inline[1..]
            .chars()
            .all(|c| matches!(c, '+' | '-' | '1'..='9'));
    let mut parts: Vec<&str> = Vec::new();
    if !block && !inline.is_empty() {
        parts.push(inline);
    }
    for line in &key.rest {
        let code = line.trim_start();
        if !code.is_empty() && line.len() - code.len() > key.indent {
            parts.push(code.trim_end());
        }
    }
    parts.join(" ")
}

/// Whether a job-level `if:` names nothing but the success of jobs it
/// needs: `needs.<job>.result == 'success'` terms joined by `&&`, inside
/// `${{ }}` or not. A condition with no status function gets GitHub's
/// implicit `success()`, so these terms only narrow what `needs:` already
/// waits for. Anything else is refused, not judged: `cancelled() || true`
/// names no function the opener list looks for and still runs after a
/// failed `gate`, because naming any status function drops the implicit
/// `success()`.
fn only_needs_succeeded(condition: &str) -> bool {
    let condition = condition.trim();
    let expression = condition
        .strip_prefix("${{")
        .and_then(|inner| inner.strip_suffix("}}"))
        .unwrap_or(condition)
        .trim();
    !expression.is_empty()
        && expression.split("&&").all(|term| {
            let sides: Vec<&str> = term.split("==").map(str::trim).collect();
            let [left, "'success'"] = sides.as_slice() else {
                return false;
            };
            left.strip_prefix("needs.")
                .and_then(|rest| rest.strip_suffix(".result"))
                .is_some_and(|job| {
                    !job.is_empty()
                        && job
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                })
        })
}

/// `attribute_condition`'s expression, from the parenthesis after the
/// name to the one that closes it, in whitespace-free text. Every
/// parenthesis inside a CEL string literal here is balanced, so depth
/// counting finds the close.
fn attribute_condition(main: &str) -> &str {
    let at = main
        .find("attribute_condition=")
        .unwrap_or_else(|| panic!("the provider declares no attribute_condition"));
    let open = at
        + main[at..]
            .find('(')
            .unwrap_or_else(|| panic!("attribute_condition opens no expression"));
    let mut depth = 0i32;
    for (offset, c) in main[open..].char_indices() {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &main[open..=open + offset];
        }
    }
    panic!("attribute_condition's expression never closes")
}

/// The provider pins deploy.yml's token to the default branch, inside the
/// condition the pool evaluates. Read from the condition's own expression,
/// not the file: a term anywhere else in main.tf (a local, a comment, an
/// output) is text the pool never evaluates.
///
/// Mutations, made in the applied cicd main.tf, carried back into the patch
/// and restored with `cmp` — wave1204 lane B82, 2026-12-12:
///
/// - drop the job_workflow_ref term: fails, "deploy.yml is not pinned to
///   the default branch in the provider condition";
/// - `==` to `startsWith(...)` in the pin: fails, the same assertion;
/// - move the term out of `attribute_condition`, into a `locals` value:
///   passed while this test read the whole file with `contains`, and fails
///   now that it reads the condition's expression; into a comment beside
///   the condition: fails the same way.
#[test]
fn the_provider_binds_deploy_yml_to_the_default_branch_once_the_patch_is_applied() {
    let files = guarded_files_with_patch();
    let main: String = files[1].1.split_whitespace().collect();
    assert!(
        main.contains("\"attribute.job_workflow_ref\"=\"assertion.job_workflow_ref\""),
        "the provider does not map job_workflow_ref, so a condition naming it is rejected at apply"
    );
    let condition = attribute_condition(&main);
    assert!(
        condition.contains("attribute.repository=='${var.github_repository}'"),
        "premise: the slice is the provider's condition: {condition}"
    );
    assert!(
        condition.contains(
            "attribute.job_workflow_ref=='${var.github_repository}/.github/workflows/deploy.yml@refs/heads/${var.default_branch}'"
        ),
        "deploy.yml is not pinned to the default branch in the provider condition"
    );
    assert!(
        condition.contains("!attribute.job_workflow_ref.startsWith('${var.github_repository}/.github/workflows/deploy.yml@')"),
        "the pin must be conditional on the workflow being deploy.yml, or infra.yml is locked out"
    );
    assert!(
        condition.contains("refs/heads/${var.default_branch}')\""),
        "the deploy.yml pin is not the last term of the condition: a trailing `|| ...` would void it"
    );
    let variables = &files[2].1;
    assert!(
        variables.contains("variable \"default_branch\""),
        "default_branch is undeclared"
    );
}

/// deploy.yml's jobs, each as its name and its body, or a refusal naming
/// the line this scan cannot place in one.
///
/// A line at exactly two spaces under `jobs:` opens a job when it is a
/// readable key with nothing after its colon but, at most, a comment:
/// `gate:` and `attest: # attests the pushed digests` alike. Every other
/// line at two spaces that is neither blank nor a comment is refused — a
/// job written as a one-line flow mapping (`publish: {uses: ..., secrets:
/// inherit}`), a complex key (`? publish`), an anchored or aliased job —
/// and so is every such line, at any indent, between `jobs:` and the first
/// job. A line at any other indent once a job is open is that job's body,
/// where `job_keys` refuses whatever is shallower than its keys. A job
/// named twice is refused as well, as `keys_at` refuses a key declared
/// twice: PyYAML keeps the last of the two, and a scan that read both would
/// judge whichever its own map kept, which need not be the one GitHub runs.
///
/// Until round 52 a job opened only on a two-space line ending in `:`, and
/// every line before the first job was discarded unread. This comment said
/// a two-space line that opened nothing "is folded into the job before it,
/// where `job_keys` refuses it"; with no job before it, it was folded into
/// nothing. So `attest: # attests the pushed digests`, written first under
/// `jobs:` with `id-token: write`, a Google-auth step and no `needs:`, was
/// never scanned at all, while PyYAML and libyaml both read it as a job
/// that starts without `gate`; so was a reusable-workflow call keyed the
/// same way, and one written as a flow mapping or a `? publish` complex
/// key. A comment after a job key is ordinary YAML, which is what made the
/// first of these the realistic one.
fn workflow_jobs(workflow: &str) -> Result<Vec<(String, String)>, String> {
    let at = workflow
        .find("\njobs:\n")
        .unwrap_or_else(|| panic!("{DEPLOY} has no jobs"));
    let mut jobs: Vec<(String, String)> = Vec::new();
    for line in workflow[at + "\njobs:\n".len()..].lines() {
        let code = line.trim_start();
        let indent = line.len() - code.len();
        if !code.is_empty() && !code.starts_with('#') {
            if indent == 2 {
                let job = key_of(code).filter(|(_, rest)| {
                    line.starts_with("  ") && (rest.is_empty() || rest.starts_with('#'))
                });
                let Some((name, _)) = job else {
                    return Err(format!(
                        "`jobs:` has `{code}` at its job indent, which opens no job this scan can \
                         read: only `<job>:` with nothing after its colon but a comment opens \
                         one, so the job it declares is refused rather than read as part of \
                         another job or not read at all"
                    ));
                };
                if jobs.iter().any(|(seen, _)| *seen == name) {
                    return Err(format!(
                        "`jobs:` declares `{name}:` twice, and YAML keeps one of the two (PyYAML \
                         the last), so the file is refused rather than judged by whichever this \
                         scan kept"
                    ));
                }
                jobs.push((name, String::new()));
                continue;
            }
            if jobs.is_empty() {
                return Err(format!(
                    "`jobs:` has `{code}` before its first job, which this scan cannot place in \
                     any job, so it is refused rather than discarded unread"
                ));
            }
        }
        if let Some((_, body)) = jobs.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    Ok(jobs)
}

/// The jobs a job's `needs:` names, in its one-line, bracketed or listed
/// form, and an error for every other form.
///
/// A form this cannot read is refused, never read as naming nothing or as
/// naming what it does not. Until round 50 a comment line between `needs:`
/// and its list was read as an empty list, and the bracketed form was read
/// by trimming brackets off the ends of the line, so `needs: [] # images,
/// gate` — which YAML reads as needing nothing — was read as needing `gate`.
///
/// Since round 52 every listed item must sit at the first item's indent.
/// An item written deeper, `- paper-gate` over `  - gate`, is to YAML the
/// rest of the item above it: PyYAML and libyaml both read
/// `["paper-gate - gate", "simulation-gate"]` where this scan read three
/// names, `gate` among them. GitHub should reject a job named `paper-gate -
/// gate`, so this is a misreading rather than a way past the guard, and it
/// is refused for the same reason as every other form this cannot read.
fn job_needs(job: &str, body: &str) -> Result<Vec<String>, String> {
    let keys = job_keys(job, body)?;
    let Some(key) = keys.iter().find(|key| key.name == "needs") else {
        return Ok(Vec::new());
    };
    let unreadable = |form: &str| {
        format!(
            "`{job}`'s `needs:` is in a form this scan cannot read ({form}), so it is refused \
             rather than read as naming nothing or as naming what it does not"
        )
    };
    let is_name = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let mut names: Vec<String> = Vec::new();
    let inline = key.inline.as_str();
    if !inline.is_empty() {
        match inline
            .strip_prefix('[')
            .and_then(|list| list.strip_suffix(']'))
        {
            Some(list) => {
                for name in list.split(',').map(str::trim) {
                    if !is_name(name) {
                        return Err(unreadable(&format!("`{inline}`")));
                    }
                    names.push(name.to_string());
                }
            }
            None if is_name(inline) => names.push(inline.to_string()),
            None => return Err(unreadable(&format!("`{inline}`"))),
        }
        // Only comments and blank lines may follow the one-line form: a
        // bracketed list continued onto the next line is a form this does
        // not read.
        if let Some(code) = key
            .rest
            .iter()
            .map(|line| line.trim())
            .find(|code| !code.is_empty() && !code.starts_with('#'))
        {
            return Err(unreadable(&format!("`{inline}` continued by `{code}`")));
        }
        return Ok(names);
    }
    // The listed form: `- <job>` items with nothing before or between them,
    // each at the first one's indent. Comments and blank lines after the
    // last item belong to what follows.
    let mut ended = false;
    let mut items: Option<usize> = None;
    for line in &key.rest {
        let code = line.trim();
        let indent = line.len() - line.trim_start().len();
        if !code.is_empty() && !code.starts_with('#') && *items.get_or_insert(indent) != indent {
            return Err(unreadable(&format!(
                "`{code}` at {indent} spaces where its first item is at {}, so YAML does not \
                 read it as another item of that list",
                items.unwrap_or_default()
            )));
        }
        if code.is_empty() || code.starts_with('#') {
            if names.is_empty() {
                let what = if code.is_empty() {
                    "a blank line"
                } else {
                    code
                };
                return Err(unreadable(&format!("`{what}` before its first item")));
            }
            ended = true;
            continue;
        }
        match code.strip_prefix("- ").map(str::trim) {
            Some(name) if !ended && is_name(name) => names.push(name.to_string()),
            _ => return Err(unreadable(&format!("`{code}` in its list"))),
        }
    }
    if names.is_empty() {
        return Err(unreadable("a `needs:` naming nothing"));
    }
    Ok(names)
}

/// A job's steps, in order, each as its text from its `- ` line, read from
/// its `steps:` list only: an item of a listed `needs:` is not a step.
fn job_steps(body: &str) -> Vec<String> {
    let mut steps: Vec<String> = Vec::new();
    let mut in_steps = false;
    for line in body.lines() {
        let code = line.trim_start();
        if !code.is_empty()
            && !code.starts_with('#')
            && line.len() - code.len() <= 4
            && let Some((key, _)) = key_of(code)
        {
            in_steps = key == "steps";
            continue;
        }
        if !in_steps {
            continue;
        }
        if line.starts_with("      - ") {
            steps.push(String::new());
        }
        if let Some(step) = steps.last_mut() {
            step.push_str(line);
            step.push('\n');
        }
    }
    steps
}

/// The code of a step or job (comment lines dropped), so a comment that
/// names a command is not read as running it.
fn code_of(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A step that obtains a Google credential, or signs or attests with one.
fn is_privileged_step(step: &str) -> bool {
    let code = code_of(step);
    code.contains("google-github-actions/auth")
        || code.contains("gcloud auth")
        || code.contains("binauthz attestations sign-and-create")
        || code.contains("cosign")
}

/// A job that asks for an OIDC token, holds a sign, attest or Google-auth
/// step, or hands its work to a workflow this file does not hold.
///
/// A job-level `uses:` calls a reusable workflow. Its steps are not in
/// deploy.yml, so none of them can be read for a sign or an auth, and with
/// `secrets:` (`inherit` or a mapping) the call passes this workflow's
/// secrets to steps nobody here can see; either key makes the job
/// privileged by construction. Until round 50 such a job had no steps for
/// `is_privileged_step` to read and so needed no `gate`. `permissions:
/// write-all` grants `id-token: write` without naming it, and the job's
/// whole code is read beside its steps, so a sign written where
/// `job_steps` does not look is still seen.
///
/// Since round 51 the token the job carries is read as well: its own
/// `permissions:` through `permissions_grant`, or, where it declares none,
/// the workflow's top-level grant `top` (`None` when the workflow declares
/// none either). Any token but a read-only one is privileged: `id-token:
/// write`, since round 52 any other scope at `write` (`contents: write`
/// pushes to the repository; `attestations: write` writes the attestations
/// a deployment is judged by), `write-all` however spelled, and the
/// repository's default, which this file does not state. Round 50 never
/// read the top level, so a
/// top-level `permissions: write-all` and a job with no `permissions:` of
/// its own fetching `$ACTIONS_ID_TOKEN_REQUEST_URL` needed no `gate`.
fn is_privileged_job(job: &str, body: &str, top: Option<&Grant>) -> Result<bool, String> {
    let keys = job_keys(job, body)?;
    let token = own_grant(job, body)?.or_else(|| top.cloned());
    let compact: String = code_of(body).split_whitespace().collect();
    Ok(compact.contains("id-token:write")
        || compact.contains("permissions:write-all")
        || compact.contains("secrets:inherit")
        || token != Some(Grant::ReadOnly)
        || keys
            .iter()
            .any(|key| key.name == "uses" || key.name == "secrets")
        || is_privileged_step(body)
        || job_steps(body).iter().any(|step| is_privileged_step(step)))
}

/// R12-CICD-9066: the default-branch guard is in the gate job, and a guard
/// is only a guard if nothing that signs can start without it. With the
/// 9066 patch applied (a scratch copy until a person applies it), every job
/// holding a sign, attest or Google-auth step, or asking for an OIDC token
/// (`id-token: write`, or `write-all`), or — since round 50 — calling a
/// reusable workflow or passing it secrets, or — since round 52 — granted
/// any scope at `write`, must reach `gate` through
/// `needs:`, directly or through jobs that do; and inside `gate`, the guard
/// must come before any step that authenticates. A job that signs beside
/// the gate rather than after it would run on a branch dispatch whatever
/// the guard said.
///
/// Mutations, made in the applied deploy.yml, carried back into the patch
/// and restored with `cmp` — wave1204 lane B82, 2026-12-12:
///
/// - remove `gate` from `images`'s `needs:`, leaving
///   `[simulation-gate, paper-gate]`: passes, and correctly. Both of those
///   need `gate`, so `images` still cannot start until the guard has run; a
///   test that failed here would be asserting a spelling, not the property;
/// - make `images` need nothing: fails, "`images` signs, attests or
///   authenticates and can start without `gate`";
/// - make `deploy` need nothing: fails, the same for `deploy`;
/// - put a Google-auth step in `gate` above the guard: fails, "the gate job
///   authenticates (step 2) before the default-branch guard (step 3)";
/// - give `images` `if: always()`: fails, "`images` runs on `if: always()`,
///   which starts it after `gate` failed or was skipped";
/// - give `deploy` `if: ${{ !cancelled() }}`: fails, the same for `deploy`;
/// - give `gate` a job-level `if: false`: fails, "the gate job carries a
///   job-level `if:` (false), so the guard can be skipped";
///
/// Round 49 (the scan reached only `gate` and the privileged jobs; each of
/// these passed that scan and fails the scan of every job on a `needs:`
/// path):
///
/// - `simulation-gate` gets `if: always()` and `images` needs
///   `[simulation-gate, paper-gate]`: fails, "`simulation-gate` runs on
///   `if: always()`, which starts it after `gate` failed or was skipped";
/// - `paper-gate` gets `continue-on-error: true`: fails, "`paper-gate`
///   carries `continue-on-error: true`, so its failure counts as success";
/// - `images` drops `gate` from its needs while `simulation-gate` has
///   `if: ${{ !cancelled() }}`: fails, "`simulation-gate` runs on
///   `if: ${{ !cancelled() }}`".
///
/// Round 50 (the scan read each header line on its own and only above
/// `steps:`, took a job's privilege from its steps alone, and read `needs:`
/// by trimming brackets). Each shape below is written into the applied
/// deploy.yml in memory by
/// `every_shape_that_evaded_the_guard_scan_is_refused_and_the_plain_forms_are_admitted`,
/// run through this test's own scan, and must fail with the text quoted.
///
/// Run through the round-49 scan on 2026-12-12 (the old test body built as
/// a scratch test target, run, and deleted), thirteen of these sixteen were
/// admitted; the three it refused, it refused by accident, as noted.
///
/// - (a) `images` gets `if: >-` with `always()` on the next line: fails,
///   "`images` runs on a job-level `if:` reading `always()` once its lines
///   are joined";
/// - (a) `deploy` gets `if: |` over `${{ !cancelled() }}`: fails, the same
///   for `deploy`, reading `${{ !cancelled() }}`;
/// - (a) `simulation-gate` gets `if: success() ||` continued by `failure()`
///   on the next line: fails, the same, reading `success() || failure()`;
/// - (a) `paper-gate` gets `if: ${{ cancelled() || true }}`, which names no
///   opener and still runs after a failed `gate`: fails, "`paper-gate`
///   carries a job-level `if: ${{ cancelled() || true }}`, which is not only
///   `needs.<job>.result == 'success'` terms joined by `&&`";
/// - (a) `gate` gets `if: false` after its steps: fails, "the gate job
///   carries a job-level `if:` (false), so the guard can be skipped";
/// - (a) `simulation-gate` gets `if: always()` after its steps: fails,
///   "`simulation-gate` runs on `if: always()`";
/// - (b) `paper-gate` gets `continue-on-error: ${{ github.event_name ==
///   'workflow_dispatch' }}`: fails, "`paper-gate` carries
///   `continue-on-error: ${{ github.event_name == 'workflow_dispatch' }}`,
///   which is not the literal `false`";
/// - (b) `images` gets `continue-on-error: >-` over `true`: fails,
///   "`images` carries `continue-on-error: true`, which is not the literal
///   `false`";
/// - (c) a new job `publish` holding only `uses:
///   ./.github/workflows/image.yml`, with no `needs:`: fails, "`publish`
///   signs, attests or authenticates and can start without `gate`"; so do
///   a steps job carrying `secrets: inherit` and one granted `permissions:
///   write-all`;
/// - (c) `publish` written as the one-line flow mapping `{uses:
///   ./.github/workflows/image.yml, secrets: inherit}`: fails, "`images` has
///   `publish: {uses: ./.github/workflows/image.yml, secrets: inherit}`
///   shallower than its keys" — and since round 52, "`jobs:` has `publish:
///   {uses: ./.github/workflows/image.yml, secrets: inherit}` at its job
///   indent, which opens no job this scan can read", because `workflow_jobs`
///   now refuses the line where it reads it;
/// - (d) a comment line between `images`'s `needs:` and its list, at the
///   item indent or at the key indent: fails, "`images`'s `needs:` is in a
///   form this scan cannot read (`# the gate and both acceptance jobs`
///   before its first item)". Round 49 refused both only because it read
///   the list as empty and so found `images` unable to reach `gate`;
/// - (d) `deploy` gets `needs: [] # images, gate`, which YAML reads as
///   needing nothing: fails, "`deploy`'s `needs:` is in a form this scan
///   cannot read (`[] # images, gate`)". Round 49 trimmed brackets off the
///   line's ends, read `gate` out of the comment, and admitted it;
/// - (d) `images` gets `needs: [gate,` continued on the next line: fails,
///   "`images`'s `needs:` is in a form this scan cannot read (`[gate,`)".
///   Round 49 refused it only on its on-path premise.
///
/// Round 51 (the scan split the file on line feeds alone, read
/// `permissions:` as two whitespace-stripped substrings of a job and never
/// at the top level, and took a key's value to end with its line). Each
/// shape below is written into the applied deploy.yml in memory by the
/// fixture test, one or two edits at a time, and must fail with the text
/// quoted. Run through round 50's scan on 2026-12-12 (its functions copied
/// verbatim into a scratch binary), all thirty of round 51's refused shapes
/// were admitted. Not all thirty are shown to evade: a vertical tab,
/// `contents: write`, a `permissions:` naming nothing, `write-all` on a job
/// that waits for `gate` or at a top level every job overrides, and the two
/// shapes with no top-level `permissions:` (whose token is the repository's
/// default) are refused because this scan cannot read them, or cannot know
/// what they grant. The other twenty-two evade: PyYAML 6.0.3 read the
/// `if:`, `continue-on-error:` or `uses:` after each of the eight line
/// breaks as a key of the job (and refused the vertical tab outright), read
/// `"id-token": write` as the key `id-token`, and read each swallowed
/// `needs:` as part of the `name:` or `env:` above it.
///
/// - (a), (b), (c) a carriage return in place of the line feed before
///   `if: ${{ always() }}` on `images`, `if: always()` on
///   `simulation-gate`, `if: false` on `gate`, `continue-on-error: true` on
///   `paper-gate`, or `uses: ./.github/workflows/image.yml` on a new job
///   with no `needs:`: fails, ".github/workflows/deploy.yml holds a carriage
///   return at line <n>, byte <b>, which YAML may read as a line break and
///   this scan, splitting on line feeds alone, does not"; U+0085, U+2028 or
///   U+2029 before the `if:` on `images` fails the same way, naming the
///   character; a vertical tab too, as "a control character (U+000B)";
/// - (c) `permissions: "write-all"`, or `permissions: >-` over `write-all`,
///   on a new job with no `needs:`: fails, "`publish` signs, attests or
///   authenticates and can start without `gate`"; the same on `images` or
///   `deploy`, which do wait for it: fails, "`images` grants `write-all`
///   (written `"write-all"`)", or "`deploy` grants `write-all` (written
///   `>-`)";
/// - (c) `"id-token": write` or `id-token: 'write'` in a block mapping, on a
///   new job with no `needs:`: fails, "`publish`'s `permissions:` names
///   `"id-token": write`, which is not a plain `<scope>: read`, `<scope>:
///   none` or `id-token: write` entry"; the flow mapping `{"id-token":
///   write}`: fails, "`publish`'s `permissions:` is in a form this scan
///   cannot read (`{"id-token": write}`"; a `permissions:` naming nothing:
///   fails, "names no scope"; `contents: write` on `images`: fails, "names
///   `contents: write`" — until round 52, which reads a documented scope at
///   `write` as a write, admits it on `images`, and refuses it instead on a
///   job that can start without `gate`;
/// - (c) a top-level `permissions: write-all` and a new job with no
///   `permissions:` of its own and no `needs:`, fetching
///   `$ACTIONS_ID_TOKEN_REQUEST_URL` in a step: fails, "`publish` signs,
///   attests or authenticates and can start without `gate`"; so do a
///   top-level `id-token: write` and no top-level `permissions:` at all.
///   With every job naming its own, the top-level `write-all` fails "the top
///   level grants `write-all` (written `write-all`)";
/// - (c) a top-level `id-token: write` and a `gate` with no `permissions:`
///   of its own: fails, "the gate job's token is not read-only: it carries
///   the top level's `permissions:`, having none of its own, reading
///   `id-token: write`"; with no top-level `permissions:` either: fails, the
///   same, "reading nothing";
/// - (d) `name: "build and push ${{ matrix.binary }}` left open over
///   `images`'s `needs:` and closed by an `x-close: "` line, which PyYAML
///   reads as one `name:` and `images` needing nothing: fails, "`images`'s
///   `name:` opens a double-quoted scalar that does not close on its own
///   line"; so do the single-quoted form, one after a `!!str` tag, one
///   ending in `\"` or in `''`, each closed by `x-close: y"` or `y'`, and a
///   double-quoted scalar inside a flow `env: {A: "x` (fails, "`images`'s
///   `env:` opens a double-quoted scalar").
///
/// Left open after round 51, and named then so it was not mistaken for
/// closed: a quoted scalar opened on a line below its key rather than on
/// the key's own line — a nested `env:` value `A: "open` over `images`'s
/// `needs:`, closed by `x-close: y"` at the key indent — was admitted by
/// this scan and read by PyYAML as `images` needing nothing. Refusing it
/// needs every line outside a block scalar checked for an open quote, which
/// is a parse of block-scalar extents this scan did not make. Strict YAML
/// 1.2 rejects the shape, since its continuation lines sit at the key
/// indent; what GitHub's parser does with it is not verified. Round 52
/// makes that parse (`quote_left_open`) and closes it, below.
///
/// Round 52 (the scan opened a job only on a two-space line ending in `:`
/// and discarded every line before the first one; checked for an open
/// quote only on a job's or the top level's own key line; and read a
/// `permissions:` entry only as `<scope>: read`, `<scope>: none` or
/// `id-token: write` with nothing after it). Round 51's review, PyYAML
/// 6.0.3 and libyaml 0.2.5 reading each shape, found the first-job drop the
/// realistic one: a comment after a job key is ordinary YAML. Each shape
/// below is written into the applied deploy.yml in memory by the fixture
/// test and must fail with the text quoted. Run through round 51's scan on
/// 2026-12-12 (its functions copied verbatim into a scratch binary by that
/// review), fourteen of round 52's twenty-three refused shapes were admitted:
/// `n1`-`n7`, `n9`, `o1`, the quoted key, the flow continuation, the flow
/// key, the four-space job and the job named twice. Ten of them evade: PyYAML
/// and libyaml read `n1`-`n7`, `n9`, the quoted key and the flow
/// continuation as a job that starts without `gate`, or a top level with no
/// `permissions:`. The rest are refused because this scan cannot read them:
/// `o1` is read by YAML as one item `paper-gate - gate`, which GitHub
/// should reject; the job named twice is read by PyYAML as the second, the
/// one that waits for `gate`, and is refused because a reader keeping the
/// first would run the one that does not; the four-space job and the flow
/// key are YAML errors. The shapes that review did not write (the quoted
/// key, the flow continuation and flow key, the four-space job, the job
/// named twice) were read here with PyYAML 6.0.1 and libyaml 0.2.5, which
/// agree on each.
///
/// - (c) `attest: # attests the pushed digests`, first under `jobs:`, with
///   `id-token: write`, a Google-auth step, a `binauthz attestations
///   sign-and-create` and no `needs:` (`n7`): fails, "`attest` signs,
///   attests or authenticates and can start without `gate`"; so do the same
///   job before `deploy` (`n8`, which round 51 refused as "`images` has
///   `attest: # ...` shallower than its keys") and `publish: # the shared
///   image workflow` over `uses:` and `secrets: inherit` (`n6`);
/// - (c) `publish: {uses: ./.github/workflows/image.yml, secrets: inherit}`
///   first under `jobs:` (`n5`): fails, "`jobs:` has `publish: {...}` at its
///   job indent, which opens no job this scan can read"; `? publish` over
///   `: {...}` (`n9`): fails, the same for `? publish`; a job at four spaces
///   between `jobs:` and `gate`: fails, "`jobs:` has `attest:` before its
///   first job"; a second `images:`, signing with no `needs:`, before the
///   one that waits for `gate`: fails, "`jobs:` declares `images:` twice";
/// - (d) a nested `env:` value `A: "open` on `images` over its `needs:`,
///   closed by `x-close: y"` (`n1`) or by a comment line `# "` (`n2`); `A:
///   'open` on `deploy` (`n4`); `"A": "open`; a flow `env: {A: x,` continued
///   by `B: "y", C: "open`; and `{k: v}: "open`: each fails,
///   ".github/workflows/deploy.yml line <n>, `<the line>`, opens a
///   double-quoted scalar that does not close on that line" (single-quoted
///   for `n4`), naming the line that opens it;
/// - (c) `- "stage` among `on.workflow_dispatch`'s options, closed by `# "`
///   under the top-level `permissions:`, which YAML then reads as absent,
///   and a new job with none of its own and no `needs:` (`n3`): fails, the
///   same, naming `- "stage`;
/// - (d) `- paper-gate` over `  - gate` in a listed `needs:` on `images`
///   (`o1`): fails, "`images`'s `needs:` is in a form this scan cannot read
///   (`- gate` at 8 spaces where its first item is at 6";
/// - (c) `contents: write` on a new job with no `needs:`: fails, "`publish`
///   signs, attests or authenticates and can start without `gate`";
///   `contents: write` on `gate`: fails, "the gate job's token is not
///   read-only: it carries its own `permissions:`, reading `contents:
///   write`"; `id-tokens: write` on `images`: fails, "whose scope
///   `id-tokens` is not one GitHub documents"; `id-token:
///   write#the-oidc-token`: fails, "which is not a plain";
/// - (a), (d) the review's fail-closed probes, now pinned to their reasons:
///   a byte-order mark before `if:` on `images` (`o2`), "shallower than its
///   keys"; a tab after `if:`'s colon (`o6`), "at its key indent, which this
///   scan cannot read as a key"; a flow `env: {A: x,` over `needs:` closed
///   by `}` at three spaces, "`images` has `}` shallower than its keys", and
///   at six (`o3`), "`images`'s `needs:` is in a form this scan cannot read
///   (`[gate, simulation-gate, paper-gate]` continued by `}`)".
///
/// Admitted since round 52, each refused by round 51: `attestations:
/// write` on `images` (`o4`), `id-token: write # the OIDC token` on
/// `images` (`o5`), `contents: write` beside `id-token: write` on `images`,
/// `permissions: # ...` over `images`'s mapping, and `gate: # ...` or
/// `images: # ...` (round 51 dropped the job and failed its own jobs
/// premise). Admitted by both: `run: | # ...` over the catalogue script,
/// whose body holds `' "$catalogue")"`, and the applied file itself
/// (`o7`).
#[test]
fn a_signing_job_cannot_start_unless_the_default_branch_guard_ran() {
    let files = guarded_files_with_patch();
    assert_every_signing_job_waits_for_the_guard(&files[0].1);
}

/// The scan the test above runs on the applied deploy.yml and the test below
/// runs on each shape that evaded it, so a shape is refused by the very code
/// that admits the committed workflow.
fn assert_every_signing_job_waits_for_the_guard(workflow: &str) {
    // Before any line is read: a break YAML sees and `lines()` does not
    // hides every key after it from everything below.
    if let Err(error) = line_break_this_scan_cannot_see(workflow) {
        panic!("{error}");
    }
    let jobs = workflow_jobs(workflow).unwrap_or_else(|error| panic!("{error}"));
    let names: Vec<&str> = jobs.iter().map(|(name, _)| name.as_str()).collect();
    assert!(
        names.contains(&"gate") && names.contains(&"images") && names.contains(&"deploy"),
        "premise: deploy.yml's jobs are read, found {names:?}"
    );

    let needs: std::collections::BTreeMap<&str, Vec<String>> = jobs
        .iter()
        .map(|(name, body)| {
            let named = job_needs(name, body).unwrap_or_else(|error| panic!("{error}"));
            (name.as_str(), named)
        })
        .collect();
    // After every job's own keys were read, so a quote left open on a job
    // key's own line is refused there with the key named; and before
    // anything is concluded from lines YAML may read as a scalar's content.
    if let Err(error) = quote_left_open(workflow) {
        panic!("{error}");
    }
    let reaches_gate = |start: &str| -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut frontier = vec![start.to_string()];
        while let Some(job) = frontier.pop() {
            if !seen.insert(job.clone()) {
                continue;
            }
            for need in needs.get(job.as_str()).into_iter().flatten() {
                if need == "gate" {
                    return true;
                }
                frontier.push(need.clone());
            }
        }
        false
    };

    let top = top_level_grant(workflow).unwrap_or_else(|error| panic!("{error}"));
    let privileged: Vec<&str> = jobs
        .iter()
        .filter(|(name, _)| name != "gate")
        .filter(|(name, body)| {
            is_privileged_job(name, body, top.as_ref()).unwrap_or_else(|error| panic!("{error}"))
        })
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(
        privileged.contains(&"images") && privileged.contains(&"deploy"),
        "premise: the jobs that sign and authenticate are found, found {privileged:?}"
    );
    for job in &privileged {
        assert!(
            reaches_gate(job),
            "`{job}` signs, attests or authenticates and can start without `gate`, so a \
             dispatch from any branch reaches it whatever the default-branch guard decides"
        );
    }

    // `needs:` waits for success only while the job's own `if:` leaves the
    // default in place. A job `if:` naming always(), !cancelled() or
    // failure() runs after a failed or skipped `gate`, and a job-level
    // `continue-on-error: true` lets a failed one count as passed, so either
    // in a header opens what `needs:` closed. The gate itself must carry no
    // job `if:` at all: a skipped gate is one the guard never ran in.
    //
    // Every job on a `needs:` path from a privileged job back to `gate` is
    // scanned, not only the two ends: a privileged job that reaches `gate`
    // only through `simulation-gate` is opened just as well by
    // `simulation-gate: if: always()` as by its own. Round 49's readers
    // found the scan stopped at the ends.
    let mut on_path: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::from(["gate".to_string()]);
    for job in &privileged {
        let mut frontier = vec![(*job).to_string()];
        while let Some(next) = frontier.pop() {
            if !on_path.insert(next.clone()) && next != *job {
                continue;
            }
            for need in needs.get(next.as_str()).into_iter().flatten() {
                if !on_path.contains(need) {
                    frontier.push(need.clone());
                }
            }
        }
    }
    assert!(
        on_path.contains("simulation-gate") && on_path.contains("paper-gate"),
        "premise: the jobs between images and gate are on the scanned path, found {on_path:?}"
    );
    for (name, body) in jobs.iter().filter(|(name, _)| on_path.contains(name)) {
        let header = job_header(body);
        for line in header.lines() {
            let key = line.trim_start();
            if let Some(condition) = key.strip_prefix("if:") {
                let compact: String = condition.split_whitespace().collect();
                assert!(
                    name != "gate",
                    "the gate job carries a job-level `if:` ({}), so the guard can be skipped",
                    condition.trim()
                );
                for opener in ["always()", "!cancelled()", "failure()"] {
                    assert!(
                        !compact.contains(opener),
                        "`{name}` runs on `if:{condition}`, which starts it after `gate` failed \
                         or was skipped, whatever the default-branch guard decided"
                    );
                }
            }
            assert!(
                !(key.starts_with("continue-on-error:") && key.contains("true")),
                "`{name}` carries `continue-on-error: true`, so its failure counts as success"
            );
        }
        // The same keys read whole, wherever they sit and however they are
        // written. The line scan above reads one line at a time, so a folded
        // or literal `if:` (`>-`, `|`) or a plain one continued below the
        // key showed it only the indicator; and a `continue-on-error:`
        // expression need not spell `true` to evaluate to it. Round 50's
        // readers found both. A job-level `if:` on this path may only narrow
        // what `needs:` waits for, and `continue-on-error:` may only be the
        // literal `false`.
        let keys = job_keys(name, body).unwrap_or_else(|error| panic!("{error}"));
        for key in &keys {
            let value = key_value(key);
            match key.name.as_str() {
                "if" => {
                    assert!(
                        name != "gate",
                        "the gate job carries a job-level `if:` ({value}), so the guard can be skipped"
                    );
                    let compact: String = value.split_whitespace().collect();
                    for opener in ["always()", "!cancelled()", "failure()"] {
                        assert!(
                            !compact.contains(opener),
                            "`{name}` runs on a job-level `if:` reading `{value}` once its lines \
                             are joined, which starts it after `gate` failed or was skipped, \
                             whatever the default-branch guard decided"
                        );
                    }
                    assert!(
                        only_needs_succeeded(&value),
                        "`{name}` carries a job-level `if: {value}`, which is not only \
                         `needs.<job>.result == 'success'` terms joined by `&&`, so it can start \
                         the job where `needs:` alone would not"
                    );
                }
                "continue-on-error" => assert!(
                    value == "false",
                    "`{name}` carries `continue-on-error: {value}`, which is not the literal \
                     `false`, so its failure can count as success"
                ),
                _ => {}
            }
        }
    }

    // `write-all` made its job privileged above, so a job holding it already
    // had to wait for `gate`. It is refused here as well, wherever it is and
    // however it is spelled: a token holding every scope at write is one no
    // reviewer reads scope by scope, and the committed file names its
    // scopes. Refused after the reach and path checks, so a `write-all` job
    // that can start without `gate` is reported as that.
    let grants = std::iter::once(("the top level".to_string(), top.clone())).chain(
        jobs.iter().map(|(name, body)| {
            let own = own_grant(name, body).unwrap_or_else(|error| panic!("{error}"));
            (format!("`{name}`"), own)
        }),
    );
    for (owner, grant) in grants {
        if let Some(Grant::WriteAll(written)) = grant {
            panic!(
                "{owner} grants `write-all` (written `{written}`): every scope at write, \
                 `id-token` among them, in a form no reviewer reads scope by scope, so it is \
                 refused wherever it appears"
            );
        }
    }

    let gate = jobs
        .iter()
        .find(|(name, _)| name == "gate")
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("premise: a gate job"));
    let steps = job_steps(gate);
    let guard = steps
        .iter()
        .position(|step| step.contains(&format!("- name: {GUARD_STEP}\n")))
        .unwrap_or_else(|| panic!("the guard is not a step of the gate job"));
    if let Some(auth) = steps.iter().position(|step| is_privileged_step(step)) {
        assert!(
            guard < auth,
            "the gate job authenticates (step {auth}) before the default-branch guard (step {guard})"
        );
    }
    assert!(
        !code_of(gate).contains("id-token: write"),
        "the gate job asks for an OIDC token, so it could authenticate before its own guard ran"
    );
    // The same for the token the gate carries without naming it: with no
    // `permissions:` of its own it holds the top level's, and with neither
    // the repository's default. Only a read-only token is admitted.
    let (gate_token, carries) =
        match own_grant("gate", gate).unwrap_or_else(|error| panic!("{error}")) {
            Some(grant) => (Some(grant), "its own `permissions:`"),
            None => (
                top,
                "the top level's `permissions:`, having none of its own",
            ),
        };
    let reads = match &gate_token {
        Some(Grant::ReadOnly) => "read only".to_string(),
        Some(Grant::Writes(scopes)) => scopes
            .iter()
            .map(|scope| format!("`{scope}: write`"))
            .collect::<Vec<_>>()
            .join(", "),
        Some(Grant::WriteAll(_)) => "`write-all`".to_string(),
        None => "nothing: neither declares any, and the repository's default stands".to_string(),
    };
    assert!(
        gate_token == Some(Grant::ReadOnly),
        "the gate job's token is not read-only: it carries {carries}, reading {reads}, so it \
         could authenticate before its own guard ran"
    );
}

/// The message a `catch_unwind` payload carries. Takes the payload already
/// dereferenced (`&*payload`): a reference to the `Box` itself also
/// satisfies `Any`, and downcasting it answers "is the payload a `Box`" —
/// always no, silently. The idiom is `event_fabric_harness.rs`'s.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_default()
}

const IMAGES_NEEDS: &str = "    needs: [gate, simulation-gate, paper-gate]\n";
const DEPLOY_NEEDS: &str = "    needs: images\n";
const SIMULATION_HEAD: &str = "    name: simulation engine and twin acceptance\n    needs: gate\n";
const PAPER_HEAD: &str = "    name: paper-trading boundary acceptance\n    needs: gate\n";
const BEFORE_SIMULATION: &str = "\n  simulation-gate:\n";
const BEFORE_PAPER: &str = "\n  paper-gate:\n";
const BEFORE_DEPLOY: &str = "\n  deploy:\n";
const IMAGES_NAME: &str = "    name: build and push ${{ matrix.binary }}\n";
const IMAGES_HEAD: &str = "    name: build and push ${{ matrix.binary }}\n    needs: [gate, simulation-gate, paper-gate]\n";
const TOP_PERMISSIONS: &str = "\npermissions:\n  contents: read\n";
const IMAGES_PERMISSIONS: &str = "    permissions:\n      contents: read\n      # The OIDC token. This \
                                  is the whole reason there is no key.\n      id-token: write\n";
const GATE_PERMISSIONS: &str = "    permissions:\n      contents: read\n      actions: read\n      \
                                checks: read\n      # Reading the pull request a commit arrived \
                                through and its reviews,\n      # for the agent boundary below. \
                                Read only.\n      pull-requests: read\n";

/// A new job `publish` before `deploy`, with no `needs:`, carrying
/// `permissions` (empty for none) and one step that fetches the OIDC token
/// directly, which `is_privileged_step` does not look for: what makes it
/// privileged, if anything does, is the token it is granted.
fn publish_job(permissions: &str) -> String {
    format!(
        "\n  publish:\n    runs-on: ubuntu-latest\n{permissions}    steps:\n      - run: curl \
         \"$ACTIONS_ID_TOKEN_REQUEST_URL\"\n{BEFORE_DEPLOY}"
    )
}

/// The edits one shape makes to the applied deploy.yml, in order: each
/// anchor, which must occur exactly once in the text so far, and its
/// replacement.
type Edits<'a> = Vec<(&'a str, String)>;

/// The scan's refusal of `workflow`, or `None` when it admits it.
fn refusal(workflow: &str) -> Option<String> {
    std::panic::catch_unwind(|| assert_every_signing_job_waits_for_the_guard(workflow))
        .err()
        .map(|payload| panic_message(&*payload))
}

/// Each job-header shape round 50's readers found passing the scan, written
/// into the applied deploy.yml in memory and run through
/// `assert_every_signing_job_waits_for_the_guard`, the scan
/// `a_signing_job_cannot_start_unless_the_default_branch_guard_ran` runs on
/// the file itself; and beside them the plain forms the scan must still
/// admit, so a scan that refused everything fails here too. Each refusal
/// must carry its own reason, so a shape refused by accident — by a premise
/// or a neighbouring check — is reported rather than counted.
///
/// Mutations of the scan, each made in this file, run with this test, and
/// the file restored byte-for-byte (checked with `cmp`) — wave1204 round
/// 50, 2026-12-12:
///
/// - (a) `key_value` keeps only the key's own line (its continuation test
///   made `if false && ...`): fails, "(a) a folded `if: >-` on `images` with
///   `always()` on the next line was refused, but not for the reason it
///   carries", the scan then reading an empty `if:` and refusing it as no
///   needs-success term. The allow-list fails closed without the join; the
///   join is what names the opener, and what admits a folded condition
///   that is only needs-success terms;
/// - (a) `only_needs_succeeded` made `true || ...`: fails, "(a) `if: ${{
///   cancelled() || true }}` on `paper-gate`, naming no opener was admitted
///   by the guard scan";
/// - (b) the `continue-on-error` arm put back to round 49's
///   `!value.contains("true")`: fails, "(b) `continue-on-error:` on
///   `paper-gate` as an expression with no literal `true` was admitted by
///   the guard scan";
/// - (c) `is_privileged_job`'s `uses`/`secrets` key term made `false &&
///   ...`: fails, "(c) a job calling a reusable workflow with no `needs:`
///   was admitted by the guard scan";
/// - (d) `job_needs` reading the one-line form as round 49 did, trimming
///   brackets off its ends: fails, "(d) `needs: [] # images, gate` on
///   `deploy`, which YAML reads as needing nothing was admitted by the guard
///   scan";
/// - (d) `job_needs` reading a comment before its list as an empty list, as
///   round 49 did (`return Ok(Vec::new())`): fails, "(d) a comment line
///   between `images`'s `needs:` and its list was refused, but not for the
///   reason it carries", the refusal being "`images` signs, attests or
///   authenticates and can start without `gate`";
/// - `job_header` stopping at `steps:` again: fails, "(a) a job-level `if:
///   always()` on `simulation-gate` written after its steps was refused, but
///   not for the reason it carries" — the key scan still refuses the shape,
///   so a header that stops at `steps:` is caught twice, and the reason is
///   what says which check did;
/// - `job_keys` skipping a line shallower than a key (`continue;`) instead
///   of refusing it: fails, "(c) a reusable-workflow call written as a
///   one-line flow mapping was admitted by the guard scan". Since round 52
///   `workflow_jobs` refuses that line before `job_keys` sees it, and this
///   mutation fails on a flow `env:` closed by `}` at three spaces instead
///   (round 52's record, below).
///
/// Round 51, 2026-12-12: each mutation made in this file, the whole
/// `deploy_provenance` binary run, and the file restored byte-for-byte from
/// a saved copy (checked with `cmp`). Every one fails this test and no
/// other:
///
/// - the line-break refusal dropped (its `Err` read as `Ok`): fails, "(a) a
///   carriage return before an `if: ${{ always() }}` on `images` was
///   admitted by the guard scan";
/// - U+2028 and U+2029 dropped from it, leaving control characters: fails,
///   "(a) U+2028 before an `if:` on `images` was admitted by the guard scan";
/// - `keys_at`'s open-quote refusal never firing: fails, "(d) a
///   double-quoted `name:` on `images` left open over its `needs:` was
///   admitted by the guard scan";
/// - `left_open` treating `\"` as a closing quote: fails, "(d) a
///   double-quoted `name:` ending in an escaped quote, left open over
///   `needs:` was admitted by the guard scan";
/// - `left_open` treating `''` as a closing quote: fails, "(d) a
///   single-quoted `name:` ending in a doubled quote, left open over
///   `needs:` was admitted by the guard scan";
/// - `left_open` not skipping a `!tag` or `&anchor`: fails, "(d) a
///   double-quoted `name:` after a `!!str` tag, left open over `needs:` was
///   admitted by the guard scan";
/// - `left_open` reading only values that start with a quote, not a flow
///   collection holding one: fails, "(d) a double-quoted scalar inside a
///   flow `env:` on `images`, left open over `needs:` was admitted by the
///   guard scan";
/// - `permissions_grant` reading the value with its quotes on: fails, "(c)
///   `permissions: "write-all"` on a job with no `needs:` was refused, but
///   not for the reason it carries", the refusal being the unreadable form
///   rather than the job's reach;
/// - an unreadable block-mapping entry skipped as round 50 did (`continue`)
///   instead of refused: fails, "(c) a quoted key `"id-token": write` on a
///   job with no `needs:` was admitted by the guard scan";
/// - any flow mapping read as read-only, not only `{}`: fails, "(c) a flow
///   mapping `{"id-token": write}` on a job with no `needs:` was admitted
///   by the guard scan";
/// - any plain scope admitted at `write`, not only `id-token`: fails, "(c)
///   `contents: write` on `images`, a scope at write other than `id-token`
///   was admitted by the guard scan". Round 52 admits a documented scope at
///   `write` by design and makes its job privileged instead, so this
///   mutation is now the code; round 52's record re-runs its property, that
///   such a write cannot pass unread, as the write read as read-only;
/// - a `permissions:` naming nothing read as read-only: fails, "(c) a
///   `permissions:` naming no scope on a job with no `needs:` was admitted by
///   the guard scan";
/// - a job without `permissions:` read as read-only whatever the top level
///   grants: fails, "(c) a top-level `permissions: write-all` and a job with
///   none of its own and no `needs:` was refused, but not for the reason it
///   carries", the refusal being the top level's `write-all` rather than the
///   job's reach;
/// - no top-level `permissions:` read as read-only: fails, "(c) no top-level
///   `permissions:` and a job with none of its own and no `needs:` was
///   admitted by the guard scan";
/// - `is_privileged_job`'s token term made `false && ...`: fails, "(c)
///   `permissions: "write-all"` on a job with no `needs:` was refused, but
///   not for the reason it carries", the refusal being `write-all` itself
///   rather than the job's reach;
/// - the `write-all` refusal never firing: fails, "(c) `permissions:
///   "write-all"` on `images`, which does wait for `gate` was admitted by
///   the guard scan";
/// - the gate's token check made `true || ...`: fails, "(c) a top-level
///   `id-token: write` and a `gate` with no `permissions:` of its own was
///   admitted by the guard scan";
/// - the gate not inheriting the top level's grant: fails, the same shape
///   "was refused, but not for the reason it carries", reading "nothing"
///   rather than `id-token: write`.
///
/// Round 50's eight mutations above, re-run on this file the same day, the
/// same way, each fail with the text quoted for it.
///
/// Round 52, 2026-12-12: each mutation made in this file, the whole
/// `deploy_provenance` binary run, and the file restored byte-for-byte from
/// a saved copy (checked with `cmp`). The test stops at its first failure,
/// so where that is not the shape the mutation was aimed at, the scan
/// functions were also copied out of the mutated file into a scratch binary
/// and run over the review's case files, and what that printed is quoted
/// too. Every one fails this test, and only the block-scalar one fails
/// another:
///
/// - `workflow_jobs` put back to round 51's rule (a job opens only on a
///   two-space line ending in `:`, every other line folded into the job
///   before it, and lines before the first job dropped): fails, "(c) a
///   reusable-workflow call written as a one-line flow mapping was refused,
///   but not for the reason it carries", the refusal being round 51's
///   "`images` has `publish: {...}` shallower than its keys"; the scratch
///   binary admits `n5`, `n6`, `n7` and `n9`, and refuses `gate: # ...` on
///   its jobs premise;
/// - the refusal of a line between `jobs:` and the first job made `false &&
///   ...`: fails, "(c) a job written at four spaces between `jobs:` and the
///   first job was admitted by the guard scan";
/// - `quote_left_open`'s refusal read as `Ok`: fails, "(d) a nested `env:`
///   value on `images` opened below its key, over its `needs:`, closed by
///   `x-close: y"` was admitted by the guard scan"; the scratch binary
///   admits `n1` and `n3`;
/// - a block scalar's body scanned like any other line (`BlockScalar(_) =>
///   {}`): fails here and in
///   `a_signing_job_cannot_start_unless_the_default_branch_guard_ran`, on
///   the applied file itself, ".github/workflows/deploy.yml line 1476, `'
///   "$catalogue")"`, opens a single-quoted scalar that does not close on
///   that line";
/// - `write` admitted for `id-token` only, as in round 51: fails, "(c)
///   `contents: write` on a job with no `needs:`, a scope at write other
///   than `id-token` was refused, but not for the reason it carries", the
///   refusal being "names `contents: write`, which is not a plain"; the
///   scratch binary refuses `o4` the same way, "names `attestations:
///   write`";
/// - a scope at `write` other than `id-token` read as read-only: fails,
///   "(c) `contents: write` on a job with no `needs:`, a scope at write other
///   than `id-token` was admitted by the guard scan"; the scratch binary
///   admits `contents: write` on `gate` too;
/// - the listed-`needs:` alignment refusal made `... && false`: fails, "(d)
///   a listed `needs:` on `images` with an item written deeper than the one
///   above it was admitted by the guard scan";
/// - the refusal of a job named twice made `false && ...`: fails, "(c) a
///   second `images:` job, signing and with no `needs:`, written before the
///   one that waits for `gate` was admitted by the guard scan";
/// - a block scalar header with a comment after it read as no header:
///   fails, "`run: | # ...` over the catalogue script, a block scalar header
///   with a comment was refused, and it must be admitted";
/// - the undocumented-scope refusal made `false && ...`: fails, "(c) a
///   scope GitHub does not document, `id-tokens: write`, on `images` was
///   admitted by the guard scan";
/// - a comment after a `permissions:` entry refused again: fails,
///   "`id-token: write # the OIDC token` on `images`, a comment after the
///   entry was refused, and it must be admitted";
/// - a comment after `permissions:` itself read as an unreadable value
///   again: fails, "`permissions: # ...` over `images`'s block mapping, a
///   comment after the key was refused, and it must be admitted";
/// - an open flow collection not carried onto the next line: fails, "(d) a
///   quote opened on a later line of a flow `env:` its key's line left open,
///   over `images`'s `needs:` was admitted by the guard scan";
/// - `line_end` stopping at a closed quoted or flow node instead of reading
///   the value after its colon: fails, "(d) a nested value behind a quoted
///   key, `"A": "open`, over `images`'s `needs:` was admitted by the guard
///   scan";
/// - `line_end` not stepping past a `- `, `? ` or `: ` marker: fails, "(c)
///   `- "stage` among the dispatch options, closed by `# "` under the
///   top-level `permissions:`, and a job with none of its own and no
///   `needs:` was admitted by the guard scan";
/// - `line_end` reading a value after a quoted key only, not after a flow
///   collection written as a key: fails, "(d) a nested value behind a
///   flow-mapping key, `{k: v}: "open`, over `images`'s `needs:` was
///   admitted by the guard scan".
///
/// Round 51's eighteen mutations and round 50's eight, re-run on this file
/// the same way: each fails this test, with the text quoted for it above,
/// except four whose text moved. `keys_at`'s open-quote refusal never
/// firing, and `left_open` reading only values that start with a quote,
/// now fail "was refused, but not for the reason it carries", the refusal
/// being `quote_left_open`'s ".github/workflows/deploy.yml line 543" or
/// "line 544": those shapes are caught twice, and the reason says which
/// check did. The any-scope-at-`write` mutation is the code now, and its
/// property is re-run as the write read as read-only, above. `job_keys`
/// skipping a shallower line fails "(d) a flow `env:` on `images` left open
/// over its `needs:` and closed by a `}` at three spaces was admitted by
/// the guard scan".
#[test]
fn every_shape_that_evaded_the_guard_scan_is_refused_and_the_plain_forms_are_admitted() {
    let files = guarded_files_with_patch();
    let applied = files[0].1.as_str();
    // The premise every case starts from: the applied file itself passes —
    // round 52's review case `o7`, and since round 52 the proof that the
    // `run: |` bodies holding unbalanced quotes are skipped as block scalars
    // by `quote_left_open` rather than refused.
    assert_every_signing_job_waits_for_the_guard(applied);
    let edit = |shape: &str, anchor: &str, replacement: &str| -> String {
        assert_eq!(
            applied.matches(anchor).count(),
            1,
            "premise: the anchor for {shape} occurs exactly once in the applied deploy.yml: \
             {anchor:?}"
        );
        applied.replacen(anchor, replacement, 1)
    };
    let images_needs = |line: &str| format!("{IMAGES_NEEDS}{line}");
    let refused: Vec<(&str, &str, String, &str)> = vec![
        (
            "(a) a folded `if: >-` on `images` with `always()` on the next line",
            IMAGES_NEEDS,
            images_needs("    if: >-\n      always()\n"),
            "`images` runs on a job-level `if:` reading `always()`",
        ),
        (
            "(a) a literal `if: |` on `deploy` holding `${{ !cancelled() }}`",
            DEPLOY_NEEDS,
            format!("{DEPLOY_NEEDS}    if: |\n      ${{{{ !cancelled() }}}}\n"),
            "`deploy` runs on a job-level `if:` reading `${{ !cancelled() }}`",
        ),
        (
            "(a) a plain `if:` on `simulation-gate` continued onto a second line",
            SIMULATION_HEAD,
            format!("{SIMULATION_HEAD}    if: success() ||\n      failure()\n"),
            "`simulation-gate` runs on a job-level `if:` reading `success() || failure()`",
        ),
        (
            "(a) `if: ${{ cancelled() || true }}` on `paper-gate`, naming no opener",
            PAPER_HEAD,
            format!("{PAPER_HEAD}    if: ${{{{ cancelled() || true }}}}\n"),
            "`paper-gate` carries a job-level `if: ${{ cancelled() || true }}`, which is not \
             only `needs.<job>.result == 'success'` terms",
        ),
        (
            "(a) a job-level `if: false` on `gate` written after its steps",
            BEFORE_SIMULATION,
            format!("\n    if: false\n{BEFORE_SIMULATION}"),
            "the gate job carries a job-level `if:` (false), so the guard can be skipped",
        ),
        (
            "(a) a job-level `if: always()` on `simulation-gate` written after its steps",
            BEFORE_PAPER,
            format!("\n    if: always()\n{BEFORE_PAPER}"),
            "`simulation-gate` runs on `if: always()`",
        ),
        (
            "(b) `continue-on-error:` on `paper-gate` as an expression with no literal `true`",
            PAPER_HEAD,
            format!(
                "{PAPER_HEAD}    continue-on-error: ${{{{ github.event_name == 'workflow_dispatch' }}}}\n"
            ),
            "`paper-gate` carries `continue-on-error: ${{ github.event_name == \
             'workflow_dispatch' }}`, which is not the literal `false`",
        ),
        (
            "(b) a folded `continue-on-error: >-` on `images` over `true`",
            IMAGES_NEEDS,
            images_needs("    continue-on-error: >-\n      true\n"),
            "`images` carries `continue-on-error: true`, which is not the literal `false`",
        ),
        (
            "(c) a job calling a reusable workflow with no `needs:`",
            BEFORE_DEPLOY,
            format!("\n  publish:\n    uses: ./.github/workflows/image.yml\n{BEFORE_DEPLOY}"),
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a job carrying `secrets: inherit` with no `needs:`",
            BEFORE_DEPLOY,
            format!(
                "\n  publish:\n    runs-on: ubuntu-latest\n    secrets: inherit\n    steps:\n      \
                 - run: echo publish\n{BEFORE_DEPLOY}"
            ),
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a job granted `permissions: write-all` with no `needs:`",
            BEFORE_DEPLOY,
            format!(
                "\n  publish:\n    runs-on: ubuntu-latest\n    permissions: write-all\n    \
                 steps:\n      - run: echo publish\n{BEFORE_DEPLOY}"
            ),
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a reusable-workflow call written as a one-line flow mapping",
            BEFORE_DEPLOY,
            format!(
                "\n  publish: {{uses: ./.github/workflows/image.yml, secrets: inherit}}\n\
                 {BEFORE_DEPLOY}"
            ),
            // Round 50 expected "`images` has `publish: {...}` shallower than
            // its keys": the line was folded into `images`. Since round 52
            // `workflow_jobs` refuses it where it reads it, as it must when
            // no job comes before it to fold it into.
            "`jobs:` has `publish: {uses: ./.github/workflows/image.yml, secrets: inherit}` at \
             its job indent, which opens no job this scan can read",
        ),
        (
            "(d) a comment line between `images`'s `needs:` and its list",
            IMAGES_NEEDS,
            "    needs:\n      # the gate and both acceptance jobs\n      - gate\n      \
             - simulation-gate\n      - paper-gate\n"
                .to_string(),
            "`images`'s `needs:` is in a form this scan cannot read (`# the gate and both \
             acceptance jobs` before its first item)",
        ),
        (
            "(d) a comment line at the key indent between `needs:` and its list",
            IMAGES_NEEDS,
            "    needs:\n    # the gate\n      - gate\n      - simulation-gate\n      \
             - paper-gate\n"
                .to_string(),
            "`images`'s `needs:` is in a form this scan cannot read (`# the gate` before its \
             first item)",
        ),
        (
            "(d) `needs: [] # images, gate` on `deploy`, which YAML reads as needing nothing",
            DEPLOY_NEEDS,
            "    needs: [] # images, gate\n".to_string(),
            "`deploy`'s `needs:` is in a form this scan cannot read (`[] # images, gate`)",
        ),
        (
            "(d) a bracketed `needs:` continued onto a second line",
            IMAGES_NEEDS,
            "    needs: [gate,\n      simulation-gate, paper-gate]\n".to_string(),
            "`images`'s `needs:` is in a form this scan cannot read (`[gate,`)",
        ),
    ];
    for (shape, anchor, replacement, reason) in &refused {
        let mutated = edit(shape, anchor, replacement);
        let outcome =
            std::panic::catch_unwind(|| assert_every_signing_job_waits_for_the_guard(&mutated));
        let message = match outcome {
            Ok(()) => panic!("{shape} was admitted by the guard scan:\n{replacement}"),
            Err(payload) => panic_message(&*payload),
        };
        assert!(
            message.contains(reason),
            "{shape} was refused, but not for the reason it carries: expected `{reason}` \
             in:\n{message}"
        );
    }
    let admitted: Vec<(&str, &str, String)> = vec![
        (
            "the listed `needs:` form on `images`",
            IMAGES_NEEDS,
            "    needs:\n      - gate\n      - simulation-gate\n      - paper-gate\n".to_string(),
        ),
        (
            "a one-line `needs:` followed by a comment line",
            SIMULATION_HEAD,
            format!("{SIMULATION_HEAD}    # waits for the guard\n"),
        ),
        (
            "`if:` naming only `needs.<job>.result == 'success'` terms on `images`",
            IMAGES_NEEDS,
            images_needs(
                "    if: ${{ needs.gate.result == 'success' && needs.paper-gate.result == \
                 'success' }}\n",
            ),
        ),
        (
            "the same condition folded with `if: >-`",
            IMAGES_NEEDS,
            images_needs(
                "    if: >-\n      needs.gate.result == 'success' &&\n      \
                 needs.paper-gate.result == 'success'\n",
            ),
        ),
        (
            "`continue-on-error: false` on `paper-gate`",
            PAPER_HEAD,
            format!("{PAPER_HEAD}    continue-on-error: false\n"),
        ),
        (
            "a reusable-workflow call that needs `images`",
            BEFORE_DEPLOY,
            format!(
                "\n  publish:\n    needs: images\n    uses: ./.github/workflows/image.yml\n    \
                 secrets: inherit\n{BEFORE_DEPLOY}"
            ),
        ),
    ];
    for (shape, anchor, replacement) in &admitted {
        let mutated = edit(shape, anchor, replacement);
        if let Err(payload) =
            std::panic::catch_unwind(|| assert_every_signing_job_waits_for_the_guard(&mutated))
        {
            panic!(
                "{shape} was refused, and it must be admitted:\n{}",
                panic_message(&*payload)
            );
        }
    }

    // Round 51. Each line break is refused for the character written into
    // the shape, at the line and byte it was written: the applied file holds
    // none, so a refusal naming another position would be a premise broken
    // rather than this shape refused.
    let breaks: Vec<(&str, &str, String, char, &str)> =
        vec![
        (
            "(a) a carriage return before an `if: ${{ always() }}` on `images`",
            IMAGES_NAME,
            format!("{}\r    if: ${{{{ always() }}}}\n", IMAGES_NAME.trim_end()),
            '\r',
            "a carriage return",
        ),
        (
            "(a) a carriage return before an `if: always()` on `simulation-gate`",
            SIMULATION_HEAD,
            "    name: simulation engine and twin acceptance\r    if: always()\n    needs: gate\n"
                .to_string(),
            '\r',
            "a carriage return",
        ),
        (
            "(a) a carriage return before an `if: false` on `gate`",
            "    name: the test suite passed\n",
            "    name: the test suite passed\r    if: false\n".to_string(),
            '\r',
            "a carriage return",
        ),
        (
            "(b) a carriage return before `continue-on-error: true` on `paper-gate`",
            PAPER_HEAD,
            "    name: paper-trading boundary acceptance\r    continue-on-error: true\n    \
             needs: gate\n"
                .to_string(),
            '\r',
            "a carriage return",
        ),
        (
            "(c) a carriage return before a reusable-workflow `uses:` on a job with no `needs:`",
            BEFORE_DEPLOY,
            format!(
                "\n  publish:\n    name: publish\r    uses: ./.github/workflows/image.yml\n\
                 {BEFORE_DEPLOY}"
            ),
            '\r',
            "a carriage return",
        ),
        (
            "(a) U+0085 before an `if:` on `images`",
            IMAGES_NAME,
            format!("{}\u{85}    if: ${{{{ always() }}}}\n", IMAGES_NAME.trim_end()),
            '\u{85}',
            "a next-line character (U+0085)",
        ),
        (
            "(a) U+2028 before an `if:` on `images`",
            IMAGES_NAME,
            format!("{}\u{2028}    if: ${{{{ always() }}}}\n", IMAGES_NAME.trim_end()),
            '\u{2028}',
            "a line separator (U+2028)",
        ),
        (
            "(a) U+2029 before an `if:` on `images`",
            IMAGES_NAME,
            format!("{}\u{2029}    if: ${{{{ always() }}}}\n", IMAGES_NAME.trim_end()),
            '\u{2029}',
            "a paragraph separator (U+2029)",
        ),
        (
            "a vertical tab in `images`'s name",
            IMAGES_NAME,
            "    name: build and push\u{b}${{ matrix.binary }}\n".to_string(),
            '\u{b}',
            "a control character (U+000B)",
        ),
    ];
    for (shape, anchor, replacement, character, what) in &breaks {
        let mutated = edit(shape, anchor, replacement);
        let at = applied.find(anchor).unwrap_or_default()
            + replacement.find(*character).unwrap_or_else(|| {
                panic!("premise: the replacement for {shape} holds the character it names")
            });
        let line = mutated[..at].matches('\n').count() + 1;
        let reason = format!("{what} at line {line}, byte {at}");
        let message = refusal(&mutated)
            .unwrap_or_else(|| panic!("{shape} was admitted by the guard scan:\n{replacement}"));
        assert!(
            message.contains(&reason),
            "{shape} was refused, but not for the reason it carries: expected `{reason}` \
             in:\n{message}"
        );
    }

    // Round 51: a quoted scalar left open, and `permissions:` in forms round
    // 50 read as granting nothing. Each written into the applied file, one
    // or two edits at a time, and refused for its own reason.
    let edits = |shape: &str, changes: &Edits| -> String {
        let mut text = applied.to_string();
        for (anchor, replacement) in changes {
            assert_eq!(
                text.matches(anchor).count(),
                1,
                "premise: the anchor for {shape} occurs exactly once: {anchor:?}"
            );
            text = text.replacen(anchor, replacement, 1);
        }
        text
    };
    let open_over_needs = |name_line: &str, close: &str| {
        vec![(
            IMAGES_HEAD,
            format!(
                "{name_line}\n    needs: [gate, simulation-gate, paper-gate]\n    x-close: {close}\n"
            ),
        )]
    };
    let swallowed: Vec<(&str, Edits, &str)> = vec![
        (
            "(d) a double-quoted `name:` on `images` left open over its `needs:`",
            open_over_needs("    name: \"build and push ${{ matrix.binary }}", "\""),
            "`images`'s `name:` opens a double-quoted scalar that does not close on its own \
             line (`\"build and push ${{ matrix.binary }}`)",
        ),
        (
            "(d) a single-quoted `name:` on `images` left open over its `needs:`",
            open_over_needs("    name: 'build and push ${{ matrix.binary }}", "'"),
            "`images`'s `name:` opens a single-quoted scalar that does not close on its own \
             line (`'build and push ${{ matrix.binary }}`)",
        ),
        (
            "(d) a double-quoted `name:` after a `!!str` tag, left open over `needs:`",
            open_over_needs("    name: !!str \"build and push", "y\""),
            "`images`'s `name:` opens a double-quoted scalar that does not close on its own \
             line (`!!str \"build and push`)",
        ),
        (
            "(d) a double-quoted `name:` ending in an escaped quote, left open over `needs:`",
            open_over_needs("    name: \"build and push \\\"", "y\""),
            "`images`'s `name:` opens a double-quoted scalar that does not close on its own \
             line (`\"build and push \\\"`)",
        ),
        (
            "(d) a single-quoted `name:` ending in a doubled quote, left open over `needs:`",
            open_over_needs("    name: 'build and push ''", "y'"),
            "`images`'s `name:` opens a single-quoted scalar that does not close on its own \
             line (`'build and push ''`)",
        ),
        (
            "(d) a double-quoted scalar inside a flow `env:` on `images`, left open over `needs:`",
            vec![(
                IMAGES_HEAD,
                format!(
                    "{IMAGES_NAME}    env: {{A: \"x\n    needs: [gate, simulation-gate, \
                     paper-gate]\n    x-close: y\"}}\n"
                ),
            )],
            "`images`'s `env:` opens a double-quoted scalar that does not close on its own line \
             (`{A: \"x`)",
        ),
        (
            "(c) `permissions: \"write-all\"` on a job with no `needs:`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions: \"write-all\"\n"),
            )],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) `permissions: >-` over `write-all` on a job with no `needs:`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions: >-\n      write-all\n"),
            )],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a quoted key `\"id-token\": write` on a job with no `needs:`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions:\n      \"id-token\": write\n"),
            )],
            "`publish`'s `permissions:` names `\"id-token\": write`, which is not a plain",
        ),
        (
            "(c) a quoted value `id-token: 'write'` on a job with no `needs:`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions:\n      id-token: 'write'\n"),
            )],
            "`publish`'s `permissions:` names `id-token: 'write'`, which is not a plain",
        ),
        (
            "(c) a flow mapping `{\"id-token\": write}` on a job with no `needs:`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions: {\"id-token\": write}\n"),
            )],
            "`publish`'s `permissions:` is in a form this scan cannot read \
             (`{\"id-token\": write}`",
        ),
        (
            "(c) a `permissions:` naming no scope on a job with no `needs:`",
            vec![(BEFORE_DEPLOY, publish_job("    permissions:\n"))],
            "`publish`'s `permissions:` names no scope",
        ),
        // Round 51 refused this scope on `images`, which waits for `gate`,
        // as "names `contents: write`, which is not a plain ... entry". Round
        // 52 reads it as a write, which makes its job privileged, so the same
        // grant is refused on a job that can start without `gate`, and
        // admitted on `images` below.
        (
            "(c) `contents: write` on a job with no `needs:`, a scope at write other than \
             `id-token`",
            vec![(
                BEFORE_DEPLOY,
                publish_job("    permissions:\n      contents: write\n"),
            )],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) `permissions: \"write-all\"` on `images`, which does wait for `gate`",
            vec![(
                IMAGES_PERMISSIONS,
                "    permissions: \"write-all\"\n".to_string(),
            )],
            "`images` grants `write-all` (written `\"write-all\"`)",
        ),
        (
            "(c) `permissions: >-` over `write-all` on `deploy`, which does wait for `gate`",
            vec![(
                "    permissions:\n      # Read-only. This job no longer commits anything: \
                 Kargo's promotion\n      # commit is the record.\n      contents: read\n      \
                 id-token: write\n",
                "    permissions: >-\n      write-all\n".to_string(),
            )],
            "`deploy` grants `write-all` (written `>-`)",
        ),
        (
            "(c) a top-level `permissions: write-all` over jobs that all name their own",
            vec![(TOP_PERMISSIONS, "\npermissions: write-all\n".to_string())],
            "the top level grants `write-all` (written `write-all`)",
        ),
        (
            "(c) a top-level `permissions: write-all` and a job with none of its own and no \
             `needs:`",
            vec![
                (TOP_PERMISSIONS, "\npermissions: write-all\n".to_string()),
                (BEFORE_DEPLOY, publish_job("")),
            ],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a top-level `id-token: write` and a job with none of its own and no `needs:`",
            vec![
                (
                    TOP_PERMISSIONS,
                    "\npermissions:\n  contents: read\n  id-token: write\n".to_string(),
                ),
                (BEFORE_DEPLOY, publish_job("")),
            ],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) no top-level `permissions:` and a job with none of its own and no `needs:`",
            vec![
                (TOP_PERMISSIONS, "\n".to_string()),
                (BEFORE_DEPLOY, publish_job("")),
            ],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a top-level `id-token: write` and a `gate` with no `permissions:` of its own",
            vec![
                (
                    TOP_PERMISSIONS,
                    "\npermissions:\n  contents: read\n  id-token: write\n".to_string(),
                ),
                (GATE_PERMISSIONS, String::new()),
            ],
            "the gate job's token is not read-only: it carries the top level's `permissions:`, \
             having none of its own, reading `id-token: write`",
        ),
        (
            "(c) no top-level `permissions:` and a `gate` with none of its own",
            vec![
                (TOP_PERMISSIONS, "\n".to_string()),
                (GATE_PERMISSIONS, String::new()),
            ],
            "the gate job's token is not read-only: it carries the top level's `permissions:`, \
             having none of its own, reading nothing",
        ),
    ];
    for (shape, changes, reason) in &swallowed {
        let mutated = edits(shape, changes);
        let message = refusal(&mutated)
            .unwrap_or_else(|| panic!("{shape} was admitted by the guard scan:\n{changes:?}"));
        assert!(
            message.contains(reason),
            "{shape} was refused, but not for the reason it carries: expected `{reason}` \
             in:\n{message}"
        );
    }

    // And the plain forms round 51's guards must still admit, so a guard
    // that refused every quote or every `permissions:` fails here.
    let plain: Vec<(&str, Edits)> = vec![
        (
            "a double-quoted `name:` on `images` closed on its line, holding escaped quotes, \
             with its other keys after it",
            vec![(
                IMAGES_NAME,
                "    name: \"build and push \\\"${{ matrix.binary }}\\\"\"\n".to_string(),
            )],
        ),
        (
            "a single-quoted `name:` on `simulation-gate` closed on its line, holding doubled \
             quotes, with `needs:` after it",
            vec![(
                SIMULATION_HEAD,
                "    name: 'simulation engine ''and'' twin acceptance'\n    needs: gate\n"
                    .to_string(),
            )],
        ),
        (
            "a flow `env:` on `images` whose quoted values close on its line",
            vec![(
                IMAGES_NEEDS,
                format!("{IMAGES_NEEDS}    env: {{A: \"x, y\", B: 'it''s'}}\n"),
            )],
        ),
        (
            "the plain top-level `permissions:` block `contents: read` and a job with none of \
             its own and no `needs:`",
            vec![
                (TOP_PERMISSIONS, TOP_PERMISSIONS.to_string()),
                (BEFORE_DEPLOY, publish_job("")),
            ],
        ),
        (
            "a top-level block with a comment and a `none` scope, and a job with none of its \
             own and no `needs:`",
            vec![
                (
                    TOP_PERMISSIONS,
                    "\npermissions:\n  # read only\n  contents: read\n  actions: none\n"
                        .to_string(),
                ),
                (BEFORE_DEPLOY, publish_job("")),
            ],
        ),
        (
            "a top-level `permissions: read-all` and a job with none of its own and no `needs:`",
            vec![
                (TOP_PERMISSIONS, "\npermissions: read-all\n".to_string()),
                (BEFORE_DEPLOY, publish_job("")),
            ],
        ),
        (
            "`permissions: read-all` on a job with no `needs:`",
            vec![(BEFORE_DEPLOY, publish_job("    permissions: read-all\n"))],
        ),
        (
            "`permissions: {}` on a job with no `needs:`",
            vec![(BEFORE_DEPLOY, publish_job("    permissions: {}\n"))],
        ),
        // Round 52: the documented scopes at `write`, and a comment after an
        // entry, on jobs that wait for `gate`.
        (
            "`attestations: write` on `images`, which waits for `gate`",
            vec![(
                IMAGES_PERMISSIONS,
                format!("{IMAGES_PERMISSIONS}      attestations: write\n"),
            )],
        ),
        (
            "`id-token: write # the OIDC token` on `images`, a comment after the entry",
            vec![(
                IMAGES_PERMISSIONS,
                "    permissions:\n      contents: read\n      id-token: write # the OIDC token\n"
                    .to_string(),
            )],
        ),
        (
            "`permissions: # ...` over `images`'s block mapping, a comment after the key",
            vec![(
                IMAGES_PERMISSIONS,
                IMAGES_PERMISSIONS.replacen(
                    "    permissions:\n",
                    "    permissions: # least privilege, scope by scope\n",
                    1,
                ),
            )],
        ),
        (
            "`contents: write` beside `id-token: write` on `images`, which round 51 refused",
            vec![(
                IMAGES_PERMISSIONS,
                "    permissions:\n      contents: write\n      id-token: write\n".to_string(),
            )],
        ),
        // Round 52: a job key with a comment after it opens its job, first
        // under `jobs:` or not, so the rule that refuses every other
        // two-space line is not a rule that refuses comments.
        (
            "`gate: # ...`, the first job's key with a comment after it",
            vec![(
                "\n  gate:\n",
                "\n  gate: # the default-branch guard runs here\n".to_string(),
            )],
        ),
        (
            "`images: # ...`, a later job's key with a comment after it",
            vec![(
                "\n  images:\n",
                "\n  images: # build, scan, sign and push each binary\n".to_string(),
            )],
        ),
        // Round 52: a block scalar's header may carry a comment, and its
        // body is still skipped; this one holds `' "$catalogue")"`, which
        // leaves a quote open by a line-by-line reading.
        (
            "`run: | # ...` over the catalogue script, a block scalar header with a comment",
            vec![(
                "        id: catalogue\n        run: |\n",
                "        id: catalogue\n        run: | # the catalogue's workloads\n".to_string(),
            )],
        ),
    ];
    for (shape, changes) in &plain {
        let mutated = edits(shape, changes);
        if let Some(message) = refusal(&mutated) {
            panic!("{shape} was refused, and it must be admitted:\n{message}");
        }
    }

    // Round 52: a quoted scalar opened on a line below its key, refused on
    // the line that opens it, by number. The first four are the shapes
    // round 51's own review (`n1`-`n4`) found PyYAML and libyaml reading as
    // the job, or the top level, losing a key this scan read; the quoted key
    // and the flow continuation after them are read the same way by both.
    // The last, a flow mapping as a key, both refuse to construct, so it is
    // here for the fail-closed side of reading such a key as a key.
    let opened: Vec<(&str, Edits, &str, &str)> = vec![
        (
            "(d) a nested `env:` value on `images` opened below its key, over its `needs:`, \
             closed by `x-close: y\"`",
            vec![(
                IMAGES_HEAD,
                format!("{IMAGES_NAME}    env:\n      A: \"open\n{IMAGES_NEEDS}    x-close: y\"\n"),
            )],
            "      A: \"open",
            "a double-quoted scalar",
        ),
        (
            "(d) the same closed by a comment line `# \"`, which this scan skipped as a comment",
            vec![(
                IMAGES_HEAD,
                format!("{IMAGES_NAME}    env:\n      A: \"open\n{IMAGES_NEEDS}    # \"\n"),
            )],
            "      A: \"open",
            "a double-quoted scalar",
        ),
        (
            "(c) `- \"stage` among the dispatch options, closed by `# \"` under the top-level \
             `permissions:`, and a job with none of its own and no `needs:`",
            vec![
                ("          - stage\n", "          - \"stage\n".to_string()),
                (
                    TOP_PERMISSIONS,
                    "\npermissions:\n  contents: read\n  # \"\n".to_string(),
                ),
                (BEFORE_DEPLOY, publish_job("")),
            ],
            "          - \"stage",
            "a double-quoted scalar",
        ),
        (
            "(d) a single-quoted nested `env:` value on `deploy` opened below its key, over its \
             `needs:`",
            vec![(
                "    name: record what was pushed (${{ inputs.environment || 'dev' }})\n    \
                 needs: images\n",
                "    name: record what was pushed (${{ inputs.environment || 'dev' }})\n    \
                 env:\n      A: 'open\n    needs: images\n    # '\n"
                    .to_string(),
            )],
            "      A: 'open",
            "a single-quoted scalar",
        ),
        (
            "(d) a nested value behind a quoted key, `\"A\": \"open`, over `images`'s `needs:`",
            vec![(
                IMAGES_HEAD,
                format!(
                    "{IMAGES_NAME}    env:\n      \"A\": \"open\n{IMAGES_NEEDS}    x-close: y\"\n"
                ),
            )],
            "      \"A\": \"open",
            "a double-quoted scalar",
        ),
        (
            "(d) a quote opened on a later line of a flow `env:` its key's line left open, over \
             `images`'s `needs:`",
            vec![(
                IMAGES_HEAD,
                format!(
                    "{IMAGES_NAME}    env: {{A: x,\n      B: \"y\", C: \"open\n{IMAGES_NEEDS}    \
                     x-close: y\"}}\n"
                ),
            )],
            "      B: \"y\", C: \"open",
            "a double-quoted scalar",
        ),
        (
            "(d) a nested value behind a flow-mapping key, `{k: v}: \"open`, over `images`'s \
             `needs:`",
            vec![(
                IMAGES_HEAD,
                format!(
                    "{IMAGES_NAME}    env:\n      {{k: v}}: \"open\n{IMAGES_NEEDS}    x-close: y\"\n"
                ),
            )],
            "      {k: v}: \"open",
            "a double-quoted scalar",
        ),
    ];
    for (shape, changes, opening, kind) in &opened {
        let mutated = edits(shape, changes);
        let needle = format!("\n{opening}\n");
        assert_eq!(
            mutated.matches(&needle).count(),
            1,
            "premise: {shape} opens its quote on one line: {opening:?}"
        );
        let at = mutated.find(&needle).unwrap_or_default() + 1;
        let line = mutated[..at].matches('\n').count() + 1;
        let reason = format!(
            "{DEPLOY} line {line}, `{}`, opens {kind} that does not close on that line",
            opening.trim()
        );
        let message = refusal(&mutated)
            .unwrap_or_else(|| panic!("{shape} was admitted by the guard scan:\n{changes:?}"));
        assert!(
            message.contains(&reason),
            "{shape} was refused, but not for the reason it carries: expected `{reason}` \
             in:\n{message}"
        );
    }

    // Round 52: a job this scan did not read because it came first under
    // `jobs:` (the review's `n5`-`n7` and `n9`, with `n8` as the control), a
    // line it would have discarded, a job named twice, a listed `needs:` item
    // out of line with the one above it (`o1`), the review's fail-closed
    // probes (`o2`, `o3`, `o6`), and `permissions:` entries the widened
    // reading must still refuse.
    let signing_job = "    runs-on: ubuntu-latest\n    permissions:\n      contents: read\n      \
                       id-token: write\n    steps:\n      - uses: google-github-actions/auth@v2\n";
    let unread: Vec<(&str, Edits, &str)> = vec![
        (
            "(c) a reusable-workflow call written as a one-line flow mapping, first under `jobs:`",
            vec![(
                "\njobs:\n",
                "\njobs:\n  publish: {uses: ./.github/workflows/image.yml, secrets: inherit}\n"
                    .to_string(),
            )],
            "`jobs:` has `publish: {uses: ./.github/workflows/image.yml, secrets: inherit}` at \
             its job indent, which opens no job this scan can read",
        ),
        (
            "(c) a reusable-workflow call keyed with a comment after it, first under `jobs:`, \
             with no `needs:`",
            vec![(
                "\njobs:\n",
                "\njobs:\n  publish: # the shared image workflow\n    uses: \
                 ./.github/workflows/image.yml\n    secrets: inherit\n"
                    .to_string(),
            )],
            "`publish` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a signing job keyed with a comment after it, first under `jobs:`, with no \
             `needs:`",
            vec![(
                "\njobs:\n",
                format!(
                    "\njobs:\n  attest: # attests the pushed digests\n{signing_job}        with:\n          \
                     workload_identity_provider: x\n      - run: gcloud container binauthz \
                     attestations sign-and-create --artifact-url=x\n"
                ),
            )],
            "`attest` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) the same keyed job placed before `deploy` rather than first",
            vec![(
                BEFORE_DEPLOY,
                format!("\n  attest: # attests the pushed digests\n{signing_job}{BEFORE_DEPLOY}"),
            )],
            "`attest` signs, attests or authenticates and can start without `gate`",
        ),
        (
            "(c) a reusable-workflow call written as a complex key, first under `jobs:`",
            vec![(
                "\njobs:\n",
                "\njobs:\n  ? publish\n  : {uses: ./.github/workflows/image.yml, secrets: \
                 inherit}\n"
                    .to_string(),
            )],
            "`jobs:` has `? publish` at its job indent, which opens no job this scan can read",
        ),
        (
            "(c) a job written at four spaces between `jobs:` and the first job",
            vec![(
                "\njobs:\n",
                "\njobs:\n    attest:\n      uses: ./.github/workflows/image.yml\n".to_string(),
            )],
            "`jobs:` has `attest:` before its first job, which this scan cannot place in any job",
        ),
        (
            "(d) a flow `env:` on `images` left open over its `needs:` and closed by a `}` at \
             three spaces",
            vec![(
                IMAGES_HEAD,
                format!("{IMAGES_NAME}    env: {{A: x,\n{IMAGES_NEEDS}   }}\n"),
            )],
            "`images` has `}` shallower than its keys",
        ),
        (
            "(d) the same flow `env:` closed by a `}` deeper than the key, below `needs:`",
            vec![(
                IMAGES_HEAD,
                format!("{IMAGES_NAME}    env: {{A: x,\n{IMAGES_NEEDS}      }}\n"),
            )],
            "`images`'s `needs:` is in a form this scan cannot read (`[gate, simulation-gate, \
             paper-gate]` continued by `}`)",
        ),
        (
            "(a) a byte-order mark before an `if:` on `images`",
            vec![(
                IMAGES_NEEDS,
                format!("{IMAGES_NEEDS}\u{feff}   if: always()\n"),
            )],
            "`images` has `\u{feff}   if: always()` shallower than its keys",
        ),
        (
            "(a) a tab after the colon of an `if:` on `images`",
            vec![(IMAGES_NEEDS, format!("{IMAGES_NEEDS}    if:\talways()\n"))],
            "`images` has `if:\talways()` at its key indent, which this scan cannot read as a key",
        ),
        (
            "(c) `contents: write` on `gate`",
            vec![(
                GATE_PERMISSIONS,
                "    permissions:\n      contents: write\n".to_string(),
            )],
            "the gate job's token is not read-only: it carries its own `permissions:`, reading \
             `contents: write`",
        ),
        (
            "(c) a scope GitHub does not document, `id-tokens: write`, on `images`",
            vec![(
                IMAGES_PERMISSIONS,
                format!("{IMAGES_PERMISSIONS}      id-tokens: write\n"),
            )],
            "`images`'s `permissions:` names `id-tokens: write`, whose scope `id-tokens` is not \
             one GitHub documents",
        ),
        (
            "(c) a second `images:` job, signing and with no `needs:`, written before the one \
             that waits for `gate`",
            vec![(
                "\n  images:\n",
                format!("\n  images:\n{signing_job}\n  images:\n"),
            )],
            "`jobs:` declares `images:` twice",
        ),
        (
            "(d) a listed `needs:` on `images` with an item written deeper than the one above it",
            vec![(
                IMAGES_NEEDS,
                "    needs:\n      - paper-gate\n        - gate\n      - simulation-gate\n"
                    .to_string(),
            )],
            "`images`'s `needs:` is in a form this scan cannot read (`- gate` at 8 spaces where \
             its first item is at 6, so YAML does not read it as another item of that list)",
        ),
        (
            "(c) `id-token: write#the-oidc-token`, a comment with no space before it, on `images`",
            vec![(
                IMAGES_PERMISSIONS,
                "    permissions:\n      contents: read\n      id-token: write#the-oidc-token\n"
                    .to_string(),
            )],
            "`images`'s `permissions:` names `id-token: write#the-oidc-token`, which is not a \
             plain",
        ),
    ];
    for (shape, changes, reason) in &unread {
        let mutated = edits(shape, changes);
        let message = refusal(&mutated)
            .unwrap_or_else(|| panic!("{shape} was admitted by the guard scan:\n{changes:?}"));
        assert!(
            message.contains(reason),
            "{shape} was refused, but not for the reason it carries: expected `{reason}` \
             in:\n{message}"
        );
    }
}

// ---- R12-CICD-10117: the exceptions list cannot be widened by its spelling --
//
// The four-line list is what makes the portal comparison a check, and the
// tests above hold its committed text. These hold the script's reading of it:
// a list whose lines are spelled so that a person reading the diff sees four
// paths and the script excuses something else, or nothing. The failure it
// prevents is a widened exception that looks like the committed one: two
// paths on one line, a `..` that names a different file than the line shows,
// a symlink standing for a secret, a directory that excuses a subtree.

/// `compare`, over an exceptions list written for the case rather than the
/// committed one.
fn compare_with_list(
    name: &str,
    list: &str,
    first: &std::path::Path,
    second: &std::path::Path,
) -> (i32, String) {
    let root = qip_acceptance::repository_root();
    let list_file = scratch_dir(&format!("list-{name}")).join("exceptions.txt");
    std::fs::write(&list_file, list)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", list_file.display()));
    let output = Command::new("bash")
        .arg(root.join(COMPARE_SCRIPT))
        .arg(&list_file)
        .arg(first)
        .arg(second)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap_or_else(|error| panic!("cannot run bash: {error}"));
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The committed list with `change` applied to its text.
fn committed_list_with(change: impl Fn(&str) -> String) -> String {
    change(&read(PORTAL_EXCEPTIONS))
}

/// Mutations, each fired on the script: delete the `*//*` / `*/../*` case arm
/// (the alias and trailing-slash cases fail); delete the duplicate check;
/// delete the `-L` test from the listed-exception loop (the symlink case
/// fails); delete the `[ ! -f ]` half of it (the directory case fails).
#[test]
fn an_exceptions_list_spelled_as_one_line_an_alias_a_symlink_or_a_directory_is_refused() {
    let (scratch, first, second) = two_builds("spelled");
    // A symlink that stands for a secret, present in both builds, so only the
    // list's spelling is wrong.
    for tree in [&first, &second] {
        // Relative, so it resolves inside the tree: an absolute target would
        // dangle on the host and be refused as "not a file" without the
        // script ever testing for a link.
        std::os::unix::fs::symlink(
            ".next/server/preview-props.json",
            tree.join("app/portal/alias.json"),
        )
        .unwrap_or_else(|error| panic!("cannot link in {}: {error}", tree.display()));
    }
    // Premise: the unmodified list is admitted over these same trees, so each
    // refusal below is the list's doing and not the fixture's.
    let (code, stderr) = compare_with_list(
        "control",
        &committed_list_with(str::to_owned),
        &first,
        &second,
    );
    assert_eq!(
        code, 0,
        "premise: the committed list admits the fixture: {stderr}"
    );
    let secret = PER_BUILD_SECRETS[1];
    let other = PER_BUILD_SECRETS[0];
    let cases: [(&str, String, i32, &str); 8] = [
        (
            "two-paths-on-one-line",
            committed_list_with(|text| {
                text.replace(&format!("{other}\n"), &format!("{other} {secret}\n"))
            }),
            1,
            "is not a file in the first build",
        ),
        (
            "a-comment-after-a-path-on-its-line",
            committed_list_with(|text| {
                text.replace(&format!("{other}\n"), &format!("{other} # why\n"))
            }),
            1,
            "is not a file in the first build",
        ),
        (
            "dot-dot-alias",
            committed_list_with(|text| {
                text.replace(
                    secret,
                    "/app/portal/.next/server/../server/preview-props.json",
                )
            }),
            2,
            "is not a plain path",
        ),
        (
            "double-slash-alias",
            committed_list_with(|text| {
                text.replace(secret, "/app/portal/.next//server/preview-props.json")
            }),
            2,
            "is not a plain path",
        ),
        (
            "trailing-slash",
            committed_list_with(|text| text.replace(secret, &format!("{secret}/"))),
            2,
            "is not a plain path",
        ),
        (
            "relative-path",
            committed_list_with(|text| text.replace(secret, secret.trim_start_matches('/'))),
            2,
            "is not an absolute image path",
        ),
        (
            "listed-twice",
            committed_list_with(|text| format!("{text}{secret}\n")),
            2,
            "is listed twice",
        ),
        (
            "symlink-for-a-secret",
            committed_list_with(|text| format!("{text}/app/portal/alias.json\n")),
            1,
            "listed exception /app/portal/alias.json is not a file in the first build",
        ),
    ];
    for (name, list, want, message) in cases {
        let (code, stderr) = compare_with_list(name, &list, &first, &second);
        assert_eq!(code, want, "{name}: wrong exit; stderr: {stderr}");
        assert!(
            stderr.contains(message),
            "{name}: stderr lacks `{message}`: {stderr}"
        );
    }
    // A directory excuses a subtree only if the script lets a non-file in.
    let (code, stderr) = compare_with_list(
        "directory",
        &committed_list_with(|text| format!("{text}/app/portal/.next/static\n")),
        &first,
        &second,
    );
    assert_eq!(code, 1, "a listed directory was admitted: {stderr}");
    assert!(
        stderr
            .contains("listed exception /app/portal/.next/static is not a file in the first build"),
        "the refusal does not name the listed directory: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

// ---- R12-CICD-10117: the comparison's other refusals, each run -------------
//
// The cases above run the script over differing bytes, a missing file and an
// extra file. These are the three refusals the script has that none of them
// reaches: a difference of mode or type with identical bytes, a symlink whose
// target differs, and a comparison that compared nothing. Each is a branch a
// delete would leave the other tests green.

/// Mutation: delete the `stat -c` comparison (`if [ "$a" != "$b" ]` to
/// `if false`); both cases below are then admitted and this fails.
#[test]
fn two_portal_builds_differing_only_in_mode_or_type_are_refused() {
    use std::os::unix::fs::PermissionsExt;
    // Same bytes, different permission bits.
    let (scratch, first, second) = two_builds("mode");
    let file = second.join("app/portal/server.js");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("cannot chmod {}: {error}", file.display()));
    let (code, stderr) = compare(&first, &second);
    assert_eq!(code, 1, "a mode-only difference was admitted: {stderr}");
    assert!(
        stderr.contains("/app/portal/server.js differs in type or mode"),
        "the refusal does not name the file whose mode differs: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);

    // A regular file in one build, a directory of the same name in the other.
    let (scratch, first, second) = two_builds("type");
    let victim = second.join("app/portal/.next/BUILD_ID");
    std::fs::remove_file(&victim)
        .unwrap_or_else(|error| panic!("cannot remove {}: {error}", victim.display()));
    std::fs::create_dir(&victim)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", victim.display()));
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a file replaced by a directory was admitted: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/.next/BUILD_ID differs in type or mode"),
        "the refusal does not name the path whose type differs: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Targets are relative and exist in both trees, so the refusal cannot be a
/// dangling link read as a missing file.
///
/// Mutation: delete the `readlink` comparison (`if [ "$(readlink ...` to
/// `if false`); this fails.
#[test]
fn a_symlink_pointing_at_a_different_target_in_the_second_build_is_refused() {
    let (scratch, first, second) = two_builds("symlink");
    for (tree, target) in [(&first, "server.js"), (&second, ".next/BUILD_ID")] {
        let link = tree.join("app/portal/current");
        std::os::unix::fs::symlink(target, &link)
            .unwrap_or_else(|error| panic!("cannot link {}: {error}", link.display()));
        assert!(
            tree.join("app/portal").join(target).is_file(),
            "premise: the target {target} exists in the tree it is linked in"
        );
    }
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a link to a different target was admitted: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/current is a symlink to two different targets"),
        "the refusal does not name the link: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Two empty trees agree about everything, which is not a reproducible build
/// but a broken export. (Two trees holding only the excused files are not
/// refused: their shared directories are compared, and the script counts them.)
///
/// Mutation: delete the `compared -eq 0` block (`if [ "$compared" -eq 0 ]` to
/// `if false`); both cases fail.
#[test]
fn two_empty_trees_are_refused_as_compared_nothing() {
    let scratch = scratch_dir("empty");
    let first = scratch.join("first");
    let second = scratch.join("second");
    std::fs::create_dir_all(&first).expect("first");
    std::fs::create_dir_all(&second).expect("second");
    let (code, stderr) = compare_with_list("empty-list", "# nothing excused\n", &first, &second);
    assert_eq!(code, 1, "two empty trees were admitted: {stderr}");
    assert!(
        stderr.contains("the comparison compared nothing"),
        "the refusal does not say nothing was compared: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// A glob in the exceptions list is a path that is not a file, so it is
/// refused and excuses nothing; a CRLF-ended list reads as the same four
/// paths, neither widened nor narrowed.
///
/// Mutation: make the script expand globs (`set +f` with an unquoted test) or
/// stop trimming `[:space:]`; the first or the second case fails.
#[test]
fn an_exceptions_list_with_a_glob_is_refused_and_one_with_crlf_endings_reads_as_the_same_four() {
    let (scratch, first, second) = two_builds("glob-crlf");
    let glob = committed_list_with(|text| format!("{text}/app/portal/.next/server/*.json\n"));
    let (code, stderr) = compare_with_list("glob", &glob, &first, &second);
    assert_eq!(code, 1, "a glob was admitted as an exception: {stderr}");
    assert!(
        stderr.contains("listed exception /app/portal/.next/server/*.json is not a file"),
        "the refusal does not name the glob: {stderr}"
    );
    let crlf = committed_list_with(|text| text.replace('\n', "\r\n"));
    let (code, stderr) = compare_with_list("crlf", &crlf, &first, &second);
    assert_eq!(
        code, 0,
        "a CRLF-ended copy of the committed list was refused, so the list reads differently from \
         the one a reviewer sees: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}
