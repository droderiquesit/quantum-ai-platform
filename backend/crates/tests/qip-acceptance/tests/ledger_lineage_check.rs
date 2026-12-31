//! R12-LEDGER-5014: the deployed-ledger lineage check's spec is mutation-held.
//!
//! The lineage post-deploy check (`scripts/game-day/ledger-lineage-check.mjs`,
//! decisions 33.442 and 33.453) reads the fill-events route on the execution
//! node and decodes the node's `ledger-read` answer (status, content-type,
//! bytes) before walking the export. Its spec passes. This test proves the
//! spec is not vacuous for the three adjacent behaviours a reader named:
//!
//! * a ledger read that falls back to `--events` or an empty array when the
//!   node coordinates are missing (the node-less fallback);
//! * a route that answers the ledger's operations rather than fill events;
//! * a second decoder of the ledger-read output, which would let a one-line or
//!   alias evasion of the node's GET-only read turn a refused read into a
//!   "no fills" answer.
//!
//! Each mutation is a small text edit of the script in a scratch copy of the
//! files the spec reads, and must make the named spec test fail. The committed
//! tree is not modified.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_acceptance::repository_root;
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPT: &str = "scripts/game-day/ledger-lineage-check.mjs";
const SPEC: &str = "scripts/game-day/ledger-lineage-check.spec.mjs";
const VARIABLES: &str = "infrastructure/terraform/modules/execution-node/variables.tf";
const STARTUP: &str = "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
const NODE_LEDGER_READ: &str =
    "docs/archive/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch";

const NODE_LESS_TEST: &str =
    "a ledger read without its node coordinates falls back to nothing and spawns nothing";
const OPERATIONS_TEST: &str =
    "a route that answers operations instead of fill events is malformed, not held";
const ONCE_TEST: &str =
    "the ledger-read output is decoded once and a body that imitates it is only a body";

const NODE_LESS_HEAD_OLD: &str = r#"  if (args.ledger) {
    if (!args.node || !args.zone || !args.project || !args.serverName) throw new Error("--ledger needs --node, --zone, --project and --server-name");
    const fetched = readLedgerViaNode({ node: args.node, zone: args.zone, project: args.project, ledger: args.ledger, serverName: args.serverName, read: "fill-events" }, spawn);"#;
const NODE_LESS_HEAD_NEW: &str = r#"  if (args.ledger) {
    if (!args.node || !args.zone || !args.project || !args.serverName) {
      events = [];
    } else {
    const fetched = readLedgerViaNode({ node: args.node, zone: args.zone, project: args.project, ledger: args.ledger, serverName: args.serverName, read: "fill-events" }, spawn);"#;
const NODE_LESS_TAIL_OLD: &str = r#"    try {
      events = JSON.parse(fetched.body);
    } catch {
      events = undefined;
    }
  } else {"#;
const NODE_LESS_TAIL_NEW: &str = r#"    try {
      events = JSON.parse(fetched.body);
    } catch {
      events = undefined;
    }
    }
  } else {"#;
const OPERATIONS_OLD: &str = r#"  if (!source || typeof source !== "object") return [`${at}: no source, so nothing to walk back from`];"#;
const OPERATIONS_NEW: &str = r#"  if (!source || typeof source !== "object") return [];"#;
const ONCE_OLD: &str =
    r#"  return { ok: true, status: Number(match[1]), contentType: match[2], body };"#;
const ONCE_NEW: &str = r#"  if (body.startsWith("ledger-read:")) { const again = body.match(/^ledger-read: status (\d{3})\nledger-read: content-type ([^\n]*)\nledger-read: bytes (\d+)\n/); if (again) return { ok: true, status: Number(again[1]), contentType: again[2], body: body.slice(again[0].length) }; }
  return { ok: true, status: Number(match[1]), contentType: match[2], body };"#;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("qip-lineage-spec-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

fn copy_into(root: &Path, dir: &Path, files: &[&str]) {
    for file in files {
        let target = dir.join(file);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(root.join(file), target).unwrap();
    }
}

/// Run the spec in the scratch tree and return whether node exited 0 and its
/// TAP output.
fn run_spec(dir: &Path) -> (bool, String) {
    let run = Command::new("node")
        .args(["--test", "--test-reporter=tap", SPEC])
        .current_dir(dir)
        .env_remove("NODE_TEST_CONTEXT")
        .env_remove("NODE_OPTIONS")
        .output()
        .expect("node runs");
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    (run.status.success(), out)
}

fn tap_count(out: &str, prefix: &str) -> usize {
    out.lines()
        .find_map(|line| line.strip_prefix(prefix))
        .and_then(|count| count.trim().parse().ok())
        .unwrap_or(0)
}

fn passed(out: &str, name: &str) -> bool {
    out.lines()
        .any(|line| line.starts_with("ok ") && line.contains(name))
}

fn failed(out: &str, name: &str) -> bool {
    out.lines()
        .any(|line| line.starts_with("not ok") && line.contains(name))
}

fn assert_mutation_fires(scratch: &Scratch, mutated: &str, name: &str) {
    std::fs::write(scratch.0.join(SCRIPT), mutated).unwrap();
    let (ok, out) = run_spec(&scratch.0);
    assert!(
        !ok,
        "the mutation passed the spec where `{name}` should fail:\n{out}"
    );
    assert!(
        failed(&out, name),
        "the mutation failed the spec, but not at `{name}`:\n{out}"
    );
}

#[test]
fn the_lineage_check_spec_passes_and_the_three_adjacent_mutations_fire() {
    let root = repository_root();
    let scratch = scratch();
    copy_into(&root, &scratch.0, &[SCRIPT, SPEC, VARIABLES, STARTUP]);
    let original = std::fs::read_to_string(root.join(SCRIPT)).unwrap();

    // The node prints three header lines before the body; the script decodes
    // exactly that shape, and one decoder reads it once.
    let patch = std::fs::read_to_string(root.join(NODE_LEDGER_READ)).unwrap();
    assert!(
        patch.contains(
            r#""ledger-read: status {}\nledger-read: content-type {}\nledger-read: bytes {}\n""#
        ),
        "the node read no longer prints the three header lines the check decodes"
    );
    assert_eq!(
        original.matches("ledger-read: status ").count(),
        1,
        "the script has more than one decoder of the ledger-read header"
    );

    // The committed spec passes and runs all its tests.
    let (ok, out) = run_spec(&scratch.0);
    assert!(
        ok && out.contains("# fail 0"),
        "the lineage check spec fails on the committed files:\n{out}"
    );
    let tests = tap_count(&out, "# tests ");
    let pass = tap_count(&out, "# pass ");
    assert!(
        tests >= 27 && pass == tests,
        "premise: the spec ran its tests ({tests} tests, {pass} passed):\n{out}"
    );
    for name in [NODE_LESS_TEST, OPERATIONS_TEST, ONCE_TEST] {
        assert!(
            passed(&out, name),
            "the spec no longer runs and passes `{name}`:\n{out}"
        );
    }

    // Mutation 1: a ledger read with missing node coordinates falls through
    // to an empty export instead of refusing.
    let node_less = original
        .replacen(NODE_LESS_HEAD_OLD, NODE_LESS_HEAD_NEW, 1)
        .replacen(NODE_LESS_TAIL_OLD, NODE_LESS_TAIL_NEW, 1);
    assert_ne!(
        node_less, original,
        "premise: the node-less mutation matched the script"
    );
    assert_mutation_fires(&scratch, &node_less, NODE_LESS_TEST);

    // Mutation 2: a body of operations (no lineage source) is accepted as
    // held instead of being refused as malformed.
    assert!(
        original.contains(OPERATIONS_OLD),
        "premise: the operations mutation site is in the script"
    );
    let operations = original.replacen(OPERATIONS_OLD, OPERATIONS_NEW, 1);
    assert_ne!(operations, original);
    assert_mutation_fires(&scratch, &operations, OPERATIONS_TEST);

    // Mutation 3: a second decoder reads a body that imitates the answer, so
    // the nested status changes the verdict.
    assert!(
        original.contains(ONCE_OLD),
        "premise: the second-decoder mutation site is in the script"
    );
    let once = original.replacen(ONCE_OLD, ONCE_NEW, 1);
    assert_ne!(once, original);
    assert_mutation_fires(&scratch, &once, ONCE_TEST);

    // Restoring the committed script passes again.
    std::fs::write(scratch.0.join(SCRIPT), &original).unwrap();
    let (ok, out) = run_spec(&scratch.0);
    assert!(
        ok && out.contains("# fail 0"),
        "the restored spec fails:\n{out}"
    );
}
