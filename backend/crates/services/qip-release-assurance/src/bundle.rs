//! Release-candidate evidence bundles (R13-GOV-11042, blueprint v13.0 §42.1).
//!
//! A release claim that cannot be traced to a code path, a named test, a
//! register status and mutation evidence is a promise, not evidence. This
//! module validates that bundle and keeps the two questions apart: what a
//! candidate records, and which rows are ready to release. A BLOCKED row is
//! valid to record — the owner needs to see it — and never counts as ready.
//!
//! Pure decision logic: no file I/O. The operator tooling reads the committed
//! JSON and hands the parsed [`ReleaseCandidate`] here.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Schema identifier written into a release-candidate bundle.
pub const BUNDLE_SCHEMA: &str = "qip.release-candidate/v1";

/// Every status the blueprint register can render, spelled as the register
/// spells it. An unknown status is refused rather than mapped to a neighbour:
/// a grade nobody gave must not be guessed by a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING-KEBAB-CASE")]
pub enum RegisterStatus {
    Complete,
    DeployReady,
    Partial,
    Missing,
    Incorrect,
    Blocked,
    Obsolete,
    NeedsValidation,
    Unassessed,
}

impl RegisterStatus {
    /// The status as the register renders it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "COMPLETE",
            Self::DeployReady => "DEPLOY-READY",
            Self::Partial => "PARTIAL",
            Self::Missing => "MISSING",
            Self::Incorrect => "INCORRECT",
            Self::Blocked => "BLOCKED",
            Self::Obsolete => "OBSOLETE",
            Self::NeedsValidation => "NEEDS-VALIDATION",
            Self::Unassessed => "UNASSESSED",
        }
    }

    /// Parse a register status, refusing any spelling the register does not
    /// use. `DEPLOY_READY` is refused, not corrected.
    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "COMPLETE" => Ok(Self::Complete),
            "DEPLOY-READY" => Ok(Self::DeployReady),
            "PARTIAL" => Ok(Self::Partial),
            "MISSING" => Ok(Self::Missing),
            "INCORRECT" => Ok(Self::Incorrect),
            "BLOCKED" => Ok(Self::Blocked),
            "OBSOLETE" => Ok(Self::Obsolete),
            "NEEDS-VALIDATION" => Ok(Self::NeedsValidation),
            "UNASSESSED" => Ok(Self::Unassessed),
            other => Err(Error::schema(format!(
                "unknown register status {other:?}; use one of COMPLETE, DEPLOY-READY, PARTIAL, \
                 MISSING, INCORRECT, BLOCKED, OBSOLETE, NEEDS-VALIDATION, UNASSESSED"
            ))),
        }
    }

    /// A row can be released only from `COMPLETE` or `DEPLOY-READY`.
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Complete | Self::DeployReady)
    }
}

/// What was broken, how the test failed, and the byte-for-byte restore.
///
/// Without all three a test is an assertion that may never have fired; the
/// bundle stores the mutation itself so a reviewer can repeat it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutationEvidence {
    pub what_broke: String,
    pub test_failure: String,
    pub restored_byte_for_byte: bool,
}

/// A gate that did not run, and why. A silent omission is refused; a named
/// omission still blocks release readiness (`qip-release-assurance` gate
/// validation refuses a not-run gate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateNotRun {
    pub gate: String,
    pub reason: String,
}

/// One changed requirement in a release candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRow {
    pub requirement_id: String,
    pub code_path: String,
    pub test_name: Option<String>,
    pub register_status: RegisterStatus,
    pub rendered_view: String,
    pub mutation_evidence: Option<MutationEvidence>,
    pub governing_adrs: Vec<String>,
    pub open_risks: Vec<String>,
    pub owner_decision_owed: Option<String>,
    pub blocker: Option<String>,
    pub gates_run: Vec<String>,
    pub gates_not_run: Vec<GateNotRun>,
}

/// A release candidate's requirement-to-test evidence bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseCandidate {
    pub schema: String,
    pub candidate_id: String,
    pub edition: String,
    pub rows: Vec<EvidenceRow>,
}

fn require_text(row_id: &str, field: &str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error::invalid(format!(
            "release candidate row {row_id} has an empty {field}; record it, or remove the row \
             from the candidate"
        )));
    }
    Ok(())
}

fn validate_row(row: &EvidenceRow) -> Result<()> {
    let id = if row.requirement_id.trim().is_empty() {
        "<missing id>"
    } else {
        row.requirement_id.as_str()
    };
    require_text(id, "requirement_id", &row.requirement_id)?;
    require_text(id, "code_path", &row.code_path)?;
    require_text(id, "rendered_view", &row.rendered_view)?;
    if row.governing_adrs.is_empty() {
        return Err(Error::invalid(format!(
            "release candidate row {id} names no governing ADR; every changed requirement is \
             governed by a recorded decision"
        )));
    }
    for adr in &row.governing_adrs {
        require_text(id, "governing ADR entry", adr)?;
    }
    for risk in &row.open_risks {
        require_text(id, "open-risk entry", risk)?;
    }
    if let Some(owed) = &row.owner_decision_owed {
        require_text(id, "owner_decision_owed", owed)?;
    }
    if row.gates_run.is_empty() {
        return Err(Error::invalid(format!(
            "release candidate row {id} records no gate that ran; record the gates with their \
             results"
        )));
    }
    for gate in &row.gates_run {
        require_text(id, "gates_run entry", gate)?;
    }
    for gate in &row.gates_not_run {
        require_text(id, "gates_not_run gate", &gate.gate)?;
        require_text(id, "gates_not_run reason", &gate.reason)?;
    }

    match row.register_status {
        status if status.is_ready() => {
            let Some(test) = &row.test_name else {
                return Err(Error::invalid(format!(
                    "release candidate row {id} is {} without a named test; a ready row names the \
                     test that proves it",
                    status.as_str()
                )));
            };
            require_text(id, "test_name", test)?;
            let Some(mutation) = &row.mutation_evidence else {
                return Err(Error::invalid(format!(
                    "release candidate row {id} is {} without mutation evidence; every new test \
                     records what broke, how it failed and the restore",
                    status.as_str()
                )));
            };
            require_text(id, "mutation evidence what_broke", &mutation.what_broke)?;
            require_text(id, "mutation evidence test_failure", &mutation.test_failure)?;
            if !mutation.restored_byte_for_byte {
                return Err(Error::invalid(format!(
                    "release candidate row {id} does not record a byte-for-byte restore after \
                     the mutation check"
                )));
            }
            if row.blocker.as_deref().is_some_and(|b| !b.trim().is_empty()) {
                return Err(Error::invalid(format!(
                    "release candidate row {id} is {} and also names a blocker; a blocked row is \
                     never ready to release",
                    status.as_str()
                )));
            }
        }
        RegisterStatus::Blocked => {
            let Some(blocker) = &row.blocker else {
                return Err(Error::invalid(format!(
                    "release candidate row {id} is BLOCKED without a blocker; name what blocks it"
                )));
            };
            require_text(id, "blocker", blocker)?;
            let Some(owed) = &row.owner_decision_owed else {
                return Err(Error::invalid(format!(
                    "release candidate row {id} is BLOCKED without the owner decision it waits \
                     for; name the decision owed"
                )));
            };
            require_text(id, "owner_decision_owed", owed)?;
        }
        _ => {}
    }
    Ok(())
}

/// Validate a candidate's structural evidence: every field the bundle
/// promises is present, ready rows carry a named test and mutation evidence,
/// and blocked rows carry both the blocker and the owner decision owed.
pub fn validate_bundle(candidate: &ReleaseCandidate) -> Result<()> {
    if candidate.schema != BUNDLE_SCHEMA {
        return Err(Error::schema(format!(
            "release candidate schema {:?} is not {BUNDLE_SCHEMA:?}",
            candidate.schema
        )));
    }
    require_text("candidate", "candidate_id", &candidate.candidate_id)?;
    require_text("candidate", "edition", &candidate.edition)?;
    if candidate.rows.is_empty() {
        return Err(Error::invalid(
            "release candidate lists no changed requirements; a candidate with no rows records \
             no evidence",
        ));
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for row in &candidate.rows {
        validate_row(row)?;
        if !seen.insert(row.requirement_id.as_str()) {
            return Err(Error::invalid(format!(
                "release candidate lists {} more than once; one evidence row per requirement",
                row.requirement_id
            )));
        }
    }
    Ok(())
}

/// The requirement ids the register marks ready to release, in candidate
/// order. Runs [`validate_bundle`] first, so a row marked COMPLETE without a
/// named test or mutation evidence is refused instead of counted.
pub fn ready_requirements(candidate: &ReleaseCandidate) -> Result<Vec<String>> {
    validate_bundle(candidate)?;
    Ok(candidate
        .rows
        .iter()
        .filter(|row| row.register_status.is_ready())
        .map(|row| row.requirement_id.clone())
        .collect())
}

/// Refuse a candidate that contains any row that is not ready to release.
/// Useful before tagging a release: recorded-but-blocked rows stay visible in
/// the candidate and still block promotion.
pub fn validate_ready_to_release(candidate: &ReleaseCandidate) -> Result<()> {
    validate_bundle(candidate)?;
    let not_ready: Vec<String> = candidate
        .rows
        .iter()
        .filter(|row| !row.register_status.is_ready())
        .map(|row| format!("{} ({})", row.requirement_id, row.register_status.as_str()))
        .collect();
    if !not_ready.is_empty() {
        return Err(Error::denied(format!(
            "release candidate {} has rows that are not ready to release: {}; complete them or \
             remove them from the candidate",
            candidate.candidate_id,
            not_ready.join(", ")
        )));
    }
    Ok(())
}
