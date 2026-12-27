//! The outside-production quantum/classical benchmark lane (R12-OBS-9164,
//! owner decisions 33.209 and 33.210).
//!
//! The production solve never records the quantum/classical delta: its
//! routing path records `QUANTUM_JOBS` only, so the `quantum-classical-delta`
//! objective reads its true unmeasured value until this lane runs. The lane
//! runs on a fixed committed instance set (`benchmarks/quantum_classical.json`)
//! against [`SimulatedProvider`], computes the classical baseline beside every
//! quantum result, and records:
//!
//! * `qip_quantum_classical_checks_total{outcome="with_baseline"|"missing_baseline"}`
//!   — the ratio-1.00 check that every harvested quantum result carries its
//!   classical baseline;
//! * `qip_quantum_classical_delta{instance=...}` — the signed fractional
//!   improvement of the quantum result over its baseline. A negative delta is
//!   reported and does not count as a missing baseline: the delta is reported,
//!   not required to be positive.
//!
//! This is a benchmark lane, not the decision core. It does not touch the
//! router or any platform cycle, and the simulated provider's result is only
//! evidence about these fixed instances, never about quantum advantage.
//!
//! Paper only, and nothing here can reach a venue.

use qip_core::error::{Error, Result};
use qip_numerics::anneal::Qubo;
use qip_observability::critical_paths::evaluate_ai;
use qip_observability::metrics::{Metrics, labels, names};
use qip_observability::slo::SloStatus;
use qip_quantum::benchmark::SolverBenchmark;
use qip_quantum::provider::SimulatedProvider;
use qip_quantum::qaoa::QaoaSettings;
use qip_quantum::solver::{ClassicalSolver, ProviderSolver, SolverEffort, SolverKind};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The service name attached to the lane's own metrics registry.
pub const LANE_SERVICE: &str = "qip-quantum-benchmark";

/// Outcome label for a harvested quantum result that carries its classical
/// baseline. This is the good outcome of the ratio-1.00 objective.
pub const WITH_BASELINE: &str = "with_baseline";

/// Outcome label for a harvested quantum result recorded without its
/// classical baseline. This is the miss outcome of the ratio-1.00 objective.
pub const MISSING_BASELINE: &str = "missing_baseline";

/// The label naming the fixed committed instance on the delta gauge.
pub const INSTANCE_LABEL: &str = "instance";

/// The exit code when the lane runs but the delta objective is not met.
pub const NOT_MET: u8 = 3;

/// The committed instance set, read at compile time so the lane cannot drift
/// with a working tree or a generated input.
pub const INSTANCE_SET_JSON: &str = include_str!("../benchmarks/quantum_classical.json");

/// The largest committed instance this statevector lane will accept. The set
/// is fixed in-repo and small; refusing a larger one keeps a mistaken edit
/// from exhausting the simulator rather than changing the lane's cost silently.
pub const MAX_COMMITTED_QUBITS: usize = 8;

/// Fixed QAOA settings for the lane: shallow, bounded and deterministic.
pub const QAOA_LAYERS: usize = 2;
/// Bounded optimiser iterations for the fixed lane.
pub const QAOA_ITERATIONS: usize = 40;
/// Bounded solver effort for the fixed lane; also caps the QAOA angle search.
pub const LANE_SWEEPS: usize = 40;

/// Fixed simulator seed for the lane.
pub const SIMULATOR_SEED: u64 = 0x51A0_9164;
/// Fixed solver effort seed for the lane.
pub const SOLVER_SEED: u64 = 0x0B5E_9164;

#[derive(Debug, Deserialize)]
struct InstanceFile {
    instances: Vec<CommittedInstance>,
}

/// One fixed committed QUBO instance of the benchmark lane.
#[derive(Clone, Debug, Deserialize)]
pub struct CommittedInstance {
    pub name: String,
    pub qubo: Qubo,
}

/// One instance's comparison in the benchmark lane.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchmarkRow {
    pub name: String,
    pub variables: usize,
    pub classical_objective: f64,
    pub quantum_objective: f64,
    /// Fractional improvement of the quantum result over its classical
    /// baseline: positive means better, negative means worse. Reported as is.
    pub delta: f64,
    pub outcome: &'static str,
}

/// What one run of the fixed committed benchmark lane recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchmarkLaneReport {
    pub rows: Vec<BenchmarkRow>,
}

impl BenchmarkLaneReport {
    /// Human-readable lines that name the classical baseline and signed delta
    /// beside every quantum result.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "quantum/classical benchmark lane on {} committed instance(s) with the simulated provider",
            self.rows.len()
        )];
        for row in &self.rows {
            lines.push(format!(
                "{} ({} variables): classical {:.6}, quantum {:.6}, delta {:+.6} ({})",
                row.name,
                row.variables,
                row.classical_objective,
                row.quantum_objective,
                row.delta,
                row.outcome
            ));
        }
        lines
    }
}

/// Parse and validate the fixed committed instance set.
pub fn committed_instances() -> Result<Vec<CommittedInstance>> {
    let parsed: InstanceFile = serde_json::from_str(INSTANCE_SET_JSON).map_err(|error| {
        Error::schema(format!(
            "the committed quantum benchmark instance set is not valid JSON: {error}"
        ))
    })?;
    if parsed.instances.is_empty() {
        return Err(Error::invalid(
            "the committed quantum benchmark instance set holds no instance",
        ));
    }
    let mut names = BTreeSet::new();
    for instance in &parsed.instances {
        if instance.name.trim().is_empty() {
            return Err(Error::invalid(
                "a committed quantum benchmark instance has a blank name",
            ));
        }
        if !names.insert(instance.name.clone()) {
            return Err(Error::invalid(format!(
                "the committed quantum benchmark instance set names {} twice",
                instance.name
            )));
        }
        if instance.qubo.n == 0 || instance.qubo.n > MAX_COMMITTED_QUBITS {
            return Err(Error::invalid(format!(
                "committed quantum benchmark instance {} has {} variables; the fixed lane accepts 1..={MAX_COMMITTED_QUBITS}",
                instance.name, instance.qubo.n
            )));
        }
        if !instance.qubo.offset.is_finite() {
            return Err(Error::numeric(format!(
                "committed quantum benchmark instance {} has a non-finite offset",
                instance.name
            )));
        }
        for &(i, j, weight) in &instance.qubo.entries {
            if i >= instance.qubo.n || j >= instance.qubo.n || i > j {
                return Err(Error::invalid(format!(
                    "committed quantum benchmark instance {} has an out-of-range or non-upper-triangular entry ({i}, {j})",
                    instance.name
                )));
            }
            if !weight.is_finite() {
                return Err(Error::numeric(format!(
                    "committed quantum benchmark instance {} has a non-finite coefficient at ({i}, {j})",
                    instance.name
                )));
            }
        }
    }
    Ok(parsed.instances)
}

/// Record one harvested quantum result on `metrics`, naming the fixed instance.
///
/// `delta` is the signed fractional improvement over the classical baseline:
/// `Some(delta)` records the baseline as carried and reports the delta,
/// while `None` records `missing_baseline` and the ratio-1.00 objective misses.
/// The real lane passes `Some` for every harvested result; the `None` arm is
/// the honest series shape that lets one missing baseline fail the objective.
pub fn record_quantum_classical_check(
    metrics: &Metrics,
    instance: &str,
    delta: Option<f64>,
) -> Result<&'static str> {
    if instance.trim().is_empty() {
        return Err(Error::invalid(
            "a quantum benchmark check must name its fixed instance",
        ));
    }
    let outcome = match delta {
        Some(delta) => {
            if !delta.is_finite() {
                return Err(Error::numeric(format!(
                    "quantum benchmark instance {instance} stated a non-finite delta {delta}"
                )));
            }
            metrics.gauge(
                names::QUANTUM_CLASSICAL_DELTA,
                labels([(INSTANCE_LABEL, instance)]),
                delta,
            );
            WITH_BASELINE
        }
        None => MISSING_BASELINE,
    };
    metrics.count(
        names::QUANTUM_CLASSICAL_CHECKS,
        labels([("outcome", outcome)]),
    );
    Ok(outcome)
}

/// Run the fixed committed benchmark lane against the simulated provider and
/// record its checks and signed deltas on `metrics`.
///
/// The classical baseline is computed by [`SolverBenchmark`] before the
/// quantum entrant; a result is recorded only when the quantum entrant
/// produced a classically validated answer beside that baseline.
pub fn run_committed(metrics: &Metrics) -> Result<BenchmarkLaneReport> {
    let instances = committed_instances()?;
    let qaoa = QaoaSettings {
        layers: QAOA_LAYERS,
        optimiser_iterations: QAOA_ITERATIONS,
        shots: 0,
    };
    let mut rows = Vec::with_capacity(instances.len());
    for (index, instance) in instances.into_iter().enumerate() {
        let quantum = ProviderSolver::new(
            Arc::new(SimulatedProvider::new(
                SIMULATOR_SEED.wrapping_add(index as u64),
            )),
            qaoa,
        );
        let report = SolverBenchmark::new(ClassicalSolver::exhaustive(20))
            .with_solver(Arc::new(quantum))
            .with_effort(SolverEffort {
                sweeps: LANE_SWEEPS,
                restarts: 1,
                seed: SOLVER_SEED.wrapping_add(index as u64),
            })
            .with_repeats(1)
            .run(&instance.qubo)?;
        let classical_objective = report.baseline_objective().ok_or_else(|| {
            Error::numeric(format!(
                "the benchmark lane has no classical baseline for instance {}",
                instance.name
            ))
        })?;
        let quantum_record = report
            .entrants
            .iter()
            .find(|record| record.kind == SolverKind::Quantum)
            .ok_or_else(|| {
                Error::invalid(format!(
                    "the benchmark lane ran no simulated quantum entrant for instance {}",
                    instance.name
                ))
            })?;
        let Some(solution) = quantum_record.usable_solution() else {
            let why = quantum_record
                .refusal
                .clone()
                .unwrap_or_else(|| "no validated answer was recorded".to_string());
            return Err(Error::numeric(format!(
                "the benchmark lane harvested no validated quantum result for instance {}: {why}",
                instance.name
            )));
        };
        let delta = quantum_record
            .quality
            .map(|quality| quality.improvement_over_baseline)
            .ok_or_else(|| {
                Error::numeric(format!(
                    "the benchmark lane has no quantum/classical delta for instance {}",
                    instance.name
                ))
            })?;
        let outcome = record_quantum_classical_check(metrics, &instance.name, Some(delta))?;
        rows.push(BenchmarkRow {
            name: instance.name,
            variables: instance.qubo.n,
            classical_objective,
            quantum_objective: solution.objective(),
            delta,
            outcome,
        });
    }
    Ok(BenchmarkLaneReport { rows })
}

/// The `quantum-classical-delta` objective as this lane's registry evaluates it.
pub fn delta_status(metrics: &Metrics) -> Result<SloStatus> {
    evaluate_ai(&metrics.snapshot())
        .into_iter()
        .find(|status| status.slo.name == qip_observability::slo::QUANTUM_CLASSICAL_DELTA)
        .ok_or_else(|| Error::invalid("the quantum-classical-delta objective is not declared"))
}

/// `qip quantum-benchmark [no arguments]`: run the lane outside the
/// production solve and print the signed deltas and objective standing.
pub fn run(args: &[String]) -> Result<(Vec<String>, u8)> {
    if let Some(argument) = args.first() {
        return Err(Error::invalid(format!(
            "unexpected argument {argument}; usage: qip quantum-benchmark"
        )));
    }
    let metrics = Metrics::new(LANE_SERVICE);
    let report = run_committed(&metrics)?;
    let mut lines = report.lines();
    let status = delta_status(&metrics)?;
    lines.push(format!(
        "quantum-classical-delta: observations={} achieved={:.4} target={:.2} met={}",
        status.observations, status.achieved, status.slo.target, status.is_met
    ));
    let code = if status.is_observed() && status.is_met {
        0
    } else {
        NOT_MET
    };
    Ok((lines, code))
}
