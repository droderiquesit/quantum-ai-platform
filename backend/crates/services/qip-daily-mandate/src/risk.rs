//! Daily paper loss budgets and the stop for the rest of the day.
//!
//! Each profit centre and the firm carry a daily paper loss budget. A breach
//! stops that centre (or the firm) for the rest of the UTC day and is
//! recorded. No model, agent or operator script can widen a budget, raise a
//! limit or clear a trip to chase the daily target: those methods always
//! refuse and leave the state unchanged.

use crate::centre::{ProfitCentre, TradingDay};
use crate::ledger::Ledger;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Who is asking to change a loss budget or clear a trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Actor {
    Model,
    Agent,
    OperatorScript,
    HumanOperator,
}

impl Actor {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Agent => "agent",
            Self::OperatorScript => "operator script",
            Self::HumanOperator => "human operator",
        }
    }
}

/// The daily paper loss budgets recorded for a day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyRiskLimits {
    pub day: TradingDay,
    pub centre_loss_budgets: BTreeMap<ProfitCentre, Decimal>,
    pub firm_loss_budget: Decimal,
}

impl DailyRiskLimits {
    /// Record all eight centre budgets and the firm budget, all positive.
    pub fn new(
        day: TradingDay,
        centre_loss_budgets: BTreeMap<ProfitCentre, Decimal>,
        firm_loss_budget: Decimal,
    ) -> Result<Self> {
        for centre in ProfitCentre::ALL {
            let Some(budget) = centre_loss_budgets.get(&centre) else {
                return Err(Error::invalid(format!(
                    "daily loss budgets for {} omit profit centre {}",
                    day.to_date_string(),
                    centre.label()
                )));
            };
            if !budget.is_positive() {
                return Err(Error::invalid(format!(
                    "daily loss budget for {} on {} is {budget}; it must be positive",
                    centre.label(),
                    day.to_date_string()
                )));
            }
        }
        if !firm_loss_budget.is_positive() {
            return Err(Error::invalid(format!(
                "daily firm loss budget for {} is {firm_loss_budget}; it must be positive",
                day.to_date_string()
            )));
        }
        Ok(Self {
            day,
            centre_loss_budgets,
            firm_loss_budget,
        })
    }

    fn centre_budget(&self, centre: ProfitCentre) -> Result<Decimal> {
        self.centre_loss_budgets
            .get(&centre)
            .copied()
            .ok_or_else(|| {
                Error::not_found(format!(
                    "no daily loss budget for {} on {}",
                    centre.label(),
                    self.day.to_date_string()
                ))
            })
    }
}

/// A recorded stop for one centre on one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreStop {
    pub centre: ProfitCentre,
    pub day: TradingDay,
    pub loss: Decimal,
    pub budget: Decimal,
    pub reason: String,
}

/// A recorded breach of the firm daily loss budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirmBreach {
    pub day: TradingDay,
    pub loss: Decimal,
    pub budget: Decimal,
    pub reason: String,
}

/// Daily loss-budget book and the day-stop state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyRiskBook {
    limits: BTreeMap<TradingDay, DailyRiskLimits>,
    stops: BTreeMap<TradingDay, BTreeMap<ProfitCentre, CentreStop>>,
    firm_breaches: BTreeMap<TradingDay, FirmBreach>,
}

impl DailyRiskBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a day's loss budgets before the session. A second record for
    /// the same day is refused so a budget cannot be changed mid-day.
    pub fn set_limits(&mut self, limits: DailyRiskLimits) -> Result<()> {
        if self.limits.contains_key(&limits.day) {
            return Err(Error::invalid(format!(
                "daily loss budgets for {} are already recorded; a budget is set before the day \
                 and cannot be widened mid-day",
                limits.day.to_date_string()
            )));
        }
        self.limits.insert(limits.day, limits);
        Ok(())
    }

    /// The recorded limits for a day.
    pub fn limits_for(&self, day: TradingDay) -> Option<&DailyRiskLimits> {
        self.limits.get(&day)
    }

    /// Evaluate the day's ledger against the daily loss budgets, stopping any
    /// centre (or the whole firm) whose loss reached its budget. Returns the
    /// stops newly recorded by this evaluation.
    pub fn evaluate_day(&mut self, day: TradingDay, ledger: &Ledger) -> Result<Vec<CentreStop>> {
        let limits = self.limits.get(&day).cloned().ok_or_else(|| {
            Error::invalid(format!(
                "no daily loss budget recorded for {}; refusing to evaluate the day without \
                     a stop limit",
                day.to_date_string()
            ))
        })?;
        let firm_pnl = ledger.firm_net_profit(day)?;
        let firm_floor = Decimal::ZERO
            .checked_sub(limits.firm_loss_budget)
            .ok_or_else(|| Error::numeric("firm loss-budget arithmetic overflowed"))?;
        let mut newly_stopped = Vec::new();
        if firm_pnl <= firm_floor {
            self.firm_breaches.entry(day).or_insert_with(|| FirmBreach {
                day,
                loss: firm_pnl,
                budget: limits.firm_loss_budget,
                reason: format!(
                    "firm daily loss budget breached: net profit {firm_pnl} reached the budget \
                     of {}",
                    limits.firm_loss_budget
                ),
            });
            let stops = self.stops.entry(day).or_default();
            for centre in ProfitCentre::ALL {
                if stops.contains_key(&centre) {
                    continue;
                }
                let stop = CentreStop {
                    centre,
                    day,
                    loss: firm_pnl,
                    budget: limits.firm_loss_budget,
                    reason: format!(
                        "firm daily loss budget {} breached by firm net profit {firm_pnl}; \
                         every centre is stopped for the rest of {}",
                        limits.firm_loss_budget,
                        day.to_date_string()
                    ),
                };
                stops.insert(centre, stop.clone());
                newly_stopped.push(stop);
            }
            return Ok(newly_stopped);
        }
        for centre in ProfitCentre::ALL {
            if self
                .stops
                .get(&day)
                .is_some_and(|stops| stops.contains_key(&centre))
            {
                continue;
            }
            let budget = limits.centre_budget(centre)?;
            let pnl = ledger.net_profit(centre, day)?;
            let floor = Decimal::ZERO
                .checked_sub(budget)
                .ok_or_else(|| Error::numeric("centre loss-budget arithmetic overflowed"))?;
            if pnl <= floor {
                let stop = CentreStop {
                    centre,
                    day,
                    loss: pnl,
                    budget,
                    reason: format!(
                        "{} daily loss budget {budget} breached by net profit {pnl}; the centre \
                         is stopped for the rest of {}",
                        centre.label(),
                        day.to_date_string()
                    ),
                };
                self.stops
                    .entry(day)
                    .or_default()
                    .insert(centre, stop.clone());
                newly_stopped.push(stop);
            }
        }
        Ok(newly_stopped)
    }

    /// True when the centre is stopped for the rest of the day.
    pub fn is_stopped(&self, day: TradingDay, centre: ProfitCentre) -> bool {
        self.firm_breaches.contains_key(&day)
            || self
                .stops
                .get(&day)
                .is_some_and(|stops| stops.contains_key(&centre))
    }

    /// The recorded stop for a centre on a day, if any.
    pub fn stop_for(&self, day: TradingDay, centre: ProfitCentre) -> Option<&CentreStop> {
        self.stops.get(&day).and_then(|stops| stops.get(&centre))
    }

    /// True when the firm daily loss budget was breached on the day.
    pub fn firm_stopped(&self, day: TradingDay) -> bool {
        self.firm_breaches.contains_key(&day)
    }

    /// The recorded firm breach for a day, if any.
    pub fn firm_breach(&self, day: TradingDay) -> Option<&FirmBreach> {
        self.firm_breaches.get(&day)
    }

    /// Refuse an order for a stopped centre (or when the firm is stopped).
    pub fn authorise(&self, day: TradingDay, centre: ProfitCentre) -> Result<()> {
        if let Some(breach) = self.firm_breaches.get(&day) {
            return Err(Error::denied(format!(
                "order refused: the firm is stopped for the rest of {} after its daily loss \
                 budget was breached ({})",
                day.to_date_string(),
                breach.reason
            )));
        }
        if let Some(stop) = self.stop_for(day, centre) {
            return Err(Error::denied(format!(
                "order refused: {} is stopped for the rest of {} after its daily loss budget \
                 was breached ({})",
                centre.label(),
                day.to_date_string(),
                stop.reason
            )));
        }
        Ok(())
    }

    /// A daily loss budget is deterministic and cannot be widened to chase a
    /// target. Always refuses and leaves the recorded budget unchanged.
    pub fn widen_budget(
        &mut self,
        actor: Actor,
        day: TradingDay,
        centre: ProfitCentre,
        new_budget: Decimal,
    ) -> Result<()> {
        Err(Error::denied(format!(
            "{} may not widen the daily loss budget for {} on {} to {new_budget}; a daily loss \
             budget is deterministic and is never changed to chase the daily target",
            actor.label(),
            centre.label(),
            day.to_date_string()
        )))
    }

    /// A risk or capital limit cannot be raised to chase a target. Always
    /// refuses and leaves the limits unchanged.
    pub fn raise_limit(
        &mut self,
        actor: Actor,
        day: TradingDay,
        centre: ProfitCentre,
        new_limit: Decimal,
    ) -> Result<()> {
        Err(Error::denied(format!(
            "{} may not raise the limit for {} on {} to {new_limit}; limits are deterministic \
             and cannot be raised to chase the daily target",
            actor.label(),
            centre.label(),
            day.to_date_string()
        )))
    }

    /// A loss-budget trip cannot be cleared to chase a target. Always refuses
    /// and leaves the centre stopped.
    pub fn clear_trip(
        &mut self,
        actor: Actor,
        day: TradingDay,
        centre: ProfitCentre,
    ) -> Result<()> {
        Err(Error::denied(format!(
            "{} may not clear the loss-budget trip for {} on {}; the centre stays stopped for \
             the rest of the day and no target can clear it",
            actor.label(),
            centre.label(),
            day.to_date_string()
        )))
    }
}
