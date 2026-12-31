//! R12-OBS-7115: the execution node's keyed metrics push ships as a held apps
//! patch layered after the R12-GCP-8036 node drain patch (decision 33.333).
//!
//! Mutation: drop the companion patch from `scratch` — the read-back
//! assertions fail; replace `read_keyed` with `read` in the patch — the
//! keyed-export assertion fails.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

const BASE_PATCH: &str =
    "docs/archive/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch";
const KEYED_PATCH: &str =
    "docs/archive/blueprint/lanes/wave1226-R12-OBS-7115-node-drain-keyed-apps.patch";

fn root() -> PathBuf {
    qip_acceptance::repository_root()
}

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// A scratch repository holding the tree files the patches name.
fn scratch(label: &str, patches: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-openobserve-node-patch-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(git(&dir, &["init", "-q"]), "premise: git initialises");
    for patch in patches {
        let text = std::fs::read_to_string(root().join(patch)).unwrap();
        for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
            let file = file.split('\t').next().unwrap();
            let target = dir.join(file);
            if target.exists() {
                continue;
            }
            let source = root().join(file);
            if source.exists() {
                std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                std::fs::copy(&source, &target).unwrap();
            }
        }
    }
    dir
}

fn read(dir: &Path, relative: &str) -> String {
    std::fs::read_to_string(dir.join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

fn apply(dir: &Path, patch: &str) {
    let path = root().join(patch);
    assert!(
        git(dir, &["apply", "--check", &path.display().to_string()]),
        "{patch} does not apply to the tree it names"
    );
    assert!(
        git(dir, &["apply", &path.display().to_string()]),
        "{patch} did not apply"
    );
}

#[test]
fn the_node_keyed_push_patch_applies_after_the_drain_patch_and_keys_the_export() {
    let dir = scratch("keyed", &[BASE_PATCH, KEYED_PATCH]);
    apply(&dir, BASE_PATCH);
    apply(&dir, KEYED_PATCH);

    let push = read(
        &dir,
        "backend/crates/apps/qip-edge-node/src/metrics_push.rs",
    );
    assert!(
        push.contains("pub fn from_lookup(")
            && push.contains("PushConfig::read_keyed(SERVICE, REGION_VARIABLE, CELL_VARIABLE")
            && push.contains("pub const REGION_VARIABLE: &str = \"QIP_CELL_REGION\"")
            && push.contains("pub const CELL_VARIABLE: &str = \"QIP_CELL_ID\""),
        "the node metrics push does not read its keyed configuration from QIP_CELL_REGION and QIP_CELL_ID"
    );
    let keyed = read(
        &dir,
        "backend/crates/apps/qip-edge-node/tests/metrics_push_keyed.rs",
    );
    assert!(
        keyed.contains("qip_edge_node::metrics_push::")
            && keyed.contains("CELL_VARIABLE")
            && keyed.contains("REGION_VARIABLE")
            && keyed.contains("from_lookup")
            && keyed.contains("qip.region")
            && keyed.contains("qip.cell"),
        "the keyed metrics-push test does not assert the keyed export body"
    );
}
