//! R12-LEDGER-8138: the production caller of `Platform::observe_ledger_reading`.
//!
//! `qip-ledgerd` serves the ledger's obligations at
//! `GET /api/v1/ledger/obligations`; `qip-api`'s cycle reads them and installs
//! them before it runs. Since R12-LEDGER-8138 the same read names this desk's
//! chain (`?desk_chain=desk-api`) and the ledger answers the position that
//! chain's tail has applied beside the obligations. The cycle then calls
//! `Platform::observe_ledger_reading(obligations, applied_desk_position)`, which
//! refuses a reading behind the last acknowledged ship and tags the source
//! `QipLedgerd`.
//!
//! Both apps are changed by a patch under decision 33.333
//! (`wave1226-R12-LEDGER-8138-obligations-reader-apps.patch`): this test applies
//! it to a scratch copy of the files it names, then reads back the wiring and
//! the guard rows that admit the new call.
//!
//! Mutations: drop `reading.applied_desk_position` from the route's call and
//! the route assertion fails; drop the `tail(chain)` lookup from the ledger's
//! route and the ledgerd assertion fails; restore `observe_ledger_obligations`
//! in the patch's route hunk and the observe_ledger_reading assertion fails.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

const PATCH: &str =
    "docs/archive/blueprint/lanes/wave1226-R12-LEDGER-8138-obligations-reader-apps.patch";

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

/// A scratch repository holding the files the patch names, as the tree has
/// them, with the patch applied.
fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-ledger-obligations-reader-{label}-{}",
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
fn the_obligations_reader_patch_applies_and_wires_the_applied_desk_chain_position_into_observe_ledger_reading()
 {
    let dir = scratch("apply");
    let patch = root().join(PATCH);
    assert!(
        git(&dir, &["apply", "--check", &patch.display().to_string()]),
        "the obligations-reader patch does not apply to the tree it names"
    );
    assert!(
        git(&dir, &["apply", &patch.display().to_string()]),
        "the obligations-reader patch does not apply"
    );

    let reader = read(
        &dir,
        "backend/crates/apps/qip-api/src/ledger_obligations.rs",
    );
    assert!(
        reader.contains("pub fn read_with_position(")
            && reader.contains("DESK_CHAIN_QUERY")
            && reader.contains("applied_desk_position: Option<u64>")
            && reader.contains("crate::DESK_CHAIN"),
        "qip-api's reader does not name this desk's chain or decode the applied position"
    );
    let routes = read(&dir, "backend/crates/apps/qip-api/src/routes.rs");
    assert!(
        routes.contains("reader.read_with_position(now)")
            && routes.contains("platform.observe_ledger_reading(")
            && routes.contains("reading.obligations")
            && routes.contains("reading.applied_desk_position"),
        "qip-api's cycle does not hand the applied desk-chain position to \
         Platform::observe_ledger_reading"
    );
    let ledgerd = read(&dir, "backend/crates/apps/qip-ledgerd/src/read_api.rs");
    assert!(
        ledgerd.contains("query_param(\"desk_chain\")")
            && ledgerd.contains("self.store.tail(chain)?")
            && ledgerd.contains("applied_desk_position"),
        "qip-ledgerd's obligations route does not report the chain's applied position"
    );
    let api_test = read(
        &dir,
        "backend/crates/apps/qip-api/tests/ledger_obligations.rs",
    );
    assert!(
        api_test.contains("desk_chain=desk-api")
            && api_test.contains("LedgerReadingSource::QipLedgerd"),
        "the caller's test does not ask for the desk chain or hold the reading's source"
    );
    for (file, needle) in [
        (
            "backend/crates/tests/qip-acceptance/tests/api_boundary.rs",
            "\"observe_ledger_reading\",",
        ),
        (
            "backend/crates/tests/qip-acceptance/tests/terraform_contract.rs",
            "\"observe_ledger_reading\",",
        ),
        (
            "backend/crates/tests/qip-acceptance/tests/pledge_source.rs",
            "names(&routes, \"observe_ledger_reading\")",
        ),
    ] {
        assert!(
            read(&dir, file).contains(needle),
            "the patch does not update the guard row in {file}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
