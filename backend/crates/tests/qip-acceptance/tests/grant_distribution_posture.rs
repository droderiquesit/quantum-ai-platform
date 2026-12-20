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
//!
//! Decision 33.441 accepts the posture in writing. The scan covers every file
//! under `infrastructure/` and `.github/`, not only the catalogue's api slice:
//! a price input given to qip-api by a workflow, a module or a tfvars is the
//! same change by another route.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{read, repository_root};

const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";

fn price_inputs() -> Vec<String> {
    let found = qip_acceptance::price_inputs::names();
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

fn files_under(root: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != ".terraform" && name != ".git" {
                files_under(&path, found);
            }
        } else {
            found.push(path);
        }
    }
}

/// Every file under `infrastructure/` and `.github/` except the catalogue,
/// whose workloads share one file and are read by `api_entry`. Any assignment
/// of a price input anywhere else is a price input for a deployment, and the
/// only deployment those names reach through a module or a workflow is the
/// one the file renders.
#[test]
fn no_file_under_infrastructure_or_the_workflows_assigns_a_price_input_to_qip_api() {
    let root = repository_root();
    let names = price_inputs();
    let mut files = Vec::new();
    files_under(&root.join("infrastructure"), &mut files);
    files_under(&root.join(".github"), &mut files);
    let mut scanned = 0;
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // a binary file assigns nothing
        };
        // The catalogue holds every workload's settings in one file. The fast
        // brain and the deep brain legitimately set the connector's source and
        // base URL for their own streams, so those two entries are excluded by
        // their markers; every other line, `locals` and the api entry included,
        // is read, because a price input defined in `locals` and merged into
        // the api entry is the same change by another route.
        let text = if path.ends_with("terraform/catalogue.tf") {
            qip_acceptance::price_inputs::outside_the_brains(&text)
        } else {
            text
        };
        scanned += 1;
        if let Some((line, name)) = qip_acceptance::price_inputs::assignment_of(&text, &names) {
            panic!(
                "{} assigns {name} (`{line}`). A price input reaching qip-api ends decision                  33.441's accepted posture (every grant at the floor, shift unmeasured): \
                 replace the first test in this file with one that a grant after that \
                 input's cycle is measured",
                path.display()
            );
        }
    }
    assert!(
        scanned >= 50,
        "premise: the scan read the infrastructure and workflow files ({scanned})"
    );
}

#[test]
fn the_scan_recognises_every_way_a_price_input_is_assigned_and_no_way_it_is_not() {
    let names = vec![
        "QIP_API_TAPE_PATH".to_string(),
        "QIP_CONNECTOR_SOURCE".to_string(),
    ];
    for assigned in [
        "          QIP_API_TAPE_PATH = \"/data/tape.json\"",
        "      QIP_API_TAPE_PATH: /data/tape.json",
        "QIP_API_TAPE_PATH=/data/tape.json",
        "  { name = \"QIP_CONNECTOR_SOURCE\", value = \"x\" }",
        "  \"QIP_CONNECTOR_SOURCE\": \"x\",",
        "  - name: 'QIP_CONNECTOR_SOURCE'",
        // The name as the unquoted value of a `name:` key, whose own value is
        // on the next line (a container env list, a manifest).
        "      - name: QIP_API_TAPE_PATH",
        "        name: QIP_CONNECTOR_SOURCE",
        "  \"name\": \"QIP_API_TAPE_PATH\",",
        "export QIP_API_TAPE_PATH=/data/tape.json",
        // A trailing comment after the name does not make it a different one,
        // and the flow forms put `name:` inside braces or brackets.
        "      - name: QIP_API_TAPE_PATH # tape",
        "  - { name: QIP_CONNECTOR_SOURCE, value: x }",
        "env: [{name: QIP_API_TAPE_PATH, value: x}]",
    ] {
        assert!(
            qip_acceptance::price_inputs::assignment_of(assigned, &names).is_some(),
            "an assignment was not recognised: {assigned}"
        );
    }
    for harmless in [
        "# QIP_API_TAPE_PATH = \"/data/tape.json\"",
        "    // QIP_CONNECTOR_SOURCE: x",
        "rendered comma-separated as `QIP_CONNECTOR_SOURCE`, and the",
        "error_message = \"a comma would be rendered into QIP_CONNECTOR_SOURCE as two\"",
        "QIP_API_TAPE_PATH_FALLBACK = \"x\"",
        "      - name: QIP_API_TAPE_PATH_FALLBACK",
        "      - name: QIP_API_TAPE_PATH_FALLBACK # x",
        "  - { name: SOMETHING_ELSE, value: QIP_API_TAPE_PATH }",
        "      - name: SOMETHING_ELSE_ENTIRELY",
        "  description: name QIP_API_TAPE_PATH is read by the binary",
    ] {
        assert_eq!(
            qip_acceptance::price_inputs::assignment_of(harmless, &names),
            None,
            "prose or a comment was read as an assignment: {harmless}"
        );
    }
}

// The posture's other half, that the governor narrows a grant it holds no
// distribution reading for at the floor and says so, is a behaviour test in
// qip-survival: `a_governor_with_no_distribution_reading_narrows_a_grant_to_the_floor_and_says_unmeasured`
// (decision 33.441). It replaces a check here that the source contained the
// right words, which a rewording or a dead branch would have satisfied.

/// The catalogue is scanned outside the brains' entries, so a price input
/// defined in a `locals` map and merged into the api entry fails the scan, and
/// the brains' own connector settings do not.
///
/// Mutation: skip `catalogue.tf` in the file scan again (the old behaviour) and
/// a price input planted in the real catalogue's `locals` passes; blank the
/// whole catalogue and this self-test's planted text is not found.
#[test]
fn a_price_input_defined_in_locals_and_merged_into_the_api_entry_is_found_and_the_brains_are_not() {
    use qip_acceptance::price_inputs::{assignment_of, outside_the_brains};
    let names = price_inputs();
    let catalogue = |locals: &str| {
        format!(
            "locals {{\n{locals}}}\nlocals {{\n  cloud_run_catalogue = {{\n    api = {{\n      env = merge(local.api_ledger_env, local.api_feed_env)\n    }}\n    fastbrain = {{\n      env = {{\n        QIP_CONNECTOR_SOURCE = var.market_data_connector.source\n        QIP_CONNECTOR_BASE_URL = var.market_data_connector.base_url\n      }}\n    }}\n    deepbrain = {{\n      env = {{\n        QIP_CONNECTOR_SOURCE = join(\",\", var.deepbrain_connector.sources)\n      }}\n    }}\n  }}\n}}\n"
        )
    };
    assert_eq!(
        assignment_of(&outside_the_brains(&catalogue("")), &names),
        None,
        "the brains' connector settings were read as qip-api's"
    );
    let planted = catalogue("  api_feed_env = {\n    QIP_API_TAPE_PATH = \"/x\"\n  }\n");
    let found = assignment_of(&outside_the_brains(&planted), &names);
    assert!(
        found.is_some_and(|(line, name)| name == "QIP_API_TAPE_PATH" && line.contains("/x")),
        "a price input defined in locals and merged into the api entry was not found"
    );
}

/// A price input planted in a `locals` block that comes **after** the
/// catalogue is found, not only one before it. The deep brain is the last entry
/// of the catalogue; if its end marker were the end of the text, everything after
/// the catalogue would be blanked with it and a later `locals` merged into the
/// api entry would pass.
///
/// Mutation: make `outside_the_brains`' end for the deep brain `text.len()`;
/// this fails.
#[test]
fn a_price_input_planted_in_a_locals_after_the_catalogue_is_found() {
    use qip_acceptance::price_inputs::{assignment_of, outside_the_brains};
    let names = price_inputs();
    let catalogue = "locals {\n  cloud_run_catalogue = {\n    api = {\n      env = merge(local.api_feed_env)\n    }\n    fastbrain = {\n      env = {\n        QIP_CONNECTOR_SOURCE = var.a\n      }\n    }\n    deepbrain = {\n      env = {\n        QIP_CONNECTOR_SOURCE = var.b\n      }\n    }\n  }\n}\n\nlocals {\n  api_feed_env = {\n    QIP_API_TAPE_PATH = \"/x\"\n  }\n}\n";
    let found = assignment_of(&outside_the_brains(catalogue), &names);
    assert!(
        found.is_some_and(|(line, name)| name == "QIP_API_TAPE_PATH" && line.contains("/x")),
        "a price input in a locals after the catalogue was not found"
    );
}
