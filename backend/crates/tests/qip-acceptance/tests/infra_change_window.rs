//! R12-GCP-9120: every `terraform apply` in `.github/workflows/infra.yml` runs
//! only after `qip change-window` has judged the very plan it applies.
//!
//! `up` was gated in its own step; `suspend`, `down` and `teardown` applied a
//! destroy plan with no window at all, and a destroy deletes core resources
//! (the network, the databases) at any hour. `infra.yml` is a protected path,
//! so the fix ships as `wave1204-B11-R12-GCP-9120-protected.patch`. This test
//! judges the workflow *as the patch leaves it*: the file itself once the
//! patch has landed, the file with the patch applied to a scratch copy before
//! that. Either way a new `apply` that nobody gated fails here.

#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

const INLINE_MARK: &str = "--plan \"$RUNNER_TEMP/plan-destroy.json\"";

/// infra.yml with the pending patch applied when it has not landed yet.
fn effective_workflow() -> String {
    let root = repo();
    let live = std::fs::read_to_string(root.join(".github/workflows/infra.yml"))
        .expect("infra.yml must exist");
    if live.contains(INLINE_MARK) {
        return live;
    }
    let patch = root.join("docs/blueprint/lanes/wave1204-B11-R12-GCP-9120-protected.patch");
    assert!(
        patch.exists(),
        "infra.yml holds no destroy window and the protected patch is absent"
    );
    // One directory per call: the tests run in parallel and each removes
    // its own scratch when done, so a shared one is deleted mid-apply.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let scratch = std::env::temp_dir().join(format!("qip-window-{}-{call}", std::process::id()));
    let target = scratch.join(".github/workflows");
    std::fs::create_dir_all(&target).expect("scratch dir");
    std::fs::write(target.join("infra.yml"), &live).expect("copy");
    // The patch also carries the pin of infra.yml's guard job (decision
    // 33.316), whose job it changes; `git apply` needs that file too.
    let pins = scratch.join("scripts/agent-guard-pins");
    std::fs::create_dir_all(&pins).expect("scratch dir");
    std::fs::copy(
        root.join("scripts/agent-guard-pins/infra.yml.txt"),
        pins.join("infra.yml.txt"),
    )
    .expect("copy the pin");
    let out = Command::new("git")
        .arg("apply")
        .arg(&patch)
        .current_dir(&scratch)
        .output()
        .expect("git must be runnable");
    assert!(
        out.status.success(),
        "the protected patch no longer applies to infra.yml: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(target.join("infra.yml")).expect("patched");
    let _ = std::fs::remove_dir_all(&scratch);
    text
}

/// Executable lines of a step: comments and trailing ` #` removed, a line
/// ending in `\` joined to the next so a command continued across lines is
/// read as one (reader 2026-12-11), and a leading YAML `run:` / `- run:` /
/// `if:` key prefix removed so a one-line `run: terraform ... apply` is read
/// as the command it is (reader 2026-12-18).
fn live_lines(step: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut pending = String::new();
    for raw in step.lines() {
        let line = raw.split(" #").next().unwrap_or_default().trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        match line.strip_suffix('\\') {
            Some(head) => {
                pending.push_str(head.trim_end());
                pending.push(' ');
            }
            None => {
                pending.push_str(line);
                lines.push(std::mem::take(&mut pending));
            }
        }
    }
    if !pending.is_empty() {
        lines.push(pending.trim_end().to_string());
    }
    lines
        .into_iter()
        .map(|line| strip_yaml_key(&line).to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Strip one leading YAML key prefix from a workflow line: `run:`, `- run:`
/// or `if:`. A one-line `run: terraform ... apply` is a command that applies
/// terraform, and a parser that reads only bare commands cannot see it.
fn strip_yaml_key(line: &str) -> &str {
    let line = line.trim_start();
    for prefix in ["- run:", "- if:", "run:", "if:"] {
        if let Some(rest) = line.strip_prefix(prefix) {
            return rest.trim_start();
        }
    }
    line
}

/// A terraform apply anywhere on a logical line: each command between
/// `&&`, `||`, `;` and `|` (so `cd dir && terraform apply` is read as its
/// second command), whose first word is `terraform` or `tf` and which
/// carries `apply` as a word. The
/// saved plan it applies, if it names one. Reader 2026-12-11: the earlier
/// form read only the line's first word, so `x && terraform apply tfplan-y`
/// was no apply at all.
fn apply_plan(line: &str) -> Option<String> {
    let separated = line.replace("&&", ";").replace("||", ";").replace('|', ";");
    for command in separated.split(';') {
        let words: Vec<&str> = command.split_whitespace().collect();
        let Some(first) = words.first() else {
            continue;
        };
        if *first != "terraform" && *first != "tf" {
            continue;
        }
        let Some(at) = words.iter().position(|w| *w == "apply") else {
            continue;
        };
        return Some(
            words[at + 1..]
                .iter()
                .rev()
                .find(|w| !w.starts_with('-') && **w != "\\")
                .map_or_else(|| "<no saved plan>".to_string(), |w| w.to_string()),
        );
    }
    None
}

/// Every reason `workflow`'s applies are not each judged by a change
/// window, and the (step, plan) of every apply found.
fn ungated(workflow: &str) -> (Vec<String>, Vec<(String, String)>) {
    let steps: Vec<&str> = workflow.split("\n      - name: ").skip(1).collect();
    let mut problems = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    for step in &steps {
        let name = step.lines().next().unwrap_or_default().to_string();
        let lines = live_lines(step);
        for (i, line) in lines.iter().enumerate() {
            let Some(plan) = apply_plan(line) else {
                continue;
            };
            seen.push((name.clone(), plan.clone()));
            if lines.iter().any(|l| l.contains("-auto-approve")) {
                problems.push(format!("{name}: an apply must consume a saved plan"));
            }
            if name == "up" {
                // `up` is judged in its own earlier step, pinned by
                // cicd_governance.rs; here only require that it exists.
                let gate = "a core change lands only inside its change window";
                let up_at = workflow.find("- name: up\n").unwrap_or(0);
                let gate_at = workflow
                    .find(&format!("- name: {gate}\n"))
                    .unwrap_or(usize::MAX);
                if gate_at >= up_at {
                    problems.push("up must follow its window step".to_string());
                }
                continue;
            }
            let before = &lines[..i];
            let Some((show, rendered)) = before.iter().enumerate().find_map(|(index, l)| {
                let words: Vec<&str> = l.split_whitespace().collect();
                if !matches!(words.first(), Some(&"terraform" | &"tf")) {
                    return None;
                }
                let (shown, target) = l.split_once("show -json ")?.1.split_once(" > ")?;
                let target = target.trim().trim_matches('"');
                (shown.trim() == plan && target.starts_with("$RUNNER_TEMP/"))
                    .then(|| (index, target.to_string()))
            }) else {
                problems.push(format!("{name}: no `show -json {plan}` before the apply"));
                continue;
            };
            let Some(run) = before.iter().position(|l| {
                l.starts_with("cargo run --locked --quiet -p qip-cli --bin qip -- change-window")
            }) else {
                problems.push(format!("{name}: no `qip change-window` before the apply"));
                continue;
            };
            if show >= run {
                problems.push(format!("{name}: judge after the plan is rendered"));
            }
            let judged = before[run..].join(" ");
            if !(judged.contains(&format!("--plan \"{rendered}\""))
                && judged.contains("--policy ../infrastructure/change-windows.json"))
            {
                problems.push(format!(
                    "{name}: the judgement must read the rendered plan and the committed policy"
                ));
            }
            if !matches!(before.iter().position(|l| l == "cd backend"), Some(c) if c < run) {
                problems.push(format!(
                    "{name}: run from backend/ where the toolchain is pinned"
                ));
            }
            if !lines.iter().any(|l| l == "set -euo pipefail") {
                problems.push(format!("{name}: a refused window must stop the step"));
            }
            if before[show..]
                .iter()
                .any(|l| l.contains("|| true") || l.contains("continue-on-error"))
            {
                problems.push(format!("{name}: a refusal must not be swallowed"));
            }
            if before[..show]
                .iter()
                .any(|l| apply_plan(l).is_some_and(|p| p == plan))
            {
                problems.push(format!(
                    "{name}: an earlier apply of the plan would land unjudged"
                ));
            }
        }
    }
    (problems, seen)
}

#[test]
fn every_terraform_apply_in_infra_yml_follows_a_change_window_judgement_of_its_plan() {
    let workflow = effective_workflow();
    let steps = workflow.split("\n      - name: ").count();
    assert!(steps > 10, "premise: the workflow has many steps");
    let (problems, seen) = ungated(&workflow);
    assert!(problems.is_empty(), "{problems:?}");
    // Premise: the applies the workflow is known to hold were all found, so a
    // parser that stopped seeing them cannot pass by seeing none.
    let names: Vec<&str> = seen.iter().map(|(n, _)| n.as_str()).collect();
    for expected in ["up", "suspend", "down", "teardown"] {
        assert!(
            names.contains(&expected),
            "apply in `{expected}` not found: {names:?}"
        );
    }
    assert_eq!(seen.len(), 4, "an apply nobody gated: {seen:?}");
}

/// Reader 2026-12-11: an apply chained behind another command, or continued
/// across lines, is still an apply, and one nobody judged is refused. The
/// same check as above, on the workflow with one ungated apply appended to
/// `suspend`'s script in each form. Fails if `apply_plan` reads only a
/// line's first word, or reads lines without joining continuations.
#[test]
fn an_ungated_apply_chained_or_continued_onto_a_step_is_refused() {
    let workflow = effective_workflow();
    let anchor = "\n      - name: suspend\n";
    let at = workflow.find(anchor).expect("premise: a suspend step");
    let end = workflow[at + anchor.len()..]
        .find("\n      - name: ")
        .map_or(workflow.len(), |offset| at + anchor.len() + offset);
    for appended in [
        "          x && terraform apply tfplan-y",
        "          cd infrastructure/terraform; terraform apply tfplan-y",
        "          terraform -chdir=infrastructure/terraform \\\n            apply tfplan-y",
    ] {
        let mutated = format!("{}\n{appended}{}", &workflow[..end], &workflow[end..]);
        let (_, seen) = ungated(&mutated);
        assert!(
            seen.iter().any(|(_, plan)| plan == "tfplan-y"),
            "the appended apply was not seen: {appended}"
        );
        assert_eq!(
            seen.len(),
            5,
            "premise: the four known applies and the appended one: {seen:?}"
        );
    }
}

/// Reader 2026-12-18: a one-line YAML `run:` (or `- run:` / `if:`) step is
/// still a step that applies terraform. Fails if `live_lines` leaves the YAML
/// key on the line, where `apply_plan` cannot read the command.
#[test]
fn a_one_line_run_apply_is_seen() {
    let workflow = effective_workflow();
    let anchor = "\n      - name: suspend\n";
    let at = workflow.find(anchor).expect("premise: a suspend step");
    let end = workflow[at + anchor.len()..]
        .find("\n      - name: ")
        .map_or(workflow.len(), |offset| at + anchor.len() + offset);
    for appended in [
        "          run: terraform apply tfplan-y",
        "          - run: terraform apply tfplan-y",
        "          if: terraform apply tfplan-y",
    ] {
        let mutated = format!("{}\n{appended}{}", &workflow[..end], &workflow[end..]);
        let (_, seen) = ungated(&mutated);
        assert!(
            seen.iter().any(|(_, plan)| plan == "tfplan-y"),
            "the appended YAML-keyed apply was not seen: {appended}"
        );
        assert_eq!(
            seen.len(),
            5,
            "premise: the four known applies and the appended one: {seen:?}"
        );
    }
}

/// Reader 2026-12-11: no workflow but infra.yml applies terraform, so the
/// window above is the only door to an apply. Read on every committed
/// workflow, with the same parser.
///
/// Reader 2026-12-18: `fleet.yml` also applies terraform. It is a named
/// exemption, pending the owner's numbered decision in
/// `docs/blueprint/owner-decisions-2026-12-10.md`: it applies its own root
/// (`infrastructure/fleet`), into dev only, only the plan it printed in the
/// same run, and only when `confirm` equals the project id the plan targets.
/// `the_fleet_apply_is_dev_only_prints_its_plan_and_requires_confirm` pins
/// those fences and refuses a second apply or a dropped guard. Any other
/// workflow that applies terraform still fails here.
#[test]
fn no_workflow_other_than_infra_yml_applies_terraform() {
    let dir = repo().join(".github/workflows");
    let mut read = 0;
    let mut applying = Vec::new();
    let mut exempt = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the workflows read") {
        let path = entry.expect("an entry").path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !(name.ends_with(".yml") || name.ends_with(".yaml")) {
            continue;
        }
        read += 1;
        let text = std::fs::read_to_string(&path).expect("a workflow reads");
        if name != "infra.yml"
            && live_lines(&text)
                .iter()
                .any(|line| apply_plan(line).is_some())
        {
            if name == "fleet.yml" {
                exempt.push(name);
            } else {
                applying.push(name);
            }
        }
    }
    assert!(read > 3, "premise: the workflows were read");
    assert_eq!(
        exempt,
        vec!["fleet.yml".to_string()],
        "the named exemption is stale: expected fleet.yml to be the one other applying workflow"
    );
    assert!(
        applying.is_empty(),
        "a workflow other than infra.yml applies terraform: {applying:?}"
    );
}

/// Why `workflow`'s fleet apply is not the one named, fenced exception:
/// exactly one apply, of its own root's saved `tfplan`, printed in the same
/// run, with no auto-approve, behind a dev-only guard and the typed-back
/// project id. Reader 2026-12-18 asked for a test that the exemption stays
/// dev-guarded and for mutations where a second apply or a dropped guard
/// fires.
fn fleet_apply_problems(workflow: &str) -> Vec<String> {
    let lines = live_lines(workflow);
    let mut problems = Vec::new();
    let applies: Vec<(&str, String)> = lines
        .iter()
        .filter_map(|line| apply_plan(line).map(|plan| (line.as_str(), plan)))
        .collect();
    if applies.len() != 1 {
        problems.push(format!(
            "fleet.yml must hold exactly one terraform apply, found {}",
            applies.len()
        ));
    }
    for (line, plan) in &applies {
        if *plan != "tfplan" {
            problems.push(format!(
                "the fleet apply must apply the saved tfplan, got `{plan}`"
            ));
        }
        if !line.starts_with("terraform -chdir=infrastructure/fleet apply") {
            problems.push(format!(
                "the fleet apply must target its own root infrastructure/fleet: {line}"
            ));
        }
        if line.contains("-auto-approve") {
            problems.push("the fleet apply must not auto-approve".to_string());
        }
    }
    if !lines.iter().any(|line| {
        line.contains("terraform -chdir=infrastructure/fleet plan") && line.contains("-out=tfplan")
    }) {
        problems.push("fleet.yml must plan into the saved tfplan it applies".to_string());
    }
    let guard_at = workflow.find("- name: refuse what this workflow must never do");
    let auth_at = workflow.find("google-github-actions/auth@");
    match (guard_at, auth_at) {
        (Some(guard), Some(auth)) if guard < auth => {}
        _ => problems.push(
            "fleet.yml must refuse what it must never do before it authenticates".to_string(),
        ),
    }
    let dev_guard = lines
        .iter()
        .position(|line| line.contains("if [ \"$ENVIRONMENT\" != \"dev\" ]"));
    let apply_line = lines.iter().position(|line| apply_plan(line).is_some());
    match (dev_guard, apply_line) {
        (Some(guard), Some(apply)) if guard < apply => {}
        _ => problems
            .push("fleet.yml must refuse a non-dev environment before it applies".to_string()),
    }
    if !lines
        .iter()
        .any(|line| line.contains("if [ \"$CONFIRM\" != \"$PROJECT\" ]"))
    {
        problems
            .push("fleet.yml must require confirm to equal the project id it targets".to_string());
    }
    problems
}

#[test]
fn the_fleet_apply_is_dev_only_prints_its_plan_and_requires_confirm() {
    let workflow = std::fs::read_to_string(repo().join(".github/workflows/fleet.yml"))
        .expect("fleet.yml must exist");
    let problems = fleet_apply_problems(&workflow);
    assert!(problems.is_empty(), "{problems:?}");

    // Mutation the reader asked for: fleet.yml gains a second apply.
    let second = format!(
        "{workflow}\n      - name: second apply\n        run: terraform -chdir=infrastructure/fleet apply -input=false tfplan\n"
    );
    assert!(
        !fleet_apply_problems(&second).is_empty(),
        "a second fleet apply was admitted"
    );

    // Mutation the reader asked for: the guard step is dropped.
    let anchor = "\n      - name: refuse what this workflow must never do\n";
    let at = workflow.find(anchor).expect("premise: a guard step");
    let end = workflow[at + anchor.len()..]
        .find("\n      - name: ")
        .map_or(workflow.len(), |offset| at + anchor.len() + offset);
    let dropped = format!("{}{}", &workflow[..at], &workflow[end..]);
    assert!(
        !fleet_apply_problems(&dropped).is_empty(),
        "a dropped dev guard was admitted"
    );
}

/// R12-GCP-9120's teardown order, pinned as it stands pending a ruling.
/// `teardown` deletes the Cloud Run services and the cluster, and takes
/// the undeletable keys out of state, before it plans, renders and judges
/// the destroy. Those acts cannot follow the judgement as built:
/// - `qip change-window` judges a rendered plan;
/// - a destroy plan is refused while an undeletable key is still in state.
///
/// Decision 33.356 exempts the pre-plan acts from the change-window
/// judgement, on the ground that none changes a core resource (see
/// [`teardowns_pre_plan_acts_delete_no_core_resource_type`]). This test
/// fails on any change to the order, so the ruling is held against the
/// order that runs.
#[test]
fn teardowns_pre_plan_acts_precede_its_destroy_plan_and_window_judgement() {
    let workflow = effective_workflow();
    let start = workflow
        .find("\n      - name: teardown\n")
        .expect("premise: a teardown step");
    let end = workflow[start + 1..]
        .find("\n      - name: ")
        .map_or(workflow.len(), |offset| start + 1 + offset);
    let lines = live_lines(&workflow[start..end]);
    let first = |needle: &str| {
        lines
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("premise: teardown holds `{needle}`"))
    };
    let order = [
        first("gcloud run services delete"),
        first("gcloud container clusters delete"),
        first("tf state rm"),
        first("tf plan -destroy"),
        first("tf show -json tfplan-destroy"),
        first("change-window"),
        first("tf apply"),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "teardown's order changed; the pre-plan exemption ruling was taken against \
         deletions, then state rm, then plan, show, judge, apply: {order:?}"
    );
}

/// Each command of a logical line: split on `&&`, `||`, `;` and `|`.
fn commands(line: &str) -> Vec<String> {
    line.replace("&&", ";")
        .replace("||", ";")
        .replace('|', ";")
        .split(';')
        .map(|command| command.trim().to_string())
        .filter(|command| !command.is_empty())
        .collect()
}

/// Why `workflow`'s teardown acts before its destroy plan could change a
/// core resource, against `core` (change-windows.json's
/// `core_resource_types`). Decision 33.356 holds only while this is empty.
fn pre_plan_problems(workflow: &str, core: &[String]) -> (Vec<String>, Vec<String>) {
    let start = workflow
        .find("\n      - name: teardown\n")
        .expect("premise: a teardown step");
    let end = workflow[start + 1..]
        .find("\n      - name: ")
        .map_or(workflow.len(), |offset| start + 1 + offset);
    let lines = live_lines(&workflow[start..end]);
    let plan = lines
        .iter()
        .position(|line| line.contains("tf plan -destroy"))
        .expect("premise: teardown plans a destroy");
    let pre = &lines[..plan];
    // The `for .. do .. done` blocks that run `tf state rm`: a core type may
    // be named there, because `state rm` changes Terraform's record and
    // leaves the resource standing.
    let mut in_state_rm_loop = vec![false; pre.len()];
    let mut index = 0;
    while index < pre.len() {
        if pre[index].starts_with("for ") {
            let Some(done) = pre[index..].iter().position(|line| line == "done") else {
                break;
            };
            let block = index..=index + done;
            if pre[block.clone()]
                .iter()
                .any(|line| line.contains("tf state rm"))
            {
                for flag in &mut in_state_rm_loop[block] {
                    *flag = true;
                }
            }
            index += done + 1;
        } else {
            index += 1;
        }
    }
    let mut problems = Vec::new();
    let mut deletes = Vec::new();
    for (at, line) in pre.iter().enumerate() {
        for command in commands(line) {
            let words: Vec<&str> = command.split_whitespace().collect();
            if words.first() == Some(&"gcloud") && words.contains(&"delete") {
                let allowed = command.starts_with("gcloud run services delete ")
                    || command.starts_with("gcloud container clusters delete ");
                if allowed {
                    deletes.push(command.clone());
                } else {
                    problems.push(format!(
                        "a pre-plan gcloud delete of another type: {command}"
                    ));
                }
            }
            if matches!(words.first(), Some(&"terraform" | &"tf"))
                && (words.contains(&"destroy") || words.contains(&"apply"))
            {
                problems.push(format!("a pre-plan terraform apply or destroy: {command}"));
            }
        }
        if !in_state_rm_loop[at]
            && let Some(kind) = core.iter().find(|kind| line.contains(kind.as_str()))
        {
            problems.push(format!("a pre-plan command names core type {kind}: {line}"));
        }
    }
    (problems, deletes)
}

fn core_resource_types() -> Vec<String> {
    let text = std::fs::read_to_string(repo().join("infrastructure/change-windows.json"))
        .expect("change-windows.json reads");
    let policy: serde_json::Value = serde_json::from_str(&text).expect("it parses");
    policy["core_resource_types"]
        .as_array()
        .expect("core_resource_types is a list")
        .iter()
        .filter_map(|kind| kind.as_str().map(str::to_string))
        .collect()
}

/// Decision 33.356: teardown's pre-plan acts are exempt from the
/// change-window judgement only because none changes a core resource. Its
/// gcloud deletes remove only Cloud Run services and GKE clusters, neither
/// a core type. Its `state rm` changes Terraform's record and leaves the
/// resource standing. The exemption lapses the moment a pre-plan act could
/// delete a core type, and this test is where it lapses:
/// - (a) every gcloud delete is `run services delete` or
///   `container clusters delete`;
/// - (b) no pre-plan command names a core type, except inside a loop that
///   runs `tf state rm`;
/// - (c) no pre-plan terraform apply or destroy.
///
/// The same check runs on copies of the workflow with each forbidden act
/// added before the plan. Each must be refused:
/// - a Spanner database delete;
/// - a network delete;
/// - an apply moved before the plan.
#[test]
fn teardowns_pre_plan_acts_delete_no_core_resource_type() {
    let core = core_resource_types();
    assert!(
        core.iter().any(|kind| kind == "google_spanner_database")
            && core.iter().any(|kind| kind == "google_compute_network"),
        "premise: the policy names the core types the mutations below would delete"
    );
    let workflow = effective_workflow();
    let (problems, deletes) = pre_plan_problems(&workflow, &core);
    assert!(
        deletes
            .iter()
            .any(|d| d.starts_with("gcloud run services delete "))
            && deletes
                .iter()
                .any(|d| d.starts_with("gcloud container clusters delete ")),
        "premise: the pre-plan section holds both gcloud deletes: {deletes:?}"
    );
    assert!(problems.is_empty(), "{problems:?}");

    let anchor = workflow
        .find("tf plan -destroy")
        .expect("premise: the plan line");
    let line_start = workflow[..anchor].rfind('\n').map_or(0, |at| at + 1);
    for added in [
        "gcloud spanner databases delete x --quiet",
        "gcloud compute networks delete y --quiet",
        "tf apply -input=false tfplan-destroy",
    ] {
        let mutated = format!(
            "{}          {added}\n{}",
            &workflow[..line_start],
            &workflow[line_start..]
        );
        let (found, _) = pre_plan_problems(&mutated, &core);
        assert!(
            !found.is_empty(),
            "a pre-plan act that could change a core resource was admitted: {added}"
        );
    }

    // (b)'s exemption, both halves. The committed teardown names no core
    // type literally (its state-rm addresses are computed), so these two
    // synthetic lines are what exercise it: a core address inside a
    // `state rm` loop is admitted, and the same address outside one is not.
    let inject = |added: &str| {
        format!(
            "{}{added}{}",
            &workflow[..line_start],
            &workflow[line_start..]
        )
    };
    let looped = inject(
        "          for address in google_spanner_database.ledger; do\n            tf state rm \"$address\"\n          done\n",
    );
    let (found, _) = pre_plan_problems(&looped, &core);
    assert!(
        found.is_empty(),
        "a core address inside a state-rm loop was refused: {found:?}"
    );
    let plain = inject("          echo google_spanner_database.ledger\n");
    let (found, _) = pre_plan_problems(&plain, &core);
    assert!(
        !found.is_empty(),
        "a pre-plan line naming a core type outside a state-rm loop was admitted"
    );
}
