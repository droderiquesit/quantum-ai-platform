//! Deterministic loss budgets, drawdown stops, kill rules and decay retirement.
//!
//! The failure held out: a losing strategy that keeps running while it waits
//! for a person or a model to approve a stop, or a model, agent or profit
//! target widening a budget or clearing a kill.

use crate::engine::StrategyKey;
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Per-strategy paper risk limits and the recorded decay-retirement window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyRiskLimits {
    /// Largest cumulative paper loss tolerated before the strategy is killed.
    pub loss_budget: Decimal,
    /// Largest peak-to-trough drawdown tolerated before the strategy is killed.
    pub drawdown_limit: Decimal,
    /// Largest exposure the strategy may carry.
    pub max_exposure: Decimal,
    /// Recorded rolling net-edge floor; falling below it for the window retires.
    pub net_edge_floor: Decimal,
    /// Number of net-edge observations that make up the rolling window.
    pub net_edge_window: usize,
}

impl StrategyRiskLimits {
    /// Refuse limits that cannot fire or a window that cannot fill.
    pub fn validate(&self) -> Result<()> {
        for (name, value) in [
            ("loss_budget", self.loss_budget),
            ("drawdown_limit", self.drawdown_limit),
            ("max_exposure", self.max_exposure),
        ] {
            if !value.is_positive() {
                return Err(Error::invalid(format!(
                    "{name} must be positive, found {value}; a limit that cannot fire is not a limit"
                )));
            }
        }
        if self.net_edge_floor.is_negative() {
            return Err(Error::invalid(format!(
                "net-edge floor must not be negative, found {}",
                self.net_edge_floor
            )));
        }
        if self.net_edge_window == 0 {
            return Err(Error::invalid(
                "net-edge retirement window must be at least one observation",
            ));
        }
        Ok(())
    }
}

/// Why a strategy was stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KillReason {
    LossBudgetBreach,
    DrawdownBreach,
}

impl KillReason {
    pub const fn label(self) -> &'static str {
        match self {
            KillReason::LossBudgetBreach => "loss budget breach",
            KillReason::DrawdownBreach => "drawdown breach",
        }
    }
}

/// The immutable record of a deterministic kill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KillRecord {
    pub reason: KillReason,
    pub at: Timestamp,
    pub cumulative_pnl: Decimal,
    pub detail: String,
}

/// The record of a decay retirement, carrying the net P&L history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetirementRecord {
    pub at: Timestamp,
    pub rolling_net_edge: Decimal,
    pub net_edge_floor: Decimal,
    pub window: usize,
    pub net_pnl_history: Vec<Decimal>,
    pub detail: String,
}

/// The state of one strategy's deterministic controls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyRiskState {
    pub limits: StrategyRiskLimits,
    pub cumulative_pnl: Decimal,
    pub peak_pnl: Decimal,
    pub recent_net_edges: Vec<Decimal>,
    pub net_pnl_history: Vec<Decimal>,
    pub kill: Option<KillRecord>,
    pub retirement: Option<RetirementRecord>,
}

impl StrategyRiskState {
    fn new(limits: StrategyRiskLimits) -> Self {
        Self {
            limits,
            cumulative_pnl: Decimal::ZERO,
            peak_pnl: Decimal::ZERO,
            recent_net_edges: Vec::new(),
            net_pnl_history: Vec::new(),
            kill: None,
            retirement: None,
        }
    }

    /// True once any deterministic rule has stopped the strategy.
    pub fn is_stopped(&self) -> bool {
        self.kill.is_some() || self.retirement.is_some()
    }
}

/// Outcome of recording an observation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskVerdict {
    Active,
    Killed(KillRecord),
    DecayRetired(RetirementRecord),
    AlreadyStopped,
}

/// Who is asking to change a limit. None of these may widen risk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Actor {
    Model,
    Agent,
    OperatorScript,
    ProfitTarget,
}

impl Actor {
    pub const fn label(self) -> &'static str {
        match self {
            Actor::Model => "model",
            Actor::Agent => "agent",
            Actor::OperatorScript => "operator script",
            Actor::ProfitTarget => "profit target",
        }
    }
}

/// A limit action that would weaken a deterministic control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LimitChange {
    RaiseLimit,
    WidenLossBudget,
    ClearKill,
}

impl LimitChange {
    pub const fn label(self) -> &'static str {
        match self {
            LimitChange::RaiseLimit => "raise a limit",
            LimitChange::WidenLossBudget => "widen a loss budget",
            LimitChange::ClearKill => "clear a kill",
        }
    }
}

/// An audit record of a refused request to weaken a control.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedChange {
    pub key: StrategyKey,
    pub actor: Actor,
    pub change: LimitChange,
}

/// All strategies' deterministic risk state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskBook {
    states: BTreeMap<StrategyKey, StrategyRiskState>,
    refusals: Vec<RefusedChange>,
}

impl RiskBook {
    /// An empty risk book.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a strategy with its recorded limits.
    pub fn register(&mut self, key: StrategyKey, limits: StrategyRiskLimits) -> Result<()> {
        if key.strategy.trim().is_empty() {
            return Err(Error::invalid("strategy key must name a strategy"));
        }
        limits.validate()?;
        if self.states.contains_key(&key) {
            return Err(Error::invalid(format!(
                "strategy {} is already registered in the risk book",
                key.strategy
            )));
        }
        self.states.insert(key, StrategyRiskState::new(limits));
        Ok(())
    }

    /// Read one strategy's state.
    pub fn state(&self, key: &StrategyKey) -> Result<&StrategyRiskState> {
        self.states.get(key).ok_or_else(|| {
            Error::not_found(format!("strategy {} is not in the risk book", key.strategy))
        })
    }

    /// True when the strategy is stopped by a kill or retirement.
    pub fn is_stopped(&self, key: &StrategyKey) -> Result<bool> {
        Ok(self.state(key)?.is_stopped())
    }

    /// Requests refused because they tried to weaken a control.
    pub fn refused_changes(&self) -> &[RefusedChange] {
        &self.refusals
    }

    /// Record a realised paper P&L observation.
    ///
    /// The stop is deterministic: breaching the loss budget or drawdown limit
    /// kills the strategy in the same call, with no human or model approval.
    pub fn record_pnl(
        &mut self,
        key: &StrategyKey,
        pnl: Decimal,
        at: Timestamp,
    ) -> Result<RiskVerdict> {
        let state = self.states.get_mut(key).ok_or_else(|| {
            Error::not_found(format!("strategy {} is not in the risk book", key.strategy))
        })?;
        if state.is_stopped() {
            return Ok(RiskVerdict::AlreadyStopped);
        }
        let cumulative = state
            .cumulative_pnl
            .checked_add(pnl)
            .ok_or_else(|| Error::numeric("cumulative P&L overflow"))?;
        state.cumulative_pnl = cumulative;
        if cumulative > state.peak_pnl {
            state.peak_pnl = cumulative;
        }
        if state.net_pnl_history.len() < 256 {
            state.net_pnl_history.push(cumulative);
        }
        let drawdown = state
            .peak_pnl
            .checked_sub(cumulative)
            .ok_or_else(|| Error::numeric("drawdown overflow"))?;
        let loss = Decimal::ZERO
            .checked_sub(cumulative)
            .ok_or_else(|| Error::numeric("loss overflow"))?;
        let mut breach: Option<(KillReason, String)> = None;
        if cumulative.is_negative() && loss > state.limits.loss_budget {
            breach = Some((
                KillReason::LossBudgetBreach,
                format!(
                    "paper loss {loss} exceeds the loss budget {}",
                    state.limits.loss_budget
                ),
            ));
        } else if drawdown > state.limits.drawdown_limit {
            breach = Some((
                KillReason::DrawdownBreach,
                format!(
                    "drawdown {drawdown} exceeds the drawdown limit {}",
                    state.limits.drawdown_limit
                ),
            ));
        }
        if let Some((reason, detail)) = breach {
            let record = KillRecord {
                reason,
                at,
                cumulative_pnl: cumulative,
                detail,
            };
            state.kill = Some(record.clone());
            return Ok(RiskVerdict::Killed(record));
        }
        Ok(RiskVerdict::Active)
    }

    /// Record one rolling net-edge observation.
    ///
    /// When the recorded window is full and the rolling mean net edge is below
    /// the recorded floor, the strategy is retired and the retirement records
    /// its net P&L history.
    pub fn record_net_edge(
        &mut self,
        key: &StrategyKey,
        edge: Decimal,
        at: Timestamp,
    ) -> Result<RiskVerdict> {
        let state = self.states.get_mut(key).ok_or_else(|| {
            Error::not_found(format!("strategy {} is not in the risk book", key.strategy))
        })?;
        if state.is_stopped() {
            return Ok(RiskVerdict::AlreadyStopped);
        }
        let window = state.limits.net_edge_window;
        state.recent_net_edges.push(edge);
        if state.recent_net_edges.len() > window {
            let excess = state.recent_net_edges.len() - window;
            state.recent_net_edges.drain(0..excess);
        }
        if state.recent_net_edges.len() < window {
            return Ok(RiskVerdict::Active);
        }
        let mut sum = Decimal::ZERO;
        for value in &state.recent_net_edges {
            sum = sum
                .checked_add(*value)
                .ok_or_else(|| Error::numeric("net-edge sum overflow"))?;
        }
        let count = Decimal::from_int(
            i64::try_from(window).map_err(|_| Error::invalid("net-edge window is too large"))?,
        );
        let mean = sum
            .checked_div(count)
            .ok_or_else(|| Error::numeric("net-edge average failed"))?;
        if mean < state.limits.net_edge_floor {
            let record = RetirementRecord {
                at,
                rolling_net_edge: mean,
                net_edge_floor: state.limits.net_edge_floor,
                window,
                net_pnl_history: state.net_pnl_history.clone(),
                detail: format!(
                    "rolling net edge {mean} over {window} observations is below the recorded floor {}",
                    state.limits.net_edge_floor
                ),
            };
            state.retirement = Some(record.clone());
            return Ok(RiskVerdict::DecayRetired(record));
        }
        Ok(RiskVerdict::Active)
    }

    /// Try to raise a limit, widen a loss budget or clear a kill.
    ///
    /// Every actor a script or model can present is refused and the attempt is
    /// recorded. There is no code path here that widens a deterministic limit.
    pub fn request_limit_change(
        &mut self,
        key: &StrategyKey,
        actor: Actor,
        change: LimitChange,
    ) -> Result<()> {
        if !self.states.contains_key(key) {
            return Err(Error::not_found(format!(
                "strategy {} is not in the risk book",
                key.strategy
            )));
        }
        self.refusals.push(RefusedChange {
            key: key.clone(),
            actor,
            change,
        });
        Err(Error::denied(format!(
            "{} may not {} for strategy {}; loss budgets, limits and kills are deterministic and cannot be weakened",
            actor.label(),
            change.label(),
            key.strategy
        )))
    }

    /// Try to clear a kill or retirement. Always refused.
    pub fn request_clear_kill(&mut self, key: &StrategyKey, actor: Actor) -> Result<()> {
        self.request_limit_change(key, actor, LimitChange::ClearKill)
    }
}
