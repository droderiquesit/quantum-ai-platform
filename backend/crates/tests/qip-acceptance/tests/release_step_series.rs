//! R12-CAPITAL-4086: every series a post-deploy check names is recorded by a
//! binary the committed configuration deploys.
//!
//! The 4086 section of `docs/blueprint/lanes/wave1210-release-step.md` used
//! to close its step 6 by reading
//! `qip_ledger_custody_halt_oldest_unacknowledged_seconds`. The second
//! callers reader (r64) refuted it: nothing on the committed deployment can
//! read that gauge. qip-ledgerd serves `/metrics` only behind its mutual-TLS
//! listener, `fabric.tf` admits qip-api's name alone, `modules/ledgerd` runs
//! no receiver, and `workload_metrics_exist` is false. A check nobody can run
//! reads as a check, and a release signed off on it has checked nothing.
//!
//! So this suite reads the section's `**Check.**` step and requires each
//! `qip_*` series it names to have a recording site: a non-test
//! `.count(`, `.increment(`, `.gauge(` or `.observe*(` call passing the
//! series, or a constant holding it, in the source of a deployed binary.
//! That source is the binary's crate and its `qip-*` dependency closure.
//! "Deployed" means the committed configuration deploys it: a RunService
//! under `infrastructure/gitops/envs/dev/`, named by its `qip-workload`
//! label. qip-ledgerd is null in every environment, so its own series
//! cannot satisfy a check.
//!
//! The replacement step 6 and the qip-api series it reads are lane patches
//! until the orchestrator folds them:
//! - `wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch`;
//! - `wave1204-B23-R12-CAPITAL-4086-step6-release-step.patch`.
//!
//! The suite reads the tree with each patch applied, or as it stands when a
//! patch is already folded (it applies in reverse). A patch that does
//! neither fails the suite, because then the text checked is neither the
//! tree's nor the release's.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const REGISTER: &str = "docs/blueprint/lanes/wave1210-release-step.md";
const SECTION: &str = "## R12-CAPITAL-4086";
const PATCHES: [&str; 2] = [
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-step6-release-step.patch",
];
const DEPLOYING_ENVIRONMENT: &str = "infrastructure/gitops/envs/dev";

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

/// The files the lane patches touch, as the release would leave them:
/// each patch applied on a scratch copy, or the tree's file where the patch
/// is already folded. Every other file is read from the tree.
struct Released {
    overlay: BTreeMap<String, String>,
}

impl Released {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "qip-release-step-series-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(
            git(&dir, &["init", "-q"]),
            "premise: git initialises a scratch"
        );
        let mut touched = BTreeSet::new();
        for patch in PATCHES {
            let text = std::fs::read_to_string(root().join(patch))
                .unwrap_or_else(|_| panic!("premise: {patch} exists"));
            for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
                let file = file.split('\t').next().unwrap().to_string();
                let target = dir.join(&file);
                std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                std::fs::copy(root().join(&file), &target).unwrap();
                touched.insert(file);
            }
        }
        assert!(
            touched.contains(REGISTER),
            "premise: a patch rewrites the register's step"
        );
        for patch in PATCHES {
            let path = root().join(patch).display().to_string();
            if git(&dir, &["apply", "--check", &path]) {
                assert!(
                    git(&dir, &["apply", &path]),
                    "{patch} checked and did not apply"
                );
            } else {
                assert!(
                    git(&dir, &["apply", "--check", "-R", &path]),
                    "{patch} neither applies to the tree nor is folded into it; regenerate it \
                     against the tree, or drop it once its text is in"
                );
            }
        }
        let overlay = touched
            .into_iter()
            .map(|file| {
                let text = std::fs::read_to_string(dir.join(&file)).unwrap();
                (file, text)
            })
            .collect();
        let _ = std::fs::remove_dir_all(&dir);
        Released { overlay }
    }

    fn read(&self, relative: &str) -> Option<String> {
        self.overlay
            .get(relative)
            .cloned()
            .or_else(|| std::fs::read_to_string(root().join(relative)).ok())
    }
}

/// The `**Check.**` step of the 4086 section: its numbered item, up to the
/// next numbered item or heading.
fn check_step(register: &str) -> String {
    let section: Vec<&str> = register
        .lines()
        .skip_while(|line| !line.starts_with(SECTION))
        .take_while({
            let mut first = true;
            move |line| {
                let keep = first || !line.starts_with("## ");
                first = false;
                keep
            }
        })
        .collect();
    assert!(!section.is_empty(), "the register has no {SECTION} section");
    let numbered = |line: &str| {
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && line[digits..].starts_with(". **")
    };
    let mut step = Vec::new();
    let mut inside = false;
    for line in section {
        if inside && (numbered(line) || line.starts_with('#')) {
            break;
        }
        if numbered(line) && line.contains("**Check.**") {
            inside = true;
        }
        if inside {
            step.push(line);
        }
    }
    assert!(!step.is_empty(), "the {SECTION} section has no Check step");
    step.join("\n")
}

/// Every `qip_*` series the text names. A token ending in `_` is a prefix
/// a command filters on, not a series.
fn series_named(text: &str) -> BTreeSet<String> {
    let ident = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("qip_") {
        let before = rest[..at].chars().next_back();
        let token: String = rest[at..].chars().take_while(|c| ident(*c)).collect();
        rest = &rest[at + token.len().max(1)..];
        if before.is_some_and(|c| ident(c) || c.is_ascii_uppercase()) || token.ends_with('_') {
            continue;
        }
        found.insert(token);
    }
    found
}

/// `qip-*` crates and their paths, from the workspace's dependency table.
fn workspace_crates(released: &Released) -> BTreeMap<String, String> {
    let manifest = released.read("backend/Cargo.toml").unwrap();
    manifest
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(" = ")?;
            let path = rest.split("path = \"").nth(1)?.split('"').next()?;
            name.starts_with("qip-")
                .then(|| (name.to_string(), format!("backend/{path}")))
        })
        .collect()
}

/// The binaries the committed configuration deploys, by crate directory.
fn deployed_binaries(released: &Released) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(root().join(DEPLOYING_ENVIRONMENT)).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(root()).unwrap().display().to_string();
        let Some(text) = released.read(&relative) else {
            continue;
        };
        if !text.lines().any(|line| line == "kind: RunService") {
            continue;
        }
        if let Some(workload) = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("qip-workload: "))
        {
            let crate_dir = format!("backend/crates/apps/qip-{workload}");
            if root().join(&crate_dir).join("Cargo.toml").is_file() {
                found.insert(crate_dir);
            }
        }
    }
    found
}

/// The crate and every `qip-*` crate it depends on, transitively, by
/// directory. Only `[dependencies]`: a dev-dependency is not deployed.
fn closure(released: &Released, start: &str) -> BTreeSet<String> {
    let crates = workspace_crates(released);
    let mut seen = BTreeSet::new();
    let mut queue = vec![start.to_string()];
    while let Some(dir) = queue.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let manifest = released.read(&format!("{dir}/Cargo.toml")).unwrap();
        let mut in_dependencies = false;
        for line in manifest.lines() {
            if line.starts_with('[') {
                in_dependencies = line == "[dependencies]";
                continue;
            }
            if !in_dependencies {
                continue;
            }
            let name: String = line
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if let Some(path) = crates.get(&name) {
                queue.push(path.clone());
            }
        }
    }
    seen
}

/// The non-test source of every `.rs` under `dir/src`: each file cut at its
/// first `#[cfg(test)]`, where this repository puts its unit tests.
fn production_source(released: &Released, dir: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    let mut pending = vec![root().join(dir).join("src")];
    while let Some(path) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let relative = path.strip_prefix(root()).unwrap().display().to_string();
                let text = released.read(&relative).unwrap();
                let cut = text.find("#[cfg(test)]").unwrap_or(text.len());
                files.push((relative, text[..cut].to_string()));
            }
        }
    }
    files
}

const RECORDERS: [&str; 4] = [".count(", ".increment(", ".gauge(", ".observe"];

/// Where `series` is recorded in `files`: a recording call whose first
/// argument is the series' literal or a constant holding it.
fn recording_sites(files: &[(String, String)], series: &str) -> Vec<String> {
    let literal = format!("\"{series}\"");
    // A constant's value may sit on the line after its name once rustfmt
    // wraps it, so read the statement the literal ends, not its line.
    let constants: BTreeSet<String> = files
        .iter()
        .flat_map(|(_, text)| {
            text.match_indices(&literal).filter_map(|(at, _)| {
                let statement = &text[text[..at].rfind(';').map_or(0, |end| end + 1)..at];
                let after = statement.rsplit("const ").next()?;
                (statement.contains("const ") && after.trim_end().ends_with('=')).then(|| {
                    after
                        .split(':')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                })
            })
        })
        .collect();
    let mut sites = Vec::new();
    for (file, text) in files {
        for recorder in RECORDERS {
            let mut from = 0;
            while let Some(at) = text[from..].find(recorder) {
                let start = from + at + recorder.len();
                from = start;
                let Some(open) = text[start..].find('(') else {
                    continue;
                };
                // `.observe` reaches every `.observe_*(` method; any other
                // recorder already ends at its parenthesis.
                if recorder == ".observe"
                    && !text[start..start + open]
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_')
                {
                    continue;
                }
                let args = if recorder == ".observe" {
                    &text[start + open + 1..]
                } else {
                    &text[start..]
                };
                let first = args.split(',').next().unwrap_or_default().trim();
                let last = first.rsplit("::").next().unwrap_or(first);
                if first == literal || constants.contains(last) {
                    sites.push(file.clone());
                }
            }
        }
    }
    sites
}

fn unrecorded_series(released: &Released) -> (BTreeSet<String>, Vec<String>) {
    let register = released.read(REGISTER).unwrap();
    let named = series_named(&check_step(&register));
    let binaries = deployed_binaries(released);
    assert!(
        binaries.contains("backend/crates/apps/qip-api"),
        "premise: dev's manifests deploy qip-api: {binaries:?}"
    );
    let mut files = Vec::new();
    for binary in &binaries {
        for dir in closure(released, binary) {
            files.extend(production_source(released, &dir));
        }
    }
    let missing = named
        .iter()
        .filter(|series| recording_sites(&files, series).is_empty())
        .cloned()
        .collect();
    (named, missing)
}

/// The rule itself, on the release's text and the release's source. Fails
/// if step 6 names a series nothing deployed records: the r64 refutation.
///
/// Mutations, each on a lane patch and restored byte-for-byte:
/// - the step-6 patch's "do not read" line rewritten to name the ledger's
///   `qip_ledger_custody_halt_oldest_unacknowledged_seconds` gauge again
///   (recorded only in qip-ledgerd, which nothing deploys);
/// - the qip-api patch's pulled-series constant renamed, so the series step
///   6 reads is recorded nowhere;
/// - the qip-api patch's `increment` of that series renamed to a method
///   that is not a recorder, so the constant exists and nothing records it.
#[test]
fn every_series_the_4086_check_step_names_is_recorded_by_a_deployed_binary() {
    let released = Released::new("rule");
    let (named, missing) = unrecorded_series(&released);
    assert!(
        named.contains("qip_api_custody_halts_pulled_total")
            && named.contains("qip_api_custody_halts_acknowledged_total"),
        "premise: the check step reads qip-api's two custody-halt series: {named:?}"
    );
    assert!(
        missing.is_empty(),
        "the R12-CAPITAL-4086 check step names series no deployed binary records: {missing:?}. \
         Name a series a binary under {DEPLOYING_ENVIRONMENT} records, or record it there first."
    );
}

/// The rule can fire: the gauge the r64 reader refuted has a recording site
/// in qip-ledgerd and none in anything deployed. Fails if the closure or the
/// site scan grows wide enough to reach the ledger, which would pass the old
/// step again.
#[test]
fn the_ledgers_custody_halt_gauge_has_no_recording_site_in_a_deployed_binary() {
    let released = Released::new("ledger-gauge");
    let gauge = "qip_ledger_custody_halt_oldest_unacknowledged_seconds";
    let ledger = production_source(&released, "backend/crates/apps/qip-ledgerd");
    assert!(
        !recording_sites(&ledger, gauge).is_empty(),
        "premise: qip-ledgerd records the gauge, so the scan can see a site when there is one"
    );
    let binaries = deployed_binaries(&released);
    assert!(
        !binaries.contains("backend/crates/apps/qip-ledgerd"),
        "premise: no dev RunService deploys qip-ledgerd: {binaries:?}"
    );
    let mut files = Vec::new();
    for binary in &binaries {
        for dir in closure(&released, binary) {
            files.extend(production_source(&released, &dir));
        }
    }
    assert!(
        recording_sites(&files, gauge).is_empty(),
        "a deployed binary records the ledger's gauge; the r64 refutation no longer holds and \
         this suite's premise must be re-read"
    );
}
