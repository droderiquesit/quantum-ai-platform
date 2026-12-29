//! The v13.0 release gate (R13-CICD-11043, blueprint v13.0 §42.2).
//!
//! A gate that does not demand a check cannot block on it. The required list
//! is an enum, not a free-text list of strings, so a report that omits the
//! blueprint check, the source-hash check, mutation evidence or the internal
//! link check is refused rather than silently passing.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Every check a v13.0 release gate must run and pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseGateCheck {
    Format,
    Lint,
    Tests,
    DependencyAllowList,
    SecretScan,
    MutationEvidence,
    SourceHashTable,
    BlueprintCheck,
    InternalLinks,
    CapabilitySwitches,
}

impl ReleaseGateCheck {
    /// The complete required gate list, in the order a report should read.
    pub const ALL: [Self; 10] = [
        Self::Format,
        Self::Lint,
        Self::Tests,
        Self::DependencyAllowList,
        Self::SecretScan,
        Self::MutationEvidence,
        Self::SourceHashTable,
        Self::BlueprintCheck,
        Self::InternalLinks,
        Self::CapabilitySwitches,
    ];

    /// Stable identifier used in reports and failure messages.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Format => "cargo_fmt",
            Self::Lint => "cargo_clippy",
            Self::Tests => "workspace_tests",
            Self::DependencyAllowList => "dependency_allow_list",
            Self::SecretScan => "secret_scan",
            Self::MutationEvidence => "mutation_evidence",
            Self::SourceHashTable => "readme_source_hashes",
            Self::BlueprintCheck => "qip_blueprint_check",
            Self::InternalLinks => "internal_documentation_links",
            Self::CapabilitySwitches => "v13_capability_switches",
        }
    }

    /// What the gate must prove.
    pub const fn requirement(self) -> &'static str {
        match self {
            Self::Format => "cargo fmt --all --check passes",
            Self::Lint => "cargo clippy with -D warnings passes",
            Self::Tests => "the workspace tests pass with --no-fail-fast",
            Self::DependencyAllowList => "the dependency allow-list check passes",
            Self::SecretScan => "the secret scan reports nothing",
            Self::MutationEvidence => {
                "every new test has mutation evidence: what broke, how the test failed and the \
                 byte-for-byte restore"
            }
            Self::SourceHashTable => {
                "the README blueprint source-hash table matches the bytes under source/"
            }
            Self::BlueprintCheck => "qip blueprint check reports the rendered views up to date",
            Self::InternalLinks => "internal documentation links resolve",
            Self::CapabilitySwitches => {
                "every v13.0 capability is listed, disabled by default, with its cost ceiling and \
                 rollback path"
            }
        }
    }
}

/// The outcome of one gate check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum GateOutcome {
    Passed,
    Failed { reason: String },
    NotRun { reason: String },
}

/// One gate check result in a release report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateResult {
    pub check: ReleaseGateCheck,
    pub outcome: GateOutcome,
}

/// The gate results a release candidate carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateReport {
    pub candidate_id: String,
    pub results: Vec<GateResult>,
}

impl GateReport {
    /// A report in which every required check passed. Callers still run
    /// [`validate_gate_report`] to prove the list is complete.
    pub fn passing(candidate_id: impl Into<String>) -> Self {
        Self {
            candidate_id: candidate_id.into(),
            results: ReleaseGateCheck::ALL
                .iter()
                .map(|check| GateResult {
                    check: *check,
                    outcome: GateOutcome::Passed,
                })
                .collect(),
        }
    }
}

/// Validate a gate report. A missing check, a duplicated check, a failed
/// check, or a check that did not run all block the release.
pub fn validate_gate_report(report: &GateReport) -> Result<()> {
    if report.candidate_id.trim().is_empty() {
        return Err(Error::invalid(
            "release gate report has no candidate id; a gate report names the candidate it judges",
        ));
    }
    let mut seen: BTreeMap<ReleaseGateCheck, &GateOutcome> = BTreeMap::new();
    for result in &report.results {
        if seen.insert(result.check, &result.outcome).is_some() {
            return Err(Error::schema(format!(
                "release gate report lists check {} more than once; one result per check",
                result.check.id()
            )));
        }
    }
    for check in ReleaseGateCheck::ALL {
        let Some(outcome) = seen.get(&check) else {
            return Err(Error::denied(format!(
                "release gate is missing required check {} ({}); the gate refuses a report that \
                 does not demand it",
                check.id(),
                check.requirement()
            )));
        };
        match outcome {
            GateOutcome::Passed => {}
            GateOutcome::Failed { reason } => {
                if reason.trim().is_empty() {
                    return Err(Error::denied(format!(
                        "release gate check {} failed without a reason; a failed check blocks the \
                         release",
                        check.id()
                    )));
                }
                return Err(Error::denied(format!(
                    "release gate check {} failed: {reason}; the release is blocked",
                    check.id()
                )));
            }
            GateOutcome::NotRun { reason } => {
                if reason.trim().is_empty() {
                    return Err(Error::denied(format!(
                        "release gate check {} did not run without a reason; a gate that did not \
                         run blocks the release",
                        check.id()
                    )));
                }
                return Err(Error::denied(format!(
                    "release gate check {} did not run: {reason}; the release is blocked",
                    check.id()
                )));
            }
        }
    }
    Ok(())
}
