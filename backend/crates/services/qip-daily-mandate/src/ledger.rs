//! The daily simulated ledger and the ledger-reconciled daily report.
//!
//! Every transaction is a balanced double-entry posting group attached to one
//! profit centre and one UTC day. The ledger exposes no edit or delete method:
//! booked profit, fills and costs cannot be changed by hand, only appended as
//! a new balanced transaction. The daily report is computed from those
//! postings by code. A report whose number differs from the ledger by even
//! one unit is blocked, the break is recorded and an incident is opened.

use crate::centre::{ProfitCentre, TradingDay};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Accounts used by the simulated daily ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Account {
    /// Cash moved by a simulated fill or a lawful simulated revenue receipt.
    Cash,
    /// Realised trading profit and loss (credit for a gain, debit for a loss).
    TradingPnl,
    /// Venue and execution fees charged to the centre.
    FeeExpense,
    /// Data, compute, model, slippage and other costs charged to the centre.
    CostExpense,
    /// Lawful simulated revenue (credit).
    Revenue,
}

/// One signed posting inside a balanced transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posting {
    pub account: Account,
    /// Signed amount; the postings of one transaction sum to exactly zero.
    pub amount: Decimal,
}

/// What a ledger transaction records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordKind {
    /// A simulated fill with realised gross P&L, fees and costs.
    SimulatedFill,
    /// Lawful simulated revenue, never fabricated or invented.
    LawfulRevenue,
    /// A cost that belongs to no single fill, such as a cycle's compute.
    OperatingCost,
}

/// One append-only balanced transaction, attributed to one centre and day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTxn {
    pub sequence: u64,
    pub day: TradingDay,
    pub centre: ProfitCentre,
    pub strategy: String,
    pub kind: RecordKind,
    pub description: String,
    pub postings: Vec<Posting>,
    pub capital_deployed: Decimal,
}

impl LedgerTxn {
    /// Net profit contributed by this transaction: income credits less
    /// expense debits, which equals the increase in cash it posted.
    fn net_profit(&self) -> Result<Decimal> {
        let mut booked = Decimal::ZERO;
        for posting in &self.postings {
            if posting.account != Account::Cash {
                booked = booked
                    .checked_add(posting.amount)
                    .ok_or_else(|| Error::numeric("ledger net-profit arithmetic overflowed"))?;
            }
        }
        Decimal::ZERO
            .checked_sub(booked)
            .ok_or_else(|| Error::numeric("ledger net-profit arithmetic overflowed"))
    }

    /// Costs (fees plus other cost expense) charged by this transaction.
    fn costs(&self) -> Result<Decimal> {
        let mut costs = Decimal::ZERO;
        for posting in &self.postings {
            if matches!(posting.account, Account::FeeExpense | Account::CostExpense) {
                costs = costs
                    .checked_add(posting.amount)
                    .ok_or_else(|| Error::numeric("ledger cost arithmetic overflowed"))?;
            }
        }
        Ok(costs)
    }

    /// Booked income (gross trading P&L plus lawful revenue), which may be
    /// negative on a losing transaction.
    fn income(&self) -> Result<Decimal> {
        let mut credits = Decimal::ZERO;
        for posting in &self.postings {
            if matches!(posting.account, Account::TradingPnl | Account::Revenue) {
                credits = credits
                    .checked_add(posting.amount)
                    .ok_or_else(|| Error::numeric("ledger income arithmetic overflowed"))?;
            }
        }
        Decimal::ZERO
            .checked_sub(credits)
            .ok_or_else(|| Error::numeric("ledger income arithmetic overflowed"))
    }

    /// Cash posted by this transaction.
    fn cash(&self) -> Result<Decimal> {
        let mut cash = Decimal::ZERO;
        for posting in &self.postings {
            if posting.account == Account::Cash {
                cash = cash
                    .checked_add(posting.amount)
                    .ok_or_else(|| Error::numeric("ledger cash arithmetic overflowed"))?;
            }
        }
        Ok(cash)
    }
}

/// The append-only simulated ledger of the daily mandate.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    txns: Vec<LedgerTxn>,
    next_sequence: u64,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validate and append one balanced transaction.
    fn append(
        &mut self,
        day: TradingDay,
        centre: ProfitCentre,
        strategy: &str,
        kind: RecordKind,
        description: &str,
        postings: Vec<Posting>,
        capital_deployed: Decimal,
    ) -> Result<()> {
        let strategy = strategy.trim();
        let description = description.trim();
        if strategy.is_empty() {
            return Err(Error::invalid(
                "every ledger transaction must name the strategy it belongs to",
            ));
        }
        if description.is_empty() {
            return Err(Error::invalid(
                "every ledger transaction must describe the simulated event it records",
            ));
        }
        if capital_deployed.is_negative() {
            return Err(Error::invalid(
                "capital deployed cannot be negative; refusing to normalise it to zero",
            ));
        }
        if postings.is_empty() {
            return Err(Error::invalid(
                "a ledger transaction needs at least one posting",
            ));
        }
        let mut sum = Decimal::ZERO;
        for posting in &postings {
            sum = sum
                .checked_add(posting.amount)
                .ok_or_else(|| Error::numeric("ledger posting sum overflowed"))?;
        }
        if !sum.is_zero() {
            return Err(Error::invalid(format!(
                "ledger transaction does not balance: postings sum to {sum}, not zero; \
                 an unbalanced posting would put profit in the report with no counterparty"
            )));
        }
        let sequence = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or_else(|| Error::numeric("ledger sequence overflowed"))?;
        self.txns.push(LedgerTxn {
            sequence,
            day,
            centre,
            strategy: strategy.to_string(),
            kind,
            description: description.to_string(),
            postings,
            capital_deployed,
        });
        Ok(())
    }

    /// Post a simulated fill: realised gross P&L, fees and costs, and the
    /// simulated capital deployed to earn it.
    pub fn record_fill(
        &mut self,
        day: TradingDay,
        centre: ProfitCentre,
        strategy: &str,
        gross_pnl: Decimal,
        fees: Decimal,
        costs: Decimal,
        capital_deployed: Decimal,
        description: &str,
    ) -> Result<()> {
        if fees.is_negative() || costs.is_negative() {
            return Err(Error::invalid(
                "fees and costs cannot be negative; refusing to credit a cost as income",
            ));
        }
        let cash = gross_pnl
            .checked_sub(fees)
            .and_then(|value| value.checked_sub(costs))
            .ok_or_else(|| Error::numeric("simulated fill cash arithmetic overflowed"))?;
        let pnl_credit = Decimal::ZERO
            .checked_sub(gross_pnl)
            .ok_or_else(|| Error::numeric("simulated fill P&L arithmetic overflowed"))?;
        let postings = vec![
            Posting {
                account: Account::Cash,
                amount: cash,
            },
            Posting {
                account: Account::TradingPnl,
                amount: pnl_credit,
            },
            Posting {
                account: Account::FeeExpense,
                amount: fees,
            },
            Posting {
                account: Account::CostExpense,
                amount: costs,
            },
        ];
        self.append(
            day,
            centre,
            strategy,
            RecordKind::SimulatedFill,
            description,
            postings,
            capital_deployed,
        )
    }

    /// Post a cost that belongs to no single fill.
    ///
    /// Not a fill with nothing in it: that would raise the fill count, and a
    /// day on which the desk only thought would count as a day it traded and
    /// lost, which drags the hit rate towards zero without a trade being wrong.
    pub fn record_cost(
        &mut self,
        day: TradingDay,
        centre: ProfitCentre,
        strategy: &str,
        amount: Decimal,
        description: &str,
    ) -> Result<()> {
        if amount.is_negative() {
            return Err(Error::invalid(
                "a cost cannot be negative; refusing to credit a cost as income",
            ));
        }
        let cash = Decimal::ZERO
            .checked_sub(amount)
            .ok_or_else(|| Error::numeric("cost arithmetic overflowed"))?;
        self.append(
            day,
            centre,
            strategy,
            RecordKind::OperatingCost,
            description,
            vec![
                Posting {
                    account: Account::Cash,
                    amount: cash,
                },
                Posting {
                    account: Account::CostExpense,
                    amount,
                },
            ],
            Decimal::ZERO,
        )
    }

    /// Post lawful simulated revenue (never a fabricated or invented entry).
    pub fn record_lawful_revenue(
        &mut self,
        day: TradingDay,
        centre: ProfitCentre,
        strategy: &str,
        source: &str,
        amount: Decimal,
    ) -> Result<()> {
        let source = source.trim();
        if source.is_empty() {
            return Err(Error::invalid(
                "lawful simulated revenue must name its source; an unnamed receipt cannot be audited",
            ));
        }
        if !amount.is_positive() {
            return Err(Error::invalid(
                "lawful simulated revenue must be positive; zero or invented revenue is refused",
            ));
        }
        let credit = Decimal::ZERO
            .checked_sub(amount)
            .ok_or_else(|| Error::numeric("revenue arithmetic overflowed"))?;
        let postings = vec![
            Posting {
                account: Account::Cash,
                amount,
            },
            Posting {
                account: Account::Revenue,
                amount: credit,
            },
        ];
        self.append(
            day,
            centre,
            strategy,
            RecordKind::LawfulRevenue,
            source,
            postings,
            Decimal::ZERO,
        )
    }

    /// All booked transactions, in append order.
    pub fn transactions(&self) -> &[LedgerTxn] {
        &self.txns
    }

    /// Digest of every booked transaction, used to seal a computed report.
    pub fn digest(&self) -> String {
        let mut text = String::new();
        for txn in &self.txns {
            text.push_str(&format!(
                "{}|{}|{}|{:?}|{}|{}|{}|",
                txn.sequence,
                txn.day.to_date_string(),
                txn.centre.label(),
                txn.kind,
                txn.strategy,
                txn.description,
                txn.capital_deployed
            ));
            for posting in &txn.postings {
                text.push_str(&format!("{:?}={};", posting.account, posting.amount));
            }
            text.push('\n');
        }
        sha256_hex(text.as_bytes())
    }

    fn sum_for<F>(
        &self,
        centre: Option<ProfitCentre>,
        from: TradingDay,
        to: TradingDay,
        value: F,
    ) -> Result<Decimal>
    where
        F: Fn(&LedgerTxn) -> Result<Decimal>,
    {
        if to.start() < from.start() {
            return Err(Error::invalid(format!(
                "window end {} precedes its start {}",
                to.to_date_string(),
                from.to_date_string()
            )));
        }
        let mut total = Decimal::ZERO;
        for txn in &self.txns {
            if txn.day.start() < from.start() || txn.day.start() > to.start() {
                continue;
            }
            if let Some(required) = centre
                && txn.centre != required
            {
                continue;
            }
            total = total
                .checked_add(value(txn)?)
                .ok_or_else(|| Error::numeric("ledger aggregate overflowed"))?;
        }
        Ok(total)
    }

    /// Net profit of one centre on one day.
    pub fn net_profit(&self, centre: ProfitCentre, day: TradingDay) -> Result<Decimal> {
        self.sum_for(Some(centre), day, day, LedgerTxn::net_profit)
    }

    /// Net profit of the whole firm on one day.
    pub fn firm_net_profit(&self, day: TradingDay) -> Result<Decimal> {
        self.sum_for(None, day, day, LedgerTxn::net_profit)
    }

    /// Net profit over an inclusive day window; `None` means the whole firm.
    pub fn net_profit_in_window(
        &self,
        centre: Option<ProfitCentre>,
        from: TradingDay,
        to: TradingDay,
    ) -> Result<Decimal> {
        self.sum_for(centre, from, to, LedgerTxn::net_profit)
    }

    /// Fees and other costs charged over an inclusive day window.
    pub fn costs_in_window(
        &self,
        centre: Option<ProfitCentre>,
        from: TradingDay,
        to: TradingDay,
    ) -> Result<Decimal> {
        self.sum_for(centre, from, to, LedgerTxn::costs)
    }

    /// Booked income (gross trading P&L plus lawful revenue) over a window.
    pub fn income_in_window(
        &self,
        centre: Option<ProfitCentre>,
        from: TradingDay,
        to: TradingDay,
    ) -> Result<Decimal> {
        self.sum_for(centre, from, to, LedgerTxn::income)
    }

    /// Cash posted by one centre on one day.
    pub fn cash_change(&self, centre: ProfitCentre, day: TradingDay) -> Result<Decimal> {
        let mut cash = Decimal::ZERO;
        for txn in &self.txns {
            if txn.day == day && txn.centre == centre {
                cash = cash
                    .checked_add(txn.cash()?)
                    .ok_or_else(|| Error::numeric("ledger cash aggregate overflowed"))?;
            }
        }
        Ok(cash)
    }

    /// Peak simulated capital deployed in a window; `None` means the firm.
    pub fn peak_capital_in_window(
        &self,
        centre: Option<ProfitCentre>,
        from: TradingDay,
        to: TradingDay,
    ) -> Result<Decimal> {
        if to.start() < from.start() {
            return Err(Error::invalid("window end precedes its start"));
        }
        let mut peak = Decimal::ZERO;
        for txn in &self.txns {
            if txn.day.start() < from.start() || txn.day.start() > to.start() {
                continue;
            }
            if let Some(required) = centre
                && txn.centre != required
            {
                continue;
            }
            if txn.capital_deployed > peak {
                peak = txn.capital_deployed;
            }
        }
        Ok(peak)
    }

    /// True when the scope traded or earned on the day. A day with nothing but
    /// operating costs lowers the profit and is not a day it took a position.
    pub fn has_activity(&self, centre: Option<ProfitCentre>, day: TradingDay) -> bool {
        self.txns
            .iter()
            .filter(|txn| txn.kind != RecordKind::OperatingCost)
            .any(|txn| txn.day == day && centre.is_none_or(|required| txn.centre == required))
    }

    /// Count of simulated fills booked on one day.
    pub fn simulated_fill_count(&self, day: TradingDay) -> usize {
        self.txns
            .iter()
            .filter(|txn| txn.day == day && txn.kind == RecordKind::SimulatedFill)
            .count()
    }
}

/// The daily profit report computed from the ledger by code.
///
/// It carries no target amount: a goal is never booked or reported as
/// realised profit. Fields are public so a stored report can be read and
/// compared; changing one without a matching ledger posting is exactly what
/// [`ReportBook::verify_and_post`] refuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyReport {
    pub day: TradingDay,
    pub per_centre_net_profit: BTreeMap<ProfitCentre, Decimal>,
    pub firm_net_profit: Decimal,
    pub per_centre_costs: BTreeMap<ProfitCentre, Decimal>,
    pub firm_costs: Decimal,
    pub per_centre_cash_change: BTreeMap<ProfitCentre, Decimal>,
    pub firm_cash_change: Decimal,
    pub simulated_fills: usize,
    pub ledger_digest: String,
}

impl DailyReport {
    /// Compute the report for one UTC day from the ledger postings only.
    pub fn compute(ledger: &Ledger, day: TradingDay) -> Result<Self> {
        let mut per_centre_net_profit = BTreeMap::new();
        let mut per_centre_costs = BTreeMap::new();
        let mut per_centre_cash_change = BTreeMap::new();
        let mut firm_net_profit = Decimal::ZERO;
        let mut firm_costs = Decimal::ZERO;
        let mut firm_cash_change = Decimal::ZERO;
        for centre in ProfitCentre::ALL {
            let net = ledger.net_profit(centre, day)?;
            let costs = ledger.sum_for(Some(centre), day, day, LedgerTxn::costs)?;
            let cash = ledger.cash_change(centre, day)?;
            per_centre_net_profit.insert(centre, net);
            per_centre_costs.insert(centre, costs);
            per_centre_cash_change.insert(centre, cash);
            firm_net_profit = firm_net_profit
                .checked_add(net)
                .ok_or_else(|| Error::numeric("daily report total overflowed"))?;
            firm_costs = firm_costs
                .checked_add(costs)
                .ok_or_else(|| Error::numeric("daily report cost total overflowed"))?;
            firm_cash_change = firm_cash_change
                .checked_add(cash)
                .ok_or_else(|| Error::numeric("daily report cash total overflowed"))?;
        }
        Ok(Self {
            day,
            per_centre_net_profit,
            firm_net_profit,
            per_centre_costs,
            firm_costs,
            per_centre_cash_change,
            firm_cash_change,
            simulated_fills: ledger.simulated_fill_count(day),
            ledger_digest: ledger.digest(),
        })
    }
}

/// A recorded difference between a submitted report and the ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationBreak {
    pub day: TradingDay,
    pub centre: Option<ProfitCentre>,
    pub field: String,
    pub reported: Decimal,
    pub expected: Decimal,
    pub difference: Decimal,
    pub incident_id: String,
    pub reason: String,
}

/// An incident opened by a blocked daily report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Incident {
    pub id: String,
    pub day: TradingDay,
    pub summary: String,
}

/// A posted, reconciled daily report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportReceipt {
    pub day: TradingDay,
    pub firm_net_profit: Decimal,
    pub ledger_digest: String,
    pub report: DailyReport,
}

/// The report gate: verifies a report against the ledger, blocks a break and
/// opens an incident, and only then posts the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportBook {
    receipts: Vec<ReportReceipt>,
    breaks: Vec<ReconciliationBreak>,
    incidents: Vec<Incident>,
    next_incident: u64,
}

impl ReportBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Posted receipts, in order.
    pub fn receipts(&self) -> &[ReportReceipt] {
        &self.receipts
    }

    /// Recorded reconciliation breaks.
    pub fn breaks(&self) -> &[ReconciliationBreak] {
        &self.breaks
    }

    /// Incidents opened by blocked reports.
    pub fn incidents(&self) -> &[Incident] {
        &self.incidents
    }

    /// The posted receipt for a day, if any.
    pub fn receipt_for(&self, day: TradingDay) -> Option<&ReportReceipt> {
        self.receipts.iter().find(|receipt| receipt.day == day)
    }

    fn first_difference(
        report: &DailyReport,
        expected: &DailyReport,
    ) -> (Option<ProfitCentre>, String, Decimal, Decimal) {
        if report.firm_net_profit != expected.firm_net_profit {
            return (
                None,
                "firm_net_profit".to_string(),
                report.firm_net_profit,
                expected.firm_net_profit,
            );
        }
        for centre in ProfitCentre::ALL {
            let reported = report
                .per_centre_net_profit
                .get(&centre)
                .copied()
                .unwrap_or(Decimal::ZERO);
            let wanted = expected
                .per_centre_net_profit
                .get(&centre)
                .copied()
                .unwrap_or(Decimal::ZERO);
            if reported != wanted {
                return (
                    Some(centre),
                    "per_centre_net_profit".to_string(),
                    reported,
                    wanted,
                );
            }
        }
        if report.firm_costs != expected.firm_costs {
            return (
                None,
                "firm_costs".to_string(),
                report.firm_costs,
                expected.firm_costs,
            );
        }
        if report.per_centre_costs != expected.per_centre_costs {
            return (
                None,
                "per_centre_costs".to_string(),
                report.firm_costs,
                expected.firm_costs,
            );
        }
        if report.firm_cash_change != expected.firm_cash_change {
            return (
                None,
                "firm_cash_change".to_string(),
                report.firm_cash_change,
                expected.firm_cash_change,
            );
        }
        if report.per_centre_cash_change != expected.per_centre_cash_change {
            return (
                None,
                "per_centre_cash_change".to_string(),
                report.firm_cash_change,
                expected.firm_cash_change,
            );
        }
        if report.simulated_fills != expected.simulated_fills {
            let reported = Decimal::from_int(report.simulated_fills as i64);
            let wanted = Decimal::from_int(expected.simulated_fills as i64);
            return (None, "simulated_fills".to_string(), reported, wanted);
        }
        (
            None,
            "ledger_digest".to_string(),
            Decimal::ZERO,
            Decimal::ZERO,
        )
    }

    /// Verify a report against the ledger and post it. A difference of one
    /// unit blocks the report and opens an incident; a day is posted once.
    pub fn verify_and_post(
        &mut self,
        report: &DailyReport,
        ledger: &Ledger,
    ) -> Result<ReportReceipt> {
        if self.receipt_for(report.day).is_some() {
            return Err(Error::invalid(format!(
                "a daily report for {} is already posted; a booked report cannot be replaced by hand",
                report.day.to_date_string()
            )));
        }
        let expected = DailyReport::compute(ledger, report.day)?;
        if report != &expected {
            let (centre, field, reported, wanted) = Self::first_difference(report, &expected);
            let incident_id = format!("incident-{}", self.next_incident);
            self.next_incident = self.next_incident.saturating_add(1);
            let difference = reported.checked_sub(wanted).unwrap_or(Decimal::ZERO);
            let reason = format!(
                "daily report for {} does not reconcile: {field} reports {reported} but the ledger \
                 computes {wanted} (difference {difference})",
                report.day.to_date_string()
            );
            self.breaks.push(ReconciliationBreak {
                day: report.day,
                centre,
                field,
                reported,
                expected: wanted,
                difference,
                incident_id: incident_id.clone(),
                reason: reason.clone(),
            });
            self.incidents.push(Incident {
                id: incident_id.clone(),
                day: report.day,
                summary: reason.clone(),
            });
            return Err(Error::guard(format!(
                "{reason}; the report is blocked and {incident_id} is opened"
            )));
        }
        let receipt = ReportReceipt {
            day: expected.day,
            firm_net_profit: expected.firm_net_profit,
            ledger_digest: expected.ledger_digest.clone(),
            report: expected,
        };
        self.receipts.push(receipt.clone());
        Ok(receipt)
    }
}
