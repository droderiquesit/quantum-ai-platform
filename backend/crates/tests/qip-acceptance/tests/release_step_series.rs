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
//! Reader r68 refuted the rewritten step 6 because qip-api recorded its two
//! custody-halt series only inside `halt_intake::carry`, and the `/cycle`
//! route calls that only when the API holds a mesh, which dev's `api.yaml`
//! does not set (decision 33.351). R12-LEDGER-5022 adds the no-mesh carrier:
//! `halt_intake::carry_to_centre` runs in the `/cycle` route's else arm when
//! no mesh is served, applies an accepted halt to the centre's kill-switch
//! scope for the one cell it names, records both series, and acknowledges
//! nothing. `a_custody_halt_series_recorded_by_the_no_mesh_carrier_is_admitted_on_dev`
//! holds that source chain and admits the two series on the committed
//! configuration.
//!
//! qip-api's custody-halt series are lane patches,
//! `wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch` and
//! `wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch`, until a
//! person applies them under 33.333. The suite reads the tree with those
//! patches applied, or as the tree stands when they are already folded (they
//! apply in reverse). A patch that does neither fails the suite, because then
//! the source checked is neither the tree's nor the release's.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

const REGISTER: &str = "docs/archive/blueprint/lanes/wave1210-release-step.md";
const SECTION: &str = "## R12-CAPITAL-4086";
/// In release order: the three FABRIC-10077 apps patches change `carry` and
/// `tests/mesh.rs` that the series patch also edits, so it applies after them
/// (lane B130 round 3; it was written against the tree before them and no
/// longer applied once they landed).
/// The patches that land after these in the release and edit files they
/// touch.
const LANDED_ON_TOP: [&str; 2] = [
    "docs/archive/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch",
    "docs/archive/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch",
];

const PATCHES: [&str; 5] = [
    "docs/archive/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch",
    "docs/archive/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch",
    "docs/archive/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch",
    "docs/archive/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch",
    "docs/archive/blueprint/lanes/wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch",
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
        for patch in LANDED_ON_TOP.iter().chain(PATCHES.iter()) {
            let text = std::fs::read_to_string(root().join(patch))
                .unwrap_or_else(|_| panic!("premise: {patch} exists"));
            for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
                let file = file.split('\t').next().unwrap().to_string();
                let target = dir.join(&file);
                // A file a patch creates is not in the tree before it lands.
                if root().join(&file).exists() {
                    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                    std::fs::copy(root().join(&file), &target).unwrap();
                    touched.insert(file);
                }
            }
        }
        // A patch the tree already holds is reversed, last first, and applied
        // again with the rest: a chain whose later patches edit the lines of
        // earlier ones (the series patch over the apps patches) does not
        // reverse one patch at a time once it has landed, and calling that
        // stale hid a chain that applies.
        // Everything of this lane's release that can sit on top of these in a
        // tree the release has reached is unwound first, last first.
        for patch in LANDED_ON_TOP.iter().chain(PATCHES.iter().rev()) {
            let path = root().join(patch).display().to_string();
            if git(&dir, &["apply", "--check", "-R", &path]) {
                assert!(git(&dir, &["apply", "-R", &path]), "reversing {patch}");
            }
        }
        for patch in PATCHES {
            let path = root().join(patch).display().to_string();
            let text = std::fs::read_to_string(root().join(patch))
                .unwrap_or_else(|_| panic!("premise: {patch} exists"));
            if qip_acceptance::patch_added_lines_hold(&text, None, |file| {
                std::fs::read_to_string(dir.join(file)).ok()
            }) {
                continue;
            }
            assert!(
                git(&dir, &["apply", "--check", &path]),
                "{patch} does not apply on the tree with the patches before it, held in the \
                 tree or not; regenerate it against the tree it follows"
            );
            assert!(git(&dir, &["apply", &path]), "applying {patch}");
        }
        let overlay = touched
            .into_iter()
            // A file a landed patch created is gone once that patch is unwound.
            .filter_map(|file| {
                let text = std::fs::read_to_string(dir.join(&file)).ok()?;
                Some((file, text))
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

/// Whether `manifest` sets `setting` as an environment variable.
fn manifest_sets(released: &Released, manifest: &str, setting: &str) -> bool {
    released.read(manifest).is_some_and(|text| {
        text.lines()
            .any(|line| line.trim() == format!("- name: {setting}"))
    })
}

/// What the deployed source says of one series.
#[derive(Debug, PartialEq, Eq)]
enum Standing {
    /// A recording site is in a deployed binary's source.
    Recorded,
    /// No site anywhere a deployed binary runs.
    Unrecorded,
}

fn standing(_released: &Released, files: &[(String, String)], series: &str) -> Standing {
    if recording_sites(files, series).is_empty() {
        Standing::Unrecorded
    } else {
        Standing::Recorded
    }
}

/// The production source of every binary dev deploys, with its closure.
fn deployed_source(released: &Released) -> Vec<(String, String)> {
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
    files
}

/// Every series `step` names that does not stand recorded, with why.
fn refused(released: &Released, step: &str) -> BTreeMap<String, Standing> {
    let files = deployed_source(released);
    series_named(step)
        .into_iter()
        .map(|series| {
            let standing = standing(released, &files, &series);
            (series, standing)
        })
        .filter(|(_, standing)| *standing != Standing::Recorded)
        .collect()
}

/// The rule on the committed step 6, with the qip-api patches applied. Fails
/// if step 6 names a series nothing deployed records (the r64 refutation).
///
/// Mutation, restored byte-for-byte: step 6 names the ledger's
/// `qip_ledger_custody_halt_oldest_unacknowledged_seconds` gauge again,
/// recorded only in qip-ledgerd, which nothing deploys: refused, unrecorded.
#[test]
fn every_series_the_4086_check_step_names_is_recorded_on_the_committed_configuration() {
    let released = Released::new("rule");
    let step = check_step(&released.read(REGISTER).unwrap());
    assert!(
        step.contains("QIP_MESH_CELLS"),
        "premise: step 6 says what the custody-halt counters wait on"
    );
    let refused = refused(&released, &step);
    assert!(
        refused.is_empty(),
        "the R12-CAPITAL-4086 check step reads series that do not stand recorded on dev: \
         {refused:?}. Name only a series a binary under {DEPLOYING_ENVIRONMENT} records on the \
         configuration it is deployed with, or defer the check to the release that sets the \
         gate's setting."
    );
}

/// The open and close byte positions of the brace block opened at `open`
/// (which must be a `{`) in `text`, by brace depth.
fn brace_block(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (offset, byte) in text[open..].bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// The no-mesh custody-halt carrier on the released qip-api source. With no
/// `QIP_MESH_CELLS` in dev's api.yaml the `/cycle` route takes the else arm
/// of its mesh check and calls `halt_intake::carry_to_centre`, which accepts
/// the ledger's custody halts, applies an accepted one to the centre's
/// kill-switch scope with `platform.apply_custody_halt`, records both series
/// and never acknowledges (only the cell's own delta can say it halted).
fn no_mesh_carrier(routes: &str, intake: &str) -> Result<(), String> {
    let compact: String = routes.chars().filter(|c| !c.is_whitespace()).collect();
    let block = "ifletSome(mesh)=&self.mesh{";
    let start = compact
        .find(block)
        .ok_or_else(|| "routes.rs no longer checks self.mesh".to_string())?;
    let if_close = brace_block(&compact, start + block.len() - 1)
        .ok_or_else(|| "the mesh block never closes".to_string())?;
    let rest = &compact[if_close + 1..];
    if !rest.starts_with("else{") {
        return Err(
            "the /cycle route has no else arm for a process that serves no mesh".to_string(),
        );
    }
    let else_open = if_close + 1 + "else{".len() - 1;
    let else_close = brace_block(&compact, else_open)
        .ok_or_else(|| "the mesh else block never closes".to_string())?;
    let else_body = &compact[else_open..=else_close];
    if !else_body.contains("halt_intake::carry_to_centre(") {
        return Err("the no-mesh else arm does not call halt_intake::carry_to_centre".to_string());
    }
    if !else_body.contains("note_ledger_obligations_problem(problem)") {
        return Err(
            "the no-mesh arm does not report the carrier's problems on the cycle".to_string(),
        );
    }
    let at = intake
        .find("pub fn carry_to_centre(")
        .ok_or_else(|| "halt_intake.rs has no carry_to_centre".to_string())?;
    let end = intake[at..]
        .find("\n}\n")
        .map(|offset| at + offset + 3)
        .unwrap_or(intake.len());
    let body: String = intake[at..end]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    for needle in [
        "accept(&halt)",
        "platform.apply_custody_halt(&halt,now)",
        "CUSTODY_HALTS_PULLED",
        "CUSTODY_HALTS_ACKNOWLEDGED",
    ] {
        if !body.contains(needle) {
            return Err(format!("carry_to_centre no longer names {needle}"));
        }
    }
    if body.contains("acknowledge_custody_halt") {
        return Err("carry_to_centre acknowledges a halt with no cell to confirm it".to_string());
    }
    Ok(())
}

/// R12-LEDGER-5022, decisions 33.341, 33.343 and 33.351: qip-api's no-mesh
/// custody-halt carrier is in the released source, and the two custody-halt
/// series it records are admitted on the committed dev configuration even
/// though dev's api.yaml sets no `QIP_MESH_CELLS`.
///
/// Mutations, each restored byte-for-byte:
/// - remove the else arm's `carry_to_centre` call: the carrier check fails
///   (a halt on dev would not be pulled at all);
/// - remove `platform.apply_custody_halt(&halt, now)`: the carrier check
///   fails (a pulled halt would halt nothing);
/// - make carry_to_centre acknowledge the halt: the check refuses an
///   acknowledgement with no cell's delta to confirm it.
#[test]
fn a_custody_halt_series_recorded_by_the_no_mesh_carrier_is_admitted_on_dev() {
    let released = Released::new("no-mesh-carrier");
    let manifest = "infrastructure/gitops/envs/dev/api.yaml";
    assert!(
        !manifest_sets(&released, manifest, "QIP_MESH_CELLS"),
        "premise: dev's api.yaml sets no QIP_MESH_CELLS"
    );
    let step = "6. **Check.** read qip_api_custody_halts_pulled_total and \
                qip_api_custody_halts_acknowledged_total off /api/v1/metrics; a custody halt \
                applied without a mesh (QIP_MESH_CELLS unset) is named in the cycle's problems.";
    assert!(
        refused(&released, step).is_empty(),
        "the no-mesh carrier does not admit the two custody-halt series on dev: {:?}",
        refused(&released, step)
    );
    let routes = released
        .read("backend/crates/apps/qip-api/src/routes.rs")
        .unwrap();
    let intake = released
        .read("backend/crates/apps/qip-api/src/halt_intake.rs")
        .unwrap();
    for series in [
        "qip_api_custody_halts_pulled_total",
        "qip_api_custody_halts_acknowledged_total",
    ] {
        let sites = recording_sites(&[("halt_intake.rs".to_string(), intake.clone())], series);
        assert!(
            !sites.is_empty() && sites.iter().all(|site| site == "halt_intake.rs"),
            "premise: {series} is recorded in halt_intake.rs: {sites:?}"
        );
    }
    assert_eq!(no_mesh_carrier(&routes, &intake), Ok(()));
    // The rule can fire: a route with the else arm's call removed is refused,
    // and so is a carrier that applies no halt or acknowledges one.
    let without_else = routes.replace(
        "carry_to_centre(reader, &mut platform, now)",
        "unused(reader)",
    );
    assert_ne!(no_mesh_carrier(&without_else, &intake), Ok(()));
    let without_apply = intake.replace("platform.apply_custody_halt(&halt, now)", "let _ = &halt");
    assert_ne!(no_mesh_carrier(&routes, &without_apply), Ok(()));
    let with_ack = intake.replace(
        "match platform.apply_custody_halt(&halt, now) {",
        "let _ = reader.acknowledge_custody_halt(&key, halt.issued_at); \
         match platform.apply_custody_halt(&halt, now) {",
    );
    assert_ne!(no_mesh_carrier(&routes, &with_ack), Ok(()));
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
