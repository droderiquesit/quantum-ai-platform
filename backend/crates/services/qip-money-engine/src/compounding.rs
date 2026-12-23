//! Compounding and reinvestment policy.
//!
//! Profit compounds only after the reserve floor, hedge capacity and stressed
//! liquidity are funded. The failure held out: compounding profit before
//! reserves turns a good year into an unhedged bet, and a research budget can
//! outrun the profit that pays for it.

use qip_core::{Decimal, Error, Result};
use serde::{Deserialize, Serialize};

/// The recorded compounding policy for the paper book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompoundingPolicy {
    /// Minimum reserve that must remain funded after any reinvestment.
    pub reserve_floor: Decimal,
    /// Minimum hedge capacity that must be funded before compounding.
    pub hedge_capacity_required: Decimal,
    /// Minimum stressed liquidity that must be funded before compounding.
    pub stressed_liquidity_required: Decimal,
    /// Recorded cap on any single reinvestment.
    pub max_reinvestment: Decimal,
    /// Share of realised net profit that may fund research and compute,
    /// expressed as a fraction between 0 and 1.
    pub research_profit_share: Decimal,
}

impl CompoundingPolicy {
    /// Refuse a policy with negative amounts or an impossible profit share.
    pub fn validate(&self) -> Result<()> {
        for (name, value) in [
            ("reserve_floor", self.reserve_floor),
            ("hedge_capacity_required", self.hedge_capacity_required),
            (
                "stressed_liquidity_required",
                self.stressed_liquidity_required,
            ),
            ("max_reinvestment", self.max_reinvestment),
        ] {
            if value.is_negative() {
                return Err(Error::invalid(format!(
                    "{name} must not be negative, found {value}"
                )));
            }
        }
        if self.research_profit_share.is_negative() || self.research_profit_share > Decimal::ONE {
            return Err(Error::invalid(format!(
                "research_profit_share must be between 0 and 1, found {}",
                self.research_profit_share
            )));
        }
        Ok(())
    }
}

/// A proposed reinvestment and the balances that would remain after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReinvestmentRequest {
    pub amount: Decimal,
    pub reserve_after: Decimal,
    pub hedge_capacity_after: Decimal,
    pub stressed_liquidity_after: Decimal,
    /// Remaining headroom under the recorded risk limits.
    pub risk_limit_headroom: Decimal,
}

/// Approve a reinvestment only when every reserve is funded, the recorded cap
/// is respected and the risk limits leave room for it.
pub fn approve_reinvestment(
    policy: &CompoundingPolicy,
    request: &ReinvestmentRequest,
) -> Result<Decimal> {
    policy.validate()?;
    if !request.amount.is_positive() {
        return Err(Error::invalid(format!(
            "reinvestment amount must be positive, found {}",
            request.amount
        )));
    }
    for (name, value) in [
        ("reserve_after", request.reserve_after),
        ("hedge_capacity_after", request.hedge_capacity_after),
        ("stressed_liquidity_after", request.stressed_liquidity_after),
        ("risk_limit_headroom", request.risk_limit_headroom),
    ] {
        if value.is_negative() {
            return Err(Error::invalid(format!(
                "{name} must not be negative, found {value}"
            )));
        }
    }
    if request.reserve_after < policy.reserve_floor {
        return Err(Error::denied(format!(
            "reinvestment refused: reserve after reinvestment {} is below the floor {}",
            request.reserve_after, policy.reserve_floor
        )));
    }
    if request.hedge_capacity_after < policy.hedge_capacity_required {
        return Err(Error::denied(format!(
            "reinvestment refused: hedge capacity {} is below the required {}",
            request.hedge_capacity_after, policy.hedge_capacity_required
        )));
    }
    if request.stressed_liquidity_after < policy.stressed_liquidity_required {
        return Err(Error::denied(format!(
            "reinvestment refused: stressed liquidity {} is below the required {}",
            request.stressed_liquidity_after, policy.stressed_liquidity_required
        )));
    }
    if request.amount > policy.max_reinvestment {
        return Err(Error::denied(format!(
            "reinvestment {} exceeds the recorded cap {}",
            request.amount, policy.max_reinvestment
        )));
    }
    if request.amount > request.risk_limit_headroom {
        return Err(Error::denied(format!(
            "reinvestment {} exceeds the remaining risk-limit headroom {}",
            request.amount, request.risk_limit_headroom
        )));
    }
    Ok(request.amount)
}

/// Approve a research and compute budget only up to the recorded share of
/// realised net profit. No positive profit, no budget.
pub fn approve_research_budget(
    policy: &CompoundingPolicy,
    measured_net_profit: Decimal,
    requested: Decimal,
) -> Result<Decimal> {
    policy.validate()?;
    if requested.is_negative() {
        return Err(Error::invalid(format!(
            "requested research budget cannot be negative: {requested}"
        )));
    }
    if requested.is_zero() {
        return Ok(Decimal::ZERO);
    }
    if measured_net_profit.is_negative() || measured_net_profit.is_zero() {
        return Err(Error::denied(format!(
            "research budget {requested} refused: measured net profit is {measured_net_profit}"
        )));
    }
    let allowed = measured_net_profit
        .checked_mul(policy.research_profit_share)
        .ok_or_else(|| Error::numeric("research budget calculation overflow"))?;
    if requested > allowed {
        return Err(Error::denied(format!(
            "research budget {requested} exceeds {allowed}, the recorded share {} of measured net profit {measured_net_profit}",
            policy.research_profit_share
        )));
    }
    Ok(requested)
}
