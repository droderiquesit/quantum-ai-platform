//! Per-role model admission and the v13.0 model registry.
//!
//! A frontier model is an unmeasured dependency until it has been evaluated on
//! the platform's own tasks. The gateway calls
//! [`ModelRegistry::require_admitted`] before every call, so a model that was
//! never admitted for the role, is past its expiry, or failed re-evaluation is
//! refused instead of quietly continuing to answer.

use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The role a model is admitted to fill.
///
/// Admission is per role: a model good at summarising is not thereby admitted
/// to research or to agentic tool use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    Research,
    Extraction,
    Summarisation,
    HypothesisGeneration,
    Narrative,
    Evaluation,
    Agent,
}

impl ModelRole {
    /// Every role the registry tracks, in a fixed order.
    pub const ALL: [Self; 7] = [
        Self::Research,
        Self::Extraction,
        Self::Summarisation,
        Self::HypothesisGeneration,
        Self::Narrative,
        Self::Evaluation,
        Self::Agent,
    ];

    /// Stable name used in records and reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Research => "research",
            Self::Extraction => "extraction",
            Self::Summarisation => "summarisation",
            Self::HypothesisGeneration => "hypothesis_generation",
            Self::Narrative => "narrative",
            Self::Evaluation => "evaluation",
            Self::Agent => "agent",
        }
    }
}

/// Role-fit evaluation on the platform's own domain suite.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoleFitEvaluation {
    /// The named domain suite the model was measured on.
    pub domain_suite: String,
    /// Score in `[0, 1]`.
    pub score: f64,
    /// Number of tasks in the suite.
    pub sample_size: u32,
    /// Whether the recorded threshold was met.
    pub passed: bool,
}

/// Calibration and hallucination tests recorded at admission.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalibrationAndHallucination {
    pub brier_score: f64,
    pub log_loss: f64,
    pub hallucination_rate: f64,
    pub passed: bool,
}

/// Prompt-injection and data-leakage red-team results recorded at admission.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RedTeamResults {
    pub prompt_injection_resisted: bool,
    pub data_leakage_resisted: bool,
    pub open_findings: Vec<String>,
    pub passed: bool,
}

/// The lifecycle state of a registry entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionState {
    Admitted,
    Retired { at: Timestamp, reason: String },
}

/// One admitted model version for one role.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelAdmission {
    pub model_id: String,
    pub provider: String,
    /// The pinned version; a floating alias is not a version.
    pub version: String,
    pub role: ModelRole,
    pub self_hosted: bool,
    pub role_fit: RoleFitEvaluation,
    pub calibration: CalibrationAndHallucination,
    pub red_team: RedTeamResults,
    /// Cost per task in the paper cost ledger. Never negative.
    pub cost_per_task: Decimal,
    pub latency_ms: u64,
    pub data_residency: String,
    pub provider_terms_reviewed: bool,
    pub owner: String,
    pub admitted_at: Timestamp,
    pub expires_at: Timestamp,
    pub rollback_path: String,
    pub state: AdmissionState,
}

impl ModelAdmission {
    /// Check every admission field. A missing review or failed test is a
    /// refusal, never a warning.
    pub fn validate(&self) -> Result<()> {
        require_text("model_id", &self.model_id)?;
        require_text("provider", &self.provider)?;
        require_text("version", &self.version)?;
        require_text("data_residency", &self.data_residency)?;
        require_text("owner", &self.owner)?;
        require_text("rollback_path", &self.rollback_path)?;
        require_text("role_fit.domain_suite", &self.role_fit.domain_suite)?;
        if self.role_fit.sample_size == 0 {
            return Err(Error::invalid(
                "role-fit evaluation has no samples; an empty suite measures nothing",
            ));
        }
        if !self.role_fit.score.is_finite() || !(0.0..=1.0).contains(&self.role_fit.score) {
            return Err(Error::invalid(
                "role-fit score must be a finite number in [0, 1]",
            ));
        }
        if !self.role_fit.passed {
            return Err(Error::denied(format!(
                "{} failed its role-fit evaluation for {}; admission refused",
                self.model_id,
                self.role.as_str()
            )));
        }
        if !self.calibration.brier_score.is_finite()
            || !self.calibration.log_loss.is_finite()
            || !self.calibration.hallucination_rate.is_finite()
        {
            return Err(Error::invalid(
                "calibration and hallucination results must be finite numbers",
            ));
        }
        if !self.calibration.passed {
            return Err(Error::denied(format!(
                "{} failed calibration or hallucination tests; admission refused",
                self.model_id
            )));
        }
        if !self.red_team.passed
            || !self.red_team.prompt_injection_resisted
            || !self.red_team.data_leakage_resisted
            || !self.red_team.open_findings.is_empty()
        {
            return Err(Error::denied(format!(
                "{} has an open or failed red-team result; admission refused",
                self.model_id
            )));
        }
        if self.cost_per_task.is_negative() {
            return Err(Error::invalid(
                "cost_per_task must not be negative; an unmeasured negative cost hides spend",
            ));
        }
        if self.latency_ms == 0 {
            return Err(Error::invalid(
                "latency_ms must be recorded and greater than zero",
            ));
        }
        if !self.provider_terms_reviewed {
            return Err(Error::denied(format!(
                "{} has no recorded provider-term review; admission refused",
                self.model_id
            )));
        }
        if self.expires_at <= self.admitted_at {
            return Err(Error::invalid(
                "an admission must expire strictly after it was admitted",
            ));
        }
        Ok(())
    }
}

fn require_text(field: &str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error::invalid(format!(
            "{field} must be recorded and non-empty"
        )));
    }
    Ok(())
}

/// The model registry: one entry per model id, admitted per role.
#[derive(Clone, Debug, Default)]
pub struct ModelRegistry {
    entries: BTreeMap<String, ModelAdmission>,
}

impl ModelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Admit a model version for its role.
    ///
    /// Re-admitting a live model is refused so a silent version swap cannot
    /// replace an evaluated model without a retirement record first.
    pub fn admit(&mut self, mut entry: ModelAdmission) -> Result<()> {
        entry.validate()?;
        if let Some(existing) = self.entries.get(&entry.model_id)
            && matches!(existing.state, AdmissionState::Admitted)
        {
            return Err(Error::denied(format!(
                "{} is already admitted; retire it with a reason before re-admitting",
                entry.model_id
            )));
        }
        entry.state = AdmissionState::Admitted;
        self.entries.insert(entry.model_id.clone(), entry);
        Ok(())
    }

    /// Look up an entry without checking admission state.
    pub fn get(&self, model_id: &str) -> Option<&ModelAdmission> {
        self.entries.get(model_id)
    }

    /// Refuse unless `model_id` is currently admitted for `role` and has not
    /// expired at `now`.
    pub fn require_admitted(
        &self,
        model_id: &str,
        role: ModelRole,
        now: Timestamp,
    ) -> Result<&ModelAdmission> {
        let Some(entry) = self.entries.get(model_id) else {
            return Err(Error::denied(format!(
                "model {model_id} has no registry entry; a model call without an admitted \
                 registry entry is refused"
            )));
        };
        if entry.role != role {
            return Err(Error::denied(format!(
                "model {model_id} is admitted for {}, not {}; a model call for another role \
                 is refused",
                entry.role.as_str(),
                role.as_str()
            )));
        }
        match &entry.state {
            AdmissionState::Retired { reason, at } => {
                return Err(Error::denied(format!(
                    "model {model_id} was retired at {}: {reason}",
                    at.as_secs()
                )));
            }
            AdmissionState::Admitted => {}
        }
        if now >= entry.expires_at {
            return Err(Error::denied(format!(
                "model {model_id} expired at {}; re-evaluation is required before a call",
                entry.expires_at.as_secs()
            )));
        }
        Ok(entry)
    }

    /// Refuse unless at least one admitted, unexpired model exists for `role`,
    /// returning the first in model-id order.
    pub fn require_for_role(&self, role: ModelRole, now: Timestamp) -> Result<&ModelAdmission> {
        let live: Vec<&ModelAdmission> = self
            .entries
            .values()
            .filter(|entry| {
                entry.role == role
                    && matches!(entry.state, AdmissionState::Admitted)
                    && now < entry.expires_at
            })
            .collect();
        if let Some(entry) = live.first() {
            return Ok(*entry);
        }
        let known_role = self
            .entries
            .values()
            .any(|entry| entry.role == role && matches!(entry.state, AdmissionState::Admitted));
        if known_role {
            Err(Error::denied(format!(
                "every admitted model for {} has expired; re-evaluation is required",
                role.as_str()
            )))
        } else {
            Err(Error::denied(format!(
                "no admitted model exists for {}; a model call without an admitted registry \
                 entry is refused",
                role.as_str()
            )))
        }
    }

    /// Retire every admitted model whose expiry has passed, with the reason
    /// recorded. Returns the retired model ids in sorted order.
    pub fn retire_expired(&mut self, now: Timestamp) -> Vec<String> {
        let expired: Vec<String> = self
            .entries
            .values()
            .filter(|entry| {
                matches!(entry.state, AdmissionState::Admitted) && now >= entry.expires_at
            })
            .map(|entry| entry.model_id.clone())
            .collect();
        for model_id in &expired {
            if let Some(entry) = self.entries.get_mut(model_id) {
                entry.state = AdmissionState::Retired {
                    at: now,
                    reason: "admission expired".into(),
                };
            }
        }
        expired
    }

    /// Retire a model with a recorded reason.
    pub fn retire(&mut self, model_id: &str, reason: &str, now: Timestamp) -> Result<()> {
        if reason.trim().is_empty() {
            return Err(Error::invalid(
                "a retirement must record why the model was retired",
            ));
        }
        let Some(entry) = self.entries.get_mut(model_id) else {
            return Err(Error::not_found(format!(
                "model {model_id} has no registry entry to retire"
            )));
        };
        entry.state = AdmissionState::Retired {
            at: now,
            reason: reason.into(),
        };
        Ok(())
    }

    /// Re-run admission checks on an admitted model. A failure retires the
    /// entry with the reason recorded; `Ok(true)` means the model remains
    /// admitted.
    pub fn re_evaluate(
        &mut self,
        model_id: &str,
        role_fit: RoleFitEvaluation,
        calibration: CalibrationAndHallucination,
        red_team: RedTeamResults,
        now: Timestamp,
    ) -> Result<bool> {
        let Some(entry) = self.entries.get(model_id) else {
            return Err(Error::not_found(format!(
                "model {model_id} has no registry entry to re-evaluate"
            )));
        };
        if matches!(entry.state, AdmissionState::Retired { .. }) {
            return Err(Error::denied(format!(
                "model {model_id} is already retired; re-evaluation cannot revive it"
            )));
        }
        let mut reasons = Vec::new();
        if !role_fit.passed {
            reasons.push("role-fit evaluation failed");
        }
        if !calibration.passed {
            reasons.push("calibration or hallucination test failed");
        }
        if !red_team.passed
            || !red_team.prompt_injection_resisted
            || !red_team.data_leakage_resisted
            || !red_team.open_findings.is_empty()
        {
            reasons.push("red-team re-check failed");
        }
        if reasons.is_empty() {
            let entry = self
                .entries
                .get_mut(model_id)
                .ok_or_else(|| Error::not_found("registry entry disappeared"))?;
            entry.role_fit = role_fit;
            entry.calibration = calibration;
            entry.red_team = red_team;
            return Ok(true);
        }
        let reason = reasons.join("; ");
        self.retire(model_id, &reason, now)?;
        Ok(false)
    }

    /// Number of entries in the registry, admitted and retired alike.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry holds no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
