//! R12-MESH-1166: the committed venue tape and listing register reach the dev
//! nodes, and the clock bound patch carries the p99 the script computes from
//! the committed samples (decisions 33.336 and 33.353).
//!
//! These tests read the release-step patches as a person applies them: the dev
//! tfvars chain first (node enable, quote limits, broker, node plan and the
//! peer mesh), then the venue tape patch and the clock bound patch, each
//! checked to apply and to leave what the node reads.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use std::path::{Path, PathBuf};
use std::process::Command;

const NODE_ENABLE: &str = "docs/archive/blueprint/lanes/node-enable-newyork-1-protected.patch";
const EXEC_5075: &str = "docs/archive/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch";
const FABRIC_BROKER: &str = "docs/archive/blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch";
const NODE_PLAN: &str =
    "docs/archive/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch";
const PEER_MESH: &str =
    "docs/archive/blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch";
const VENUE_TAPE: &str =
    "docs/archive/blueprint/lanes/wave1204-B136-R12-MESH-1166-venue-tape-protected.patch";
const CLOCK_BOUND: &str =
    "docs/archive/blueprint/lanes/wave1204-B136-R12-MESH-1166-clock-bound-protected.patch";
const DEV: &str = "infrastructure/environments/dev/terraform.tfvars";

fn git(dir: &Path, args: &[&str]) -> bool {
    let archived = match (args.first(), args.last()) {
        (Some(&"apply"), Some(patch)) => qip_acceptance::without_archived_hunks(patch),
        _ => Vec::new(),
    };
    Command::new("git")
        .args(args.iter().take(1))
        .args(archived)
        .args(args.iter().skip(1))
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// A scratch repository holding every file the named patches touch, copied
/// from the tree, with the patches applied in order. Each patch is copied in
/// full from the repository, so a stale hunk fails here.
fn release(patches: &[&str]) -> PathBuf {
    let root = repository_root();
    let dir = std::env::temp_dir().join(format!(
        "qip-mesh-1166-{}-{}",
        std::process::id(),
        patches.len()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    assert!(git(&dir, &["init", "-q"]), "git init");
    for patch in patches {
        let text = std::fs::read_to_string(root.join(patch))
            .unwrap_or_else(|error| panic!("{patch}: {error}"));
        for line in text.lines() {
            if let Some(path) = line.strip_prefix("+++ b/") {
                let path = path.split('\t').next().unwrap_or(path);
                let target = dir.join(path);
                if target.exists() {
                    continue;
                }
                let source = qip_acceptance::patch_source(&root, path);
                if !source.exists() {
                    continue;
                }
                std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
                std::fs::copy(&source, &target).expect("copy into scratch");
            }
        }
    }
    for patch in patches {
        let path = root.join(patch).display().to_string();
        assert!(
            git(&dir, &["apply", "--check", &path]) && git(&dir, &["apply", &path]),
            "{patch} does not apply after the patches before it"
        );
    }
    dir
}

/// The clock bound patch applies after the peer-mesh patch and the venue tape
/// patch, puts `clock_bound_ms` on both nodes inside `peer_mesh`, and the
/// value it states is the one `scripts/post-deploy/clock-bound.py` computes
/// from the committed samples.
///
/// Mutations: change `clock_bound_ms` in the patch to a value the script does
/// not print and the equality fails; change one sample's offsets past the
/// bound and the computed figure changes; drop the clock hunk and the field
/// is absent.
#[test]
fn the_clock_bound_patch_applies_after_the_chain_and_states_the_p99_of_the_committed_samples() {
    let root = repository_root();
    let script = root.join("scripts/post-deploy/clock-bound.py");
    let output = Command::new("python3")
        .arg(&script)
        .output()
        .expect("python3 runs the clock-bound script");
    assert!(
        output.status.success(),
        "clock-bound.py failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let printed = String::from_utf8(output.stdout).expect("the script prints UTF-8");
    let bound: i64 = printed
        .split("clock_bound_ms=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("clock-bound.py printed no clock_bound_ms=<n>: {printed:?}"));
    assert!(
        (1..=1000).contains(&bound),
        "the computed bound {bound} ms is outside 1..=1000, which qip-edge-node refuses"
    );
    let samples = root.join("data/clock-bound/dev-peer-mesh-samples.jsonl");
    let lines = std::fs::read_to_string(&samples)
        .expect("the committed samples file")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    assert_eq!(
        lines, 5760,
        "the committed samples are not 24 h at every 15 s (5760 samples)"
    );

    let dir = release(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        NODE_PLAN,
        PEER_MESH,
        VENUE_TAPE,
        CLOCK_BOUND,
    ]);
    let dev = std::fs::read_to_string(dir.join(DEV)).expect("dev tfvars");
    let nodes = ["newyork-1", "chicago-1"].map(|id| {
        let open = format!("\n  \"{id}\" = {{\n");
        let start = dev
            .find(&open)
            .unwrap_or_else(|| panic!("the release declares no {id} node"))
            + 1;
        let end = start
            + dev[start..]
                .find("\n  }\n")
                .expect("the node block closes at map depth")
            + "\n  }\n".len();
        dev[start..end].to_string()
    });
    for (node, block) in ["newyork-1", "chicago-1"].into_iter().zip(nodes) {
        let value = block
            .lines()
            .find_map(|line| {
                let line = line.split('#').next().unwrap_or("").trim();
                let rest = line.strip_prefix("clock_bound_ms")?;
                let rest = rest.trim_start().strip_prefix('=')?;
                Some(rest.trim().to_string())
            })
            .unwrap_or_else(|| {
                panic!("{node}'s peer_mesh sets no clock_bound_ms in the patched tfvars")
            });
        assert_eq!(
            value,
            bound.to_string(),
            "{node}'s clock_bound_ms is {value}, and the script computes {bound} from the committed samples"
        );
        let mesh = block
            .find("peer_mesh = {")
            .map(|at| &block[at..])
            .expect("the node sets a peer mesh");
        assert!(
            mesh.contains(&format!("clock_bound_ms = {bound}")),
            "{node}'s clock_bound_ms is not inside its peer_mesh map"
        );
        // With the bound written the pair no longer relies on the 5 ms default.
        assert!(
            !block.contains("clock_bound_ms is left to the binary's default"),
            "{node} still says its clock bound is the default after the clock-bound patch"
        );
    }

    // The venue tape patch puts the committed market source and register on
    // both nodes, with paths and sources that exist in the repository.
    for node in ["newyork-1", "chicago-1"] {
        let open = format!("\n  \"{node}\" = {{\n");
        let start = dev.find(&open).expect("node declared") + 1;
        let end = start + dev[start..].find("\n  }\n").expect("node closes") + 4;
        let block = &dev[start..end];
        for (field, expected) in [
            ("venue_tape_path", "/etc/qip/venue-tape.jsonl"),
            (
                "venue_tape_source",
                "backend/crates/apps/qip-edge-node/fixtures/dev-venue-tape.jsonl",
            ),
            ("listing_register_path", "/etc/qip/listing-register.json"),
            ("listing_register_source", "data/edge/listing-register.json"),
        ] {
            let line = block
                .lines()
                .find(|line| line.trim_start().starts_with(field))
                .unwrap_or_else(|| panic!("{node} sets no {field}"));
            assert!(
                line.contains(&format!("\"{expected}\"")),
                "{node}'s {field} does not name {expected}: {line}"
            );
        }
    }
    for source in [
        "backend/crates/apps/qip-edge-node/fixtures/dev-venue-tape.jsonl",
        "data/edge/listing-register.json",
    ] {
        assert!(
            root.join(source).is_file(),
            "the patched dev tfvars names {source}, which is not committed"
        );
    }
    // The register's references are the committed SIMULATED / paper records,
    // by path and SHA-256.
    let register: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("data/edge/listing-register.json")).expect("register"),
    )
    .expect("the listing register parses");
    let permissions = register["permissions"]
        .as_array()
        .expect("the register holds permissions");
    assert_eq!(permissions.len(), 9, "three actions x three authorities");
    for row in permissions {
        let reference = row["reference"].as_str().expect("a reference");
        let (path, hash) = reference.split_once("#sha256=").expect("path#sha256=hex");
        let body = std::fs::read(root.join(path))
            .unwrap_or_else(|error| panic!("{path}: the cited record is not committed: {error}"));
        let actual = qip_core::sha256_hex(&body);
        assert_eq!(
            actual, hash,
            "{path} hashes to {actual}, not to the {hash} the register cites"
        );
        let record: serde_json::Value = serde_json::from_slice(&body).expect("the record parses");
        assert_eq!(record["posture"], "SIMULATED / paper", "{path}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
