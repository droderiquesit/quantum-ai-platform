//! Recorded daily and rolling net-profit targets.
//!
//! A target is a goal. It lives in [`TargetBook`], never in the ledger, and
//! no report computes profit from it. Every UTC day records a minimum daily
//! target and rolling seven-day and thirty-day targets for every profit
//! centre and for the firm; a record missing any centre or carrying a
//! negative goal is refused.

use crate::centre::{ProfitCentre, TradingDay};
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Minimum net-profit targets for one centre or for the firm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetSet {
    pub daily: Decimal,
    pub rolling_seven_day: Decimal,
    pub rolling_thirty_day: Decimal,
}

impl TargetSet {
    /// Build a target set, refusing a negative goal.
    pub fn new(
        daily: Decimal,
        rolling_seven_day: Decimal,
        rolling_thirty_day: Decimal,
    ) -> Result<Self> {
        if daily.is_negative()
            || rolling_seven_day.is_negative()
            || rolling_thirty_day.is_negative()
        {
            return Err(Error::invalid(
                "a net-profit target is a minimum goal and cannot be negative; refusing to store it",
            ));
        }
        Ok(Self {
            daily,
            rolling_seven_day,
            rolling_thirty_day,
        })
    }
}

/// One day's recorded targets: every centre and the firm, each with daily,
/// seven-day and thirty-day targets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTargets {
    pub day: TradingDay,
    pub centres: BTreeMap<ProfitCentre, TargetSet>,
    pub firm: TargetSet,
}

impl DailyTargets {
    /// Build a day's target record, refusing a missing centre.
    pub fn new(
        day: TradingDay,
        centres: BTreeMap<ProfitCentre, TargetSet>,
        firm: TargetSet,
    ) -> Result<Self> {
        for centre in ProfitCentre::ALL {
            if !centres.contains_key(&centre) {
                return Err(Error::invalid(format!(
                    "targets for {} omit profit centre {}; every centre needs a recorded daily \
                     and rolling target",
                    day.to_date_string(),
                    centre.label()
                )));
            }
        }
        Ok(Self { day, centres, firm })
    }

    /// The target set recorded for one centre.
    pub fn for_centre(&self, centre: ProfitCentre) -> Result<&TargetSet> {
        self.centres.get(&centre).ok_or_else(|| {
            Error::not_found(format!(
                "no targets recorded for {} on {}",
                centre.label(),
                self.day.to_date_string()
            ))
        })
    }
}

/// The record of daily targets. Targets are goals and never bookings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetBook {
    targets: BTreeMap<TradingDay, DailyTargets>,
}

impl TargetBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a day's targets; a second record for the same day is refused so
    /// a target cannot be quietly rewritten after the day's result is known.
    pub fn record(&mut self, targets: DailyTargets) -> Result<()> {
        if self.targets.contains_key(&targets.day) {
            return Err(Error::invalid(format!(
                "targets for {} are already recorded; a target cannot be rewritten after the \
                 day's result is known",
                targets.day.to_date_string()
            )));
        }
        self.targets.insert(targets.day, targets);
        Ok(())
    }

    /// The recorded targets for a day.
    pub fn for_day(&self, day: TradingDay) -> Option<&DailyTargets> {
        self.targets.get(&day)
    }

    /// Check that a day has recorded targets for every centre and the firm.
    pub fn require_day(&self, day: TradingDay) -> Result<&DailyTargets> {
        self.targets.get(&day).ok_or_else(|| {
            Error::not_found(format!(
                "no daily, seven-day and thirty-day targets recorded for {}",
                day.to_date_string()
            ))
        })
    }
}
