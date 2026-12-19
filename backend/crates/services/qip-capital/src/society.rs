//! The capital society (R12-CAPITAL-4085, ADR 0229): ten named agents that
//! each propose a capital plan every cycle, recorded before the kernel
//! chooses.
//!
//! The agents only propose. The plan acted on is the allocator's, with each
//! line narrowed to the minimum of every non-abstaining agent's line for that
//! strategy: [`settle`] can lower a line and can never raise one, so nothing
//! is sized here that the allocator did not size (decision 7 of
//! `docs/blueprint/owner-decisions-2026-10-31.md`).
//!
//! An agent with no input abstains and names what it lacks. Abstention
//! constrains nothing, deliberately: a missing figure is not evidence that a
//! line should be zero, and reading it as zero would let an unwired input
//! close the desk without anyone deciding to.

use crate::allocation::AllocationPlan;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The ten agents the requirement names, as a closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CapitalAgent {
    Treasury,
    Liquidity,
    Funding,
    Leverage,
    Collateral,
    StrategyAllocation,
    RegionAllocation,
    VenueAllocation,
    TaxAware,
    Survival,
}

impl CapitalAgent {
    /// Every agent, in the order their plans are recorded.
    pub const ALL: [Self; 10] = [
        Self::Treasury,
        Self::Liquidity,
        Self::Funding,
        Self::Leverage,
        Self::Collateral,
        Self::StrategyAllocation,
        Self::RegionAllocation,
        Self::VenueAllocation,
        Self::TaxAware,
        Self::Survival,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Treasury => "treasury",
            Self::Liquidity => "liquidity",
            Self::Funding => "funding",
            Self::Leverage => "leverage",
            Self::Collateral => "collateral",
            Self::StrategyAllocation => "strategy-allocation",
            Self::RegionAllocation => "region-allocation",
            Self::VenueAllocation => "venue-allocation",
            Self::TaxAware => "tax-aware",
            Self::Survival => "survival",
        }
    }
}

/// What one agent proposes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Proposal {
    /// A notional per strategy the agent has an opinion on. A strategy it
    /// omits is one it is silent on, not one it would give nothing.
    Lines(BTreeMap<String, Decimal>),
    /// No opinion, and the input the agent would need to have one.
    Abstain { missing: String },
}

/// One agent's plan for one allocation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapitalPlan {
    pub agent: CapitalAgent,
    pub proposal: Proposal,
}

/// The figures already on record that the central plane hands the society.
/// `None` or empty is "not on record", and the agent that would read it
/// abstains.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SocietyInputs {
    /// What the survival waterfall released to opportunity this cycle.
    pub survival_budget: Option<Decimal>,
    /// The capital ceiling on record per cell.
    pub cell_ceilings: BTreeMap<String, Decimal>,
    /// The widest disagreement among the forecasting members this cycle, as
    /// a spread in `[0, 1]`: `None` is "no forecast on record" and narrows
    /// nothing, the same abstention rule the agents follow.
    pub forecast_spread: Option<Decimal>,
    /// The desk's funding position: the cash its paper book holds free this
    /// cycle. Read by the treasury agent, and the base the funding and
    /// collateral agents subtract from.
    pub treasury_funding: Option<Decimal>,
    /// What the desk owes on commitments not yet funded (unfunded private
    /// commitments, R12-LEDGER-5006). The funding agent caps the plan at the
    /// treasury figure less this.
    pub funding_obligations: Option<Decimal>,
    /// Equity times the limit set's `MaxLeverage`: the gross the desk may
    /// carry. Read by the leverage agent.
    pub leverage_ceiling: Option<Decimal>,
    /// The maintenance the book's positions require at their venues, which
    /// is collateral already spoken for. The collateral agent caps the plan
    /// at the treasury figure less this.
    pub collateral_committed: Option<Decimal>,
    /// Each strategy's exit capacity: the conservative capacity of the
    /// notional its proposal's liquidity can carry. Read by the liquidity
    /// agent per strategy.
    pub exit_capacity: BTreeMap<String, Decimal>,
    /// The capital ceiling on record per venue. Read by the venue-allocation
    /// agent.
    pub venue_ceilings: BTreeMap<String, Decimal>,
    /// The unrealised gain held in lots that are not yet long-term under the
    /// desk's declared holding-period test (decision 33.344), or `None` where
    /// the desk declares no test. Read by the tax-aware agent.
    pub short_term_gain: Option<Decimal>,
}

/// Every agent's plan for `plan`, in [`CapitalAgent::ALL`] order.
pub fn propose_all(plan: &AllocationPlan, inputs: &SocietyInputs) -> Result<Vec<CapitalPlan>> {
    CapitalAgent::ALL
        .iter()
        .map(|agent| {
            Ok(CapitalPlan {
                agent: *agent,
                proposal: propose(*agent, plan, inputs)?,
            })
        })
        .collect()
}

fn abstain(missing: &str) -> Proposal {
    Proposal::Abstain {
        missing: missing.to_string(),
    }
}

fn propose(agent: CapitalAgent, plan: &AllocationPlan, inputs: &SocietyInputs) -> Result<Proposal> {
    Ok(match agent {
        // The allocator is the strategy-allocation agent.
        CapitalAgent::StrategyAllocation => Proposal::Lines(
            plan.allocations
                .iter()
                .map(|line| (line.strategy.as_str().to_string(), line.notional))
                .collect(),
        ),
        CapitalAgent::Survival => match inputs.survival_budget {
            None => abstain("the survival waterfall's released budget for this cycle"),
            Some(budget) => Proposal::Lines(scaled(
                plan.allocations
                    .iter()
                    .map(|line| (line.strategy.as_str().to_string(), line.notional)),
                budget,
                "the survival budget",
            )?),
        },
        CapitalAgent::RegionAllocation => {
            if inputs.cell_ceilings.is_empty() {
                abstain("a capital ceiling on record for each cell")
            } else {
                let mut lines = BTreeMap::new();
                for (cell, ceiling) in &inputs.cell_ceilings {
                    lines.extend(scaled(
                        plan.allocations
                            .iter()
                            .filter(|line| &line.cell == cell)
                            .map(|line| (line.strategy.as_str().to_string(), line.notional)),
                        *ceiling,
                        "the cell's ceiling",
                    )?);
                }
                Proposal::Lines(lines)
            }
        }
        CapitalAgent::Treasury => match inputs.treasury_funding {
            None => abstain("the treasury's per-desk funding position"),
            Some(funding) => Proposal::Lines(scaled(
                every_line(plan),
                funding.max(Decimal::ZERO),
                "the desk's funding position",
            )?),
        },
        CapitalAgent::Liquidity => {
            if inputs.exit_capacity.is_empty() {
                abstain("the liquidity ladder's per-strategy exit capacity")
            } else {
                Proposal::Lines(
                    plan.allocations
                        .iter()
                        .filter_map(|line| {
                            let strategy = line.strategy.as_str();
                            inputs.exit_capacity.get(strategy).map(|capacity| {
                                (strategy.to_string(), line.notional.min(*capacity))
                            })
                        })
                        .collect(),
                )
            }
        }
        CapitalAgent::Funding => match (inputs.treasury_funding, inputs.funding_obligations) {
            (Some(funding), Some(owed)) => Proposal::Lines(scaled(
                every_line(plan),
                funding
                    .checked_sub(owed)
                    .ok_or_else(|| Error::numeric("funding less obligations"))?
                    .max(Decimal::ZERO),
                "the funding left after obligations",
            )?),
            (None, _) => abstain("the treasury's per-desk funding position"),
            (_, None) => abstain("the funding plan's per-strategy obligations"),
        },
        CapitalAgent::Leverage => match inputs.leverage_ceiling {
            None => abstain("each strategy's leverage on record"),
            Some(ceiling) => Proposal::Lines(scaled(
                every_line(plan),
                ceiling.max(Decimal::ZERO),
                "the leverage ceiling",
            )?),
        },
        CapitalAgent::Collateral => match (inputs.treasury_funding, inputs.collateral_committed) {
            (Some(funding), Some(pledged)) => Proposal::Lines(scaled(
                every_line(plan),
                funding
                    .checked_sub(pledged)
                    .ok_or_else(|| Error::numeric("funding less pledged collateral"))?
                    .max(Decimal::ZERO),
                "the cash not pledged as collateral",
            )?),
            (None, _) => abstain("the treasury's per-desk funding position"),
            (_, None) => abstain("the collateral graph's per-strategy pledges"),
        },
        CapitalAgent::VenueAllocation => {
            if inputs.venue_ceilings.is_empty() {
                abstain("a capital ceiling on record for each venue")
            } else {
                let mut lines = BTreeMap::new();
                for (venue, ceiling) in &inputs.venue_ceilings {
                    lines.extend(scaled(
                        plan.allocations
                            .iter()
                            .filter(|line| line.venue.as_str() == venue)
                            .map(|line| (line.strategy.as_str().to_string(), line.notional)),
                        *ceiling,
                        "the venue's ceiling",
                    )?);
                }
                Proposal::Lines(lines)
            }
        }
        // Decision 33.344: the tax-aware agent reads the book's lots under the
        // desk's declared holding-period test, and no rate. With no
        // short-term gain its line is the unconstrained one; with a
        // short-term gain the plan is held below the allocation less that
        // gain, so the capital it deploys is not raised by realising gains
        // before they turn long-term.
        CapitalAgent::TaxAware => match inputs.short_term_gain {
            None => abstain("a holding-period test the desk declares for its jurisdiction"),
            Some(gain) if !gain.is_positive() => Proposal::Lines(every_line(plan).collect()),
            Some(gain) => Proposal::Lines(scaled(
                every_line(plan),
                plan.allocated()
                    .checked_sub(gain)
                    .ok_or_else(|| Error::numeric("allocation less short-term gain"))?
                    .max(Decimal::ZERO),
                "the allocation not raised by realising short-term gains",
            )?),
        },
    })
}

// A desk figure below zero (cash overdrawn, equity negative) is read as a
// bound of nothing rather than refused: the figure is a real measurement, and
// the plan it permits on it is no new capital at all. It narrows, never
// widens, so it is the restrictive reading, not a correction of a bad input.
// The survival budget is not a desk figure in this sense and is not read this
// way: the waterfall's release is never negative by construction, so a
// negative one is a caller bug, and `scaled` refuses it — the allocation then
// fails and the cycle reports it, rather than sizing on a corrected figure.

/// Every line of `plan`, as (strategy, notional).
fn every_line(plan: &AllocationPlan) -> impl Iterator<Item = (String, Decimal)> + '_ {
    plan.allocations
        .iter()
        .map(|line| (line.strategy.as_str().to_string(), line.notional))
}

/// `lines` scaled pro rata so their sum is at most `bound`, or unchanged
/// when it already is. A negative bound is refused rather than read as zero.
fn scaled(
    lines: impl Iterator<Item = (String, Decimal)>,
    bound: Decimal,
    what: &str,
) -> Result<BTreeMap<String, Decimal>> {
    if bound.is_negative() {
        return Err(Error::invalid(format!(
            "{what} is {bound}; a capital bound is zero or more, never negative"
        )));
    }
    let lines: BTreeMap<String, Decimal> = lines.collect();
    let total = lines.values().fold(Decimal::ZERO, |sum, line| sum + *line);
    if total <= bound || total.is_zero() {
        return Ok(lines);
    }
    lines
        .into_iter()
        .map(|(strategy, line)| {
            let share = line
                .checked_mul(bound)
                .and_then(|product| product.checked_div(total))
                .ok_or_else(|| Error::numeric(format!("scaling {strategy}'s line to {what}")))?;
            Ok((strategy, share.min(line)))
        })
        .collect()
}

/// `plan` with each line at the minimum of its own notional and every
/// non-abstaining agent's line for that strategy. A line an agent lowered
/// names the agent among its binding constraints. Never raises a line.
pub fn settle(plan: &AllocationPlan, plans: &[CapitalPlan]) -> AllocationPlan {
    let mut settled = plan.clone();
    for line in &mut settled.allocations {
        let strategy = line.strategy.as_str().to_string();
        for proposal in plans {
            if let Proposal::Lines(lines) = &proposal.proposal
                && let Some(proposed) = lines.get(&strategy)
                && *proposed < line.notional
            {
                line.notional = (*proposed).max(Decimal::ZERO);
                line.binding_constraints
                    .push(format!("capital-society:{}", proposal.agent.as_str()));
            }
        }
    }
    settled
}

/// [`narrow_for_disagreement`] with one spread per cell instead of one for the
/// platform (decision 33.424): each line keeps the complement of **its own
/// cell's** spread. A cell absent from `spreads` has nothing to measure and
/// keeps its line; a cell present with a spread outside `[0, 1]` is refused,
/// not clamped. Never raises a line.
pub fn narrow_for_disagreement_by_cell(
    plan: &AllocationPlan,
    spreads: &std::collections::BTreeMap<String, Decimal>,
) -> Result<AllocationPlan> {
    let mut narrowed = plan.clone();
    for line in &mut narrowed.allocations {
        let Some(spread) = spreads.get(&line.cell).copied() else {
            continue;
        };
        check_spread(Some(spread))?;
        if spread.is_zero() {
            continue;
        }
        let lowered = line
            .notional
            .checked_mul(Decimal::ONE - spread)
            .ok_or_else(|| Error::numeric("narrowing a line for forecast disagreement"))?;
        if lowered < line.notional {
            line.notional = lowered.max(Decimal::ZERO);
            line.binding_constraints
                .push(FORECAST_DISAGREEMENT.to_string());
        }
    }
    Ok(narrowed)
}

/// The binding constraint a line narrowed for forecast disagreement names.
pub const FORECAST_DISAGREEMENT: &str = "capital-society:forecast-disagreement";

/// Refuses a forecast spread outside `[0, 1]`; `None` is admitted.
pub fn check_spread(spread: Option<Decimal>) -> Result<()> {
    match spread {
        Some(spread) if spread.is_negative() || spread > Decimal::ONE => {
            Err(Error::invalid(format!(
                "forecast disagreement spread is {spread}; it is a share in [0, 1], never outside it"
            )))
        }
        _ => Ok(()),
    }
}

/// `plan` with every line scaled by `1 - spread`, where `spread` is the
/// widest disagreement among the forecasting members (R12-CAPITAL-10122).
///
/// Sizing a grant as if the members agreed, when they do not, spends capital
/// on a consensus nobody holds. The factor is the complement of the measured
/// spread itself, so no tuned rate stands between the evidence and the grant:
/// no disagreement leaves the line alone and a total contradiction leaves
/// nothing to grant. It can lower a line and never raise one. A spread
/// outside `[0, 1]` is refused, not clamped: a forecast that reports one is
/// a caller bug, and a clamp would size on it silently.
pub fn narrow_for_disagreement(
    plan: &AllocationPlan,
    spread: Option<Decimal>,
) -> Result<AllocationPlan> {
    let mut narrowed = plan.clone();
    check_spread(spread)?;
    let Some(spread) = spread else {
        return Ok(narrowed);
    };
    if spread.is_zero() {
        return Ok(narrowed);
    }
    let keep = Decimal::ONE - spread;
    for line in &mut narrowed.allocations {
        let lowered = line
            .notional
            .checked_mul(keep)
            .ok_or_else(|| Error::numeric("narrowing a line for forecast disagreement"))?;
        if lowered < line.notional {
            line.notional = lowered.max(Decimal::ZERO);
            line.binding_constraints
                .push(FORECAST_DISAGREEMENT.to_string());
        }
    }
    Ok(narrowed)
}
