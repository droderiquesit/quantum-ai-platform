//! Routing and classical verification of quantum candidates (§36.4, §38 I6).
//!
//! No quantum result is used without a classical baseline solved on the same
//! problem. A tie goes to the classical solver. Quantum and quantum-inspired
//! outputs enter only as classically verified candidates or ensemble
//! features, never as direct authority.

use crate::benchmark::{ProviderRegistry, Substrate};
use crate::portfolio::{ClassicalVerifier, Workload, WorkloadPortfolio};
use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};

/// A candidate that has passed its registered classical check and beaten the
/// baseline. Its fields are private so it can only be built by
/// [`verify_candidate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCandidate {
    substrate: Substrate,
    value: Decimal,
    classical_baseline: Decimal,
    verifier_id: String,
    improvement: Decimal,
}

impl VerifiedCandidate {
    /// Substrate that produced the candidate.
    pub fn substrate(&self) -> Substrate {
        self.substrate
    }

    /// The candidate's objective value.
    pub fn value(&self) -> Decimal {
        self.value
    }

    /// The classical baseline on the same problem instance.
    pub fn classical_baseline(&self) -> Decimal {
        self.classical_baseline
    }

    /// Identifier of the classical verifier that checked it.
    pub fn verifier_id(&self) -> &str {
        &self.verifier_id
    }

    /// Verified improvement over the classical baseline.
    pub fn improvement(&self) -> Decimal {
        self.improvement
    }
}

/// What a decision may consume: the classical baseline, or a verified
/// candidate carried only as an ensemble feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionInput {
    ClassicalBaseline { value: Decimal, verifier_id: String },
    EnsembleFeature(VerifiedCandidate),
}

/// A raw candidate offered by a simulator, quantum-inspired solver or hardware
/// job. The baseline and check result are optional so their absence can be
/// refused rather than assumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawCandidate {
    pub substrate: Substrate,
    pub value: Option<Decimal>,
    pub classical_baseline: Option<Decimal>,
    pub classical_check_passed: bool,
}

/// What the router chose for one workload. The classical baseline is always
/// required, including when hardware is qualified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub workload: Workload,
    pub substrate: Substrate,
    pub verifier: ClassicalVerifier,
    pub classical_baseline_required: bool,
}

/// The hybrid compute router's decision entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputeRouter;

impl ComputeRouter {
    /// Choose a substrate for a workload. Refuses a workload without a
    /// registered classical check and refuses hardware without a current
    /// qualification. The classical baseline is always required, and if
    /// hardware is not requested the classical solver is selected.
    pub fn route(
        portfolio: &WorkloadPortfolio,
        registry: &ProviderRegistry,
        provider: &str,
        workload: Workload,
        prefer_hardware: bool,
    ) -> Result<Route> {
        let verifier = portfolio.dispatch(workload)?.clone();
        let substrate = if prefer_hardware {
            registry.route_to_hardware(provider, workload.id())?
        } else {
            Substrate::Classical
        };
        Ok(Route {
            workload,
            substrate,
            verifier,
            classical_baseline_required: true,
        })
    }
}

/// Classically verify a quantum or quantum-inspired candidate.
///
/// Refuses a candidate when the workload has no registered classical check,
/// when a simulator or hardware result carries no classical baseline, when the
/// check has not passed, or when a classical run is offered as a quantum
/// candidate. A candidate that does not beat the baseline (including a tie)
/// yields the classical baseline as the decision input. A winner enters only
/// as an ensemble feature.
pub fn verify_candidate(
    workload: Workload,
    portfolio: &WorkloadPortfolio,
    raw: &RawCandidate,
) -> Result<DecisionInput> {
    let verifier = portfolio.dispatch(workload)?;
    if raw.substrate == Substrate::Classical {
        return Err(Error::invalid(
            "a classical run is the baseline itself, not a quantum candidate to verify",
        ));
    }
    let baseline = raw.classical_baseline.ok_or_else(|| {
        Error::denied(format!(
            "a {} candidate for {} has no classical baseline on the same instance; it is refused",
            raw.substrate.label(),
            workload.id()
        ))
    })?;
    let value = raw.value.ok_or_else(|| {
        Error::invalid(format!(
            "a {} candidate for {} carries no value",
            raw.substrate.label(),
            workload.id()
        ))
    })?;
    if !raw.classical_check_passed {
        return Err(Error::denied(format!(
            "a {} candidate for {} has not passed the classical check; it cannot enter a decision",
            raw.substrate.label(),
            workload.id()
        )));
    }
    if value <= baseline {
        return Ok(DecisionInput::ClassicalBaseline {
            value: baseline,
            verifier_id: verifier.id.clone(),
        });
    }
    let improvement = value
        .checked_sub(baseline)
        .ok_or_else(|| Error::numeric("candidate improvement overflow"))?;
    Ok(DecisionInput::EnsembleFeature(VerifiedCandidate {
        substrate: raw.substrate,
        value,
        classical_baseline: baseline,
        verifier_id: verifier.id.clone(),
        improvement,
    }))
}
