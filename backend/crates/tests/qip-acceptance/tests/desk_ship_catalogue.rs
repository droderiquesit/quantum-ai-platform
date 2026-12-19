//! Decision 33.449: a manifest that points a desk shipper at the fabric also
//! mounts the stream catalogue, because `qip_desk_ship::build` refuses to start
//! a shipper with `QIP_FABRIC_URL` set and `QIP_DESK_SHIP_CATALOGUE` not.
//!
//! The refusal is in the binary; this holds the other half. A manifest that
//! set the URL and not the catalogue would pass every plan and then stop the
//! process at its first start, which is the failure a deployment should have
//! met at review. Today no manifest sets the URL for a desk shipper, so the
//! check is vacuous on the tree and holds the next one that does: it fails the
//! commit that adds `QIP_FABRIC_URL` to a service's environment without the
//! catalogue beside it.
//!
//! Out of scope on purpose: `modules/execution-node`, whose `QIP_FABRIC_URL` is
//! the node's own producer (a different consumer that never calls
//! `qip_desk_ship::build`), and test fixtures.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;
use std::path::{Path, PathBuf};

const URL: &str = "QIP_FABRIC_URL";
const CATALOGUE: &str = "QIP_DESK_SHIP_CATALOGUE";

/// Files under `directory` that set the URL without the catalogue, read as
/// `(path, text)` pairs by `read_all`. A file "sets" the URL when the name
/// appears and is not the node's module.
fn offenders(files: &[(String, String)]) -> Vec<String> {
    files
        .iter()
        .filter(|(path, text)| {
            !path.contains("modules/execution-node")
                && !path.contains("/tests/")
                && text.contains(URL)
                && !text.contains(CATALOGUE)
        })
        .map(|(path, _)| path.clone())
        .collect()
}

fn read_all(relative: &str, out: &mut Vec<(String, String)>) {
    let root = qip_acceptance::repository_root();
    let mut stack: Vec<PathBuf> = vec![root.join(relative)];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path).into_iter().flatten().flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.') {
                    stack.push(entry.path());
                }
            }
        } else if let Ok(text) = fs::read_to_string(&path) {
            let shown = path
                .strip_prefix(&root)
                .unwrap_or(Path::new(""))
                .display()
                .to_string();
            out.push((shown, text));
        }
    }
}

#[test]
fn no_manifest_points_a_desk_shipper_at_the_fabric_without_mounting_the_catalogue() {
    let mut files = Vec::new();
    for directory in [
        "infrastructure/terraform",
        "infrastructure/gitops",
        "infrastructure/environments",
    ] {
        read_all(directory, &mut files);
    }
    assert!(
        files.len() > 100,
        "premise: the walk read the deployment files, read {}",
        files.len()
    );
    // Premise: the walk would see a manifest that did set the catalogue.
    assert!(
        files.iter().any(|(_, text)| text.contains("QIP_UNIVERSE_CATALOGUE")
            || text.contains("QIP_EGRESS")),
        "premise: the walk sees environment variable names at all"
    );
    let bad = offenders(&files);
    assert!(
        bad.is_empty(),
        "these files set {URL} and not {CATALOGUE}; qip-desk-ship refuses to start without it: {bad:?}"
    );
}

/// Mutation: make `offenders` return nothing and the first assertion fails;
/// stop excluding the execution node and the third does.
#[test]
fn the_check_names_a_manifest_that_sets_the_url_alone() {
    let service = |path: &str, text: &str| (path.to_string(), text.to_string());
    let alone = [service(
        "infrastructure/gitops/envs/dev/api.yaml",
        "env:\n  - name: QIP_FABRIC_URL\n    value: https://10.0.36.10:9200\n",
    )];
    assert_eq!(offenders(&alone).len(), 1, "a URL alone was not named");
    let both = [service(
        "infrastructure/gitops/envs/dev/api.yaml",
        "QIP_FABRIC_URL=https://x:1\nQIP_DESK_SHIP_CATALOGUE=/etc/qip/streams.json\n",
    )];
    assert!(
        offenders(&both).is_empty(),
        "a URL beside the catalogue was named"
    );
    let node = [service(
        "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl",
        "QIP_FABRIC_URL=${fabric_url}\n",
    )];
    assert!(
        offenders(&node).is_empty(),
        "the node's own producer URL was named"
    );
}
