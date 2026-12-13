//! The committed post-deploy checks read what the binaries serve (lane B108,
//! the orchestrator's r66 item 1).
//!
//! A post-deploy check is evidence only if it can run on the deployed
//! configuration and fail when the property fails. An earlier record cited
//! `.peer_mesh.frames_received` and `.peer_mesh.frames_refused`; no node
//! serves either, so the check could only ever have failed for the wrong
//! reason. This suite holds `scripts/post-deploy/peer-mesh.sh` to the peer
//! mesh body `qip-edge-node`'s `DecisionLoop::health_body` writes, and to the
//! metric name the node records, by reading both files.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative))
        .unwrap_or_else(|error| panic!("{relative}: {error}"))
}

/// Every `.peer_mesh.<key>` the script reads.
fn keys_read(script: &str) -> BTreeSet<String> {
    script
        .match_indices(".peer_mesh.")
        .map(|(at, needle)| {
            script[at + needle.len()..]
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .collect::<String>()
        })
        .filter(|key| !key.is_empty())
        .collect()
}

/// The keys of the `peer_mesh` body: the one format string in scheduler.rs
/// that opens with `edge_states_held`.
fn keys_served(scheduler: &str) -> BTreeSet<String> {
    let start = scheduler
        .find(r#"r#"{{"edge_states_held""#)
        .expect("premise: scheduler.rs writes the peer_mesh body it always has");
    let body =
        &scheduler[start..start + scheduler[start..].find("\"#").expect("the raw string ends")];
    body.split("{{\"")
        .chain(body.split(",\""))
        .filter_map(|piece| {
            piece
                .split_once("\":")
                .map(|(key, _)| key.trim_start_matches('"'))
        })
        .filter(|key| key.chars().all(|c| c.is_ascii_lowercase() || c == '_') && !key.is_empty())
        .map(str::to_string)
        .collect()
}

/// Mutation: rename `.peer_mesh.refusals` to `.peer_mesh.frames_refused` in
/// the script and this fails naming it; rename `received` in scheduler.rs and
/// it fails the same way from the other side.
#[test]
fn the_peer_mesh_post_deploy_check_reads_only_keys_the_edge_node_serves() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let scheduler = read("backend/crates/apps/qip-edge-node/src/scheduler.rs");
    let read_keys = keys_read(&script);
    let served = keys_served(&scheduler);
    assert!(
        read_keys.len() >= 6 && served.contains("received") && served.contains("refusals"),
        "premise: both sides were parsed: read {read_keys:?}, served {served:?}"
    );
    for key in &read_keys {
        assert!(
            served.contains(key),
            "scripts/post-deploy/peer-mesh.sh reads .peer_mesh.{key}, which qip-edge-node's \
             health body does not serve ({served:?})"
        );
    }
}

/// The metric the script reads for the round trip is the name the node
/// records, and the script parses as shell and is executable.
///
/// Mutation: misspell the metric in the script and the first assertion
/// fails.
#[test]
fn the_peer_mesh_post_deploy_check_reads_the_recorded_round_trip_metric_and_parses() {
    let script = read("scripts/post-deploy/peer-mesh.sh");
    let metrics = read("backend/crates/libs/qip-observability/src/metrics.rs");
    let name = "qip_edge_peer_round_trip_ms";
    assert!(
        metrics.contains(&format!("EDGE_PEER_ROUND_TRIP_MS: &str = \"{name}\"")),
        "premise: the node records {name}"
    );
    assert!(
        script.contains(&format!("/^{name}\\{{/")),
        "the script does not read {name} from /metrics"
    );
    let path = root().join("scripts/post-deploy/peer-mesh.sh");
    let parsed = std::process::Command::new("bash")
        .arg("-n")
        .arg(&path)
        .status()
        .expect("bash runs");
    assert!(parsed.success(), "the script does not parse as bash");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path)
            .expect("the script exists")
            .permissions()
            .mode();
        assert!(mode & 0o111 != 0, "the script is not executable");
    }
}
