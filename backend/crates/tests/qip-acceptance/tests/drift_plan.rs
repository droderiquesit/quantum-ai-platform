//! The scheduled drift plan (R12-CICD-8032, R12-GCP-9086).
//!
//! `infra.yml` plans only when a person dispatches it, so nothing compared
//! dev with main between dispatches, and a change made by hand stayed
//! invisible until somebody read it as their own. `drift.yml` plans dev once
//! a day and fails on a non-empty plan. These tests pin what makes it a check
//! and not a second path to change dev: it runs on a schedule, it can only
//! plan, it plans dev and nothing else, no agent starts it, and its verdict
//! step turns Terraform's exit 2 into a failure. The last is driven under
//! bash with `terraform` stubbed, because a test matching the spelling of a
//! `case` arm pins the spelling and not what the arm does.

// The workspace denies `panic_in_result_fn` for production code. In a test
// the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::read;
use std::process::Command;

const DRIFT: &str = ".github/workflows/drift.yml";
const POLICY: &str = "scripts/agent-policy.json";

/// The workflow with its comment lines removed.
fn code() -> String {
    read(DRIFT)
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `run: |` body of the step with this name, dedented to its own margin.
fn run_body(step: &str) -> String {
    let text = read(DRIFT);
    let mut lines = text
        .lines()
        .skip_while(|line| line.trim() != format!("- name: {step}"));
    assert!(lines.next().is_some(), "{DRIFT} has no step named `{step}`");
    let mut lines = lines.skip_while(|line| line.trim() != "run: |");
    let opening = lines
        .next()
        .unwrap_or_else(|| panic!("`{step}` has no `run: |` body"));
    let margin = opening.len() - opening.trim_start().len() + 2;
    lines
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() >= margin)
        .map(|line| line.get(margin..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn drift_is_planned_on_a_schedule_and_on_demand() {
    let code = code();
    let triggers: Vec<&str> = code
        .lines()
        .skip_while(|line| *line != "on:")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '))
        .collect();
    assert!(
        triggers.iter().any(|line| line.trim() == "schedule:"),
        "{DRIFT} has no schedule, so it compares dev with main only when someone remembers to"
    );
    assert!(
        triggers
            .iter()
            .any(|line| line.trim().starts_with("- cron: '")),
        "{DRIFT}'s schedule names no cron"
    );
    // A push or pull_request trigger would plan on every merge, with the
    // infra identity, for code nobody asked to compare.
    for refused in [
        "push:",
        "pull_request:",
        "pull_request_target:",
        "workflow_run:",
    ] {
        assert!(
            !triggers.iter().any(|line| line.trim() == refused),
            "{DRIFT} runs on `{refused}`; a drift check runs on a clock, not on a change"
        );
    }
}

#[test]
fn the_drift_workflow_can_only_plan() {
    let code = code();
    assert!(
        !code.trim().is_empty() && code.contains("terraform -chdir=infrastructure/terraform plan"),
        "premise: the workflow's code is read and holds the plan line"
    );
    // Premise: it does plan, with the exit code that distinguishes drift.
    assert!(
        code.contains("plan -input=false") && code.contains("-detailed-exitcode"),
        "{DRIFT} does not run `terraform plan -detailed-exitcode`; it cannot tell a clean plan \
         from a drifted one"
    );
    assert!(
        code.contains("-lock=false"),
        "{DRIFT} plans with the state lock, so a daily read could hold the lock an apply needs"
    );
    for verb in [
        " apply",
        " destroy",
        " import",
        " state ",
        " taint",
        " untaint",
        "force-unlock",
        " -out",
        "gcloud ",
        "kubectl ",
    ] {
        // Every non-comment line, not only the ones naming terraform: a
        // `gcloud` or `kubectl` write on a line of its own named neither,
        // and the earlier filter let it through (reader 2026-12-11). An
        // `echo` line is exempt and nothing else is: its text is a message
        // to the person reading the run ("apply through infra.yml"), and
        // the subcommand test below reads what each command actually runs.
        assert!(
            !code
                .lines()
                .filter(|line| !line.trim_start().starts_with("echo "))
                .any(|line| line.contains(verb)),
            "{DRIFT} contains `{}`; a drift check reads and changes nothing",
            verb.trim()
        );
    }
    // No self-grant: infra.yml's `add-iam-policy-binding` loop is a write.
    assert!(
        !code.contains("add-iam-policy-binding"),
        "{DRIFT} grants itself a role; a drift check must not change IAM to see IAM"
    );
}

#[test]
fn the_drift_workflow_plans_dev_and_nothing_else() {
    let code = code();
    assert!(
        code.lines().any(|line| line.trim() == "ENVIRONMENT: dev"),
        "{DRIFT} does not fix its environment to the literal `dev`"
    );
    // The environment is never an input, so no dispatch can point it at prod.
    for open in ["inputs.", "workflow_dispatch:\n    inputs"] {
        assert!(
            !code.contains(open),
            "{DRIFT} reads `{open}`; the environment it plans must not be chosen at dispatch"
        );
    }
    assert!(
        !code.contains("prod"),
        "{DRIFT} names prod; prod is never touched from a workflow"
    );
    // It queues behind infra.yml's dev operations rather than racing them.
    assert!(
        code.lines().any(|line| line.trim() == "group: infra-dev")
            && code
                .lines()
                .any(|line| line.trim() == "cancel-in-progress: false"),
        "{DRIFT} does not share infra.yml's dev concurrency group, so it can plan mid-apply"
    );
}

#[test]
fn no_agent_starts_the_drift_workflow() {
    let code = code();
    assert!(
        code.contains("agent-guard.mjs dispatch") && code.contains("--workflow drift.yml"),
        "{DRIFT} does not run the agent guard for itself"
    );
    let policy: serde_json::Value = serde_json::from_str(&read(POLICY)).expect("policy is JSON");
    let refused: Vec<&str> = policy["dispatch_refused_for_agents"]["workflows"]
        .as_array()
        .expect("dispatch_refused_for_agents.workflows is a list")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    // Premise: the list is the one infra.yml relies on.
    assert!(
        refused.contains(&"infra.yml"),
        "premise: {POLICY} no longer lists infra.yml"
    );
    assert!(
        refused.contains(&"drift.yml"),
        "{POLICY} does not list drift.yml, so its guard step admits an agent: the guard refuses \
         only the workflows the list names"
    );
}

/// The verdict step's exit status when `terraform plan` exits `status`.
fn verdict_for(status: i32) -> i32 {
    let body = run_body("plan, and fail on drift");
    let script = format!("terraform() {{ return {status}; }}\nENVIRONMENT=dev\n{body}\n");
    Command::new("bash")
        .arg("-c")
        .arg(&script)
        .output()
        .expect("bash runs")
        .status
        .code()
        .expect("an exit code")
}

#[test]
fn a_non_empty_plan_fails_the_run_and_a_clean_one_passes() {
    // Premise: the body was found and calls terraform at all.
    assert!(
        run_body("plan, and fail on drift").contains("terraform -chdir"),
        "the verdict step does not run terraform"
    );
    assert_eq!(verdict_for(0), 0, "a clean plan failed the drift check");
    assert_ne!(
        verdict_for(2),
        0,
        "terraform's exit 2 (the plan has changes) passed the drift check, so drift alerts nobody"
    );
    assert_ne!(
        verdict_for(1),
        0,
        "a plan that errored passed the drift check, so a check that cannot plan reads as clean"
    );
}

/// Every command a step runs: the text of each one-line `run:` and each
/// logical command of each `run: |` body, comment lines dropped and a
/// backslash-continued line joined to the command it continues.
fn run_commands_from(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut raw = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim_start();
        let after = trimmed
            .strip_prefix("- run:")
            .or_else(|| trimmed.strip_prefix("run:"));
        index += 1;
        let Some(after) = after else {
            continue;
        };
        let after = after.trim();
        if !after.is_empty() && !after.starts_with('|') && !after.starts_with('>') {
            raw.push(after.to_string());
            continue;
        }
        let margin = line.len() - trimmed.len();
        while index < lines.len()
            && (lines[index].trim().is_empty()
                || lines[index].len() - lines[index].trim_start().len() > margin)
        {
            let body = lines[index].trim();
            if !body.is_empty() && !body.starts_with('#') {
                raw.push(body.to_string());
            }
            index += 1;
        }
    }
    logical_commands(&raw)
}

/// `raw` command lines with each backslash continuation joined to the line it
/// continues, so `terraform \` followed by `  -chdir=x console` is read as one
/// command. Without this a verb split over a continuation was read as a
/// `terraform` token with no subcommand after it and was dropped.
fn logical_commands(raw: &[String]) -> Vec<String> {
    let mut logical = Vec::new();
    let mut open = String::new();
    for line in raw {
        let trimmed = line.trim_end();
        if let Some(head) = trimmed.strip_suffix('\\') {
            open.push_str(head.trim_end());
            open.push(' ');
        } else {
            open.push_str(trimmed);
            logical.push(std::mem::take(&mut open).trim().to_string());
        }
    }
    if !open.trim().is_empty() {
        logical.push(open.trim().to_string());
    }
    logical.into_iter().filter(|c| !c.is_empty()).collect()
}

/// The two terraform subcommands a drift check may run. Any other first
/// non-flag word after a logical `terraform` token is refused.
const ALLOWED_TERRAFORM_SUBCOMMANDS: [&str; 2] = ["init", "plan"];

/// The simple commands inside one logical command, split at shell separators.
fn shell_segments(command: &str) -> Vec<&str> {
    command
        .split([';', '|', '&'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect()
}

/// The terraform subcommands a workflow text runs, and the `terraform`
/// invocations whose token has only flags or nothing after it. A token with
/// no subcommand is a finding of its own rather than being dropped: a
/// continuation could otherwise hide the verb that follows it.
fn terraform_subcommands_from(text: &str) -> (Vec<String>, Vec<String>) {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for command in run_commands_from(text) {
        for segment in shell_segments(&command) {
            let words: Vec<&str> = segment.split_whitespace().collect();
            for (at, word) in words.iter().enumerate() {
                if *word != "terraform" {
                    continue;
                }
                match words[at + 1..].iter().find(|word| !word.starts_with('-')) {
                    Some(subcommand) => found.push((*subcommand).to_string()),
                    None => missing.push(segment.to_string()),
                }
            }
        }
    }
    (found, missing)
}

/// The commands that invoke a cloud CLI (`gcloud`, `kubectl`, `gsutil`, `bq`),
/// read from a workflow text after continuations are joined.
fn cloud_cli_commands_from(text: &str) -> Vec<String> {
    run_commands_from(text)
        .into_iter()
        .filter(|command| {
            command
                .split(|c: char| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | '`'))
                .any(|word| matches!(word, "gcloud" | "kubectl" | "gsutil" | "bq"))
        })
        .collect()
}

/// Reader 2026-12-11, R12-GCP-9086: whatever a step runs, the only
/// `terraform` subcommands are `init` and `plan`, and nothing runs `gcloud`
/// or `kubectl`. The verb scan above reads words; this reads each command's
/// own subcommand after backslash continuations are joined, in block and
/// one-line `run:` forms alike, so a write added as a plain line or a
/// one-line step cannot pass as prose, and a `terraform` token with no
/// subcommand is refused rather than silently dropped.
///
/// The scans take the workflow text as a parameter so each refuted shape is a
/// fixture asserted in-test below: a one-line `run: terraform console`,
/// `gcloud run services describe x`, a continuation-split verb, and a
/// `terraform` token with no subcommand. The real workflow's own result is
/// the integration check.
///
/// Mutations, each restored byte-identical, each fired:
/// - stop joining continuations: `a_line_continuation_cannot_hide_a_terraform_write_verb`
///   and `a_terraform_token_with_no_subcommand_is_refused` fail;
/// - drop the refusal of a `terraform` token with no subcommand:
///   `a_terraform_token_with_no_subcommand_is_refused` fails;
/// - admit `console` in the allow-list: `a_one_line_terraform_console_is_refused`
///   and `a_line_continuation_cannot_hide_a_terraform_write_verb` fail;
/// - skip the cloud CLI scan: `a_gcloud_or_kubectl_line_is_refused` fails.
#[test]
fn drift_workflow_has_no_non_plan_terraform_or_cloud_write_step() {
    let text = read(DRIFT);
    let (subcommands, missing) = terraform_subcommands_from(&text);
    assert!(
        subcommands.contains(&"init".to_string()) && subcommands.contains(&"plan".to_string()),
        "premise: the run bodies hold terraform init and plan: {subcommands:?}"
    );
    let others: Vec<&String> = subcommands
        .iter()
        .filter(|sub| !ALLOWED_TERRAFORM_SUBCOMMANDS.contains(&sub.as_str()))
        .collect();
    assert!(
        others.is_empty(),
        "{DRIFT} runs terraform {others:?}; a drift check runs init and plan only"
    );
    assert!(
        missing.is_empty(),
        "{DRIFT} has a terraform token with no subcommand: {missing:?}"
    );
    let cloud = cloud_cli_commands_from(&text);
    assert!(
        cloud.is_empty(),
        "{DRIFT} runs a cloud CLI, which a drift check never needs: {cloud:?}"
    );
}

/// A one-step workflow text with the given one-line `run:` value.
fn workflow(step: &str) -> String {
    format!("jobs:\n  plan:\n    steps:\n      - name: probe\n        run: {step}\n")
}

/// A one-step workflow text whose `run: |` body is `body`, indented under the
/// block scalar.
fn workflow_block(body: &str) -> String {
    let indented: String = body
        .lines()
        .map(|line| format!("          {line}\n"))
        .collect();
    format!("jobs:\n  plan:\n    steps:\n      - name: probe\n        run: |\n{indented}")
}

/// The refused subcommands in a workflow text, filtered through the allow
/// list exactly as the real workflow's check does.
fn refused_subcommands(text: &str) -> Vec<String> {
    let (subcommands, _) = terraform_subcommands_from(text);
    subcommands
        .into_iter()
        .filter(|sub| !ALLOWED_TERRAFORM_SUBCOMMANDS.contains(&sub.as_str()))
        .collect()
}

#[test]
fn a_one_line_terraform_console_is_refused() {
    let text = workflow("terraform console");
    assert_eq!(
        refused_subcommands(&text),
        ["console"],
        "a one-line `run: terraform console` is not refused by the allow-list"
    );
}

#[test]
fn a_line_continuation_cannot_hide_a_terraform_write_verb() {
    let text = workflow_block("terraform \\\n  -chdir=x console");
    let (subcommands, missing) = terraform_subcommands_from(&text);
    assert_eq!(
        subcommands,
        ["console"],
        "the continuation-split verb was not read as one command: {subcommands:?}"
    );
    assert!(
        missing.is_empty(),
        "the continued command was dropped as subcommand-less: {missing:?}"
    );
    assert_eq!(refused_subcommands(&text), ["console"]);
}

#[test]
fn a_terraform_token_with_no_subcommand_is_refused() {
    for (name, text) in [
        (
            "a one-line token with only a flag",
            workflow("terraform -chdir=x"),
        ),
        (
            "a token continued with only a flag",
            workflow_block("terraform -chdir=x \\"),
        ),
    ] {
        let (subcommands, missing) = terraform_subcommands_from(&text);
        assert!(
            subcommands.is_empty(),
            "{name}: unexpected subcommand {subcommands:?}"
        );
        assert!(
            !missing.is_empty(),
            "{name}: a terraform token with no subcommand was silently dropped"
        );
    }
}

#[test]
fn a_gcloud_or_kubectl_line_is_refused() {
    for (name, text, cli) in [
        (
            "a one-line gcloud describe",
            workflow("gcloud run services describe x"),
            "gcloud",
        ),
        (
            "a continuation-split kubectl",
            workflow_block("kubectl \\\n  get pods"),
            "kubectl",
        ),
    ] {
        let cloud = cloud_cli_commands_from(&text);
        assert!(
            cloud.iter().any(|command| command.contains(cli)),
            "{name}: the cloud CLI was not found: {cloud:?}"
        );
    }
}

#[test]
fn an_allowed_terraform_line_is_admitted() {
    let text = workflow("terraform -chdir=infrastructure/terraform plan -input=false");
    let (subcommands, missing) = terraform_subcommands_from(&text);
    assert_eq!(subcommands, ["plan"]);
    assert!(missing.is_empty());
    assert!(cloud_cli_commands_from(&text).is_empty());
    let chained = workflow("terraform init && terraform plan");
    let (subcommands, missing) = terraform_subcommands_from(&chained);
    assert_eq!(subcommands, ["init", "plan"]);
    assert!(missing.is_empty());
    assert!(
        refused_subcommands(&chained).is_empty(),
        "init and plan were not admitted"
    );
}
