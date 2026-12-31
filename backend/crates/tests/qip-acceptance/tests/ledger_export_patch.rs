//! R12-LEDGER-8141: the signed-export patch walks the sharded watermark index.
//!
//! `qip-ledgerd` is an app, so the export job, its `LedgerStore::watermark_chain`
//! support and its tests ship as `wave1204-B27-R12-LEDGER-8141-export-job.patch`
//! (decision 33.333). This test applies that patch to a scratch copy of the
//! files it names and reads back the watermark walk and its tests, so the
//! remaining build item cannot be dropped from the patch unnoticed.
//!
//! Mutations: replace the manifest's `watermark.signature.clone()` with
//! `String::new()` in the patch and the head-signature assertion fails; drop
//! `pub fn watermark_chain` from the store hunk and the walk assertion fails.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

const PATCH: &str = "docs/archive/blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch";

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

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-ledger-export-patch-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        git(&dir, &["init", "-q"]),
        "premise: git initialises a scratch"
    );
    let text = std::fs::read_to_string(root().join(PATCH)).unwrap();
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
    dir
}

fn read(dir: &Path, relative: &str) -> String {
    std::fs::read_to_string(dir.join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

#[test]
fn the_ledger_export_patch_applies_and_walks_the_sharded_watermark_index() {
    let dir = scratch("apply");
    let patch = root().join(PATCH);
    assert!(
        git(&dir, &["apply", "--check", &patch.display().to_string()]),
        "the ledger export patch does not apply to the tree it names"
    );
    assert!(
        git(&dir, &["apply", &patch.display().to_string()]),
        "the ledger export patch does not apply"
    );

    let store = read(&dir, "backend/crates/apps/qip-ledgerd/src/store.rs");
    assert!(
        store.contains("pub fn watermark_chain(")
            && store.contains("watermark.previous_digest != previous.signature")
            && store.contains("the watermark chain is broken"),
        "the store hunk does not walk the sharded watermark index and refuse a broken chain"
    );
    let export = read(&dir, "backend/crates/apps/qip-ledgerd/src/export.rs");
    assert!(
        export.contains("let chain = store.watermark_chain()?;")
            && export.contains("watermark.signature.clone()")
            && export.contains("manifest.watermark_signature")
            && export.contains("the watermark history was replaced"),
        "the export job does not walk the chain, carry the head's signature, or refuse a replaced history"
    );
    let tests = read(&dir, "backend/crates/apps/qip-ledgerd/tests/store.rs");
    for name in [
        "an_export_walks_the_sharded_watermark_index_and_refuses_a_broken_or_replaced_chain",
        "an_export_verifies_against_the_replayed_history_and_a_tampered_or_stale_one_is_refused",
        "ledger_exports_current_state_including_watermarks",
    ] {
        assert!(tests.contains(name), "the patch's tests lost {name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
