//! What leaving each held position would cost, read off the book the platform
//! actually holds and journaled when an exit cannot be costed or takes longer
//! than the instrument's own catalogue record says it should (R12-RISK-4096,
//! reader r112: "`margin::estimate_exit` has no production caller").
//!
//! [`qip_capital::margin::estimate_exit`] already refused to invent a number —
//! an exit with no quote, a short with nothing to borrow against, and an
//! instrument that trades by negotiation are each `Unavailable` rather than a
//! zero — and nothing outside a test ever asked it. A time-to-exit estimate
//! with no caller is the shape this repository has already shipped once as
//! `MaxExpectedShortfall`: it reads as a control and cannot fire. This module
//! is the whole of the difference, and it is deliberately **a finding and not
//! a gate**: nothing here refuses or sizes an order, because the refusals that
//! can stop an order for these three reasons already stand where the order is
//! made (the borrow gate, the quote gate, the ladder's rung for an illiquid
//! name). What a desk had no way to see is the book it already holds going
//! stale against them — a borrow reading that has aged out under a short, a
//! last price nobody has refreshed — and that is what this reports.
//!
//! **Every figure is a catalogue field or a platform fact, and none is
//! chosen here.** The participation rate is the instrument's own
//! `max_participation_rate`, the days it is compared against its own
//! `days_to_liquidate`, the impact and borrow terms its own
//! `transaction_costs`. A threshold invented in this module would be a number
//! nobody measured wearing a record's authority.

use qip_capital::margin::{ExitCost, ExitUnavailable, estimate_exit};
use qip_core::Decimal;
use qip_core::error::Result;
use qip_core::time::Timestamp;
use qip_events::{EventBody, Topic};
use qip_financial::costs::{LiquidityProfile, TransactionCostModel};
use serde::{Deserialize, Serialize};

/// One held position and what the platform knows about leaving it.
#[derive(Clone, Debug)]
pub struct ExitInput {
    pub instrument: String,
    /// Signed: negative is short.
    pub net_quantity: Decimal,
    pub profile: LiquidityProfile,
    pub costs: TransactionCostModel,
    /// An observed positive price is in the market snapshot.
    pub quote_available: bool,
    /// A fresh borrow reading covers the shorted quantity. Read for a short
    /// only; a long leaves it unused.
    pub borrow_available: bool,
}

/// One position's reading, with the figure it is held against.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExitRow {
    pub instrument: String,
    pub net_quantity: Decimal,
    /// The catalogue's own days to exit a position of average size. The bar a
    /// position's estimate is held to, stated by the record and not by us.
    pub declared_days: f64,
    pub cost: ExitCost,
}

impl ExitRow {
    /// A row is a finding when its exit cannot be costed, or when the
    /// estimate runs longer than the record says an average position takes.
    pub fn is_finding(&self) -> bool {
        match self.cost {
            ExitCost::Unavailable(_) => true,
            ExitCost::Estimated { days, .. } => days > self.declared_days,
        }
    }
}

/// The whole book's exit read.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ExitCostReview {
    pub rows: Vec<ExitRow>,
    /// Held instruments the catalogue does not list, so no profile exists to
    /// read an exit against. Named, not skipped: a position nobody can cost is
    /// the finding.
    pub unlisted: Vec<String>,
}

/// Read every position. Rows come out in input order, so a caller that feeds
/// a `BTreeMap` gets a replayable record.
///
/// A profile whose participation rate is not a positive fraction (a
/// negotiated instrument states zero) is read as `NoVolumeEstimate` rather
/// than handed to [`estimate_exit`], which refuses such a rate as an input
/// error: for this question a negotiated instrument is not malformed, it is
/// one with no volume to size an exit against.
pub fn review(inputs: &[ExitInput], unlisted: Vec<String>) -> Result<ExitCostReview> {
    let mut rows = Vec::with_capacity(inputs.len());
    for input in inputs {
        let rate = input.profile.max_participation_rate;
        let cost = if rate > 0.0 && rate <= 1.0 {
            estimate_exit(
                input.net_quantity,
                &input.profile,
                &input.costs,
                rate,
                input.quote_available,
                input.borrow_available,
            )?
        } else if !input.quote_available {
            ExitCost::Unavailable(ExitUnavailable::NoQuote)
        } else {
            ExitCost::Unavailable(ExitUnavailable::NoVolumeEstimate)
        };
        rows.push(ExitRow {
            instrument: input.instrument.clone(),
            net_quantity: input.net_quantity,
            declared_days: input.profile.days_to_liquidate,
            cost,
        });
    }
    Ok(ExitCostReview { rows, unlisted })
}

impl ExitCostReview {
    pub fn is_finding(&self) -> bool {
        !self.unlisted.is_empty() || self.rows.iter().any(ExitRow::is_finding)
    }

    /// One sentence for the stage, naming each position that is a finding.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = self
            .rows
            .iter()
            .filter(|row| row.is_finding())
            .map(|row| match row.cost {
                ExitCost::Unavailable(why) => format!(
                    "{} cannot be exited at a known cost ({})",
                    row.instrument,
                    match why {
                        ExitUnavailable::NoQuote => "no observed price",
                        ExitUnavailable::NoBorrow => "no fresh borrow covers the short",
                        ExitUnavailable::NoVolumeEstimate => "no volume to size an exit against",
                    }
                ),
                ExitCost::Estimated { days, .. } => format!(
                    "{} takes {days:.2} sessions to exit against the {:.2} its record declares",
                    row.instrument, row.declared_days
                ),
            })
            .collect();
        if !self.unlisted.is_empty() {
            parts.push(format!(
                "{} held but not listed, so no exit can be read: {}",
                self.unlisted.len(),
                self.unlisted.join(", ")
            ));
        }
        format!("exit cost: {}", parts.join("; "))
    }
}

/// Journaled when [`ExitCostReview::is_finding`] holds and not otherwise, for
/// the reason `CrossMarginFinding` is: a record every cycle that says
/// "everything exits in time" is a record nobody reads, and the absence of the
/// entry already means it. Filed under [`Topic::RiskEvaluated`] because it is
/// an evaluation; nothing refuses an order on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExitCostFinding {
    /// Only the positions that are findings, in instrument order.
    pub rows: Vec<ExitRow>,
    pub unlisted: Vec<String>,
    /// Positions read in all, so a finding names its denominator.
    pub positions_read: usize,
    pub cycle: u64,
    pub at: Timestamp,
}

impl ExitCostFinding {
    pub fn of(review: &ExitCostReview, cycle: u64, at: Timestamp) -> Option<Self> {
        review.is_finding().then(|| Self {
            rows: review
                .rows
                .iter()
                .filter(|row| row.is_finding())
                .cloned()
                .collect(),
            unlisted: review.unlisted.clone(),
            positions_read: review.rows.len() + review.unlisted.len(),
            cycle,
            at,
        })
    }
}

impl EventBody for ExitCostFinding {
    const TOPIC: Topic = Topic::RiskEvaluated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("exit-cost:{}", self.cycle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::dec;

    fn input(symbol: &str, quantity: Decimal, quote: bool, borrow: bool) -> ExitInput {
        ExitInput {
            instrument: symbol.to_string(),
            net_quantity: quantity,
            profile: LiquidityProfile::listed(dec!("1000"), 3.0),
            costs: TransactionCostModel::listed(3.0),
            quote_available: quote,
            borrow_available: borrow,
        }
    }

    /// Each arm of `estimate_exit` reaches the review as the row it is, and a
    /// book that exits inside its own declared days is not a finding.
    ///
    /// Mutations: treat `Unavailable` as not a finding and the first three
    /// rows' assertions fail; compare days against zero and the clean row is a
    /// finding.
    #[test]
    fn every_unavailable_arm_and_an_overlong_exit_is_a_finding_and_a_clean_book_is_not() {
        // 1000 a day at the house 10% is 100 a day: 50 exits in half a day.
        let clean = review(&[input("OK", dec!("50"), true, true)], vec![]).expect("reads");
        assert!(!clean.is_finding(), "{clean:?}");
        assert!(ExitCostFinding::of(&clean, 1, Timestamp::from_secs(0)).is_none());

        let book = review(
            &[
                input("NOQUOTE", dec!("50"), false, true),
                input("NOBORROW", dec!("-50"), true, false),
                input("SLOW", dec!("500"), true, true),
            ],
            vec![],
        )
        .expect("reads");
        let causes: Vec<_> = book.rows.iter().map(|row| row.cost).collect();
        assert!(matches!(
            causes[0],
            ExitCost::Unavailable(ExitUnavailable::NoQuote)
        ));
        assert!(matches!(
            causes[1],
            ExitCost::Unavailable(ExitUnavailable::NoBorrow)
        ));
        assert!(
            matches!(causes[2], ExitCost::Estimated { days, .. } if days > 1.0),
            "{causes:?}"
        );
        assert!(book.rows.iter().all(ExitRow::is_finding));
        let finding = ExitCostFinding::of(&book, 7, Timestamp::from_secs(0)).expect("a finding");
        assert_eq!(finding.rows.len(), 3);
        assert_eq!(finding.positions_read, 3);
        let sentence = book.describe();
        for needle in ["NOQUOTE", "NOBORROW", "SLOW", "no fresh borrow"] {
            assert!(sentence.contains(needle), "{sentence}");
        }
    }

    /// A negotiated instrument states a participation rate of zero, which
    /// `estimate_exit` refuses as input; here it is a row.
    #[test]
    fn a_negotiated_instrument_is_a_row_and_not_an_error() {
        let mut negotiated = input("OTC", dec!("5"), true, true);
        negotiated.profile = LiquidityProfile::illiquid(90.0, 250.0);
        let book = review(&[negotiated], vec![]).expect("reads");
        assert!(matches!(
            book.rows[0].cost,
            ExitCost::Unavailable(ExitUnavailable::NoVolumeEstimate)
        ));
    }

    /// A held name the catalogue does not list is named, never skipped.
    #[test]
    fn an_unlisted_holding_is_a_finding_by_itself() {
        let book = review(&[], vec!["GHOST".to_string()]).expect("reads");
        assert!(book.is_finding());
        assert!(book.describe().contains("GHOST"));
    }
}
