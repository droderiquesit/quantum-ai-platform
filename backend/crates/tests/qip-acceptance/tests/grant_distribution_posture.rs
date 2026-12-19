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

/// Whether `text` assigns one of `names`, and the offending line. An
/// assignment is the name followed by `=` or `:` (HCL, YAML, shell, JSON), or
/// the name as a quoted string, which is how an environment entry is written
/// as `{ name = "..." }`. A name in prose, a description or an error message
/// is not one, and a comment line says why a thing is off rather than setting
/// it.
fn assignment_of<'a>(text: &'a str, names: &[String]) -> Option<(&'a str, String)> {
    text.lines().find_map(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            return None;
        }
        names.iter().find_map(|name| {
            let mut from = 0;
            while let Some(found) = line[from..].find(name.as_str()) {
                let at = from + found;
                let end = at + name.len();
                from = end;
                let before = line[..at].chars().next_back();
                let after = line[end..].chars().next();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    || after.is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    continue; // a longer identifier that contains this one
                }
                let quoted = matches!(before, Some('"' | '\''))
                    && matches!(after, Some('"' | '\''))
                    && before == after;
                let rest = line[end..].trim_start_matches(['"', '\'']).trim_start();
                let sets =
                    rest.starts_with(':') || (rest.starts_with('=') && !rest.starts_with("=="));
                if quoted || sets {
                    return Some((line.trim(), name.clone()));
                }
            }
            None
        })
    })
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
        if path.ends_with("terraform/catalogue.tf") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // a binary file assigns nothing
        };
        scanned += 1;
        if let Some((line, name)) = assignment_of(&text, &names) {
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
    ] {
        assert!(
            assignment_of(assigned, &names).is_some(),
            "an assignment was not recognised: {assigned}"
        );
    }
    for harmless in [
        "# QIP_API_TAPE_PATH = \"/data/tape.json\"",
        "    // QIP_CONNECTOR_SOURCE: x",
        "rendered comma-separated as `QIP_CONNECTOR_SOURCE`, and the",
        "error_message = \"a comma would be rendered into QIP_CONNECTOR_SOURCE as two\"",
        "QIP_API_TAPE_PATH_FALLBACK = \"x\"",
    ] {
        assert_eq!(
            assignment_of(harmless, &names),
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
