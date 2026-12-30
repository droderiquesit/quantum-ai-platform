//! What the paper loop earned: the daily report and rolling scoreboard, folded
//! from the event log and reconciled to the live book.
//!
//! # The failure this ends
//!
//! The cycle bought, sold, booked and learned, and no surface could say what it
//! had earned. `GET /pnl` answered with an absence, and `qip-daily-mandate`,
//! which computes exactly this report, was linked by no binary. The loop's last
//! hop, a result a person can read, did not exist.
//!
//! # Two claims, compared
//!
//! The log is folded through the book's own average-cost arithmetic, record by
//! record, and each step is posted as a balanced transaction in the mandate's
//! daily ledger. The live book holds its own running totals. [`compute`]
//! refuses unless the two agree to the last unit: a truncated log, a fill
//! booked and never logged, or one logged twice is an error naming both
//! figures, never a number on a screen.
//!
//! # What the figure is and is not
//!
//! Realised only: an open position is not marked, so a book carrying a loss
//! shows nothing until it closes. Net of venue fees and of what the cycles cost
//! to think: each sealed cycle record carries its bill, priced at the cost
//! router's tariff, and that bill is charged to the day the cycle finished.
//! The tariff is a planning price and not an invoice, so the page says so. Data
//! licences are not charged. Every entry is simulated, and a record that says
//! otherwise is refused.
//!
//! The log is the source for the bill, not `Platform::compute_spend`: that
//! counter starts at zero in every process, so on a log that is kept, a restart
//! would have made the same day look more profitable. On a log held in memory a
//! restart loses the bills and the fills together.
//!
//! The live book checks the realised profit and the fees. It never sees the
//! compute, so nothing checks that total, and a log that has released its
//! oldest records is refused rather than read as a cheaper desk.
//!
//! The desk's fills carry no profit centre, so the whole trading book reports
//! as systematic alpha, and repo interest as treasury yield. The other six
//! centres have no book here and are reported as unmeasured, never as zero.

use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::time::Timestamp;
use qip_daily_mandate::Ledger;
use qip_daily_mandate::scoreboard::DailyScoreboard;
use std::collections::BTreeSet;

pub use qip_daily_mandate::scoreboard::{ScoreboardRow, ScoreboardWindow};
pub use qip_daily_mandate::{DailyReport, ProfitCentre, TradingDay};

/// What every figure is stated on, for a reader who sees only the figures.
pub const BASIS: &str = "simulated fills, realised only, net of venue fees and of \
    compute and model use at the cost router's tariff; open positions are not marked, and data \
    licences are not charged; the live book confirms the profit and the fees, not the compute";

/// The strategy the desk's book is held under in the daily ledger.
const DESK: &str = "central-desk";

/// The centres this process keeps a book for.
const MEASURED: [ProfitCentre; 2] = [ProfitCentre::SystematicAlpha, ProfitCentre::TreasuryYield];

/// Which kind of record moved the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResultKind {
    Fill,
    RepoMaturity,
    /// One cycle's compute and model bill. It moves no position.
    CycleBill,
}

/// What one logged record did to the book.
#[derive(Clone, Debug, PartialEq)]
pub struct BookedResult {
    pub kind: ResultKind,
    /// Unique within its kind: the order and fill, or the repo and operation.
    pub reference: String,
    /// Profit or loss this record realised, before its own fees.
    pub realised: Decimal,
    pub fees: Decimal,
    /// What the desk paid to think, on a [`ResultKind::CycleBill`]. Kept apart
    /// from `fees` because the book holds the fees and never sees this.
    pub compute: Decimal,
    /// The whole book's gross notional at cost once the record is applied.
    pub gross_at_cost: Decimal,
    pub at: Timestamp,
    pub simulated: bool,
}

/// The day's report, the scoreboard and the running totals.
#[derive(Clone, Debug, PartialEq)]
pub struct DailyProfit {
    pub report: DailyReport,
    pub scoreboard: DailyScoreboard,
    /// Fills over the life of the log. A repo maturing is not a fill.
    pub fills: usize,
    pub day_fills: usize,
    pub total_realised: Decimal,
    pub total_fees: Decimal,
    pub total_compute: Decimal,
    pub total_net: Decimal,
    pub measured_centres: Vec<ProfitCentre>,
}

impl DailyProfit {
    /// The centres nothing here measures.
    pub fn unmeasured_centres(&self) -> Vec<ProfitCentre> {
        ProfitCentre::ALL
            .into_iter()
            .filter(|centre| !self.measured_centres.contains(centre))
            .collect()
    }
}

/// Post `results` to a daily ledger and report the day `as_of` falls in.
///
/// `book_realised` and `book_fees` are the live book's own totals. Refuses a
/// result that is not simulated, one that appears twice, one dated after the
/// day asked about, and any difference from the live book.
pub fn compute(
    results: &[BookedResult],
    book_realised: Decimal,
    book_fees: Decimal,
    as_of: Timestamp,
) -> Result<DailyProfit> {
    let day = TradingDay::containing(as_of);
    let overflow = || Error::numeric("the daily profit total is not representable");
    let mut ledger = Ledger::new();
    let mut seen: BTreeSet<(ResultKind, &str)> = BTreeSet::new();
    let (mut total_realised, mut total_fees) = (Decimal::ZERO, Decimal::ZERO);
    let mut total_compute = Decimal::ZERO;
    let (mut fills, mut day_fills) = (0_usize, 0_usize);
    for result in results {
        if !result.simulated {
            return Err(Error::denied(format!(
                "{} is recorded as not simulated; this platform is paper only and reports no \
                 result for it",
                result.reference
            )));
        }
        if !seen.insert((result.kind, result.reference.as_str())) {
            return Err(Error::invalid(format!(
                "{} is in the event log twice, and counting it twice would state a profit \
                 nobody made",
                result.reference
            )));
        }
        let booked_on = TradingDay::containing(result.at);
        if booked_on > day {
            return Err(Error::invalid(format!(
                "{} is booked on {}, after {}, the day asked about; ask as of that day or later",
                result.reference,
                booked_on.to_date_string(),
                day.to_date_string()
            )));
        }
        let (centre, what) = match result.kind {
            ResultKind::Fill => {
                fills += 1;
                day_fills += usize::from(booked_on == day);
                (ProfitCentre::SystematicAlpha, "fill")
            }
            ResultKind::RepoMaturity => (ProfitCentre::TreasuryYield, "repo maturity"),
            ResultKind::CycleBill => (ProfitCentre::SystematicAlpha, "cycle bill"),
        };
        let what = format!("{what} {}", result.reference);
        if result.kind == ResultKind::CycleBill {
            ledger.record_cost(booked_on, centre, DESK, result.compute, &what)?;
        } else {
            ledger.record_fill(
                booked_on,
                centre,
                DESK,
                result.realised,
                result.fees,
                result.compute,
                result.gross_at_cost,
                &what,
            )?;
        }
        total_realised = total_realised
            .checked_add(result.realised)
            .ok_or_else(overflow)?;
        total_fees = total_fees.checked_add(result.fees).ok_or_else(overflow)?;
        total_compute = total_compute
            .checked_add(result.compute)
            .ok_or_else(overflow)?;
    }
    if total_realised != book_realised || total_fees != book_fees {
        return Err(Error::guard(format!(
            "the event log gives {total_realised} realised and {total_fees} in fees, and the live \
             book holds {book_realised} and {book_fees}; find the record that is missing or \
             repeated before reading either"
        )));
    }
    let report = DailyReport::compute(&ledger, day)?;
    let scoreboard = DailyScoreboard::compute(&ledger, day)?;
    Ok(DailyProfit {
        report,
        scoreboard,
        fills,
        day_fills,
        total_realised,
        total_fees,
        total_compute,
        total_net: total_realised
            .checked_sub(total_fees)
            .and_then(|net| net.checked_sub(total_compute))
            .ok_or_else(overflow)?,
        measured_centres: MEASURED.to_vec(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use qip_core::dec;
    use qip_core::time::Duration;

    fn noon() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
            .start_of_day()
            .saturating_add(Duration::from_hours(12))
    }

    fn result(reference: &str, realised: Decimal, fees: Decimal, at: Timestamp) -> BookedResult {
        BookedResult {
            kind: ResultKind::Fill,
            reference: reference.to_string(),
            realised,
            fees,
            compute: Decimal::ZERO,
            gross_at_cost: dec!("1000"),
            at,
            simulated: true,
        }
    }

    #[test]
    fn a_days_profit_is_net_of_fees_and_earlier_days_count_only_in_the_windows_that_hold_them() {
        let results = [
            result(
                "ord-1/fill-1",
                dec!("40"),
                dec!("1"),
                noon().saturating_sub(Duration::from_days(10)),
            ),
            result(
                "ord-2/fill-2",
                dec!("-7"),
                dec!("2"),
                noon().saturating_sub(Duration::from_days(2)),
            ),
            result("ord-3/fill-3", dec!("5"), dec!("3"), noon()),
        ];
        let profit = compute(&results, dec!("38"), dec!("6"), noon()).unwrap();
        assert_eq!(profit.report.firm_net_profit, dec!("2"));
        assert_eq!(
            profit.scoreboard.rolling_seven_day.firm.net_profit,
            dec!("-7")
        );
        assert_eq!(
            profit.scoreboard.rolling_thirty_day.firm.net_profit,
            dec!("32")
        );
        assert_eq!(profit.total_net, dec!("32"));
        assert_eq!((profit.fills, profit.day_fills), (3, 1));
    }

    #[test]
    fn what_the_desk_paid_to_think_lowers_the_net_and_is_never_a_fill_or_a_fee() {
        let mut bill = result("cycle-1", Decimal::ZERO, Decimal::ZERO, noon());
        bill.kind = ResultKind::CycleBill;
        bill.compute = dec!("1.5");
        let trade = result("ord-1/fill-1", dec!("5"), dec!("1"), noon());
        let profit = compute(&[bill, trade], dec!("5"), dec!("1"), noon()).unwrap();
        assert_eq!(profit.total_compute, dec!("1.5"));
        assert_eq!(profit.total_net, dec!("2.5"));
        assert_eq!(profit.report.firm_net_profit, dec!("2.5"));
        assert_eq!(
            profit.total_fees,
            dec!("1"),
            "the book has no compute line, so mixing it into the fees would break the comparison"
        );
        assert_eq!(profit.fills, 1);
        assert_eq!(profit.report.simulated_fills, 1);
    }

    #[test]
    fn a_log_that_disagrees_with_the_live_book_yields_no_figure() {
        let results = [result("ord-1/fill-1", dec!("5"), dec!("1"), noon())];
        assert!(
            compute(&results, dec!("5"), dec!("1"), noon()).is_ok(),
            "premise: the two agree"
        );
        for (realised, fees) in [(dec!("5.01"), dec!("1")), (dec!("5"), dec!("1.01"))] {
            let refused = compute(&results, realised, fees, noon()).unwrap_err();
            assert!(
                refused.message().contains("live book"),
                "{}",
                refused.message()
            );
        }
    }

    #[test]
    fn a_record_logged_twice_is_refused_even_when_the_book_counted_it_twice_too() {
        // A resumed book folds the same log, so it would agree with the doubled
        // total; agreement alone cannot catch this one.
        let once = result("ord-1/fill-1", dec!("5"), dec!("1"), noon());
        let refused = compute(&[once.clone(), once], dec!("10"), dec!("2"), noon()).unwrap_err();
        assert!(refused.message().contains("twice"), "{}", refused.message());
    }

    #[test]
    fn a_result_that_is_not_simulated_or_is_dated_after_the_day_is_refused() {
        let mut live = result("ord-1/fill-1", dec!("5"), dec!("1"), noon());
        live.simulated = false;
        let refused = compute(&[live], dec!("5"), dec!("1"), noon()).unwrap_err();
        assert_eq!(refused.code(), "denied");

        let tomorrow = noon().saturating_add(Duration::from_days(1));
        let late = result("ord-1/fill-1", dec!("5"), dec!("1"), tomorrow);
        assert!(
            compute(std::slice::from_ref(&late), dec!("5"), dec!("1"), tomorrow).is_ok(),
            "premise: the same record is reported on its own day"
        );
        let refused = compute(&[late], dec!("5"), dec!("1"), noon()).unwrap_err();
        assert!(refused.message().contains("after"), "{}", refused.message());
    }

    #[test]
    fn repo_interest_is_treasury_yield_and_the_other_centres_are_named_as_unmeasured() {
        let mut repo = result("repo-1/4", dec!("3"), Decimal::ZERO, noon());
        repo.kind = ResultKind::RepoMaturity;
        let profit = compute(&[repo], dec!("3"), Decimal::ZERO, noon()).unwrap();
        assert_eq!(
            profit.report.per_centre_net_profit[&ProfitCentre::TreasuryYield],
            dec!("3")
        );
        assert_eq!(profit.fills, 0, "a maturity is not a fill");
        assert_eq!(profit.unmeasured_centres().len(), 6);
        assert!(
            !profit
                .unmeasured_centres()
                .contains(&ProfitCentre::TreasuryYield)
        );
    }
}
