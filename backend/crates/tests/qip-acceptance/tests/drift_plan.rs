//! No workflow changes the cloud.
//!
//! This suite held the scheduled drift plan to planning (R12-CICD-8032,
//! R12-GCP-9086). `drift.yml`, `infra.yml` and `deploy.yml` are archived, so
//! what its command reader now holds is wider: no workflow left in the
//! repository, no script one runs and no engine job applies terraform or calls
//! a cloud CLI.

// The workspace denies `panic_in_result_fn` for production code. In a test
// the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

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

/// The terraform subcommands a workflow may run; none writes to the cloud. Any other first
/// non-flag word after a logical `terraform` token is refused.
const ALLOWED_TERRAFORM_SUBCOMMANDS: [&str; 5] = ["fmt", "init", "plan", "test", "validate"];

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

/// No workflow, and no script one runs, applies terraform or calls a cloud
/// CLI: `infra.yml` and `deploy.yml` are archived, so no workflow is the
/// reviewed door to a cloud change, and one added beside the checks would be
/// an unreviewed one. The only terraform subcommands are those that change
/// nothing outside the runner.
///
/// Mutations: add `run: terraform apply plan` to a workflow; add a `gcloud`
/// line to one; add an `apply` step to the engine's `infra` job. Each fails.
#[test]
fn no_workflow_and_no_engine_job_changes_the_cloud() {
    let workflows = qip_acceptance::files_with_extension(".github/workflows", "yml");
    assert!(workflows.len() >= 6, "premise: the workflows were read");
    let scripts = qip_acceptance::files_with_extension("scripts/eng", "sh");
    assert!(
        scripts.len() >= 3,
        "premise: the engine's scripts were read"
    );
    let mut texts: Vec<(String, String)> = workflows
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            (path.display().to_string(), text)
        })
        .collect();
    for path in &scripts {
        let body = std::fs::read_to_string(path).unwrap();
        texts.push((path.display().to_string(), workflow_block(&body)));
    }
    let engine = qip_acceptance::eng_job_commands("infra").join("\n");
    texts.push((
        "./eng verify job infra".to_string(),
        workflow_block(&engine),
    ));

    let mut commands = 0;
    for (name, text) in &texts {
        commands += run_commands_from(text).len();
        let (_, missing) = terraform_subcommands_from(text);
        assert!(
            missing.is_empty(),
            "{name} has a terraform token with no subcommand: {missing:?}"
        );
        let refused = refused_subcommands(text);
        assert!(
            refused.is_empty(),
            "{name} runs terraform {refused:?}; no workflow changes the cloud"
        );
        let cloud = cloud_cli_commands_from(text);
        assert!(cloud.is_empty(), "{name} runs a cloud CLI: {cloud:?}");
    }
    assert!(
        commands >= 60,
        "premise: only {commands} commands were read"
    );
    let (engine_runs, _) = terraform_subcommands_from(&workflow_block(&engine));
    assert!(
        engine_runs.iter().any(|sub| sub == "validate"),
        "premise: the engine's terraform steps were read: {engine_runs:?}"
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
