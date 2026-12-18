//! R12-ARCH-9012: the intelligence platform is decomposed into independently
//! scalable services, and the decomposition is the three central brains.
//!
//! The requirement's check is an inspection: "each named cognitive service is
//! a separately deployable binary with its own scaling settings". The named
//! services are `qip-api`, `qip-fastbrain` and `qip-deepbrain`, composed over
//! `qip-kernel` (the decision record is the ADR drafted in
//! `docs/blueprint/lanes/wave1204-B132-adr-specialist-brain-decomposition.md`
//! and numbered by the orchestrator; decision 33.13). This suite is what makes
//! the inspection repeatable and what makes a *fourth* split a reviewed
//! change rather than an unnoticed one: the catalogue's binary set must equal
//! the three, so a new central service that is not in an ADR fails here.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::fs;

const BRAINS: [&str; 3] = ["api", "fastbrain", "deepbrain"];

fn read(relative: &str) -> String {
    let path = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `binary = "qip-..."` names the catalogue declares, comments excluded.
fn catalogue_binaries() -> BTreeSet<String> {
    read("infrastructure/terraform/catalogue.tf")
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let (key, value) = l.split_once('=')?;
            (key.trim() == "binary").then(|| value.trim().trim_matches('"').to_string())
        })
        .collect()
}

/// An integer field read from a RunService manifest line such as `  maxInstanceCount: 3`.
fn field(manifest: &str, name: &str) -> Option<u32> {
    manifest.lines().find_map(|l| {
        l.trim()
            .strip_prefix(&format!("{name}:"))?
            .trim()
            .parse()
            .ok()
    })
}

#[test]
fn the_catalogues_central_binaries_are_exactly_the_three_brains() {
    let found = catalogue_binaries();
    let expected: BTreeSet<String> = BRAINS.iter().map(|b| format!("qip-{b}")).collect();
    assert!(
        !found.is_empty(),
        "premise: the catalogue was read and declares binaries"
    );
    assert_eq!(
        found, expected,
        "a central service was added or removed without the ADR that decomposition decision 33.13 says a split requires"
    );
}

#[test]
fn each_brain_is_its_own_binary_crate_composed_over_the_kernel() {
    for brain in BRAINS {
        let manifest = read(&format!("backend/crates/apps/qip-{brain}/Cargo.toml"));
        assert!(
            manifest.contains("[[bin]]"),
            "qip-{brain} declares no binary of its own"
        );
        assert!(
            manifest
                .lines()
                .any(|l| l.trim_start().starts_with("qip-kernel")),
            "qip-{brain} is not composed over qip-kernel"
        );
        let main = read(&format!("backend/crates/apps/qip-{brain}/src/main.rs"));
        assert!(main.contains("fn main"), "qip-{brain} has no entry point");
    }
}

#[test]
fn each_brain_is_a_separately_deployed_service_with_its_own_scaling_and_limits() {
    let mut scaling = BTreeSet::new();
    for brain in BRAINS {
        let manifest = read(&format!("infrastructure/gitops/envs/dev/{brain}.yaml"));
        assert!(
            manifest.contains("kind: RunService"),
            "{brain}.yaml is not a RunService"
        );
        assert!(
            manifest.contains(&format!("name: qip-dev-{brain}")),
            "{brain}.yaml names another service"
        );
        assert!(
            manifest.contains(&format!("image: qip-{brain}")),
            "{brain}.yaml runs another binary's image"
        );
        let min = field(&manifest, "minInstanceCount")
            .unwrap_or_else(|| panic!("{brain}: no minInstanceCount, so no scaling of its own"));
        let max = field(&manifest, "maxInstanceCount")
            .unwrap_or_else(|| panic!("{brain}: no maxInstanceCount, so no scaling of its own"));
        let concurrency = field(&manifest, "maxInstanceRequestConcurrency").expect("concurrency");
        assert!(
            max >= min && max >= 1,
            "{brain}: scaling bounds {min}..{max} are not a range"
        );
        assert!(
            manifest.contains("limits:")
                && manifest.contains("cpu:")
                && manifest.contains("memory:"),
            "{brain}: no resource limits of its own"
        );
        scaling.insert((min, max, concurrency));
    }
    assert!(
        scaling.len() >= 2,
        "all three brains carry identical scaling settings, so they are not scaled independently: {scaling:?}"
    );
}
