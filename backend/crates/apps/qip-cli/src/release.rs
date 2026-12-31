//! `qip release check` — is a release candidate fit to release, judged
//! against the repository it was cut from.
//!
//! A candidate file is a claim. `qip-release-assurance` checks that the claim
//! is complete; until this command nothing an operator could run compared it
//! with the tree. So a row could stay COMPLETE in the candidate after the
//! register had downgraded it, or name a test since renamed, and a release
//! would be read as ready on the strength of an old file.
//!
//! It also reports what the candidate has no field for: a requirement whose
//! code no running binary reaches. Such a row is built and tested and still
//! does nothing for anybody who installs the release.

use qip_core::error::{Error, Result};
use qip_release_assurance::{
    ReleaseCandidate, SwitchBoard, run_all, validate_bundle, validate_game_day_records,
};
use std::path::Path;

/// The candidate read when none is named.
pub const DEFAULT_CANDIDATE: &str = "docs/archive/blueprint/release-candidates/v13.0-rc1.json";
/// The exit code when the candidate is not fit to release: three, as for
/// every verdict here.
pub const NOT_READY: u8 = 3;

/// What stands between a candidate and a release.
#[derive(Debug, Default)]
pub struct Verdict {
    pub candidate: String,
    pub rows: usize,
    /// The candidate says something the repository does not.
    pub drifted: Vec<String>,
    /// Rows the candidate itself records as not ready.
    pub unready: Vec<String>,
    /// Rows no running binary reaches.
    pub unreached: Vec<String>,
}

impl Verdict {
    pub fn is_ready(&self) -> bool {
        self.drifted.is_empty() && self.unready.is_empty() && self.unreached.is_empty()
    }
}

/// Whether the file a candidate row names is in the tree.
///
/// The bundle is a sealed record, so its rows keep the paths they were written
/// with. The documents moved whole from `docs/` to `docs/archive/` on
/// 2026-12-31, and a row naming one of them has not lost its evidence. Only
/// documents moved: code is looked for where the row says and nowhere else.
fn evidence_exists(root: &Path, path: &str) -> bool {
    root.join(path).exists()
        || path
            .strip_prefix("docs/")
            .is_some_and(|rest| root.join("docs/archive").join(rest).exists())
}

/// Judge the candidate at `path`, relative to the repository `root`.
pub fn check(root: &Path, path: &str) -> Result<Verdict> {
    let read = |file: &str| {
        std::fs::read_to_string(root.join(file))
            .map_err(|error| Error::io(format!("could not read {file}: {error}")))
    };
    let candidate: ReleaseCandidate = serde_json::from_str(&read(path)?)
        .map_err(|error| Error::invalid(format!("{path}: {error}")))?;
    validate_bundle(&candidate)?;
    // The recovery drills run in process and prove the drill, not a deployment;
    // the switch board proves every capability is off until an owner decides.
    validate_game_day_records(&run_all())?;
    SwitchBoard::all_off().validate_defaults()?;

    let register = crate::blueprint::load(root)?;
    let mut verdict = Verdict {
        candidate: candidate.candidate_id.clone(),
        rows: candidate.rows.len(),
        ..Verdict::default()
    };
    for row in &candidate.rows {
        let id = &row.requirement_id;
        let claimed = row.register_status.as_str();
        let Some(assessed) = register.assessment.get(id) else {
            verdict
                .drifted
                .push(format!("{id}: the register does not assess it"));
            continue;
        };
        let scored = assessed["status"].as_str().unwrap_or("UNASSESSED");
        if scored != claimed {
            verdict.drifted.push(format!(
                "{id}: the candidate says {claimed} and the register says {scored}"
            ));
        }
        if !row.register_status.is_ready() {
            let blocker = row.blocker.as_deref().unwrap_or("no blocker recorded");
            verdict.unready.push(format!("{id}: {claimed}, {blocker}"));
            continue;
        }
        if !evidence_exists(root, &row.code_path) {
            verdict
                .drifted
                .push(format!("{id}: {} is not there", row.code_path));
        }
        let test = row.test_name.as_deref().unwrap_or_default();
        let found = test.rsplit_once("::").is_some_and(|(file, name)| {
            read(file).is_ok_and(|source| source.contains(&format!("fn {name}(")))
        });
        if !found {
            verdict
                .drifted
                .push(format!("{id}: the test `{test}` is not there"));
        }
        if assessed["integrated"].as_bool() != Some(true) {
            verdict.unreached.push(id.clone());
        }
    }
    Ok(verdict)
}

/// The verdict as a person reads it.
pub fn lines(verdict: &Verdict) -> Vec<String> {
    let mut out = vec![format!(
        "{}: {} ({} requirements)",
        verdict.candidate,
        if verdict.is_ready() {
            "ready"
        } else {
            "NOT READY"
        },
        verdict.rows
    )];
    let mut section = |title: &str, rows: &[String]| {
        if !rows.is_empty() {
            out.push(format!("\n{title} ({})", rows.len()));
            out.extend(rows.iter().map(|row| format!("  {row}")));
        }
    };
    section(
        "The candidate and the repository disagree",
        &verdict.drifted,
    );
    section("Recorded as not ready", &verdict.unready);
    section(
        "Built and tested, but no running binary reaches it",
        &verdict.unreached,
    );
    out
}
