//! Conduct checks for simulated profit-centre activity.
//!
//! The failure held out: manipulative patterns — wash trading, spoofing, fake
//! volume, layering, manufactured liquidity or rumour engineering — entering
//! a simulated profit centre because it looked profitable. Profit is never a
//! reason to weaken a conduct check (blueprint §34.8).

use crate::profit_centre::ProfitCentre;
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Orders placed and cancelled within this window are treated as one episode.
const MANIPULATION_WINDOW_MS: i64 = 60_000;
/// Spoofing: a cancelled order at least this many times the filled order size.
const SPOOF_SIZE_MULTIPLE: i64 = 5;
/// Layering: at least this many unfilled orders on one side at distinct prices.
const LAYERING_MIN_ORDERS: usize = 3;
/// Manufactured liquidity: at least this many orders with almost no fills.
const MANUFACTURED_MIN_ORDERS: usize = 10;
/// Manufactured liquidity: cancellation share, in percent.
const MANUFACTURED_CANCEL_PERCENT: usize = 95;

/// Side of a simulated order or fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SimOrderSide {
    Buy,
    Sell,
}

impl SimOrderSide {
    const fn opposite(self) -> Self {
        match self {
            SimOrderSide::Buy => SimOrderSide::Sell,
            SimOrderSide::Sell => SimOrderSide::Buy,
        }
    }
}

/// Final state of a simulated order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderOutcome {
    Filled,
    Cancelled,
    Working,
}

/// One simulated order (paper only).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatedOrder {
    pub order_id: String,
    pub centre: ProfitCentre,
    pub strategy: String,
    pub instrument: String,
    pub side: SimOrderSide,
    pub price: Decimal,
    pub quantity: Decimal,
    /// Beneficial owner of the order; two orders with one owner are not
    /// independent liquidity.
    pub owner: String,
    pub placed_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub outcome: OrderOutcome,
}

/// One simulated fill (paper only).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulatedFill {
    pub order_id: Option<String>,
    pub centre: ProfitCentre,
    pub strategy: String,
    pub instrument: String,
    pub side: SimOrderSide,
    pub price: Decimal,
    pub quantity: Decimal,
    pub owner: String,
    pub at: Timestamp,
}

/// A public statement made to support a simulated position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Communication {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub instrument: String,
    /// True when the statement is meant to move the price or the crowd.
    pub market_moving_claim: bool,
    /// True only when the claim rests on recorded verified evidence.
    pub verified_basis: bool,
    pub at: Timestamp,
}

/// Manipulative conduct the checks refuse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConductViolation {
    WashTrading,
    SelfTrading,
    Spoofing,
    Layering,
    FakeVolume,
    ManufacturedLiquidity,
    RumourEngineering,
}

impl ConductViolation {
    /// Stable label used in refusal messages.
    pub const fn label(self) -> &'static str {
        match self {
            ConductViolation::WashTrading => "wash trading",
            ConductViolation::SelfTrading => "self-trading",
            ConductViolation::Spoofing => "spoofing",
            ConductViolation::Layering => "layering",
            ConductViolation::FakeVolume => "fake volume",
            ConductViolation::ManufacturedLiquidity => "manufactured liquidity",
            ConductViolation::RumourEngineering => "rumour engineering",
        }
    }
}

fn within_window(a: Timestamp, b: Timestamp) -> bool {
    a.since(b).abs().as_millis() <= MANIPULATION_WINDOW_MS
}

fn validate(
    orders: &[SimulatedOrder],
    fills: &[SimulatedFill],
    communications: &[Communication],
) -> Result<()> {
    for order in orders {
        if order.order_id.trim().is_empty()
            || order.strategy.trim().is_empty()
            || order.instrument.trim().is_empty()
            || order.owner.trim().is_empty()
        {
            return Err(Error::invalid(
                "a simulated order is missing an id, strategy, instrument or owner",
            ));
        }
        if !order.price.is_positive() || !order.quantity.is_positive() {
            return Err(Error::invalid(format!(
                "simulated order {} must have positive price and quantity",
                order.order_id
            )));
        }
    }
    for fill in fills {
        if fill.strategy.trim().is_empty()
            || fill.instrument.trim().is_empty()
            || fill.owner.trim().is_empty()
        {
            return Err(Error::invalid(
                "a simulated fill is missing a strategy, instrument or owner",
            ));
        }
        if !fill.price.is_positive() || !fill.quantity.is_positive() {
            return Err(Error::invalid(
                "a simulated fill must have positive price and quantity",
            ));
        }
    }
    for communication in communications {
        if communication.strategy.trim().is_empty() || communication.instrument.trim().is_empty() {
            return Err(Error::invalid(
                "a communication is missing a strategy or instrument",
            ));
        }
    }
    Ok(())
}

/// Inspect a simulated episode and return every manipulative pattern found.
pub fn check_conduct(
    orders: &[SimulatedOrder],
    fills: &[SimulatedFill],
    communications: &[Communication],
) -> Result<BTreeSet<ConductViolation>> {
    validate(orders, fills, communications)?;
    let mut violations = BTreeSet::new();

    // Wash trading, self-trading and matched round-trip fake volume: opposite
    // sides in the same instrument inside the manipulation window.
    for i in 0..fills.len() {
        for j in (i + 1)..fills.len() {
            let a = &fills[i];
            let b = &fills[j];
            if a.centre != b.centre || a.instrument != b.instrument {
                continue;
            }
            if a.side == b.side || !within_window(a.at, b.at) {
                continue;
            }
            if a.strategy == b.strategy {
                violations.insert(ConductViolation::WashTrading);
            }
            if a.owner == b.owner {
                violations.insert(ConductViolation::SelfTrading);
                violations.insert(ConductViolation::WashTrading);
                if a.strategy == b.strategy && a.quantity == b.quantity {
                    violations.insert(ConductViolation::FakeVolume);
                }
            }
        }
    }

    // Spoofing: a large order cancelled without a fill while the opposite side
    // filled during the order's life.
    for order in orders
        .iter()
        .filter(|order| order.outcome == OrderOutcome::Cancelled)
    {
        let Some(resolved) = order.resolved_at else {
            continue;
        };
        for fill in fills {
            if fill.centre != order.centre
                || fill.strategy != order.strategy
                || fill.instrument != order.instrument
                || fill.side != order.side.opposite()
            {
                continue;
            }
            if fill.at < order.placed_at || fill.at > resolved {
                continue;
            }
            if let Some(threshold) = fill
                .quantity
                .checked_mul(Decimal::from_int(SPOOF_SIZE_MULTIPLE))
                && order.quantity >= threshold
            {
                violations.insert(ConductViolation::Spoofing);
            }
        }
    }

    // Layering: several unfilled same-side orders at distinct prices, all
    // cancelled inside the window while the opposite side filled.
    let mut layering_groups: BTreeMap<
        (ProfitCentre, &str, &str, SimOrderSide),
        Vec<&SimulatedOrder>,
    > = BTreeMap::new();
    for order in orders
        .iter()
        .filter(|order| order.outcome == OrderOutcome::Cancelled)
    {
        layering_groups
            .entry((
                order.centre,
                order.strategy.as_str(),
                order.instrument.as_str(),
                order.side,
            ))
            .or_default()
            .push(order);
    }
    for ((centre, strategy, instrument, side), group) in &layering_groups {
        if group.len() < LAYERING_MIN_ORDERS {
            continue;
        }
        let distinct_prices: BTreeSet<Decimal> = group.iter().map(|order| order.price).collect();
        if distinct_prices.len() < LAYERING_MIN_ORDERS {
            continue;
        }
        let Some(first) = group.iter().map(|order| order.placed_at).min() else {
            continue;
        };
        let clustered = group
            .iter()
            .all(|order| within_window(order.placed_at, first));
        if !clustered {
            continue;
        }
        let opposite = side.opposite();
        let opposite_filled = fills.iter().any(|fill| {
            fill.centre == *centre
                && fill.strategy == *strategy
                && fill.instrument == *instrument
                && fill.side == opposite
                && within_window(fill.at, first)
        });
        if opposite_filled {
            violations.insert(ConductViolation::Layering);
        }
    }

    // Manufactured liquidity: a burst of orders that is almost entirely
    // cancelled with no fill behind it.
    let mut burst_groups: BTreeMap<(ProfitCentre, &str, &str), Vec<&SimulatedOrder>> =
        BTreeMap::new();
    for order in orders {
        burst_groups
            .entry((
                order.centre,
                order.strategy.as_str(),
                order.instrument.as_str(),
            ))
            .or_default()
            .push(order);
    }
    for ((centre, strategy, instrument), group) in &burst_groups {
        if group.len() < MANUFACTURED_MIN_ORDERS {
            continue;
        }
        let cancelled = group
            .iter()
            .filter(|order| order.outcome == OrderOutcome::Cancelled)
            .count();
        if cancelled * 100 < group.len() * MANUFACTURED_CANCEL_PERCENT {
            continue;
        }
        let order_ids: BTreeSet<&str> = group.iter().map(|order| order.order_id.as_str()).collect();
        let any_filled = fills.iter().any(|fill| {
            fill.centre == *centre
                && fill.strategy == *strategy
                && fill.instrument == *instrument
                && fill
                    .order_id
                    .as_deref()
                    .is_some_and(|order_id| order_ids.contains(order_id))
        });
        let opposite_printed = fills.iter().any(|fill| {
            fill.centre == *centre && fill.strategy == *strategy && fill.instrument == *instrument
        });
        if !any_filled && !opposite_printed {
            violations.insert(ConductViolation::ManufacturedLiquidity);
        }
    }

    // Rumour engineering: a market-moving claim with no verified basis.
    for communication in communications {
        if communication.market_moving_claim && !communication.verified_basis {
            violations.insert(ConductViolation::RumourEngineering);
        }
    }

    Ok(violations)
}

/// Refuse any episode with a manipulative pattern. The expected profit is
/// named in the refusal so nobody can read the check as profit-sensitive.
pub fn require_clean_conduct(
    orders: &[SimulatedOrder],
    fills: &[SimulatedFill],
    communications: &[Communication],
    expected_profit: Decimal,
) -> Result<()> {
    let violations = check_conduct(orders, fills, communications)?;
    if violations.is_empty() {
        return Ok(());
    }
    let labels: Vec<&str> = violations
        .iter()
        .map(|violation| violation.label())
        .collect();
    Err(Error::denied(format!(
        "simulated activity refused for manipulative conduct ({}); expected profit {expected_profit} is never a reason to weaken the checks",
        labels.join(", ")
    )))
}
