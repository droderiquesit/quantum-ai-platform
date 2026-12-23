//! Provider qualification and the measured benchmark protocol (§36.3).
//!
//! A hardware provider is qualified only by a recorded benchmark on identical
//! problem instances across classical baseline, simulator, quantum-inspired
//! solver and hardware job. The score is net economic value after job cost,
//! latency, queue delay and failure rate. A tie goes to the classical solver,
//! and rolling degradation de-qualifies the provider.

use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The four substrates every qualification benchmark compares on the same
/// instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Substrate {
    Classical,
    Simulator,
    QuantumInspired,
    Hardware,
}

impl Substrate {
    /// Every substrate, classical first so a tie is kept by the baseline.
    pub const ALL: [Self; 4] = [
        Self::Classical,
        Self::Simulator,
        Self::QuantumInspired,
        Self::Hardware,
    ];

    /// Stable label for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Classical => "classical",
            Self::Simulator => "simulator",
            Self::QuantumInspired => "quantum-inspired",
            Self::Hardware => "hardware",
        }
    }
}

/// The cost model that turns a benchmark run into net economic value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostModel {
    /// Cost of one millisecond of latency.
    pub latency_cost_per_ms: Decimal,
    /// Cost of one millisecond of queue delay.
    pub queue_cost_per_ms: Decimal,
    /// Penalty charged for a failed run.
    pub failure_penalty: Decimal,
}

impl CostModel {
    /// Refuse a cost model with a negative coefficient: a negative cost would
    /// reward slow or failing runs.
    pub fn validate(&self) -> Result<()> {
        if self.latency_cost_per_ms.is_negative()
            || self.queue_cost_per_ms.is_negative()
            || self.failure_penalty.is_negative()
        {
            return Err(Error::invalid(
                "benchmark cost coefficients cannot be negative",
            ));
        }
        Ok(())
    }

    /// Solution quality minus job cost, latency cost, queue cost and failure
    /// penalty. Checked arithmetic throughout: an overflow is refused, never
    /// folded into a zero cost.
    pub fn net_economic_value(
        &self,
        solution_quality: Decimal,
        job_cost: Decimal,
        latency_ms: u64,
        queue_delay_ms: u64,
        failed: bool,
    ) -> Result<Decimal> {
        self.validate()?;
        let latency = Decimal::from_int(
            i64::try_from(latency_ms)
                .map_err(|_| Error::numeric("latency exceeds representable range"))?,
        );
        let queue = Decimal::from_int(
            i64::try_from(queue_delay_ms)
                .map_err(|_| Error::numeric("queue delay exceeds representable range"))?,
        );
        let latency_cost = latency
            .checked_mul(self.latency_cost_per_ms)
            .ok_or_else(|| Error::numeric("latency cost overflow"))?;
        let queue_cost = queue
            .checked_mul(self.queue_cost_per_ms)
            .ok_or_else(|| Error::numeric("queue cost overflow"))?;
        let mut value = solution_quality
            .checked_sub(job_cost)
            .ok_or_else(|| Error::numeric("net economic value overflow"))?
            .checked_sub(latency_cost)
            .ok_or_else(|| Error::numeric("net economic value overflow"))?
            .checked_sub(queue_cost)
            .ok_or_else(|| Error::numeric("net economic value overflow"))?;
        if failed {
            value = value
                .checked_sub(self.failure_penalty)
                .ok_or_else(|| Error::numeric("failure penalty overflow"))?;
        }
        Ok(value)
    }
}

/// One run of one substrate on one problem instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceRun {
    /// The shared problem instance identifier.
    pub instance_id: String,
    /// The substrate that produced the solution.
    pub substrate: Substrate,
    /// Solution quality in money units.
    pub solution_quality: Decimal,
    /// Job cost charged for this run.
    pub job_cost: Decimal,
    /// Wall-clock latency in milliseconds.
    pub latency_ms: u64,
    /// Queue delay in milliseconds.
    pub queue_delay_ms: u64,
    /// Whether the run failed.
    pub failed: bool,
}

impl InstanceRun {
    /// Net economic value of this run under the given cost model.
    pub fn net_value(&self, costs: &CostModel) -> Result<Decimal> {
        costs.net_economic_value(
            self.solution_quality,
            self.job_cost,
            self.latency_ms,
            self.queue_delay_ms,
            self.failed,
        )
    }
}

/// A recorded benchmark for one provider on one workload across instances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkRecord {
    /// Hardware provider identifier.
    pub provider: String,
    /// Workload identifier from the portfolio.
    pub workload_id: String,
    /// Runs for every substrate over the identical instance set.
    pub runs: Vec<InstanceRun>,
    /// The cost model applied to each run.
    pub cost_model: CostModel,
}

/// The mean of a non-empty list of decimal values.
fn mean(values: &[Decimal]) -> Result<Decimal> {
    if values.is_empty() {
        return Err(Error::invalid("mean of an empty set is undefined"));
    }
    let mut sum = Decimal::ZERO;
    for value in values {
        sum = sum
            .checked_add(*value)
            .ok_or_else(|| Error::numeric("mean overflow"))?;
    }
    let count = i64::try_from(values.len()).map_err(|_| Error::numeric("count overflow"))?;
    sum.checked_div(Decimal::from_int(count))
        .ok_or_else(|| Error::numeric("mean division failed"))
}

impl BenchmarkRecord {
    /// Check that every substrate ran the same non-empty instance set, once
    /// each. Refuse a missing substrate or a mismatched instance set: a
    /// qualification on different problems proves nothing.
    pub fn validate_identical_instances(&self) -> Result<()> {
        if self.provider.trim().is_empty() {
            return Err(Error::invalid("benchmark record needs a provider id"));
        }
        if self.workload_id.trim().is_empty() {
            return Err(Error::invalid("benchmark record needs a workload id"));
        }
        self.cost_model.validate()?;
        let mut sets: BTreeMap<Substrate, BTreeSet<String>> = BTreeMap::new();
        let mut seen: BTreeSet<(Substrate, String)> = BTreeSet::new();
        for run in &self.runs {
            if run.instance_id.trim().is_empty() {
                return Err(Error::invalid("benchmark run needs an instance id"));
            }
            if !seen.insert((run.substrate, run.instance_id.clone())) {
                return Err(Error::invalid(format!(
                    "duplicate run for {} on instance {}",
                    run.substrate.label(),
                    run.instance_id
                )));
            }
            sets.entry(run.substrate)
                .or_default()
                .insert(run.instance_id.clone());
        }
        let Some(classical) = sets.get(&Substrate::Classical) else {
            return Err(Error::invalid(
                "benchmark needs a classical baseline run on the same instances",
            ));
        };
        if classical.is_empty() {
            return Err(Error::invalid("benchmark has no classical instances"));
        }
        for substrate in Substrate::ALL {
            let Some(instances) = sets.get(&substrate) else {
                return Err(Error::invalid(format!(
                    "benchmark has no {} runs; all four substrates are required",
                    substrate.label()
                )));
            };
            if instances != classical {
                return Err(Error::invalid(format!(
                    "{} ran a different instance set from the classical baseline",
                    substrate.label()
                )));
            }
        }
        Ok(())
    }

    /// The mean net economic value per substrate.
    pub fn mean_scores(&self) -> Result<BTreeMap<Substrate, Decimal>> {
        self.validate_identical_instances()?;
        let mut scores: BTreeMap<Substrate, Vec<Decimal>> = BTreeMap::new();
        for run in &self.runs {
            scores
                .entry(run.substrate)
                .or_default()
                .push(run.net_value(&self.cost_model)?);
        }
        let mut means = BTreeMap::new();
        for substrate in Substrate::ALL {
            let values = scores.get(&substrate).ok_or_else(|| {
                Error::invalid(format!("no {} runs in benchmark", substrate.label()))
            })?;
            means.insert(substrate, mean(values)?);
        }
        Ok(means)
    }

    /// The substrate with the highest mean net economic value. A tie with the
    /// classical baseline keeps the classical solver; the comparison is strict
    /// so the baseline wins every equal score.
    pub fn best_substrate(&self) -> Result<Substrate> {
        let means = self.mean_scores()?;
        let classical = *means
            .get(&Substrate::Classical)
            .ok_or_else(|| Error::invalid("missing classical mean"))?;
        let mut best = Substrate::Classical;
        let mut best_score = classical;
        for substrate in [
            Substrate::Simulator,
            Substrate::QuantumInspired,
            Substrate::Hardware,
        ] {
            let score = *means
                .get(&substrate)
                .ok_or_else(|| Error::invalid("missing substrate mean"))?;
            if score > best_score {
                best = substrate;
                best_score = score;
            }
        }
        Ok(best)
    }

    /// Whether `candidate` beats the classical baseline with statistical
    /// significance. Paired differences are taken per instance; the mean must
    /// exceed zero by at least 1.96 standard errors. Fewer than two paired
    /// instances cannot establish significance and return false.
    pub fn significant_advantage(&self, candidate: Substrate) -> Result<bool> {
        self.validate_identical_instances()?;
        if candidate == Substrate::Classical {
            return Ok(false);
        }
        let mut classical: BTreeMap<&str, Decimal> = BTreeMap::new();
        let mut other: BTreeMap<&str, Decimal> = BTreeMap::new();
        for run in &self.runs {
            let value = run.net_value(&self.cost_model)?;
            if run.substrate == Substrate::Classical {
                classical.insert(run.instance_id.as_str(), value);
            } else if run.substrate == candidate {
                other.insert(run.instance_id.as_str(), value);
            }
        }
        let mut differences: Vec<f64> = Vec::new();
        for (instance, baseline) in &classical {
            let Some(value) = other.get(instance) else {
                return Err(Error::invalid(format!(
                    "{} has no run for instance {instance}",
                    candidate.label()
                )));
            };
            // Statistics boundary: money is compared as Decimal, and only the
            // paired differences cross to f64 for the significance test.
            differences.push(
                value
                    .checked_sub(*baseline)
                    .map_or(f64::NAN, Decimal::to_f64),
            );
        }
        if differences.len() < 2 {
            return Ok(false);
        }
        if differences.iter().any(|value| !value.is_finite()) {
            return Err(Error::numeric("difference could not be represented"));
        }
        let n = differences.len() as f64;
        let mean_diff = differences.iter().sum::<f64>() / n;
        if mean_diff <= 0.0 {
            return Ok(false);
        }
        let variance = differences
            .iter()
            .map(|value| (value - mean_diff).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        let standard_error = variance.sqrt() / n.sqrt();
        Ok(mean_diff - 1.96 * standard_error > 0.0)
    }
}

/// The outcome of evaluating one benchmark record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualificationRecord {
    /// Hardware provider identifier.
    pub provider: String,
    /// Workload identifier.
    pub workload_id: String,
    /// Mean net economic value per substrate.
    pub scores: BTreeMap<Substrate, Decimal>,
    /// Substrate selected by the benchmark itself; classical on a tie.
    pub selected: Substrate,
    /// Whether the hardware advantage is statistically significant.
    pub statistically_significant: bool,
    /// Whether the provider may route this workload to hardware.
    pub qualified: bool,
    /// Hardware mean minus classical mean.
    pub margin: Decimal,
}

impl QualificationRecord {
    /// Evaluate a recorded benchmark. Hardware is qualified only when it is
    /// the best substrate and beats the classical baseline with statistical
    /// significance. A tie selects classical and qualifies nobody.
    pub fn evaluate(record: &BenchmarkRecord) -> Result<Self> {
        let scores = record.mean_scores()?;
        let classical = *scores
            .get(&Substrate::Classical)
            .ok_or_else(|| Error::invalid("missing classical score"))?;
        let hardware = *scores
            .get(&Substrate::Hardware)
            .ok_or_else(|| Error::invalid("missing hardware score"))?;
        let margin = hardware
            .checked_sub(classical)
            .ok_or_else(|| Error::numeric("margin overflow"))?;
        let selected = record.best_substrate()?;
        let statistically_significant = record.significant_advantage(Substrate::Hardware)?;
        let qualified = statistically_significant && selected == Substrate::Hardware;
        Ok(Self {
            provider: record.provider.clone(),
            workload_id: record.workload_id.clone(),
            scores,
            selected,
            statistically_significant,
            qualified,
            margin,
        })
    }
}

/// The qualified providers for each workload, with rolling degradation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderRegistry {
    window: usize,
    floor: Decimal,
    records: BTreeMap<String, BTreeMap<String, QualificationRecord>>,
    rolling_margins: BTreeMap<String, BTreeMap<String, Vec<Decimal>>>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self {
            window: 3,
            floor: Decimal::ZERO,
            records: BTreeMap::new(),
            rolling_margins: BTreeMap::new(),
        }
    }
}

impl ProviderRegistry {
    /// A registry that keeps the last three margins and requires a positive
    /// rolling mean.
    pub fn new() -> Self {
        Self::default()
    }

    /// A registry with an explicit rolling window and margin floor. Both are
    /// policy inputs; a zero window or negative floor is refused.
    pub fn with_policy(window: usize, floor: Decimal) -> Result<Self> {
        if window == 0 {
            return Err(Error::invalid(
                "rolling benchmark window must be at least one",
            ));
        }
        if floor.is_negative() {
            return Err(Error::invalid("rolling margin floor cannot be negative"));
        }
        Ok(Self {
            window,
            floor,
            ..Self::default()
        })
    }

    /// Record one benchmark for a provider and workload. A qualified result
    /// installs the provider; a tie, a loss, a non-significant result, a
    /// degraded rolling mean or a failed re-benchmark removes the provider's
    /// qualification for that workload.
    pub fn record_benchmark(&mut self, benchmark: &BenchmarkRecord) -> Result<QualificationRecord> {
        let evaluation = QualificationRecord::evaluate(benchmark)?;
        let provider = benchmark.provider.clone();
        let workload = benchmark.workload_id.clone();
        let margins = self
            .rolling_margins
            .entry(provider.clone())
            .or_default()
            .entry(workload.clone())
            .or_default();
        margins.push(evaluation.margin);
        if margins.len() > self.window {
            let excess = margins.len() - self.window;
            margins.drain(..excess);
        }
        let rolling = mean(margins)?;
        let mut record = evaluation;
        record.qualified = record.qualified && rolling > self.floor;
        if record.qualified {
            self.records
                .entry(provider)
                .or_default()
                .insert(workload, record.clone());
        } else if let Some(by_workload) = self.records.get_mut(&record.provider) {
            by_workload.remove(&record.workload_id);
        }
        Ok(record)
    }

    /// Route a workload to a hardware provider. Refused without a current
    /// qualification record.
    pub fn route_to_hardware(&self, provider: &str, workload_id: &str) -> Result<Substrate> {
        let qualified = self
            .qualification(provider, workload_id)
            .is_some_and(|record| record.qualified);
        if !qualified {
            return Err(Error::denied(format!(
                "provider {provider} is not qualified for workload {workload_id}; a hardware job is refused"
            )));
        }
        Ok(Substrate::Hardware)
    }

    /// The current qualification record, if the provider is installed.
    pub fn qualification(&self, provider: &str, workload_id: &str) -> Option<&QualificationRecord> {
        self.records
            .get(provider)
            .and_then(|by_workload| by_workload.get(workload_id))
    }

    /// Whether a provider is currently qualified for a workload.
    pub fn is_qualified(&self, provider: &str, workload_id: &str) -> bool {
        self.qualification(provider, workload_id)
            .is_some_and(|record| record.qualified)
    }

    /// The rolling margins kept for a provider and workload.
    pub fn rolling_margins(&self, provider: &str, workload_id: &str) -> &[Decimal] {
        self.rolling_margins
            .get(provider)
            .and_then(|by_workload| by_workload.get(workload_id))
            .map_or(&[], Vec::as_slice)
    }
}
