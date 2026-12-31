//! The `model-pack-publish.yml` patches publish a reflex package from its own
//! reviewed path and a model pack from its own, never the other's
//! (R12-REASON-7203, decisions 33.225 and 33.259, lane B133).
//!
//! `t5-04-R12-REASON-7203.patch` added the `kind` input and the reflex-package
//! signing branches but left the path check on `data/model-packs/`, so a
//! reflex package was refused before it reached them. The companion patch
//! splits the check by kind. The workflow is a protected path, so this reads
//! the two patches, not the live file, and runs the companion's shell
//! fragment under bash.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::process::Command;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const T504: &str = "docs/archive/blueprint/lanes/t5-04-R12-REASON-7203.patch";
const COMPANION: &str =
    "docs/archive/blueprint/lanes/wave1204-B133-R12-REASON-7203-reflex-path-protected.patch";

/// The path check as the companion leaves it: the workflow hunk's context and
/// added lines, from the `kind` branch to the second `fi`, unindented.
fn path_check() -> String {
    let patch = read(COMPANION);
    // The workflow's hunks only: the pin file's hunk below them is the same text.
    let workflow = patch
        .split("diff --git ")
        .nth(1)
        .expect("the workflow hunk");
    let after: Vec<String> = workflow
        .lines()
        .filter(|l| l.starts_with('+') || l.starts_with(' '))
        .filter(|l| !l.starts_with("+++"))
        .map(|l| l[1..].trim_start().to_string())
        .collect();
    let start = after
        .iter()
        .position(|l| l.starts_with("if [ \"$KIND\" = \"reflex-package\" ]"))
        .expect("the kind branch");
    let mut fis = 0;
    let mut end = start;
    for (offset, line) in after[start..].iter().enumerate() {
        if line == "fi" {
            fis += 1;
            if fis == 2 {
                end = start + offset;
                break;
            }
        }
    }
    assert_eq!(
        fis, 2,
        "premise: the branch and the refusal each close with fi"
    );
    after[start..=end].join("\n")
}

fn verdict(kind: &str, pack: &str) -> bool {
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "set -euo pipefail\n{}",
            path_check().replace("exit 1", "exit 7")
        ))
        .env("KIND", kind)
        .env("PACK", pack)
        .output()
        .unwrap();
    match out.status.code() {
        Some(0) => true,
        Some(7) => false,
        other => panic!(
            "the fragment did not run: {other:?} {}",
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// Mutation: make the reflex branch's pattern `data/model-packs/` — the first
/// assertion fails; drop the else branch's pattern to the reflex directory —
/// the third fails.
#[test]
fn each_kind_is_published_from_its_own_reviewed_path_and_not_the_others() {
    assert!(verdict(
        "reflex-package",
        "data/reflex-packages/gap-fill.json"
    ));
    assert!(verdict("model-pack", "data/model-packs/alpha-1.json"));
    assert!(!verdict("reflex-package", "data/model-packs/alpha-1.json"));
    assert!(!verdict("model-pack", "data/reflex-packages/gap-fill.json"));
    assert!(!verdict("reflex-package", "data/reflex-packages/../x.json"));
    assert!(!verdict(
        "reflex-package",
        "data/reflex-packages/x.json.sig"
    ));
}

/// Both signing steps of the first patch branch on `reflex-package`, and each
/// branch calls the verb the CLI has: a branch that named a verb `qip
/// reflex-package` lacks would fail only at a live dispatch.
///
/// Mutation: rename `attach-signature` in the first patch's reflex branch —
/// the CLI-verb assertion fails.
#[test]
fn the_signing_branches_call_verbs_qip_reflex_package_serves() {
    let patch = read(T504);
    let cli = read("backend/crates/apps/qip-cli/src/reflex_package.rs");
    let branches = patch.matches("\"$KIND\" = \"reflex-package\"").count();
    assert!(
        branches >= 2,
        "premise: signing-message and attach-signature both branch"
    );
    for verb in ["signing-message", "attach-signature", "verify"] {
        assert!(
            patch.contains(&format!("qip reflex-package {verb}")),
            "the workflow does not call {verb}"
        );
        assert!(
            cli.contains(&format!("\"{verb}\"")),
            "qip reflex-package has no {verb}"
        );
    }
}
