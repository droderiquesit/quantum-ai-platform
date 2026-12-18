//! R12-COVERAGE-7149: the fast reflex lane deploys without the slow cognitive
//! lane.
//!
//! `arch_001_independent_reflex.rs` proves the compiled graph: nothing
//! `qip-edge-node` links is a cognitive crate. A graph can be clean and a
//! deployment still coupled: a node that is handed a brain's address in its
//! environment, or a drill that starts the brains beside the node, would pass
//! that suite and still wait on one at run time. This suite holds the
//! deployed unit: the node's startup script, its configuration reads, the
//! committed game-day scenario that starts the node alone, and the
//! post-deploy script the release step runs against newyork-1 once it exists
//! (`scripts/game-day/node-independence.mjs`, whose own tests run in the
//! scripts job).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;
use std::path::PathBuf;

fn read(relative: &str) -> String {
    let path: PathBuf = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Non-comment lines of `text` naming a fast or deep brain, by whole token.
fn brain_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| {
            let t = line.trim_start();
            !(t.starts_with('#')
                || t.starts_with("//")
                || t.starts_with("/*")
                || t.starts_with('*'))
        })
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            [
                "fastbrain",
                "deepbrain",
                "fast-brain",
                "deep-brain",
                "fast_brain",
                "deep_brain",
            ]
            .iter()
            .any(|needle| {
                lower.match_indices(needle).any(|(at, _)| {
                    let before = lower[..at].chars().next_back();
                    let after = lower[at + needle.len()..].chars().next();
                    // `qip-deepbrain` and `QIP_DEEPBRAIN_URL` both count: only an
                    // alphanumeric neighbour makes it part of another word.
                    !before.is_some_and(|c| c.is_ascii_alphanumeric())
                        && !after.is_some_and(|c| c.is_ascii_alphanumeric())
                })
            })
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_detector_sees_a_brain_address_and_ignores_a_comment_about_one() {
    assert_eq!(brain_lines("QIP_DEEPBRAIN_URL=http://x").len(), 1);
    assert_eq!(brain_lines("let a = \"qip-fastbrain:8080\";").len(), 1);
    assert!(brain_lines("# the node never calls qip-deepbrain").is_empty());
    assert!(brain_lines("// qip-fastbrain is not a dependency").is_empty());
    assert!(brain_lines("a_deepbrainish_word").is_empty());
}

#[test]
fn the_deployed_node_is_told_no_fast_or_deep_brain_endpoint() {
    let files = [
        "backend/crates/apps/qip-edge-node/src/main.rs",
        "backend/crates/apps/qip-edge-node/src/pass.rs",
        "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl",
    ];
    for file in files {
        let text = read(file);
        assert!(
            text.lines().count() > 20,
            "premise: {file} was read and is not empty"
        );
        let hits = brain_lines(&text);
        assert!(
            hits.is_empty(),
            "{file} names a cognitive-lane endpoint: {hits:?}"
        );
    }
}

#[test]
fn the_independence_drill_starts_the_node_alone_and_without_a_brain_address() {
    let text = read("scripts/game-day/scenarios/independent-lane-deploy.json");
    let scenario: serde_json::Value = serde_json::from_str(&text).expect("the scenario is JSON");
    let processes = scenario["processes"].as_array().expect("processes");
    assert_eq!(
        processes.len(),
        1,
        "the drill starts exactly one process: the node"
    );
    assert_eq!(processes[0]["binary"], "qip-edge-node");
    let env = processes[0]["env"].as_object().expect("env");
    assert!(
        env.contains_key("QIP_VENUE_FEED"),
        "premise: the env block was read"
    );
    for key in env.keys() {
        assert!(
            !key.starts_with("QIP_FABRIC"),
            "{key}: the node is given no broker either, since the broker is the cognitive lane's transport"
        );
    }
    // The scenario's prose says the brains are absent, so only what the node is
    // *given* (its environment) is searched, not the sentence describing it.
    let given = serde_json::to_string_pretty(&processes[0]["env"]).unwrap();
    assert!(
        brain_lines(&given).is_empty(),
        "the node's environment names a brain: {given}"
    );
    let during = scenario["during"].as_array().expect("during");
    let names: Vec<&str> = during
        .iter()
        .map(|c| c["metric"]["name"].as_str().unwrap_or(""))
        .collect();
    assert!(
        names.contains(&"qip_edge_work_passes_total"),
        "it must judge passes, not liveness: {names:?}"
    );
    assert!(
        names.contains(&"qip_edge_halted"),
        "it must judge that the node is not halted: {names:?}"
    );
}

#[test]
fn the_post_deploy_script_and_its_committed_result_exist_and_the_result_is_met() {
    let script = read("scripts/game-day/node-independence.mjs");
    assert!(script.contains("qip_edge_work_passes_total") && script.contains("qip_edge_halted"));
    let dir = qip_acceptance::repository_root().join("docs/ops/game-days/results");
    let met: Vec<_> = fs::read_dir(&dir)
        .expect("results dir")
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with("-independent-lane-deploy.json")
        })
        .map(|e| {
            serde_json::from_str::<serde_json::Value>(&fs::read_to_string(e.path()).unwrap())
                .unwrap()
        })
        .collect();
    assert!(!met.is_empty(), "a recorded run of the drill is committed");
    assert!(
        met.iter().any(|r| r["verdict"] == "met"),
        "the committed run met its checks"
    );
}
