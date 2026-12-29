//! Daily and rolling profit scoreboards computed from the ledger.
//!
//! Net profit, hit rate, cost ratio, capacity and drawdown are computed by
//! code from the booked postings for every profit centre and for the firm,
//! for the day and for the rolling seven-day and thirty-day windows. No value
//! is typed in by hand: [`DailyScoreboard::verify_against_ledger`] recomputes
//! the whole board and refuses a missing centre or an edited number.

use crate::centre::{ProfitCentre, TradingDay};
use crate::ledger::Ledger;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One scoreboard row for a centre or for the firm over a window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreboardRow {
    pub net_profit: Decimal,
    /// Winning days divided by active days in the window (zero with no activity).
    pub hit_rate: Decimal,
    /// Fees and costs divided by booked income; costs with no income read 1.00.
    pub cost_ratio: Decimal,
    /// Peak simulated capital deployed in the window as booked by fills.
    pub capacity: Decimal,
    /// Peak-to-trough drawdown of cumulative net profit across the window.
    pub drawdown: Decimal,
}

/// A scoreboard for every centre and the firm over one window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreboardWindow {
    pub days: u32,
    pub centres: BTreeMap<ProfitCentre, ScoreboardRow>,
    pub firm: ScoreboardRow,
}

impl ScoreboardWindow {
    /// Compute one window of `days` UTC days ending on `day` inclusive.
    pub fn compute(ledger: &Ledger, day: TradingDay, days: u32) -> Result<Self> {
        if days == 0 {
            return Err(Error::invalid(
                "a scoreboard window must span at least one day",
            ));
        }
        let span = i64::from(days)
            .checked_sub(1)
            .ok_or_else(|| Error::invalid("scoreboard window is too large"))?;
        let start = day.offset(-span)?;
        let mut centres = BTreeMap::new();
        for centre in ProfitCentre::ALL {
            centres.insert(centre, compute_row(ledger, start, day, days, Some(centre))?);
        }
        let firm = compute_row(ledger, start, day, days, None)?;
        Ok(Self {
            days,
            centres,
            firm,
        })
    }
}

fn compute_row(
    ledger: &Ledger,
    start: TradingDay,
    end: TradingDay,
    days: u32,
    scope: Option<ProfitCentre>,
) -> Result<ScoreboardRow> {
    let net_profit = ledger.net_profit_in_window(scope, start, end)?;
    let costs = ledger.costs_in_window(scope, start, end)?;
    let income = ledger.income_in_window(scope, start, end)?;
    let capacity = ledger.peak_capital_in_window(scope, start, end)?;

    let mut active_days: i64 = 0;
    let mut winning_days: i64 = 0;
    let mut cumulative = Decimal::ZERO;
    let mut peak = Decimal::ZERO;
    let mut drawdown = Decimal::ZERO;
    for offset in 0..days {
        let day = start.offset(i64::from(offset))?;
        let day_net = ledger.net_profit_in_window(scope, day, day)?;
        if ledger.has_activity(scope, day) {
            active_days += 1;
            if day_net.is_positive() {
                winning_days += 1;
            }
        }
        cumulative = cumulative
            .checked_add(day_net)
            .ok_or_else(|| Error::numeric("scoreboard cumulative profit overflowed"))?;
        if cumulative > peak {
            peak = cumulative;
        }
        let fall = peak
            .checked_sub(cumulative)
            .ok_or_else(|| Error::numeric("scoreboard drawdown arithmetic overflowed"))?;
        if fall > drawdown {
            drawdown = fall;
        }
    }

    let hit_rate = if active_days == 0 {
        Decimal::ZERO
    } else {
        Decimal::from_int(winning_days)
            .checked_div(Decimal::from_int(active_days))
            .ok_or_else(|| Error::numeric("scoreboard hit-rate division failed"))?
    };
    let cost_ratio = if income.is_positive() {
        costs
            .checked_div(income)
            .ok_or_else(|| Error::numeric("scoreboard cost-ratio division failed"))?
    } else if costs.is_zero() {
        Decimal::ZERO
    } else {
        Decimal::ONE
    };

    Ok(ScoreboardRow {
        net_profit,
        hit_rate,
        cost_ratio,
        capacity,
        drawdown,
    })
}

/// The day's scoreboard plus the rolling seven-day and thirty-day windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyScoreboard {
    pub day: TradingDay,
    pub daily: ScoreboardWindow,
    pub rolling_seven_day: ScoreboardWindow,
    pub rolling_thirty_day: ScoreboardWindow,
    pub ledger_digest: String,
}

impl DailyScoreboard {
    /// Compute the daily and rolling scoreboards for a day from the ledger.
    pub fn compute(ledger: &Ledger, day: TradingDay) -> Result<Self> {
        Ok(Self {
            day,
            daily: ScoreboardWindow::compute(ledger, day, 1)?,
            rolling_seven_day: ScoreboardWindow::compute(ledger, day, 7)?,
            rolling_thirty_day: ScoreboardWindow::compute(ledger, day, 30)?,
            ledger_digest: ledger.digest(),
        })
    }

    /// Recompute the scoreboard from the ledger and refuse any difference,
    /// including a removed centre or a hand-edited value.
    pub fn verify_against_ledger(&self, ledger: &Ledger) -> Result<()> {
        let expected = Self::compute(ledger, self.day)?;
        if self != &expected {
            return Err(Error::guard(format!(
                "scoreboard for {} differs from the ledger; hand-edited values and missing \
                 centres are refused",
                self.day.to_date_string()
            )));
        }
        Ok(())
    }
}

/// Posted scoreboards. A board is computed when posted and can be re-verified
/// against the ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreboardBoard {
    posted: Vec<DailyScoreboard>,
}

impl ScoreboardBoard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Compute and post a day's scoreboard from the ledger. A day is posted
    /// once; the values come from the ledger, never from a caller.
    pub fn post(&mut self, ledger: &Ledger, day: TradingDay) -> Result<&DailyScoreboard> {
        if self.posted.iter().any(|board| board.day == day) {
            return Err(Error::invalid(format!(
                "a scoreboard for {} is already posted",
                day.to_date_string()
            )));
        }
        let board = DailyScoreboard::compute(ledger, day)?;
        self.posted.push(board);
        self.posted
            .last()
            .ok_or_else(|| Error::not_found("posted scoreboard disappeared after insert"))
    }

    /// The posted scoreboard for a day.
    pub fn posted_for(&self, day: TradingDay) -> Option<&DailyScoreboard> {
        self.posted.iter().find(|board| board.day == day)
    }

    /// Every posted scoreboard, in posting order.
    pub fn posted(&self) -> &[DailyScoreboard] {
        &self.posted
    }
}
