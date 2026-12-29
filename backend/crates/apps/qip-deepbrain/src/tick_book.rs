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
//! no marks (`Platform::equity` says so). A weight is therefore
//! `quantity * average_cost / equity`, signed, a fraction of net asset value at
//! cost. The pure weight and venue-attribution functions live in `qip-twin`
//! now ([`qip_twin::futures::book_weights`],
//! [`qip_twin::futures::counterparty_splits`]), so the kernel's own cycle path
//! and this desk share one implementation.

use qip_core::{Decimal, Timestamp};
use qip_execution_engine::order::Side;
use qip_kernel::platform::FillBooked;
use qip_twin::futures::{FillSide, JournaledFill, PortfolioOutcome};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use qip_twin::futures::{CounterpartySplits, VenueSplit};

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
    let journaled: Vec<JournaledFill> = fills
        .iter()
        .map(|fill| JournaledFill {
            instrument: fill.object_id.clone(),
            venue: fill.venue.clone(),
            side: if fill.side == Side::Buy {
                FillSide::Buy
            } else {
                FillSide::Sell
            },
            quantity: fill.quantity,
        })
        .collect();
    qip_twin::futures::counterparty_splits(positions, &journaled)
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
