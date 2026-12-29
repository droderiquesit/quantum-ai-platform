//! Quantum machine learning experiments (§36.5).
//!
//! Kernel methods, variational classifiers, quantum reservoir and ensemble
//! features form an experimental track. Each experiment records its data
//! encoding, circuit, noise and evaluation against a classical model of the
//! same capacity. No experiment is promoted without an independent
//! evaluation, and a promoted experiment enters as an ensemble feature only.

use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};

/// The four experimental QML families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QmlMethod {
    KernelMethod,
    VariationalClassifier,
    QuantumReservoir,
    EnsembleFeature,
}

impl QmlMethod {
    /// Stable label for records.
    pub const fn label(self) -> &'static str {
        match self {
            Self::KernelMethod => "kernel-method",
            Self::VariationalClassifier => "variational-classifier",
            Self::QuantumReservoir => "quantum-reservoir",
            Self::EnsembleFeature => "ensemble-feature",
        }
    }
}

/// A recorded comparison against a classical model of equal capacity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicalComparison {
    /// Model capacity both models are held to.
    pub model_capacity: u32,
    /// Whether the classical comparison was built with the same capacity.
    pub equal_capacity: bool,
    /// Classical model's score on the evaluation.
    pub classical_score: Decimal,
    /// Quantum experiment's score on the evaluation.
    pub quantum_score: Decimal,
}

impl ClassicalComparison {
    /// Refuse a comparison that does not record an equal-capacity classical
    /// baseline: a quantum model compared to a weak baseline proves nothing.
    pub fn validate(&self) -> Result<()> {
        if !self.equal_capacity {
            return Err(Error::denied(
                "a QML experiment needs a classical model of equal capacity; the comparison is refused",
            ));
        }
        if self.model_capacity == 0 {
            return Err(Error::invalid(
                "a QML comparison needs a positive model capacity",
            ));
        }
        Ok(())
    }
}

/// An independent evaluator's record for one QML experiment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndependentEvaluation {
    /// Evaluator identifier or role.
    pub evaluator: String,
    /// Whether the evaluator is independent of the experiment's author.
    pub independent_of_author: bool,
    /// Whether evaluation passed.
    pub passed: bool,
}

impl IndependentEvaluation {
    /// Refuse an evaluation that is not independent or did not pass.
    pub fn validate(&self) -> Result<()> {
        if self.evaluator.trim().is_empty() {
            return Err(Error::invalid(
                "an independent evaluation needs an evaluator",
            ));
        }
        if !self.independent_of_author {
            return Err(Error::denied(
                "an experiment author cannot be its own independent evaluator",
            ));
        }
        if !self.passed {
            return Err(Error::denied(
                "a QML experiment whose independent evaluation did not pass cannot be promoted",
            ));
        }
        Ok(())
    }
}

/// One QML experiment record. It is experimental until promoted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QmlExperiment {
    pub id: String,
    pub method: QmlMethod,
    pub data_encoding: String,
    pub circuit: String,
    pub noise: String,
    pub equal_capacity_classical: Option<ClassicalComparison>,
    pub independent_evaluation: Option<IndependentEvaluation>,
    pub promoted: bool,
}

impl QmlExperiment {
    /// Refuse an experiment missing its encoding, circuit or noise record.
    pub fn validate_record(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(Error::invalid("a QML experiment needs an id"));
        }
        if self.data_encoding.trim().is_empty() {
            return Err(Error::invalid(
                "a QML experiment must record its data encoding",
            ));
        }
        if self.circuit.trim().is_empty() {
            return Err(Error::invalid("a QML experiment must record its circuit"));
        }
        if self.noise.trim().is_empty() {
            return Err(Error::invalid(
                "a QML experiment must record its noise model",
            ));
        }
        Ok(())
    }
}

/// How a QML experiment may be promoted: as an ensemble feature, never as
/// direct decision authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Promotion {
    EnsembleFeatureOnly,
}

/// Promote a QML experiment. Refuses a record missing its encoding, circuit or
/// noise; refuses one with no recorded equal-capacity classical comparison;
/// and refuses one without an independent passing evaluation. On success the
/// only available promotion target is an ensemble feature.
pub fn promote(
    experiment: &mut QmlExperiment,
    evaluation: &IndependentEvaluation,
) -> Result<Promotion> {
    experiment.validate_record()?;
    let comparison = experiment.equal_capacity_classical.as_ref().ok_or_else(|| {
        Error::denied(format!(
            "QML experiment {} has no recorded equal-capacity classical comparison; it cannot be promoted",
            experiment.id
        ))
    })?;
    comparison.validate()?;
    evaluation.validate()?;
    if let Some(recorded) = &experiment.independent_evaluation {
        recorded.validate()?;
    }
    experiment.independent_evaluation = Some(evaluation.clone());
    experiment.promoted = true;
    Ok(Promotion::EnsembleFeatureOnly)
}
