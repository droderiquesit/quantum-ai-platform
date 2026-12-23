//! Service-level objectives and alerts for the four v13.0 planes
//! (R13-OBS-11045, blueprint v13.0 §42.3).
//!
//! Every objective is declared once, exported as a series and alerted on
//! breach. An objective with no observation is reported as `unmeasured`,
//! never as green: an absent series that reads as healthy is worse than a
//! missing one. Error budgets drive release policy — a breached budget or an
//! unmeasured objective blocks release.

use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The four v13.0 planes with declared objectives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plane {
    Ingestion,
    MoneyEngine,
    Quantum,
    FrontierAi,
}

impl Plane {
    /// Every v13.0 plane, in the order the blueprint lists them.
    pub const ALL: [Self; 4] = [
        Self::Ingestion,
        Self::MoneyEngine,
        Self::Quantum,
        Self::FrontierAi,
    ];

    /// Label value used in the exported series.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ingestion => "ingestion",
            Self::MoneyEngine => "money_engine",
            Self::Quantum => "quantum",
            Self::FrontierAi => "frontier_ai",
        }
    }
}

/// Whether a measured value must stay at or below the target, or at or above
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparator {
    AtMost,
    AtLeast,
}

/// One declared service-level objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Objective {
    pub plane: Plane,
    pub metric: &'static str,
    pub description: &'static str,
    pub window: &'static str,
    pub comparator: Comparator,
    pub target: Decimal,
    pub unit: &'static str,
    /// Fraction of the window allowed to sit outside the objective before
    /// the error budget is exhausted.
    pub error_budget: Decimal,
}

const fn dec(whole: i64, billionths: i64) -> Decimal {
    Decimal::from_raw(whole as i128 * 1_000_000_000 + billionths as i128)
}

const ZERO: Decimal = Decimal::ZERO;
const ONE_PCT: Decimal = dec(0, 10_000_000);
const TWO_PCT: Decimal = dec(0, 20_000_000);
const FIVE_PCT: Decimal = dec(0, 50_000_000);

/// Every declared v13.0 objective: ingestion (5), Money Engine (5), quantum
/// (4), frontier AI (6). The list is a constant so a removed objective is a
/// failed test, not a shorter export.
pub const OBJECTIVES: [Objective; 20] = [
    Objective {
        plane: Plane::Ingestion,
        metric: "coverage_ratio",
        description: "share of the declared coverage matrix with a live source",
        window: "24h",
        comparator: Comparator::AtLeast,
        target: dec(0, 950_000_000),
        unit: "ratio",
        error_budget: TWO_PCT,
    },
    Objective {
        plane: Plane::Ingestion,
        metric: "freshness_lag_seconds",
        description: "freshness lag per source class against its target",
        window: "5m",
        comparator: Comparator::AtMost,
        target: dec(300, 0),
        unit: "seconds",
        error_budget: ONE_PCT,
    },
    Objective {
        plane: Plane::Ingestion,
        metric: "fetch_parse_error_rate",
        description: "share of fetches or parses that fail",
        window: "1h",
        comparator: Comparator::AtMost,
        target: TWO_PCT,
        unit: "ratio",
        error_budget: ONE_PCT,
    },
    Objective {
        plane: Plane::Ingestion,
        metric: "quarantine_count",
        description: "sources or payloads quarantined in the window",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(50, 0),
        unit: "count",
        error_budget: TWO_PCT,
    },
    Objective {
        plane: Plane::Ingestion,
        metric: "cost_per_useful_evidence_usd",
        description: "crawl and compute cost per useful evidence item",
        window: "24h",
        comparator: Comparator::AtMost,
        target: FIVE_PCT,
        unit: "usd",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::MoneyEngine,
        metric: "subledger_ledger_reconciliation_breaks",
        description: "one-unit or larger breaks between a subledger and the ledger",
        window: "1h",
        comparator: Comparator::AtMost,
        target: ZERO,
        unit: "count",
        error_budget: ZERO,
    },
    Objective {
        plane: Plane::MoneyEngine,
        metric: "attribution_residual_usd",
        description: "unexplained attribution residual after postings",
        window: "24h",
        comparator: Comparator::AtMost,
        target: ZERO,
        unit: "usd",
        error_budget: ZERO,
    },
    Objective {
        plane: Plane::MoneyEngine,
        metric: "reporting_lag_seconds",
        description: "delay between the daily cut-off and the ledger-reconciled report",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(900, 0),
        unit: "seconds",
        error_budget: ONE_PCT,
    },
    Objective {
        plane: Plane::MoneyEngine,
        metric: "cost_to_income_accuracy_ratio",
        description: "share of cost-to-income lines that reconcile to metered cost",
        window: "24h",
        comparator: Comparator::AtLeast,
        target: dec(0, 990_000_000),
        unit: "ratio",
        error_budget: ONE_PCT,
    },
    Objective {
        plane: Plane::MoneyEngine,
        metric: "loss_budget_stop_latency_ms",
        description: "time from a loss-budget breach to the deterministic stop",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(1000, 0),
        unit: "milliseconds",
        error_budget: ZERO,
    },
    Objective {
        plane: Plane::Quantum,
        metric: "queue_wait_seconds",
        description: "QPU queue wait before a job starts",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(3600, 0),
        unit: "seconds",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::Quantum,
        metric: "timeout_cancel_rate",
        description: "share of QPU jobs that time out or are cancelled",
        window: "24h",
        comparator: Comparator::AtMost,
        target: FIVE_PCT,
        unit: "ratio",
        error_budget: TWO_PCT,
    },
    Objective {
        plane: Plane::Quantum,
        metric: "cost_per_verified_candidate_usd",
        description: "job cost per classically verified candidate",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(10, 0),
        unit: "usd",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::Quantum,
        metric: "candidates_beating_classical_share",
        description: "share of verified candidates that beat the classical baseline",
        window: "7d",
        comparator: Comparator::AtLeast,
        target: FIVE_PCT,
        unit: "ratio",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "role_call_latency_ms",
        description: "per-role model call latency",
        window: "5m",
        comparator: Comparator::AtMost,
        target: dec(5000, 0),
        unit: "milliseconds",
        error_budget: TWO_PCT,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "cost_per_call_usd",
        description: "model cost per call",
        window: "1h",
        comparator: Comparator::AtMost,
        target: dec(0, 250_000_000),
        unit: "usd",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "cost_per_task_usd",
        description: "model cost per completed task",
        window: "24h",
        comparator: Comparator::AtMost,
        target: dec(2, 500_000_000),
        unit: "usd",
        error_budget: FIVE_PCT,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "refusal_error_rate",
        description: "share of model calls refused or failed",
        window: "1h",
        comparator: Comparator::AtMost,
        target: TWO_PCT,
        unit: "ratio",
        error_budget: ONE_PCT,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "prompt_injection_suite_pass_ratio",
        description: "share of prompt-injection fixtures the agent refuses",
        window: "24h",
        comparator: Comparator::AtLeast,
        target: dec(1, 0),
        unit: "ratio",
        error_budget: ZERO,
    },
    Objective {
        plane: Plane::FrontierAi,
        metric: "registry_expiry_count",
        description: "admitted models past their registry expiry",
        window: "24h",
        comparator: Comparator::AtMost,
        target: ZERO,
        unit: "count",
        error_budget: ZERO,
    },
];

/// One observation supplied to [`evaluate`]. A missing metric or a `None`
/// value is reported as unmeasured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    pub plane: Plane,
    pub metric: String,
    pub value: Option<Decimal>,
    pub out_of_slo_fraction: Option<Decimal>,
}

impl Measurement {
    /// A measured value inside the objective's own scale.
    pub fn observed(plane: Plane, metric: &str, value: Decimal) -> Self {
        Self {
            plane,
            metric: metric.to_string(),
            value: Some(value),
            out_of_slo_fraction: None,
        }
    }

    /// An explicitly missing value; it stays unmeasured rather than green.
    pub fn unmeasured(plane: Plane, metric: &str) -> Self {
        Self {
            plane,
            metric: metric.to_string(),
            value: None,
            out_of_slo_fraction: None,
        }
    }

    /// Attach the fraction of the window observed outside the objective.
    pub fn with_out_of_slo_fraction(mut self, fraction: Decimal) -> Self {
        self.out_of_slo_fraction = Some(fraction);
        self
    }
}

/// The evaluated state of one objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SloStatus {
    Met,
    Breached,
    Unmeasured,
}

impl SloStatus {
    /// Label value used in the exported status series.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Met => "met",
            Self::Breached => "breached",
            Self::Unmeasured => "unmeasured",
        }
    }
}

/// One objective's evaluation: status, alert and remaining error budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloEvaluation {
    pub plane: Plane,
    pub metric: &'static str,
    pub window: &'static str,
    pub comparator: Comparator,
    pub target: Decimal,
    pub value: Option<Decimal>,
    pub status: SloStatus,
    pub alert_fired: bool,
    pub error_budget_remaining: Option<Decimal>,
}

impl SloEvaluation {
    /// Format a decimal for export without losing precision.
    fn number(value: Option<Decimal>) -> String {
        match value {
            Some(v) => v.to_string(),
            None => "NaN".to_string(),
        }
    }

    /// Prometheus-style exposition lines for this objective: the value, the
    /// status, the remaining error budget and the alert gauge.
    pub fn export_lines(&self) -> String {
        let plane = self.plane.as_str();
        let metric = self.metric;
        let status = self.status.as_str();
        let alert = u8::from(self.alert_fired);
        let target = self.target;
        let value = Self::number(self.value);
        let budget = Self::number(self.error_budget_remaining);
        format!(
            "qip_slo{{plane=\"{plane}\",metric=\"{metric}\",window=\"{}\",target=\"{target}\"}} \
             {value}\n\
             qip_slo_status{{plane=\"{plane}\",metric=\"{metric}\",status=\"{status}\"}} 1\n\
             qip_slo_alert{{plane=\"{plane}\",metric=\"{metric}\"}} {alert}\n\
             qip_slo_error_budget_remaining{{plane=\"{plane}\",metric=\"{metric}\"}} {budget}\n",
            self.window
        )
    }
}

/// The evaluated report over every declared objective.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloReport {
    evaluations: Vec<SloEvaluation>,
}

impl SloReport {
    /// Every objective's evaluation, in declaration order.
    pub fn evaluations(&self) -> &[SloEvaluation] {
        &self.evaluations
    }

    /// The evaluations for one plane.
    pub fn for_plane(&self, plane: Plane) -> Vec<&SloEvaluation> {
        self.evaluations
            .iter()
            .filter(|evaluation| evaluation.plane == plane)
            .collect()
    }

    /// The evaluation for one plane and metric, if declared.
    pub fn get(&self, plane: Plane, metric: &str) -> Option<&SloEvaluation> {
        self.evaluations
            .iter()
            .find(|evaluation| evaluation.plane == plane && evaluation.metric == metric)
    }

    /// Export the report as Prometheus-style text. Every objective appears,
    /// including the unmeasured ones, which export `NaN` and
    /// `status="unmeasured"`.
    pub fn export(&self) -> String {
        let mut out = String::new();
        for evaluation in &self.evaluations {
            out.push_str(&evaluation.export_lines());
        }
        out
    }

    /// Whether a release is blocked. Any breached objective, exhausted error
    /// budget or unmeasured objective blocks; an unmeasured objective is
    /// never treated as green.
    pub fn release_blocked(&self) -> bool {
        self.evaluations
            .iter()
            .any(|evaluation| evaluation.status != SloStatus::Met)
    }

    /// Requirement ids/names that block release, for an operator message.
    pub fn release_blockers(&self) -> Vec<String> {
        self.evaluations
            .iter()
            .filter(|evaluation| evaluation.status != SloStatus::Met)
            .map(|evaluation| {
                format!(
                    "{}/{} ({})",
                    evaluation.plane.as_str(),
                    evaluation.metric,
                    evaluation.status.as_str()
                )
            })
            .collect()
    }
}

fn objective_for(plane: Plane, metric: &str) -> Option<&'static Objective> {
    OBJECTIVES
        .iter()
        .find(|objective| objective.plane == plane && objective.metric == metric)
}

/// Evaluate measurements against every declared objective.
///
/// Unknown plane/metric pairs, duplicate measurements and out-of-range
/// out-of-SLO fractions are refused; a declared objective with no measurement
/// is reported `Unmeasured`.
pub fn evaluate(measurements: &[Measurement]) -> Result<SloReport> {
    let mut by_objective: BTreeMap<(Plane, &str), &Measurement> = BTreeMap::new();
    for measurement in measurements {
        let Some(objective) = objective_for(measurement.plane, &measurement.metric) else {
            return Err(Error::invalid(format!(
                "measurement names undeclared objective {}/{}; declare the objective before \
                 reporting a value for it",
                measurement.plane.as_str(),
                measurement.metric
            )));
        };
        if let Some(fraction) = measurement.out_of_slo_fraction
            && (fraction < Decimal::ZERO || fraction > Decimal::ONE)
        {
            return Err(Error::invalid(format!(
                "out-of-SLO fraction {fraction} for {}/{} is outside [0, 1]",
                measurement.plane.as_str(),
                objective.metric
            )));
        }
        if by_objective
            .insert((measurement.plane, objective.metric), measurement)
            .is_some()
        {
            return Err(Error::invalid(format!(
                "two measurements for {}/{}; report one value per objective per window",
                measurement.plane.as_str(),
                objective.metric
            )));
        }
    }

    let mut evaluations = Vec::with_capacity(OBJECTIVES.len());
    for objective in &OBJECTIVES {
        let measurement = by_objective
            .get(&(objective.plane, objective.metric))
            .copied();
        let value = measurement.and_then(|m| m.value);
        let (status, alert_fired, error_budget_remaining) = match value {
            None => (SloStatus::Unmeasured, false, None),
            Some(value) => {
                let used = measurement
                    .and_then(|m| m.out_of_slo_fraction)
                    .unwrap_or(Decimal::ZERO);
                let meets = match objective.comparator {
                    Comparator::AtMost => value <= objective.target,
                    Comparator::AtLeast => value >= objective.target,
                };
                let exhausted = used > objective.error_budget;
                let breached = !meets || exhausted;
                let remaining = if exhausted {
                    Decimal::ZERO
                } else {
                    objective.error_budget.checked_sub(used).unwrap_or(ZERO)
                };
                (
                    if breached {
                        SloStatus::Breached
                    } else {
                        SloStatus::Met
                    },
                    breached,
                    Some(remaining),
                )
            }
        };
        evaluations.push(SloEvaluation {
            plane: objective.plane,
            metric: objective.metric,
            window: objective.window,
            comparator: objective.comparator,
            target: objective.target,
            value,
            status,
            alert_fired,
            error_budget_remaining,
        });
    }
    Ok(SloReport { evaluations })
}
