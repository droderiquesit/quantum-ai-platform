//! What distribution reading does the deployed qip-api hold when it issues a
//! grant?
//!
//! Decision 33.385 (R12-RISK-4114): a capital grant never takes an unmeasured
//! distribution as calm. A process that holds no reading narrows the grant at
//! `OOD_FLOOR` and records the shift as unmeasured. qip-api measures a
//! distribution only from the price history its own cycle observes, and it
//! observes one only through a tape or a connector. Reader round r77 found the
//! shift narrowing proven only where a test fed it, and asked what the
//! deployment feeds.
//!
//! **This file states the accepted posture and holds it.** The committed
//! catalogue gives qip-api no price input, so a deployed qip-api issues every
//! grant at the floor with the shift marked unmeasured. That is the fail-closed
//! posture the orchestrator accepted until a route exists (a committed tape or
//! connector for qip-api's cycle, or a brain's reading carried over an existing
//! link). The day a price input is committed for qip-api, the first test here
//! fails and names what to do: replace the accepted posture with a test that a
//! grant after that input's cycle is measured.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{read, repository_root};

const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";
const FEED_SOURCE: &str = "backend/crates/apps/qip-api/src/feed.rs";

/// The three settings that give qip-api a price history, from the binary's own
/// constants so the list tracks the source.
fn price_inputs() -> Vec<String> {
    let source = read(FEED_SOURCE);
    let found: Vec<String> = [
        "TAPE_PATH_VARIABLE",
        "CONNECTOR_SOURCE_VARIABLE",
        "CONNECTOR_BASE_URL_VARIABLE",
    ]
    .iter()
    .map(|name| {
        let at = source
            .find(&format!("pub const {name}: &str = \""))
            .unwrap_or_else(|| panic!("feed.rs declares {name}"));
        let rest = &source[at..];
        let start = rest.find('"').unwrap() + 1;
        let end = start + rest[start..].find('"').unwrap();
        rest[start..end].to_string()
    })
    .collect();
    assert_eq!(
        found.len(),
        3,
        "premise: the binary names three price inputs"
    );
    found
}

/// The catalogue's `api` entry: from its opening to the next workload's.
fn api_entry() -> String {
    let catalogue = read(CATALOGUE);
    let start = catalogue
        .find("\n    api = {")
        .expect("catalogue.tf declares the api entry");
    let end = start
        + catalogue[start..]
            .find("\n    fastbrain = {")
            .expect("the api entry is followed by the fast brain's");
    catalogue[start..end].to_string()
}

#[test]
fn the_committed_catalogue_gives_qip_api_no_price_input_so_its_grants_issue_unmeasured() {
    let entry = api_entry();
    for name in price_inputs() {
        assert!(
            !entry.contains(&name),
            "catalogue.tf now sets {name} for qip-api. A deployed qip-api then holds a price \
             history and measures a distribution, so decision 33.385's accepted posture (every \
             grant issued at the floor, shift unmeasured) no longer describes it: replace this \
             test with one that a grant after that input's cycle is measured"
        );
    }
}

#[test]
fn no_committed_environment_names_a_price_input_for_qip_api() {
    let environments = repository_root().join("infrastructure/environments");
    let mut seen = 0;
    for entry in std::fs::read_dir(&environments).unwrap() {
        let tfvars = entry.unwrap().path().join("terraform.tfvars");
        let Ok(text) = std::fs::read_to_string(&tfvars) else {
            continue;
        };
        // Comments say why a thing is off; only a line that sets one counts.
        let text: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        seen += 1;
        for name in price_inputs() {
            assert!(
                !text.contains(&name),
                "{} names {name}; see the first test in this file",
                tfvars.display()
            );
        }
    }
    assert!(
        seen >= 3,
        "premise: the scan read the environments' tfvars ({seen})"
    );
}

/// The posture's other half: the confidence governor really does narrow a grant
/// it holds no distribution reading for, at the floor, and says so. Read from
/// the source so a change to either the floor rule or its wording shows here.
#[test]
fn the_governor_narrows_an_unmeasured_grant_at_the_floor_and_says_so() {
    let source = read("backend/crates/services/qip-survival/src/confidence.rs");
    assert!(
        source.contains("if !self.distribution_measured {")
            && source.contains("multiplier: OOD_FLOOR,")
            && source.contains("the shift is unmeasured"),
        "decision 33.385's unmeasured contraction is not in decide_for_grant"
    );
}
