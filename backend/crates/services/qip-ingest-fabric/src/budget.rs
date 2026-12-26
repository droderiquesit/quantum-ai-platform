//! Crawl budgets, value-of-information gate and cost per useful evidence
//! (R13-FINOPS-11022).
//!
//! Unbounded crawling spends real money for data no strategy will pay for.
//! Every crawl has a budget and a deadline; a step whose marginal information
//! value does not exceed its cost is not taken; and every cost is charged to
//! the consuming strategy so the cost per useful evidence item is a measured
//! number, never a free input.

use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a crawl step consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostKind {
    DataAcquisition,
    CrawlCompute,
}

/// A cost posted to the strategy that consumed the data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostCharge {
    pub strategy_id: String,
    pub crawl_id: String,
    pub amount: Decimal,
    pub kind: CostKind,
}

/// The per-strategy cost book the fabric posts into.
#[derive(Debug, Clone, Default)]
pub struct StrategyCostBook {
    charges: BTreeMap<String, Vec<CostCharge>>,
}

impl StrategyCostBook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn post(&mut self, charge: CostCharge) -> Result<()> {
        if charge.strategy_id.trim().is_empty() {
            return Err(Error::invalid("a cost charge needs a consuming strategy"));
        }
        if charge.amount < Decimal::ZERO {
            return Err(Error::invalid("a cost charge cannot be negative"));
        }
        self.charges
            .entry(charge.strategy_id.clone())
            .or_default()
            .push(charge);
        Ok(())
    }

    pub fn charges_for(&self, strategy_id: &str) -> &[CostCharge] {
        self.charges
            .get(strategy_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn total_for(&self, strategy_id: &str) -> Decimal {
        self.charges_for(strategy_id)
            .iter()
            .fold(Decimal::ZERO, |total, charge| total + charge.amount)
    }
}

/// Why a crawl stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopReason {
    BudgetExhausted,
    MarginalValueBelowCost,
    DeadlinePassed,
}

/// One authorized crawl step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepAuthorization {
    pub crawl_id: String,
    pub strategy_id: String,
    pub cost: Decimal,
    pub remaining: Decimal,
}

/// The budget state of one crawl.
#[derive(Debug, Clone)]
pub struct CrawlGovernor {
    crawl_id: String,
    limit: Decimal,
    spent: Decimal,
    deadline: Timestamp,
    costs: StrategyCostBook,
    useful_evidence: u64,
    stop_reason: Option<StopReason>,
}

impl CrawlGovernor {
    pub fn new(crawl_id: &str, limit: Decimal, deadline: Timestamp) -> Result<Self> {
        if crawl_id.trim().is_empty() {
            return Err(Error::invalid("a crawl needs an id"));
        }
        if limit <= Decimal::ZERO {
            return Err(Error::invalid("a crawl budget must be positive"));
        }
        Ok(Self {
            crawl_id: crawl_id.to_string(),
            limit,
            spent: Decimal::ZERO,
            deadline,
            costs: StrategyCostBook::new(),
            useful_evidence: 0,
            stop_reason: None,
        })
    }

    pub fn remaining(&self) -> Decimal {
        self.limit - self.spent
    }

    pub fn spent(&self) -> Decimal {
        self.spent
    }

    pub fn stop_reason(&self) -> Option<StopReason> {
        self.stop_reason
    }

    pub fn is_stopped(&self) -> bool {
        self.stop_reason.is_some()
    }

    /// Gate one crawl step. The step is refused and the crawl is stopped when
    /// the deadline has passed, the budget cannot fund the cost, or marginal
    /// information value does not exceed the cost. On authorization the cost is
    /// spent against the budget and posted to the consuming strategy.
    pub fn authorize_step(
        &mut self,
        strategy_id: &str,
        marginal_value: Decimal,
        cost: Decimal,
        at: Timestamp,
    ) -> Result<StepAuthorization> {
        if let Some(reason) = self.stop_reason {
            return Err(Error::guard(format!(
                "crawl {} is stopped: {reason:?}",
                self.crawl_id
            )));
        }
        if strategy_id.trim().is_empty() {
            return Err(Error::invalid("a crawl step needs a consuming strategy"));
        }
        if cost < Decimal::ZERO {
            return Err(Error::invalid("a crawl step cost cannot be negative"));
        }
        if at > self.deadline {
            self.stop_reason = Some(StopReason::DeadlinePassed);
            return Err(Error::guard(format!(
                "crawl {} passed its decision deadline",
                self.crawl_id
            )));
        }
        if marginal_value <= cost {
            self.stop_reason = Some(StopReason::MarginalValueBelowCost);
            return Err(Error::guard(format!(
                "crawl {} stopped: marginal information value {marginal_value} does not exceed cost {cost}",
                self.crawl_id
            )));
        }
        if self.spent + cost > self.limit {
            self.stop_reason = Some(StopReason::BudgetExhausted);
            return Err(Error::guard(format!(
                "crawl {} would exceed its budget of {}",
                self.crawl_id, self.limit
            )));
        }
        self.spent += cost;
        self.costs.post(CostCharge {
            strategy_id: strategy_id.to_string(),
            crawl_id: self.crawl_id.clone(),
            amount: cost,
            kind: CostKind::DataAcquisition,
        })?;
        Ok(StepAuthorization {
            crawl_id: self.crawl_id.clone(),
            strategy_id: strategy_id.to_string(),
            cost,
            remaining: self.remaining(),
        })
    }

    /// Record useful evidence items produced by the crawl.
    pub fn record_useful_evidence(&mut self, count: u64) -> Result<()> {
        if count == 0 {
            return Err(Error::invalid("useful evidence count must be positive"));
        }
        self.useful_evidence = self
            .useful_evidence
            .checked_add(count)
            .ok_or_else(|| Error::numeric("useful evidence count overflow"))?;
        Ok(())
    }

    pub fn useful_evidence(&self) -> u64 {
        self.useful_evidence
    }

    /// Cost per useful evidence item. With no useful evidence there is no
    /// ratio to report, and a fabricated zero would read as a free crawl.
    pub fn cost_per_useful_evidence(&self) -> Result<Decimal> {
        if self.useful_evidence == 0 {
            return Err(Error::numeric(
                "cost per useful evidence is undefined until evidence is recorded",
            ));
        }
        self.spent
            .checked_div(Decimal::from_int(
                i64::try_from(self.useful_evidence)
                    .map_err(|_| Error::numeric("useful evidence count is too large"))?,
            ))
            .ok_or_else(|| Error::numeric("cost per useful evidence overflow"))
    }

    pub fn charges_for(&self, strategy_id: &str) -> &[CostCharge] {
        self.costs.charges_for(strategy_id)
    }
}
