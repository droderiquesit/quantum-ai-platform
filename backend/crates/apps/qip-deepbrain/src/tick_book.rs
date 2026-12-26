//! The platform's book as the tick desk's future tree reads it
//! (R12-TICK-10121).
//!
//! `FutureTree::portfolio_outcomes` turns a branch's per-instrument impact
//! into a move of the whole portfolio, and for a long time nothing but its own
//! test called it: the desk grew worlds, and no world was ever priced against
//! what the platform actually held, so a forecast could not inform sizing.
//! This module is the seam that supplies the positions.
//!
//! The book holds signed quantity at average cost, because the platform holds
//! no marks (`Platform::equity` says so). A weight here is therefore
//! `quantity * average_cost / equity`, signed, a fraction of net asset value at
//! cost. That is the honest figure available, and it is stated on the record
//! so nobody reads it as a mark-to-market exposure.

use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use qip_execution_engine::order::Side;
use qip_kernel::platform::FillBooked;
use qip_twin::futures::PortfolioOutcome;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One open position's venue split: venue -> share of the position's quantity.
pub type VenueSplit = BTreeMap<String, f64>;

/// Every open position's venue split. `None` means no journaled fill on the
/// position's side built it, so its counterparty is unattributed.
pub type CounterpartySplits = BTreeMap<String, Option<VenueSplit>>;

/// Signed weights of the open book, as a fraction of equity.
///
/// Refuses non-positive equity rather than dividing by it or flooring it: a
/// book whose equity is gone has no meaningful weight, and a clamped figure
/// would size the next round against a portfolio that does not exist. A flat
/// book is not an error; it has no positions and so no outcome.
pub fn book_weights(
    positions: &BTreeMap<String, (Decimal, Decimal)>,
    equity: Decimal,
) -> Result<BTreeMap<String, f64>> {
    if positions.is_empty() {
        return Ok(BTreeMap::new());
    }
    if !equity.is_positive() {
        return Err(Error::invalid(format!(
            "the book has {} open position(s) but equity {equity}, so no weight can be stated; \
             a portfolio outcome is not computed against an exhausted book",
            positions.len()
        )));
    }
    let mut weights = BTreeMap::new();
    for (instrument, (quantity, average_cost)) in positions {
        if quantity.is_zero() {
            continue;
        }
        let notional = quantity
            .checked_mul(*average_cost)
            .ok_or_else(|| Error::numeric(format!("position {instrument} notional overflows")))?;
        let weight = notional
            .checked_div(equity)
            .ok_or_else(|| Error::numeric(format!("position {instrument} weight overflows")))?;
        // The money-to-statistic crossing: a weight is a ratio fed to the
        // twin's f64 arithmetic, and no amount crosses back.
        weights.insert(instrument.clone(), weight.to_f64());
    }
    Ok(weights)
}

/// Each open position's venue split from the journaled desk fills that built
/// it, pro rata by filled quantity on the side the position is held on
/// (R12-TICK-10121, owner decision 13 of 2026-11-29). A position with no
/// journaled fill on that side is `None` — unattributed, never given a venue
/// nobody filled at. Fills are read from the event log's `FillBooked`
/// records, the same records the desk's book is rebuilt from.
pub fn counterparty_splits(
    positions: &BTreeMap<String, (Decimal, Decimal)>,
    fills: &[FillBooked],
) -> CounterpartySplits {
    positions
        .iter()
        .filter(|(_, (quantity, _))| !quantity.is_zero())
        .map(|(object, (quantity, _))| {
            let side = if quantity.is_positive() {
                Side::Buy
            } else {
                Side::Sell
            };
            let mut by_venue: BTreeMap<&str, Decimal> = BTreeMap::new();
            for fill in fills.iter().filter(|fill| {
                fill.object_id.as_str() == object.as_str()
                    && fill.side == side
                    && fill.quantity.is_positive()
            }) {
                let entry = by_venue.entry(fill.venue.as_str()).or_insert(Decimal::ZERO);
                *entry = *entry + fill.quantity;
            }
            let total = by_venue
                .values()
                .copied()
                .fold(Decimal::ZERO, |sum, filled| sum + filled);
            let split = total.is_positive().then(|| {
                by_venue
                    .iter()
                    .map(|(venue, filled)| {
                        let share = filled.checked_div(total).unwrap_or(Decimal::ZERO).to_f64();
                        ((*venue).to_string(), share)
                    })
                    .collect()
            });
            (object.clone(), split)
        })
        .collect()
}

/// What one round stated about the book, written beside the world branches so
/// the distribution can be reproduced from the output store alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortfolioOutcomeRecord {
    pub manifest: String,
    pub as_of_nanos: i64,
    /// The weights the outcomes were computed from.
    pub positions: BTreeMap<String, f64>,
    /// Each position's venue split from its journaled fills (R12-TICK-10121);
    /// defaulted so a record written before the field replays as unattributed.
    #[serde(default)]
    pub counterparties: CounterpartySplits,
    pub outcomes: Vec<PortfolioOutcome>,
}

impl PortfolioOutcomeRecord {
    pub fn new(
        manifest: &str,
        as_of: Timestamp,
        positions: &BTreeMap<String, f64>,
        counterparties: &CounterpartySplits,
        outcomes: Vec<PortfolioOutcome>,
    ) -> Self {
        Self {
            manifest: manifest.to_string(),
            as_of_nanos: as_of.as_nanos(),
            positions: positions.clone(),
            counterparties: counterparties.clone(),
            outcomes,
        }
    }
}
