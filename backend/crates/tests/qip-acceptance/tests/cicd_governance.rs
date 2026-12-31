//! CICD-081: the pull request template prompts for the goal a change came
//! from. It is a prompt, not enforcement — the assessment row says so — but
//! the two lines and the origin taxonomy must not disappear silently.
//!
//! CICD-067: all terraform apply and destroy operations must consume saved plan
//! artifacts instead of running with -auto-approve flags. This ensures all
//! infrastructure changes are reviewed through the plan before being applied.

use std::path::Path;

fn template() -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.github/pull_request_template.md");
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => panic!("PR template must exist at .github/pull_request_template.md: {e}"),
    }
}

#[test]
fn pr_template_requires_goal_id_and_goal_origin() {
    let text = template();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();

    assert!(
        lines.iter().any(|l| l.starts_with("**Goal ID:**")),
        "PR template must carry a '**Goal ID:**' line (CICD-081)"
    );

    // Match the whole delimited line, not a substring: "incident" alone also
    // appears in the Goal ID line, so a contains() check could never fail.
    assert!(
        lines.contains(&"**Goal Origin:** (incident / backlog item / expansion gap)"),
        "PR template must carry the Goal Origin line naming exactly the three origin classes"
    );
}

/// R12-GOV-9080: an agent proposing an exception cites the rule it changes.
///
/// The template carries the field and algorik-ci.yml's `policy` job refuses a
/// pull request that changes a rule file without naming it there. What the
/// script decides is `scripts/rule-citation.test.mjs`, run by the `scripts`
/// job; this holds the wiring, which those tests cannot see.
///
/// Mutation: drop the step's last line, or move the step to another job.
#[test]
fn a_pull_request_that_changes_a_rule_must_name_it_and_ci_refuses_one_that_does_not() {
    let text = template();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    // The whole delimited line: the script reads the text after this exact
    // label, so a reworded label would leave every body uncited.
    assert!(
        lines.contains(&"**Rule changed:** none"),
        "PR template must carry the '**Rule changed:** none' line the policy job reads"
    );

    let ci = workflow("algorik-ci.yml");
    assert!(
        trigger_block(&ci).contains(&"  pull_request:"),
        "the citation check is not bound to pull requests, which carry a description"
    );
    let policy: Vec<&str> = ci
        .lines()
        .skip_while(|line| *line != "  policy:")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("   "))
        .map(str::trim)
        .collect();
    for line in [
        "if: ${{ !cancelled() && github.event_name == 'pull_request' }}",
        "git show HEAD^1:scripts/rule-citation.mjs > \"$RUNNER_TEMP/rule-citation.mjs\"",
        "env -u GH_TOKEN node \"$RUNNER_TEMP/rule-citation.mjs\" --event \"$RUNNER_TEMP/pr.json\" --changed \"$RUNNER_TEMP/changed.txt\"",
    ] {
        assert!(
            policy.contains(&line),
            "the policy job does not judge the description against the changed paths: `{line}` is gone"
        );
    }
    assert!(
        !ci.contains("github.event.pull_request.body"),
        "the body is pasted into the job as an expression; it is a stranger's text and is read from a file only"
    );
    let tests = qip_acceptance::eng_job_commands("scripts");
    assert!(
        tests.iter().any(|command| command
            .split(' ')
            .any(|word| word == "scripts/rule-citation.test.mjs")),
        "the rule-citation script's tests are not run by the scripts job: {tests:?}"
    );
}

fn workflow(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../.github/workflows")
        .join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => panic!("{name} must exist under .github/workflows: {e}"),
    }
}

/// The lines of a workflow's top-level `on:` block, without the `on:` line.
fn trigger_block(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| *line != "on:")
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' ') || line.starts_with('#'))
        .collect()
}

/// The workflow's own `name:` — what a `workflow_run` trigger refers to it by.
fn workflow_name(text: &str) -> String {
    text.lines()
        .find_map(|line| line.strip_prefix("name: "))
        .map(|name| name.trim().trim_matches('"').to_string())
        .unwrap_or_else(|| panic!("workflow has no top-level name"))
}

#[test]
fn the_human_release_pipeline_never_depends_on_the_autonomous_development_plane() {
    // RES-9178: losing the autonomous development plane must stop autonomous
    // change and nothing else. So no check and no release path waits on, is
    // started by, or calls into the workflow the agents run in, holds its
    // environment, or needs its model credential.
    let agents = workflow("algorik-control.yml");
    assert!(
        agents.contains("environment: algorik-engine")
            && agents.contains("CLAUDE_CODE_OAUTH_TOKEN"),
        "premise: algorik-control.yml is where the agents run"
    );
    let name = workflow_name(&agents);
    assert_eq!(name, "algorik-control", "premise: the agent plane is named");

    for file in [
        "algorik-ci.yml",
        "algorik-integration.yml",
        "algorik-delivery.yml",
        "algorik-comprehensive.yml",
    ] {
        let text = workflow(file);
        for (number, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with('#') {
                continue;
            }
            for dependency in [
                name.as_str(),
                "environment: algorik-engine",
                "CLAUDE_CODE_OAUTH_TOKEN",
                "eng cycle",
            ] {
                assert!(
                    !code.contains(dependency),
                    "{file}:{} depends on the agent plane (`{dependency}`); it would stop when \
                     the agents do: {code}",
                    number + 1
                );
            }
        }
    }
    assert!(
        trigger_block(&workflow("algorik-delivery.yml")).contains(&"  workflow_dispatch:"),
        "algorik-delivery.yml must stay dispatchable by a person"
    );
}

/// Hosts a hosted language model is reached at.
const MODEL_HOSTS: [&str; 5] = [
    "api.anthropic.com",
    "api.openai.com",
    "aiplatform.googleapis.com",
    "generativelanguage.googleapis.com",
    "openrouter.ai",
];

fn names_a_model_host(text: &str) -> bool {
    MODEL_HOSTS.iter().any(|host| text.contains(host))
}

#[test]
fn no_deployable_binary_names_a_model_host_so_no_runtime_component_calls_an_agent_service() {
    // R12-RES-9178, second half. The first half (every release workflow stays
    // dispatchable by a person) is the test above. This one is the runtime
    // side: a binary that names a model host calls an agent service with no
    // person anywhere in the path, and losing the autonomous plane would then
    // stop more than autonomous change. The platform reaches a model only
    // through the `LanguageModel` port in a library adapter that the
    // model-gateway boundary suite pins; the composition roots under
    // `apps/` configure it and carry no host of their own.
    let root = qip_acceptance::repository_root();
    let mut scanned = 0usize;
    let mut naming: Vec<String> = Vec::new();
    for file in qip_acceptance::files_with_extension("backend/crates/apps", "rs") {
        scanned += 1;
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", file.display()));
        if names_a_model_host(&text) {
            naming.push(
                file.strip_prefix(&root)
                    .unwrap_or(&file)
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    assert!(
        scanned > 50,
        "only {scanned} application sources were scanned"
    );
    assert_eq!(naming, Vec::<String>::new(), "a binary names a model host");

    // The detector finds each host, so the empty result is a finding.
    for host in MODEL_HOSTS {
        assert!(names_a_model_host(&format!(
            "const U: &str = \"https://{host}/v1\";"
        )));
    }
    assert!(!names_a_model_host(
        "const U: &str = \"http://127.0.0.1:9105\";"
    ));
}
