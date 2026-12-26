//! The v13.0 eligible workload portfolio (§36.2).
//!
//! Quantum and quantum-inspired methods are considered only for a workload
//! that maps to a registered classical check. A workload with no verifier
//! cannot be dispatched: without a same-instance baseline there is no way to
//! tell a better answer from a more expensive guess.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One of the seven v13.0 eligible workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Workload {
    PortfolioSelection,
    ArbitragePathSearch,
    HedgeBasketSelection,
    FeatureEnsembleSelection,
    ScenarioSampling,
    GraphClustering,
    ComputeCrawlScheduling,
}

impl Workload {
    /// Every listed workload, in the order of the §36.2 table.
    pub const ALL: [Self; 7] = [
        Self::PortfolioSelection,
        Self::ArbitragePathSearch,
        Self::HedgeBasketSelection,
        Self::FeatureEnsembleSelection,
        Self::ScenarioSampling,
        Self::GraphClustering,
        Self::ComputeCrawlScheduling,
    ];

    /// Stable identifier used by registries and benchmark records.
    pub const fn id(self) -> &'static str {
        match self {
            Self::PortfolioSelection => "portfolio-selection",
            Self::ArbitragePathSearch => "arbitrage-path-search",
            Self::HedgeBasketSelection => "hedge-basket-selection",
            Self::FeatureEnsembleSelection => "feature-ensemble-selection",
            Self::ScenarioSampling => "scenario-sampling",
            Self::GraphClustering => "graph-clustering",
            Self::ComputeCrawlScheduling => "compute-crawl-scheduling",
        }
    }
}

/// The problem form a workload is encoded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProblemForm {
    QuboIsingQaoa,
    QuboTwoToTwentyLegGraphSearch,
    QuboIsingSampling,
    QuboKernelSubset,
    SamplingAmplitudeTechniques,
    GraphSpectralKernelClustering,
    QuboScheduling,
}

impl ProblemForm {
    /// A short human-readable label for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::QuboIsingQaoa => "QUBO/Ising, QAOA",
            Self::QuboTwoToTwentyLegGraphSearch => "QUBO, graph search (2-20 legs)",
            Self::QuboIsingSampling => "QUBO, sampling",
            Self::QuboKernelSubset => "QUBO, kernels",
            Self::SamplingAmplitudeTechniques => "sampling, amplitude techniques",
            Self::GraphSpectralKernelClustering => "graph, spectral, kernels",
            Self::QuboScheduling => "QUBO",
        }
    }
}

/// The classical check that verifies any candidate for a workload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassicalVerifier {
    /// Stable verifier identifier.
    pub id: String,
    /// What the verifier computes.
    pub description: String,
    /// The acceptance check it applies to a candidate.
    pub check: String,
}

/// A workload registered with its form and mandatory classical check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkloadRegistration {
    /// The workload being registered.
    pub workload: Workload,
    /// The form the workload is encoded in.
    pub form: ProblemForm,
    /// The classical check that must be solved on the same instance.
    pub classical_verifier: ClassicalVerifier,
    /// Quantum-inspired classical solvers are first-class candidates because
    /// they run on CPU/GPU and can win today.
    pub quantum_inspired_first_class: bool,
}

impl WorkloadRegistration {
    /// Refuse a registration whose classical check is blank: a workload with
    /// no verifier cannot be dispatched.
    pub fn validate(&self) -> Result<()> {
        if self.classical_verifier.id.trim().is_empty()
            || self.classical_verifier.description.trim().is_empty()
            || self.classical_verifier.check.trim().is_empty()
        {
            return Err(Error::invalid(format!(
                "workload {} has no registered classical check; it cannot be dispatched",
                self.workload.id()
            )));
        }
        Ok(())
    }
}

/// The registry of dispatchable workloads and their classical verifiers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkloadPortfolio {
    registrations: BTreeMap<Workload, WorkloadRegistration>,
}

impl WorkloadPortfolio {
    /// An empty portfolio; every dispatch is refused until a workload is
    /// registered with a classical verifier.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a workload. A blank verifier is refused rather than stored, so
    /// dispatch cannot succeed later by accident.
    pub fn register(&mut self, registration: WorkloadRegistration) -> Result<()> {
        registration.validate()?;
        self.registrations
            .insert(registration.workload, registration);
        Ok(())
    }

    /// Remove a registration, for example when a verifier is withdrawn.
    pub fn withdraw(&mut self, workload: Workload) -> Option<WorkloadRegistration> {
        self.registrations.remove(&workload)
    }

    /// Return the registration for a workload, refusing an unregistered one.
    pub fn registration(&self, workload: Workload) -> Result<&WorkloadRegistration> {
        self.registrations.get(&workload).ok_or_else(|| {
            Error::denied(format!(
                "workload {} is not registered with a classical verifier",
                workload.id()
            ))
        })
    }

    /// Dispatch precondition: returns the classical verifier that must run on
    /// the same instance. Refuses any workload without one.
    pub fn dispatch(&self, workload: Workload) -> Result<&ClassicalVerifier> {
        Ok(&self.registration(workload)?.classical_verifier)
    }

    /// Every registered workload in identifier order.
    pub fn registered(&self) -> Vec<Workload> {
        self.registrations.keys().copied().collect()
    }

    /// The seven §36.2 workloads with their forms and required classical
    /// checks. Quantum-inspired solvers are marked first-class for every row.
    pub fn with_standard_workloads() -> Self {
        let mut portfolio = Self::new();
        let rows = [
            (
                Workload::PortfolioSelection,
                ProblemForm::QuboIsingQaoa,
                "classical-portfolio-full-score",
                "Full constraint score and net return after costs on the same instance",
                "reject a candidate that violates cardinality, turnover or cost constraints; compare net return after costs with the classical solution",
            ),
            (
                Workload::ArbitragePathSearch,
                ProblemForm::QuboTwoToTwentyLegGraphSearch,
                "classical-arbitrage-executable-edge",
                "Executable edge after fees, latency and unwind for a 2-20 leg path",
                "reject any path that is not executable after fees, latency and unwind; compare net edge with the classical shortest-path baseline",
            ),
            (
                Workload::HedgeBasketSelection,
                ProblemForm::QuboIsingSampling,
                "classical-hedge-basket-cost",
                "Hedge cost, basis risk and survival constraints",
                "check survival constraints and basis risk; compare hedge cost with the classical basket",
            ),
            (
                Workload::FeatureEnsembleSelection,
                ProblemForm::QuboKernelSubset,
                "classical-feature-ensemble-out-of-sample",
                "Out-of-sample score against the classical baseline",
                "score the subset out of sample on the same split and compare with the classical baseline",
            ),
            (
                Workload::ScenarioSampling,
                ProblemForm::SamplingAmplitudeTechniques,
                "classical-scenario-distribution-validity",
                "Distribution validity and economic cost",
                "reject a sampled distribution that fails validity checks; compare economic cost with the classical scenario set",
            ),
            (
                Workload::GraphClustering,
                ProblemForm::GraphSpectralKernelClustering,
                "classical-entity-resolution-labelled-pairs",
                "Precision and recall on labelled pairs and cost",
                "score precision and recall on the labelled pairs and compare cost with the classical clustering",
            ),
            (
                Workload::ComputeCrawlScheduling,
                ProblemForm::QuboScheduling,
                "classical-scheduling-makespan-cost",
                "Measured makespan and cost against a greedy baseline",
                "simulate the schedule for makespan and cost and compare with the greedy classical baseline",
            ),
        ];
        for (workload, form, id, description, check) in rows {
            let registration = WorkloadRegistration {
                workload,
                form,
                classical_verifier: ClassicalVerifier {
                    id: id.to_string(),
                    description: description.to_string(),
                    check: check.to_string(),
                },
                quantum_inspired_first_class: true,
            };
            // The table itself is a constant: every row carries a verifier.
            // Validation is exercised by the registration API and its tests.
            portfolio.registrations.insert(workload, registration);
        }
        portfolio
    }
}
