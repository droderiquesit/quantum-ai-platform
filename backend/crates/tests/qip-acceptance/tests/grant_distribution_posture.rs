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

/// Decision 33.508: every place the platform writes its price history is read
/// off `platform.rs`, mapped to its function, and held to a reviewed list, so
/// a write added tomorrow (a seeder, a restore, a loader) is a failure here
/// whatever it is called and however it is reached. The two reviewed writers
/// are `absorb_records`, the one that takes records in, whose public reach is
/// `observe` and `observe_with_lineage` alone; and `apply_corporate_action`,
/// which rewrites history a bar already holds (it is reached by
/// `apply_due_corporate_actions` from the cycle only for an action whose
/// instrument has a bar at or after its ex-date), so its public reach is
/// `run_cycle` alone.
///
/// Mutations: drop `apply_corporate_action` from the allow-list; rename
/// `apply_corporate_action` in `platform.rs` (the writer set no longer equals
/// the list); remove the `.insert(` match from the scan (the real writer
/// `apply_corporate_action` is not found). Each fails it.
/// The check behind the door test, over any source text: the writers equal
/// the reviewed list, the public feeds reaching the writer are `observe...`
/// only, and the corporate-action rewriter is reached by `run_cycle` alone.
/// Returned as an error so a planted source can be shown to fail it.
fn price_history_door_violation(source: &str) -> Result<(), String> {
    use qip_acceptance::price_inputs::{price_history_writers, public_functions_reaching};
    const REVIEWED_WRITERS: [&str; 2] = ["absorb_records", "apply_corporate_action"];
    let writers = price_history_writers(source);
    let reviewed: std::collections::BTreeSet<String> = REVIEWED_WRITERS
        .iter()
        .map(|name| name.to_string())
        .collect();
    if writers != reviewed {
        return Err(format!(
            "the functions that write the price history are not the reviewed list ({writers:?}): \
             a new writer is a new way a price reaches a platform, and qip-api's dormancy scan \
             has not reviewed it"
        ));
    }
    let feeds = public_functions_reaching(source, "absorb_records");
    if !(feeds.contains("observe") && feeds.iter().all(|name| name.starts_with("observe"))) {
        return Err(format!(
            "a public function that is not observe... reaches the feed writer: {feeds:?}"
        ));
    }
    let corporate = public_functions_reaching(source, "apply_corporate_action");
    if corporate != std::collections::BTreeSet::from(["run_cycle".to_string()]) {
        return Err(format!(
            "the corporate-action rewriter is reached from outside by something other than the \
             cycle: {corporate:?}"
        ));
    }
    Ok(())
}

#[test]
fn every_write_to_the_platforms_price_history_is_in_a_reviewed_function_reached_only_through_the_reviewed_doors()
 {
    let source = std::fs::read_to_string(
        qip_acceptance::repository_root().join("backend/crates/runtime/qip-kernel/src/platform.rs"),
    )
    .expect("platform.rs is committed");
    if let Err(failure) = price_history_door_violation(&source) {
        panic!("{failure}");
    }
}

/// R12-RISK-4112, reader r122: a new public method that feeds the price history
/// through a path-qualified call (`Platform::absorb_records`) or a function
/// reference handed on (`.for_each(Self::absorb_records)`) must fail the door
/// check, though it is neither a dot call nor named `observe...`.
///
/// Mutation: restore the `.name(`/`Self::name(`-only reach in
/// `public_functions_reaching` and the planted method is no longer reported, so
/// `expect_err` finds no violation and this test fails.
#[test]
fn a_planted_public_feed_under_another_name_fails_the_price_history_door_check() {
    let source = std::fs::read_to_string(
        qip_acceptance::repository_root().join("backend/crates/runtime/qip-kernel/src/platform.rs"),
    )
    .expect("platform.rs is committed");
    let anchor = "impl Platform {\n";
    for planted in [
        "impl Platform {\n    pub fn warm(&mut self, records: Vec<SensedRecord>) {\n        Platform::absorb_records(self, records);\n    }\n",
        "impl Platform {\n    pub fn warm(&mut self, batches: Vec<Vec<SensedRecord>>) {\n        batches.into_iter().for_each(Self::absorb_records);\n    }\n",
    ] {
        let changed = source.replacen(anchor, planted, 1);
        assert_ne!(
            changed, source,
            "premise: platform.rs has an `impl Platform {{` block"
        );
        let failure = price_history_door_violation(&changed)
            .expect_err("a public feed under another name must fail the door check");
        assert!(
            failure.contains("warm"),
            "the failure names the planted feed: {failure}"
        );
    }
}

/// R12-RISK-4114: the reach scan counts a path-qualified call with any prefix
/// (`Platform::`, `Self::`) and a bare function reference handed on, not only
/// `.name(` and `Self::name(`. A module segment or a longer identifier is not a
/// caller.
///
/// Mutation: restore the `.name(`/`Self::name(`-only rule and the two planted
/// callers go missing while `alias` stays absent.
#[test]
fn the_reach_scan_sees_path_qualified_calls_and_function_references() {
    use qip_acceptance::price_inputs::public_functions_reaching;
    let planted = "impl P {\n    pub fn warm(&mut self, r: R) {\n        Platform::absorb_records(self, r);\n    }\n    pub fn each(&mut self, sets: Vec<R>) {\n        sets.into_iter().for_each(Self::absorb_records);\n    }\n    pub fn alias(&self) -> usize {\n        crate::absorb_records::other() + other::absorb_records_extra()\n    }\n    fn absorb_records(&mut self, r: R) {}\n}\n";
    let found = public_functions_reaching(planted, "absorb_records");
    assert!(
        found.contains("warm") && found.contains("each"),
        "a path-qualified call or a function reference was not seen: {found:?}"
    );
    assert!(
        !found.contains("alias"),
        "a module segment or a longer name was read as a call: {found:?}"
    );
}

/// The writer scan sees a write under any name and by any of its forms, and
/// not a read, a comment or a string.
#[test]
fn the_writer_scan_finds_a_seeder_under_any_name_and_not_a_read() {
    use qip_acceptance::price_inputs::price_history_writers;
    for planted in [
        "impl P {\n    pub fn seed_history(&mut self, o: String, c: Vec<f64>) {\n        self.price_history.insert(o, c);\n    }\n}\n",
        "impl P {\n    pub fn warm(&mut self, o: String) {\n        self.price_history.entry(o).or_default().push(1.0);\n    }\n}\n",
        "impl P {\n    pub fn restore(&mut self, h: H) {\n        self.price_history = h;\n    }\n}\n",
        "impl P {\n    pub fn lend(&mut self) {\n        hand_to(&mut self.price_history);\n    }\n}\n",
        "impl P {\n    pub fn trim(&mut self) {\n        self.price_history\n            .retain(|_, v| !v.is_empty());\n    }\n}\n",
        // A `&mut` borrow through a receiver other than `self`, and one split
        // across a line (reader r122).
        "impl P {\n    pub fn lend_other(p: &mut P) {\n        hand_to(&mut p.price_history);\n    }\n}\n",
        "impl P {\n    pub fn lend_split(&mut self) {\n        hand_to(&mut self\n            .price_history);\n    }\n}\n",
        // Methods that yield a mutable borrow or entry handle.
        "impl P {\n    pub fn span_mut(&mut self) {\n        self.price_history.range_mut(..);\n    }\n}\n",
        "impl P {\n    pub fn occupy(&mut self) {\n        self.price_history.first_entry();\n    }\n}\n",
        // Destructuring binds the field: by name in a pattern, or as `ref mut`.
        "impl P {\n    pub fn take(p: P) {\n        let P { price_history: h, .. } = p;\n        let _ = h;\n    }\n}\n",
        "impl P {\n    pub fn bind(p: &mut P) {\n        let P { ref mut price_history, .. } = *p;\n        price_history.clear();\n    }\n}\n",
    ] {
        assert_eq!(
            price_history_writers(planted).len(),
            1,
            "a write to the price history was not found: {planted}"
        );
    }
    for harmless in [
        "impl P {\n    pub fn read(&self) -> usize {\n        self.price_history.len() + self.price_history.get(\"a\").map_or(0, Vec::len)\n    }\n}\n",
        "impl P {\n    pub fn note(&self) {\n        // self.price_history.insert(o, c);\n        let s = \"self.price_history.insert(o, c)\";\n    }\n}\n",
        "impl P {\n    pub fn same(&self) -> bool {\n        self.price_history == other\n    }\n}\n",
        "impl P {\n    pub fn keys(&self) -> usize {\n        self.price_history.keys().count()\n    }\n}\n",
        // Read-only map methods on the allow-list are not writes.
        "impl P {\n    pub fn bounds(&self) -> Option<(&String, &Vec<f64>)> {\n        self.price_history.first_key_value()\n    }\n}\n",
        "impl P {\n    pub fn span(&self) -> bool {\n        self.price_history.range(\"a\".to_string()..\"b\".to_string()).next().is_some()\n    }\n}\n",
        // A struct literal constructs a new platform; it does not write the
        // history of an existing one.
        "impl P {\n    pub fn fresh() -> P {\n        P { price_history: BTreeMap::new(), other: 0 }\n    }\n}\n",
    ] {
        assert!(
            price_history_writers(harmless).is_empty(),
            "something that does not write the price history was found: {harmless}"
        );
    }
}

/// A `#[cfg(test)]` method among the shipped ones hid every writer below it
/// (R12-RISK-4112/4114, reader r113): the scan cut the file at the first
/// `#[cfg(test)]`, and `desk_ledger_mut` stood at platform.rs:32329, so a
/// `pub fn` that seeded `self.price_history` below it was never read. The scan
/// now blanks the attributed item alone.
///
/// Mutations, run: restore the cut (`split("#[cfg(test)]").next()` ahead of the
/// blanking) and this fails at the planted seeder; move `desk_ledger_mut` back
/// above a shipped method in `platform.rs` and
/// `no_shipped_function_follows_a_test_item_in_the_platform` fails naming the
/// method after it.
#[test]
fn a_test_only_method_above_a_shipped_writer_does_not_hide_it() {
    use qip_acceptance::price_inputs::price_history_writers;
    for planted in [
        "impl P {\n    #[cfg(test)]\n    pub(crate) fn seam(&mut self) -> &mut X {\n        &mut self.x\n    }\n\n    pub fn seed(&mut self, o: String, c: Vec<f64>) {\n        self.price_history.insert(o, c);\n    }\n}\n",
        "impl P {\n    #[cfg(test)]\n    #[allow(dead_code)]\n    fn seam(&self, a: [u8; 4]) {}\n\n    pub fn seed(&mut self, o: String, c: Vec<f64>) {\n        self.price_history.insert(o, c);\n    }\n}\n",
        "#[cfg(test)]\nuse helper::x;\nimpl P {\n    pub fn seed(&mut self, o: String, c: Vec<f64>) {\n        self.price_history.insert(o, c);\n    }\n}\n",
    ] {
        let found = price_history_writers(planted);
        assert!(
            found.contains("seed"),
            "a writer after a test-only item was not found: {planted}"
        );
    }
    // A write that is itself under `#[cfg(test)]` is not shipped, and is not a
    // writer: the blanking removes the item, not everything after it.
    let only_in_tests = "impl P {\n    #[cfg(test)]\n    fn seed(&mut self, o: String, c: Vec<f64>) {\n        self.price_history.insert(o, c);\n    }\n}\n";
    assert!(price_history_writers(only_in_tests).is_empty());
}

/// The placement that hid writers is itself refused in the platform's own
/// source: the seam block is after every shipped method, and the check names
/// the first shipped function that follows a test item.
#[test]
fn no_shipped_function_follows_a_test_item_in_the_platform() {
    use qip_acceptance::price_inputs::shipped_function_after_a_test_item;
    let source = std::fs::read_to_string(
        qip_acceptance::repository_root().join("backend/crates/runtime/qip-kernel/src/platform.rs"),
    )
    .expect("platform.rs is committed");
    assert_eq!(
        shipped_function_after_a_test_item(&source),
        None,
        "a shipped function stands after a #[cfg(test)] item in platform.rs: move the test seam \
         into the block after every shipped method"
    );
    // The check fires on the placement it exists for.
    let planted = "impl P {\n    #[cfg(test)]\n    fn seam(&mut self) {}\n\n    pub fn shipped(&mut self) {}\n}\n";
    assert_eq!(
        shipped_function_after_a_test_item(planted).as_deref(),
        Some("shipped")
    );
    let clean = "impl P {\n    pub fn shipped(&mut self) {}\n}\n#[cfg(test)]\nimpl P {\n    fn seam(&mut self) {}\n}\n";
    assert_eq!(shipped_function_after_a_test_item(clean), None);
}

/// The scans read `platform.rs` alone. A `mod name;` in it, or a `platform/`
/// directory beside it, would put shipped methods in a file they never read.
#[test]
fn the_platform_has_no_submodule_the_writer_scans_would_miss() {
    let root = qip_acceptance::repository_root().join("backend/crates/runtime/qip-kernel/src");
    assert!(
        !root.join("platform").exists(),
        "a platform/ directory exists: its files are outside every platform.rs scan"
    );
    let source = std::fs::read_to_string(root.join("platform.rs")).expect("platform.rs");
    let code = qip_acceptance::price_inputs::code_above_the_tests(&source);
    let declared: Vec<&str> = code
        .lines()
        .map(str::trim)
        .filter(|line| {
            (line.starts_with("mod ")
                || line.starts_with("pub mod ")
                || line.starts_with("pub(crate) mod "))
                && line.ends_with(';')
        })
        .collect();
    assert!(
        declared.is_empty(),
        "platform.rs declares out-of-line modules the scans never read: {declared:?}"
    );
}

/// A function standing right after a reviewed writer is its own function at
/// any indent (reader r117). The scan used to open a function only at exactly
/// four spaces and ran each body to the next such line, so a column-0 `fn`, or
/// an eight-space `fn` in a nested `mod`, placed after a reviewed writer's
/// closing brace was counted into that writer's body and never named.
///
/// Mutation, run: restore the four-space rule in `functions_of` and both
/// planted names go missing (the writer set is only the reviewed one).
#[test]
fn a_writer_at_any_indent_right_after_a_reviewed_writer_is_found_under_its_own_name() {
    use qip_acceptance::price_inputs::{price_history_writers, shipped_function_after_a_test_item};
    for (planted, name) in [
        (
            "impl P {\n    pub fn absorb_records(&mut self) {\n        self.price_history.len();\n    }\n}\nfn seed(p: &mut Platform) { p.price_history.insert(a, b); }\n",
            "seed",
        ),
        (
            "impl P {\n    pub fn apply_corporate_action(&mut self) {\n        self.price_history.len();\n    }\n}\nmod seed {\n    impl Platform {\n        pub fn warm(&mut self) {\n            self.price_history.insert(a, b);\n        }\n    }\n}\n",
            "warm",
        ),
    ] {
        let found = price_history_writers(planted);
        assert!(
            found.contains(name),
            "a writer named {name} standing after a reviewed one was not found: {found:?}"
        );
        assert!(
            !found.contains("absorb_records") && !found.contains("apply_corporate_action"),
            "the reviewed writer was blamed for a body that is not its own: {found:?}"
        );
    }
    // The placement check sees a column-0 and a nested function after a test item.
    for planted in [
        "impl P {\n    #[cfg(test)]\n    fn seam(&mut self) {}\n}\nfn shipped() {}\n",
        "#[cfg(test)]\nfn seam() {}\nmod m {\n        pub fn shipped() {}\n}\n",
    ] {
        assert_eq!(
            shipped_function_after_a_test_item(planted).as_deref(),
            Some("shipped"),
            "a shipped function at another indent was not named: {planted}"
        );
    }
}

/// Decision 33.524, reader r119: the writer scan listed mutating forms and
/// passed every one nobody had listed. Every shape that reader planted is a
/// write here, and every read the platform actually performs is not. Lane B135
/// wrote this on 2026-12-20 and its container was reclaimed before it was
/// committed; run against the scan that replaced it, it found one shape still
/// passing, the shorthand pattern `let Self { price_history, .. } = self`.
///
/// Mutations, run: admit only `:` after the field in `destructured` (the
/// shorthand pattern passes); add `split_off` to `READ_ONLY` (it passes).
#[test]
fn any_reach_of_the_price_history_but_a_named_read_is_a_write() {
    use qip_acceptance::price_inputs::price_history_writers;
    let body = |expression: &str| {
        format!("impl P {{\n    pub fn planted(&mut self) {{\n        {expression}\n    }}\n}}\n")
    };
    for planted in [
        "hand_to(&mut p.price_history);",
        "hand_to(&mut self\n            .price_history);",
        "hand_to(&mut\n  self.price_history);",
        "self.price_history.range_mut(..);",
        "self.price_history.first_entry();",
        "self.price_history.last_entry();",
        "self.price_history.pop_first();",
        "self.price_history.pop_last();",
        "let rest = self.price_history.split_off(\"k\");",
        "let Self { price_history: ph, .. } = self;",
        "let Self { price_history, .. } = self;",
        "let Self { price_history: ref mut ph, .. } = self;",
        "self.price_history = other;",
        "self.price_history.insert(a, b);",
    ] {
        assert_eq!(
            price_history_writers(&body(planted)).len(),
            1,
            "a write to the price history was not found: {planted}"
        );
    }
    for read in [
        "let n = self.price_history.len();",
        "let v = self.price_history.get(\"a\");",
        "let k = self.price_history.keys().count();",
        "let v = self.price_history.values().count();",
        "let v = self.price_history.iter().count();",
        "let v = self.price_history.contains_key(\"a\");",
        "let v = self.price_history.range(..).count();",
        "let v = self.price_history.first_key_value();",
        "let v = self.price_history.last_key_value();",
        "let v = self.price_history.is_empty();",
        "feed(&self.price_history);",
        "let v = &self.price_history[\"a\"];",
        "let same = self.price_history == other;",
        "let book = Book { price_history: &self.price_history };",
        "let platform = Platform { price_history: BTreeMap::new() };",
    ] {
        assert!(
            price_history_writers(&body(read)).is_empty(),
            "a read of the price history was taken for a write: {read}"
        );
    }
    // An identifier that merely contains the name is not the history.
    assert!(price_history_writers(&body("self.price_history_len.push(1);")).is_empty());
}

/// The reach scan counts a path to a watched function as a call, with or
/// without a `(` (decision 33.524): a qualified call
/// (`Platform::absorb_records(self, ..)`), a function handed on
/// (`.for_each(Self::absorb_records)`) and one bound
/// (`let f = Platform::absorb_records`). A longer name that merely begins the
/// same is another function.
///
/// Mutation, run: require a `(` after the path in `public_functions_reaching`;
/// the two forms that hand the function on are no longer counted.
#[test]
fn the_reach_scan_counts_any_path_to_a_watched_function_as_a_call() {
    use qip_acceptance::price_inputs::public_functions_reaching;
    let with = |call: &str| {
        format!(
            "impl P {{\n    fn absorb_records(&mut self) {{}}\n    pub fn feed(&mut self) {{\n        {call}\n    }}\n}}\n"
        )
    };
    for call in [
        "Platform::absorb_records(self, r);",
        "batches.into_iter().for_each(Self::absorb_records);",
        "let f = Platform::absorb_records;",
        "self.absorb_records();",
        "qip_kernel::platform::Platform::absorb_records(self);",
    ] {
        let reached = public_functions_reaching(&with(call), "absorb_records");
        assert!(
            reached.contains("feed"),
            "a path to the watched function was not counted: {call}"
        );
    }
    let other = public_functions_reaching(
        &with("Platform::absorb_records_more(self);"),
        "absorb_records",
    );
    assert!(
        other.is_empty(),
        "a longer name was taken for the watched one: {other:?}"
    );
}
