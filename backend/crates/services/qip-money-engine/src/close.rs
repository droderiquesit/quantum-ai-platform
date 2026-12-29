//! Profit-centre subledger close against the general ledger (blueprint §42.6).
//!
//! The failure held out: a close that accepts a difference between a
//! profit-centre subledger and the ledger. Every balance must reconcile with
//! zero unexplained difference; a break blocks the close and opens an
//! incident.

use crate::engine::MoneyEngine;
use crate::profit_centre::ProfitCentre;
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};

/// The fixed cadence at which subledgers close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CloseCadence {
    Daily,
    Weekly,
    Monthly,
}

impl CloseCadence {
    pub const fn label(self) -> &'static str {
        match self {
            CloseCadence::Daily => "daily",
            CloseCadence::Weekly => "weekly",
            CloseCadence::Monthly => "monthly",
        }
    }
}

/// One centre's subledger statement presented for close.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreCloseStatement {
    pub centre: ProfitCentre,
    pub subledger_net: Decimal,
    pub cash: Decimal,
    pub positions: Decimal,
    pub cost_total: Decimal,
}

impl CentreCloseStatement {
    /// Build the statement the subledger should hold, read from the ledger.
    /// Tests tamper with a copy to prove a break blocks the close.
    pub fn from_engine(engine: &MoneyEngine, centre: ProfitCentre) -> Result<Self> {
        let balances = engine.ledger().centre_balances(centre)?;
        Ok(Self {
            centre,
            subledger_net: balances.net,
            cash: balances.cash,
            positions: balances.positions,
            cost_total: balances.cost_total,
        })
    }
}

/// One unexplained difference found at close.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseBreak {
    pub centre: ProfitCentre,
    pub field: String,
    pub subledger: Decimal,
    pub ledger: Decimal,
    pub difference: Decimal,
}

/// A completed close with zero unexplained difference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseRecord {
    pub cadence: CloseCadence,
    pub as_of: Timestamp,
    pub centres_closed: Vec<ProfitCentre>,
    pub total_net: Decimal,
}

/// The close book records the last good close, every break and every incident.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseBook {
    last_close: Option<CloseRecord>,
    breaks: Vec<CloseBreak>,
    incidents: Vec<String>,
}

impl CloseBook {
    /// A close book with no close yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The last successful close, if any.
    pub fn last_close(&self) -> Option<&CloseRecord> {
        self.last_close.as_ref()
    }

    /// Every break recorded by a blocked close.
    pub fn breaks(&self) -> &[CloseBreak] {
        &self.breaks
    }

    /// Every incident opened by a blocked close.
    pub fn incidents(&self) -> &[String] {
        &self.incidents
    }

    /// Close every profit-centre subledger at `as_of`.
    ///
    /// Refuses a missing centre statement. Compares the statement with the
    /// ledger across net, cash, positions and cost total; any non-zero
    /// difference records a break, opens an incident and blocks the close.
    pub fn close(
        &mut self,
        engine: &MoneyEngine,
        cadence: CloseCadence,
        as_of: Timestamp,
        statements: &[CentreCloseStatement],
    ) -> Result<CloseRecord> {
        let mut new_breaks = Vec::new();
        for centre in ProfitCentre::ALL {
            let statement = statements
                .iter()
                .find(|s| s.centre == centre)
                .ok_or_else(|| {
                    Error::invalid(format!(
                        "close statement for {} is missing; every profit centre must close",
                        centre.label()
                    ))
                })?;
            let balances = engine.ledger().centre_balances(centre)?;
            for (field, subledger, ledger) in [
                ("subledger_net", statement.subledger_net, balances.net),
                ("cash", statement.cash, balances.cash),
                ("positions", statement.positions, balances.positions),
                ("cost_total", statement.cost_total, balances.cost_total),
            ] {
                let difference = subledger
                    .checked_sub(ledger)
                    .ok_or_else(|| Error::numeric("close difference overflow"))?;
                if !difference.is_zero() {
                    new_breaks.push(CloseBreak {
                        centre,
                        field: field.to_string(),
                        subledger,
                        ledger,
                        difference,
                    });
                }
            }
        }
        if !new_breaks.is_empty() {
            let summary = format!(
                "{} close at {as_of} blocked: {} unexplained difference(s) between profit-centre subledgers and the ledger",
                cadence.label(),
                new_breaks.len()
            );
            self.breaks.extend(new_breaks);
            self.incidents.push(summary.clone());
            return Err(Error::guard(summary));
        }
        let mut total_net = Decimal::ZERO;
        for centre in ProfitCentre::ALL {
            let balances = engine.ledger().centre_balances(centre)?;
            total_net = total_net
                .checked_add(balances.net)
                .ok_or_else(|| Error::numeric("close total overflow"))?;
        }
        let record = CloseRecord {
            cadence,
            as_of,
            centres_closed: ProfitCentre::ALL.to_vec(),
            total_net,
        };
        self.last_close = Some(record.clone());
        Ok(record)
    }
}
