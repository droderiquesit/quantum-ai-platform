//! Model spend caps and the usage ledger.
//!
//! Frontier model calls are a recurring cost that can exceed the edge of the
//! strategy that makes them. Every call is metered once, before and after
//! dispatch, and an over-cap call is refused before a provider is invoked.

use crate::model_registry::ModelRole;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One metered model call, posted exactly once per dispatched call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageEntry {
    pub sequence: u64,
    pub role: ModelRole,
    pub model_id: String,
    pub provider_id: String,
    pub agent_id: String,
    pub strategy_id: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cost: Decimal,
    pub at: Timestamp,
}

/// Per-agent and per-strategy spend caps in the paper cost ledger.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendCaps {
    pub(crate) agent_caps: BTreeMap<String, Decimal>,
    pub(crate) strategy_caps: BTreeMap<String, Decimal>,
}

impl SpendCaps {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set an agent's cumulative spend cap. A negative cap is refused.
    pub fn set_agent_cap(&mut self, agent_id: &str, cap: Decimal) -> Result<()> {
        require_cap("agent", agent_id, cap)?;
        self.agent_caps.insert(agent_id.to_string(), cap);
        Ok(())
    }

    /// Set a strategy's cumulative spend cap. A negative cap is refused.
    pub fn set_strategy_cap(&mut self, strategy_id: &str, cap: Decimal) -> Result<()> {
        require_cap("strategy", strategy_id, cap)?;
        self.strategy_caps.insert(strategy_id.to_string(), cap);
        Ok(())
    }

    /// Check a proposed additional cost against both caps. A party with no cap
    /// set is refused rather than treated as unlimited: an unbounded frontier
    /// spend is not a permitted state.
    pub fn check(
        &self,
        agent_id: &str,
        strategy_id: &str,
        spent_by_agent: Decimal,
        spent_by_strategy: Decimal,
        additional: Decimal,
    ) -> Result<()> {
        if additional.is_negative() {
            return Err(Error::invalid("a model call cost cannot be negative"));
        }
        let Some(agent_cap) = self.agent_caps.get(agent_id) else {
            return Err(Error::denied(format!(
                "agent {agent_id} has no model spend cap; an uncapped call is refused"
            )));
        };
        let Some(strategy_cap) = self.strategy_caps.get(strategy_id) else {
            return Err(Error::denied(format!(
                "strategy {strategy_id} has no model spend cap; an uncapped call is refused"
            )));
        };
        let agent_total = spent_by_agent
            .checked_add(additional)
            .ok_or_else(|| Error::numeric("agent model spend overflowed"))?;
        if agent_total > *agent_cap {
            return Err(Error::guard(format!(
                "agent {agent_id} model spend {agent_total} would exceed its cap {agent_cap}; call \
                 refused before dispatch"
            )));
        }
        let strategy_total = spent_by_strategy
            .checked_add(additional)
            .ok_or_else(|| Error::numeric("strategy model spend overflowed"))?;
        if strategy_total > *strategy_cap {
            return Err(Error::guard(format!(
                "strategy {strategy_id} model spend {strategy_total} would exceed its cap \
                 {strategy_cap}; call refused before dispatch"
            )));
        }
        Ok(())
    }
}

fn require_cap(kind: &str, id: &str, cap: Decimal) -> Result<()> {
    if id.trim().is_empty() {
        return Err(Error::invalid(format!("{kind} id must be non-empty")));
    }
    if cap.is_negative() {
        return Err(Error::invalid(format!(
            "{kind} model spend cap must not be negative"
        )));
    }
    Ok(())
}

/// The usage ledger: every dispatched model call and its cost.
#[derive(Clone, Debug, Default)]
pub struct UsageLedger {
    entries: Vec<UsageEntry>,
    agent_spend: BTreeMap<String, Decimal>,
    strategy_spend: BTreeMap<String, Decimal>,
}

impl UsageLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append one usage entry and add its cost to the agent and strategy
    /// totals. Each call posts exactly one entry.
    pub fn record(&mut self, mut entry: UsageEntry) -> Result<()> {
        if entry.model_id.trim().is_empty()
            || entry.provider_id.trim().is_empty()
            || entry.agent_id.trim().is_empty()
            || entry.strategy_id.trim().is_empty()
        {
            return Err(Error::invalid(
                "a usage entry must name its model, provider, agent and strategy",
            ));
        }
        if entry.cost.is_negative() {
            return Err(Error::invalid("a usage entry cost cannot be negative"));
        }
        if entry.input_tokens == 0 && entry.output_tokens == 0 {
            return Err(Error::invalid(
                "a usage entry with no tokens records no work and is refused",
            ));
        }
        entry.sequence = self.entries.len() as u64 + 1;
        let agent_total = self
            .agent_spend
            .get(&entry.agent_id)
            .copied()
            .unwrap_or(Decimal::ZERO)
            .checked_add(entry.cost)
            .ok_or_else(|| Error::numeric("agent spend overflowed"))?;
        let strategy_total = self
            .strategy_spend
            .get(&entry.strategy_id)
            .copied()
            .unwrap_or(Decimal::ZERO)
            .checked_add(entry.cost)
            .ok_or_else(|| Error::numeric("strategy spend overflowed"))?;
        self.agent_spend.insert(entry.agent_id.clone(), agent_total);
        self.strategy_spend
            .insert(entry.strategy_id.clone(), strategy_total);
        self.entries.push(entry);
        Ok(())
    }

    pub fn entries(&self) -> &[UsageEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn spend_by_agent(&self, agent_id: &str) -> Decimal {
        self.agent_spend
            .get(agent_id)
            .copied()
            .unwrap_or(Decimal::ZERO)
    }

    pub fn spend_by_strategy(&self, strategy_id: &str) -> Decimal {
        self.strategy_spend
            .get(strategy_id)
            .copied()
            .unwrap_or(Decimal::ZERO)
    }

    /// Check a proposed cost against the caps using the ledger's recorded
    /// spend.
    pub fn check_caps(
        &self,
        caps: &SpendCaps,
        agent_id: &str,
        strategy_id: &str,
        additional: Decimal,
    ) -> Result<()> {
        caps.check(
            agent_id,
            strategy_id,
            self.spend_by_agent(agent_id),
            self.spend_by_strategy(strategy_id),
            additional,
        )
    }
}
