//! Production is reachable from no workflow trigger (R12 Decision 6).
//!
//! `.claude/rules/02-change-management.md` says `prod` is refused by both
//! `infra.yml` and the deploy gate. `deploy.yml` listed `prod` as a
//! `workflow_dispatch` choice and its refusal skipped `workflow_dispatch`, so
//! a human dispatch was gated only by the `prod` GitHub environment's
//! required reviewers: a repository setting no file in this tree can create
//! or read. The reading taken is the stricter one: the gate refuses prod on
//! every trigger, a dispatch included, and prod is not a dispatch choice in
//! any workflow. Lifting it is an ADR (0024 decision 3, 0036 decision 6).
//!
//! The tests read the workflows as text (no YAML parser is admitted here) and
//! drive the refusal scripts under bash, because a test that matches a
//! spelling pins the spelling and not the behaviour.

use qip_acceptance::{files_with_extension, read};

const WORKFLOWS: &str = ".github/workflows";

/// `(file name, text)` for every workflow.
fn workflows() -> Vec<(String, String)> {
    let found: Vec<(String, String)> = files_with_extension(WORKFLOWS, "yml")
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            (name.clone(), read(&format!("{WORKFLOWS}/{name}")))
        })
        .collect();
    // Premise: the walk saw the workflows this suite is about.
    for needed in [
        "algorik-ci.yml",
        "algorik-delivery.yml",
        "algorik-control.yml",
    ] {
        assert!(
            found.iter().any(|(name, _)| name == needed),
            "{WORKFLOWS}/{needed} was not found; the walk sees no workflows"
        );
    }
    found
}

/// The `on:` block: from the `on:` line to the next top-level key.
fn on_block(text: &str) -> String {
    let mut lines = text.lines().skip_while(|line| *line != "on:");
    let mut block = Vec::new();
    assert!(lines.next().is_some(), "no top-level `on:` key");
    for line in lines {
        if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('#') {
            break;
        }
        block.push(line);
    }
    block.join("\n")
}

/// The trigger names: keys at two spaces of indentation in the `on:` block.
fn triggers(text: &str) -> Vec<String> {
    on_block(text)
        .lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.trim().strip_suffix(':').map(str::to_string))
        .collect()
}

/// Every value listed under an `options:` key in the `on:` block.
fn dispatch_options(text: &str) -> Vec<String> {
    let block = on_block(text);
    let mut options = Vec::new();
    let mut inside: Option<usize> = None;
    for line in block.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // `options: [dev, test]` lists them on the one line.
        if let Some(list) = trimmed
            .strip_prefix("options: [")
            .and_then(|list| list.strip_suffix(']'))
        {
            options.extend(
                list.split(',')
                    .map(|item| item.trim().trim_matches(['"', '\'']).to_string()),
            );
            continue;
        }
        if trimmed == "options:" {
            inside = Some(indent);
            continue;
        }
        if let Some(at) = inside {
            if let Some(item) = trimmed.strip_prefix("- ") {
                options.push(item.trim().trim_matches('"').to_string());
                continue;
            }
            if indent <= at {
                inside = None;
            }
        }
    }
    options
}

#[test]
fn no_workflow_offers_prod_as_a_dispatch_choice() {
    // The first layer: nobody is offered the button. Every workflow, not a
    // list of the ones known today, so a new workflow that takes an
    // environment choice cannot add prod unseen.
    let all = workflows();
    let mut seen_choice_lists = 0usize;
    for (name, text) in &all {
        let options = dispatch_options(text);
        if !options.is_empty() {
            seen_choice_lists += 1;
        }
        assert!(
            !options.iter().any(|option| option == "prod"),
            "{name} offers `prod` as a dispatch choice ({options:?}); production is changed by a \
             person from the bootstrap script and by no workflow (ADR 0024 decision 3, ADR 0036 \
             decision 6)"
        );
    }
    // Premise: the parser found choice lists at all, and the environment one.
    assert!(
        seen_choice_lists >= 2,
        "only {seen_choice_lists} workflows show an `options:` list"
    );
    let delivery = &all
        .iter()
        .find(|(name, _)| name == "algorik-delivery.yml")
        .expect("algorik-delivery.yml is present")
        .1;
    assert_eq!(
        dispatch_options(delivery),
        ["dev", "test", "stage"],
        "algorik-delivery.yml's environments changed; prod is not one"
    );
}

#[test]
fn only_the_triggers_that_exist_today_can_reach_an_environment() {
    // Every trigger path, enumerated. A new trigger on a workflow that takes
    // an environment is a new way to reach prod, and has to be read by a
    // person before it is admitted here.
    let all = workflows();
    let expected: &[(&str, &[&str])] = &[
        (
            "algorik-ci.yml",
            &[
                "pull_request",
                "merge_group",
                "workflow_dispatch",
                "workflow_call",
            ],
        ),
        // The engine's own merges start no workflow, so it asks for this one
        // (2027-01-02). It deploys nothing, and a promotion still refuses a
        // build that a push did not start.
        ("algorik-integration.yml", &["push", "workflow_dispatch"]),
        (
            "algorik-comprehensive.yml",
            &["schedule", "workflow_dispatch"],
        ),
        ("algorik-delivery.yml", &["workflow_dispatch"]),
        // A finished check or merge and a review wake the engine (2027-01-02).
        // Neither is a person, so the refusal below covers both: a workflow
        // they start may name the engine's own environment and no other.
        (
            "algorik-control.yml",
            &[
                "workflow_dispatch",
                "schedule",
                "workflow_run",
                "pull_request_review",
            ],
        ),
        (
            "algorik-maintenance.yml",
            &["schedule", "workflow_run", "workflow_dispatch"],
        ),
    ];
    // Every workflow there is, so a new one is read before it is admitted.
    let present: Vec<&str> = all.iter().map(|(name, _)| name.as_str()).collect();
    for name in &present {
        assert!(
            expected.iter().any(|(file, _)| file == name),
            "{name} is a workflow this suite has not read"
        );
    }
    for (file, wanted) in expected {
        let text = &all
            .iter()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is missing"))
            .1;
        let mut found = triggers(text);
        found.sort();
        let mut wanted: Vec<String> = wanted.iter().map(|t| (*t).to_string()).collect();
        wanted.sort();
        assert_eq!(
            found, wanted,
            "{file} is triggered by {found:?}; each added trigger is a path to an environment \
             that this suite has not read. Extend it only with a refusal of prod on that path."
        );
    }
    let mut named = 0usize;
    for (name, text) in &all {
        let found = triggers(text);
        assert!(
            !found.iter().any(|t| t == "repository_dispatch"),
            "{name} listens for repository_dispatch, which anyone holding a token can fire"
        );
        assert!(
            !found.iter().any(|t| t == "pull_request_target"),
            "{name} runs on pull_request_target with the base repository's secrets"
        );
        if found.iter().any(|t| t == "workflow_call") {
            assert!(
                !text.contains("inputs.environment"),
                "{name} is reusable and takes an environment; a caller can then pass prod"
            );
        }
        // A scheduled or pull-request run has no human to refuse, so it must
        // not take an environment at all.
        let alone = [
            "schedule",
            "pull_request",
            "workflow_run",
            "pull_request_review",
        ];
        if found.iter().any(|t| alone.contains(&t.as_str())) {
            assert!(
                !text.contains("inputs.environment"),
                "{name} runs without a person and names a target environment"
            );
            // `algorik-engine` holds the engine's credentials and deploys
            // nothing. A literal name, so an expression is refused as well.
            for line in text.lines().map(str::trim) {
                if let Some(target) = line.strip_prefix("environment:") {
                    named += 1;
                    assert_eq!(
                        target.trim(),
                        "algorik-engine",
                        "{name} runs without a person and reaches an environment other than the \
                         engine's own"
                    );
                }
            }
        }
    }
    assert!(
        named > 0,
        "no unattended workflow names an environment; the check above read nothing"
    );
    // Premise for the filter above: the enumeration is not vacuous.
    assert!(
        all.iter()
            .any(|(_, t)| triggers(t).iter().any(|x| x == "schedule")),
        "no workflow parses as scheduled; `triggers` cannot see a schedule"
    );
}
