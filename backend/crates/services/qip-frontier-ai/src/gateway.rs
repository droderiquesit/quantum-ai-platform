//! The provider-neutral model gateway.
//!
//! A caller states what it needs — a role, a token count, a latency ceiling,
//! an agent and a strategy — and the gateway chooses the cheapest admitted,
//! healthy provider. The response type is the same whatever provider served
//! the call, so a caller never depends on one vendor's API shape. Failover
//! skips a degraded provider without changing the caller.
//!
//! Deterministic work cannot reach the gateway at all. [`GatewayCall`] has
//! private fields and its only constructor, [`GatewayCall::try_new`], refuses
//! a [`Workload::Required`]. There is no other way to obtain a value that
//! [`ModelGateway::dispatch`] accepts.

use crate::model_registry::{ModelRegistry, ModelRole};
use crate::usage::{SpendCaps, UsageEntry, UsageLedger};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Whether a piece of work may use a language model at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Determinism {
    /// The answer must be reproducible from deterministic code alone.
    Required,
    /// A model may help with narrative, extraction or research.
    Optional,
}

/// The work behind a would-be model call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Workload {
    Required { name: String },
    Optional { task: String },
}

impl Workload {
    pub fn determinism(&self) -> Determinism {
        match self {
            Self::Required { .. } => Determinism::Required,
            Self::Optional { .. } => Determinism::Optional,
        }
    }
}

/// A model call that has passed the determinism gate.
///
/// The fields are private on purpose: the only way to build one is
/// [`GatewayCall::try_new`], which refuses `Determinism::Required` work. A
/// deterministic caller therefore cannot construct the argument
/// [`ModelGateway::dispatch`] requires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayCall {
    role: ModelRole,
    task: Option<String>,
    agent_id: String,
    strategy_id: String,
    input_tokens: u32,
    output_tokens: u32,
    max_latency_ms: Option<u64>,
}

impl GatewayCall {
    /// Build a call, refusing deterministic work before it can reach a model.
    pub fn try_new(
        workload: Workload,
        role: ModelRole,
        agent_id: &str,
        strategy_id: &str,
        input_tokens: u32,
        output_tokens: u32,
        max_latency_ms: Option<u64>,
    ) -> Result<Self> {
        let task = match workload {
            Workload::Required { name } => {
                return Err(Error::denied(format!(
                    "workload {name:?} requires deterministic computation; Determinism::Required \
                     work cannot reach the model gateway"
                )));
            }
            Workload::Optional { task } => {
                if task.trim().is_empty() {
                    return Err(Error::invalid(
                        "an optional model task must name what it is for",
                    ));
                }
                task
            }
        };
        if agent_id.trim().is_empty() || strategy_id.trim().is_empty() {
            return Err(Error::invalid(
                "a model call must name its agent and its strategy for the spend ledger",
            ));
        }
        if input_tokens == 0 && output_tokens == 0 {
            return Err(Error::invalid(
                "a model call with no tokens records no work and is refused",
            ));
        }
        if max_latency_ms.is_some_and(|ms| ms == 0) {
            return Err(Error::invalid(
                "a zero latency ceiling cannot be met and is refused",
            ));
        }
        Ok(Self {
            role,
            task: Some(task),
            agent_id: agent_id.to_string(),
            strategy_id: strategy_id.to_string(),
            input_tokens,
            output_tokens,
            max_latency_ms,
        })
    }

    pub fn role(&self) -> ModelRole {
        self.role
    }

    pub fn task(&self) -> &str {
        self.task.as_deref().unwrap_or("")
    }

    pub fn agent_id(&self) -> &str {
        &self.agent_id
    }

    pub fn strategy_id(&self) -> &str {
        &self.strategy_id
    }

    pub fn input_tokens(&self) -> u32 {
        self.input_tokens
    }

    pub fn output_tokens(&self) -> u32 {
        self.output_tokens
    }

    pub fn max_latency_ms(&self) -> Option<u64> {
        self.max_latency_ms
    }
}

/// Whether a provider is a hosted service or a self-hosted model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Hosted,
    SelfHosted,
}

/// A provider's offer of one model for one role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOffer {
    pub provider_id: String,
    pub model_id: String,
    pub role: ModelRole,
    pub kind: ProviderKind,
    pub cost_per_1k_tokens: Decimal,
    pub latency_ms: u64,
}

impl ModelOffer {
    fn validate(&self) -> Result<()> {
        if self.provider_id.trim().is_empty() || self.model_id.trim().is_empty() {
            return Err(Error::invalid(
                "a model offer must name its provider and its model",
            ));
        }
        if self.cost_per_1k_tokens.is_negative() {
            return Err(Error::invalid("a model offer cost cannot be negative"));
        }
        if self.latency_ms == 0 {
            return Err(Error::invalid(
                "a model offer must record a non-zero expected latency",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
struct ProviderState {
    degraded: bool,
    calls: u64,
}

/// The provider-neutral response a caller sees, whoever served the call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayResponse {
    pub role: ModelRole,
    pub model_id: String,
    pub provider_id: String,
    pub kind: ProviderKind,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub latency_ms: u64,
    pub cost: Decimal,
    pub failover: bool,
}

/// The gateway: offers, provider health, caps and the usage ledger.
#[derive(Clone, Debug)]
pub struct ModelGateway {
    registry: ModelRegistry,
    offers: Vec<ModelOffer>,
    providers: BTreeMap<String, ProviderState>,
    caps: SpendCaps,
    ledger: UsageLedger,
}

impl ModelGateway {
    pub fn new(registry: ModelRegistry) -> Self {
        Self {
            registry,
            offers: Vec::new(),
            providers: BTreeMap::new(),
            caps: SpendCaps::new(),
            ledger: UsageLedger::new(),
        }
    }

    /// Add a provider offer. Duplicate offers are refused so a caller cannot
    /// silently shadow a provider's price or latency.
    pub fn register_offer(&mut self, offer: ModelOffer) -> Result<()> {
        offer.validate()?;
        if self.offers.iter().any(|existing| {
            existing.provider_id == offer.provider_id
                && existing.model_id == offer.model_id
                && existing.role == offer.role
        }) {
            return Err(Error::invalid(format!(
                "{} already offers {} for {}; duplicate offer refused",
                offer.provider_id,
                offer.model_id,
                offer.role.as_str()
            )));
        }
        self.providers.entry(offer.provider_id.clone()).or_default();
        self.offers.push(offer);
        Ok(())
    }

    /// Mark a provider degraded. Dispatch skips it and fails over to the next
    /// cheapest admitted offer without changing the caller's request.
    pub fn mark_degraded(&mut self, provider_id: &str, degraded: bool) -> Result<()> {
        let Some(state) = self.providers.get_mut(provider_id) else {
            return Err(Error::not_found(format!(
                "provider {provider_id} has no registered offer to degrade"
            )));
        };
        state.degraded = degraded;
        Ok(())
    }

    /// Set an agent's cumulative model spend cap.
    pub fn set_agent_cap(&mut self, agent_id: &str, cap: Decimal) -> Result<()> {
        self.caps.set_agent_cap(agent_id, cap)
    }

    /// Set a strategy's cumulative model spend cap.
    pub fn set_strategy_cap(&mut self, strategy_id: &str, cap: Decimal) -> Result<()> {
        self.caps.set_strategy_cap(strategy_id, cap)
    }

    /// Dispatch a model call through the cheapest admitted healthy provider.
    ///
    /// The order is: build the candidate set from admitted, unexpired offers;
    /// fail closed when none exists; sort by cost, latency, provider and
    /// model; check both spend caps; and only then record one usage entry and
    /// count one provider call. A refused call leaves the ledger untouched.
    pub fn dispatch(&mut self, call: &GatewayCall, now: Timestamp) -> Result<GatewayResponse> {
        let total_tokens = call
            .input_tokens
            .checked_add(call.output_tokens)
            .ok_or_else(|| Error::numeric("token total overflowed"))?;
        let role_offers: Vec<&ModelOffer> = self
            .offers
            .iter()
            .filter(|offer| offer.role == call.role)
            .collect();
        if role_offers.is_empty() {
            return Err(Error::denied(format!(
                "no provider offers a model for {}; the call is refused",
                call.role.as_str()
            )));
        }

        let mut candidates: Vec<(&ModelOffer, Decimal)> = Vec::new();
        let mut refused_admission: Vec<String> = Vec::new();
        for offer in &role_offers {
            match self
                .registry
                .require_admitted(&offer.model_id, call.role, now)
            {
                Ok(_) => {}
                Err(error) => {
                    refused_admission.push(error.to_string());
                    continue;
                }
            }
            if self
                .providers
                .get(&offer.provider_id)
                .is_some_and(|state| state.degraded)
            {
                continue;
            }
            if call
                .max_latency_ms
                .is_some_and(|ceiling| offer.latency_ms > ceiling)
            {
                continue;
            }
            let cost = estimate_cost(offer.cost_per_1k_tokens, total_tokens)?;
            candidates.push((offer, cost));
        }

        if candidates.is_empty() {
            let admitted = role_offers.iter().any(|offer| {
                self.registry
                    .require_admitted(&offer.model_id, call.role, now)
                    .is_ok()
            });
            if admitted {
                return Err(Error::unavailable(format!(
                    "every admitted provider for {} is degraded or exceeds the latency ceiling; \
                     failover is exhausted and the call is refused",
                    call.role.as_str()
                )));
            }
            let detail = refused_admission
                .first()
                .cloned()
                .unwrap_or_else(|| "no admitted model is offered".into());
            return Err(Error::denied(format!(
                "no admitted model is offered for {}: {detail}",
                call.role.as_str()
            )));
        }

        candidates.sort_by(|(left_offer, left_cost), (right_offer, right_cost)| {
            left_cost
                .cmp(right_cost)
                .then_with(|| left_offer.latency_ms.cmp(&right_offer.latency_ms))
                .then_with(|| left_offer.provider_id.cmp(&right_offer.provider_id))
                .then_with(|| left_offer.model_id.cmp(&right_offer.model_id))
        });
        let (chosen_ref, cost) = candidates[0];
        let chosen = ModelOffer::clone(chosen_ref);
        let failover = role_offers.iter().any(|offer| {
            self.providers
                .get(&offer.provider_id)
                .is_some_and(|state| state.degraded)
        });

        // Cap check comes before any provider call or ledger entry: an
        // over-cap call must leave no trace of a dispatched call.
        self.ledger
            .check_caps(&self.caps, call.agent_id(), call.strategy_id(), cost)?;

        self.ledger.record(UsageEntry {
            sequence: 0,
            role: call.role,
            model_id: chosen.model_id.clone(),
            provider_id: chosen.provider_id.clone(),
            agent_id: call.agent_id().to_string(),
            strategy_id: call.strategy_id().to_string(),
            input_tokens: call.input_tokens(),
            output_tokens: call.output_tokens(),
            cost,
            at: now,
        })?;
        if let Some(state) = self.providers.get_mut(&chosen.provider_id) {
            state.calls = state.calls.saturating_add(1);
        }

        Ok(GatewayResponse {
            role: call.role,
            model_id: chosen.model_id.clone(),
            provider_id: chosen.provider_id.clone(),
            kind: chosen.kind,
            input_tokens: call.input_tokens(),
            output_tokens: call.output_tokens(),
            latency_ms: chosen.latency_ms,
            cost,
            failover,
        })
    }

    pub fn ledger(&self) -> &UsageLedger {
        &self.ledger
    }

    pub fn usage(&self) -> &[UsageEntry] {
        self.ledger.entries()
    }

    pub fn provider_calls(&self, provider_id: &str) -> u64 {
        self.providers
            .get(provider_id)
            .map_or(0, |state| state.calls)
    }

    pub fn registry(&self) -> &ModelRegistry {
        &self.registry
    }
}

fn estimate_cost(cost_per_1k_tokens: Decimal, total_tokens: u32) -> Result<Decimal> {
    let tokens = Decimal::from_int(i64::from(total_tokens));
    let product = cost_per_1k_tokens
        .checked_mul(tokens)
        .ok_or_else(|| Error::numeric("model call cost overflowed"))?;
    product
        .checked_div(Decimal::from_int(1000))
        .ok_or_else(|| Error::numeric("model call cost division failed"))
}
