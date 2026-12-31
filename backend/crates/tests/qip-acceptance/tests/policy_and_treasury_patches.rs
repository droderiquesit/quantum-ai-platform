//! R12-RISK-4101 and R12-CAPITAL-1098: the qip-api app changes ship as
//! release-step patches under decision 33.333.
//!
//! * `wave1226-R12-RISK-4101-policy-sources-apps.patch` makes qip-api read the
//!   operator's declared build-set and credential-schedule files at start-up
//!   and stamp them into every policy payload.
//! * `wave1226-R12-CAPITAL-1098-central-treasury-read-apps.patch` applies
//!   after `wave1226-R12-LEDGER-8138-obligations-reader-apps.patch`: it reads
//!   the central treasury's balance beside the obligations and arms
//!   `Platform::require_funded_grants` only together with that read.
//!
//! Each test applies the patch(es) to a scratch repository holding the files
//! the patch names, then reads back the wiring. Mutation: drop a hunk from a
//! patch and the matching read-back assertion fails.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

const POLICY_PATCH: &str =
    "docs/archive/blueprint/lanes/wave1226-R12-RISK-4101-policy-sources-apps.patch";
const OBLIGATIONS_PATCH: &str =
    "docs/archive/blueprint/lanes/wave1226-R12-LEDGER-8138-obligations-reader-apps.patch";
const TREASURY_PATCH: &str =
    "docs/archive/blueprint/lanes/wave1226-R12-CAPITAL-1098-central-treasury-read-apps.patch";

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

/// A scratch repository holding the tree files a patch names.
fn scratch(label: &str, patches: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-policy-treasury-patches-{label}-{}",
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
fn the_policy_sources_patch_applies_and_declares_the_build_and_credential_sources() {
    let dir = scratch("policy", &[POLICY_PATCH]);
    apply(&dir, POLICY_PATCH);

    let sources = read(&dir, "backend/crates/apps/qip-api/src/policy_sources.rs");
    assert!(
        sources.contains(
            "pub const ACCEPTABLE_BUILDS_PATH_VARIABLE: &str = \"QIP_ACCEPTABLE_BUILDS_PATH\""
        ) && sources.contains(
            "pub const VENUE_CREDENTIALS_PATH_VARIABLE: &str = \"QIP_VENUE_CREDENTIALS_PATH\""
        ) && sources.contains("declare_acceptable_builds")
            && sources.contains("declare_venue_credentials"),
        "the policy sources module does not read and declare the two operator files"
    );
    let main = read(&dir, "backend/crates/apps/qip-api/src/main.rs");
    assert!(
        main.contains("declare_policy_sources(&mut platform"),
        "qip-api's composition root does not declare the policy sources at start-up"
    );
    let mesh = read(&dir, "backend/crates/apps/qip-api/src/mesh.rs");
    assert!(
        mesh.contains("payload.acceptable_builds = platform.acceptable_builds_slot(now)")
            && mesh.contains("payload.venue_credentials = platform.venue_credentials_slot(now)"),
        "the policy payload builder does not ship the declared build set and credential schedule"
    );
    let wiring = read(
        &dir,
        "backend/crates/tests/qip-acceptance/tests/manifest_wiring.rs",
    );
    assert!(
        wiring.contains("\"QIP_ACCEPTABLE_BUILDS_PATH\"")
            && wiring.contains("\"QIP_VENUE_CREDENTIALS_PATH\""),
        "manifest_wiring does not argue why neither declared file is set by a deployment"
    );
    let test = read(&dir, "backend/crates/apps/qip-api/tests/policy_sources.rs");
    assert!(
        test.contains(
            "declared_files_become_produced_slots_in_the_payload_and_unset_leaves_them_unproduced"
        ) && test.contains(
            "a_named_unreadable_or_malformed_file_stops_start_up_and_leaves_the_slot_unproduced"
        ),
        "the policy-sources test does not hold the produced/unproduced/unreadable cases"
    );
}

#[test]
fn the_central_treasury_read_patch_applies_after_the_obligations_patch_and_arms_funded_grants() {
    let dir = scratch("treasury", &[OBLIGATIONS_PATCH, TREASURY_PATCH]);
    apply(&dir, OBLIGATIONS_PATCH);
    apply(&dir, TREASURY_PATCH);

    let reader = read(
        &dir,
        "backend/crates/apps/qip-api/src/ledger_obligations.rs",
    );
    assert!(
        reader.contains("pub const CENTRAL_TREASURY_ACCOUNT: &str = \"treasury:central\"")
            && reader.contains("pub fn read_central_treasury_balance(")
            && reader
                .contains("/api/v1/ledger/balance?account={CENTRAL_TREASURY_ACCOUNT}&unit={UNIT}")
            && reader.contains("pub fn arm_funded_grants(")
            && reader.contains("platform.require_funded_grants()"),
        "the reader does not read the central treasury balance or arm funded grants with it"
    );
    let routes = read(&dir, "backend/crates/apps/qip-api/src/routes.rs");
    assert!(
        routes.contains("reader.read_central_treasury_balance()")
            && routes.contains("platform.observe_central_treasury_balance(")
            && routes.contains("reading.applied_desk_position"),
        "qip-api's cycle does not install the central treasury balance under the lag rule"
    );
    let main = read(&dir, "backend/crates/apps/qip-api/src/main.rs");
    assert!(
        main.contains("arm_funded_grants(&mut platform, &ledger_obligations)"),
        "qip-api's composition root does not arm funded grants together with the ledger read"
    );
    let test = read(
        &dir,
        "backend/crates/apps/qip-api/tests/ledger_obligations.rs",
    );
    assert!(
        test.contains("qip_apis_cycle_reads_and_installs_the_central_treasury_balance_and_the_grant_refusal_is_armed_only_with_a_ledger_reader")
            && test.contains("stub_ledger_answering"),
        "the ledger obligations test does not hold the central treasury read and arming"
    );
}
