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
    let scratch = std::env::temp_dir().join(format!("qip-window-{}", std::process::id()));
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

/// Executable lines of a step: comments and trailing ` #` removed.
fn live_lines(step: &str) -> Vec<String> {
    step.lines()
        .map(|l| l.split(" #").next().unwrap_or_default().trim().to_string())
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .collect()
}

/// A terraform apply: `terraform ... apply ...` or `tf apply ...`, as words.
fn apply_plan(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let first = *words.first()?;
    if first != "terraform" && first != "tf" {
        return None;
    }
    let at = words.iter().position(|w| *w == "apply")?;
    words[at + 1..]
        .iter()
        .rev()
        .find(|w| !w.starts_with('-') && **w != "\\" && **w != "||")
        .map(|w| w.to_string())
}

#[test]
fn every_terraform_apply_in_infra_yml_follows_a_change_window_judgement_of_its_plan() {
    let workflow = effective_workflow();
    let steps: Vec<&str> = workflow.split("\n      - name: ").skip(1).collect();
    assert!(steps.len() > 10, "premise: the workflow has many steps");

    let mut seen: Vec<(String, String)> = Vec::new();
    for step in &steps {
        let name = step.lines().next().unwrap_or_default().to_string();
        let lines = live_lines(step);
        for (i, line) in lines.iter().enumerate() {
            let Some(plan) = apply_plan(line) else {
                continue;
            };
            seen.push((name.clone(), plan.clone()));
            assert!(
                !lines.iter().any(|l| l.contains("-auto-approve")),
                "{name}: an apply must consume a saved plan"
            );
            if name == "up" {
                // `up` is judged in its own earlier step, pinned by
                // cicd_governance.rs; here only require that it exists.
                let gate = "a core change lands only inside its change window";
                let up_at = workflow.find("- name: up\n").expect("up step");
                let gate_at = workflow
                    .find(&format!("- name: {gate}\n"))
                    .unwrap_or(usize::MAX);
                assert!(gate_at < up_at, "up must follow its window step");
                continue;
            }
            let before = &lines[..i];
            let show = before
                .iter()
                .position(|l| {
                    (l.starts_with("terraform -chdir=infrastructure/terraform show -json ")
                        || l.starts_with("tf show -json "))
                        && l.ends_with(&format!("{plan} > \"$RUNNER_TEMP/plan-destroy.json\""))
                })
                .unwrap_or_else(|| panic!("{name}: no `show -json {plan}` before the apply"));
            let run = before
                .iter()
                .position(|l| {
                    l.starts_with(
                        "cargo run --locked --quiet -p qip-cli --bin qip -- change-window",
                    )
                })
                .unwrap_or_else(|| panic!("{name}: no `qip change-window` before the apply"));
            assert!(show < run, "{name}: judge after the plan is rendered");
            let rest = before[run + 1..].join(" ");
            assert!(
                rest.contains("--plan \"$RUNNER_TEMP/plan-destroy.json\"")
                    && rest.contains("--policy ../infrastructure/change-windows.json"),
                "{name}: the judgement must read the rendered plan and the committed policy"
            );
            let cd = before.iter().position(|l| l == "cd backend");
            assert!(
                matches!(cd, Some(c) if c < run),
                "{name}: run from backend/ where the toolchain is pinned"
            );
            assert!(
                lines.iter().any(|l| l == "set -euo pipefail"),
                "{name}: a refused window must stop the step"
            );
            assert!(
                !before[show..]
                    .iter()
                    .any(|l| l.contains("|| true") || l.contains("continue-on-error")),
                "{name}: a refusal must not be swallowed"
            );
            assert!(
                !before[..show]
                    .iter()
                    .any(|l| l.contains(plan.as_str()) && l.contains("apply")),
                "{name}: an earlier apply of the plan would land unjudged"
            );
        }
    }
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
