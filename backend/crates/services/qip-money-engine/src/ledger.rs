//! Double-entry ledger and zero-residual profit attribution.
//!
//! Profit is recognised only from balanced double-entry postings. The failure
//! held out: a reported profit figure with no posting behind it, or an
//! attribution bucket whose parts do not add up to the recognised total.

use crate::cost::CostCategory;
use crate::profit_centre::ProfitCentre;
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Ledger accounts used by the Money Engine.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Account {
    Cash,
    Revenue,
    CostExpense(CostCategory),
    TaxPayable,
    Positions,
}

/// Which side of the double entry a leg posts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntrySide {
    Debit,
    Credit,
}

/// One leg of a journal entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub account: Account,
    pub side: EntrySide,
    pub amount: Decimal,
    pub centre: ProfitCentre,
    pub strategy: String,
}

/// A balanced journal entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: String,
    pub when: Timestamp,
    pub narration: String,
    pub legs: Vec<Leg>,
}

impl JournalEntry {
    fn side_total(&self, side: EntrySide) -> Result<Decimal> {
        let mut total = Decimal::ZERO;
        for leg in self.legs.iter().filter(|leg| leg.side == side) {
            total = total
                .checked_add(leg.amount)
                .ok_or_else(|| Error::numeric("ledger total overflow"))?;
        }
        Ok(total)
    }
}

/// Per-strategy totals computed from ledger postings only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyTotals {
    pub revenue: Decimal,
    pub costs: BTreeMap<CostCategory, Decimal>,
    pub cost_total: Decimal,
    pub net: Decimal,
}

/// Per-centre balances computed from ledger postings only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreBalances {
    /// Recognised net P&L (revenue less cost expense) for the centre.
    pub net: Decimal,
    /// Net cash movement (debits to Cash less credits to Cash).
    pub cash: Decimal,
    /// Net position value carried in the Positions account.
    pub positions: Decimal,
    /// Total cost expense recognised for the centre.
    pub cost_total: Decimal,
}

/// Profit attribution across the seven dimensions blueprint §34.5 names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attribution {
    pub centre: Decimal,
    pub strategy: Decimal,
    pub model: Decimal,
    pub forecast: Decimal,
    pub data_source: Decimal,
    pub execution_path: Decimal,
}

impl Attribution {
    /// Sum of the six named attribution buckets.
    pub fn attributed_total(&self) -> Result<Decimal> {
        let mut total = self.centre;
        for part in [
            self.strategy,
            self.model,
            self.forecast,
            self.data_source,
            self.execution_path,
        ] {
            total = total
                .checked_add(part)
                .ok_or_else(|| Error::numeric("attribution sum overflow"))?;
        }
        Ok(total)
    }

    /// Difference between attributed parts and the total; zero is required.
    pub fn residual(&self, total: Decimal) -> Result<Decimal> {
        self.attributed_total()?
            .checked_sub(total)
            .ok_or_else(|| Error::numeric("attribution residual overflow"))
    }

    /// Refuse a non-zero residual: unexplained P&L is a defect, not an
    /// "other" bucket.
    pub fn validate(&self, total: Decimal) -> Result<()> {
        let residual = self.residual(total)?;
        if !residual.is_zero() {
            return Err(Error::guard(format!(
                "attribution residual is {residual}, not zero; unexplained profit is refused"
            )));
        }
        Ok(())
    }
}

/// A profit recognised from the ledger with zero-residual attribution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecognisedProfit {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub total: Decimal,
    pub attribution: Attribution,
    pub posting_ids: Vec<String>,
}

/// The general ledger. Append-only: entries are never edited or deleted, and
/// every entry must balance.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    entries: Vec<JournalEntry>,
    ids: BTreeSet<String>,
}

impl Ledger {
    /// An empty ledger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Post a balanced double-entry journal entry.
    ///
    /// Refuses an empty or duplicate id, fewer than two legs, non-positive
    /// amounts, an unnamed strategy, and any entry whose debits do not equal
    /// its credits.
    pub fn post(&mut self, entry: JournalEntry) -> Result<()> {
        if entry.id.trim().is_empty() {
            return Err(Error::invalid("journal entry must have an id"));
        }
        if self.ids.contains(&entry.id) {
            return Err(Error::invalid(format!(
                "journal entry {} was already posted; entries are append-only",
                entry.id
            )));
        }
        if entry.legs.len() < 2 {
            return Err(Error::invalid(format!(
                "journal entry {} has fewer than two legs; double-entry needs both sides",
                entry.id
            )));
        }
        for leg in &entry.legs {
            if !leg.amount.is_positive() {
                return Err(Error::invalid(format!(
                    "journal entry {} has a non-positive leg amount {}",
                    entry.id, leg.amount
                )));
            }
            if leg.strategy.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "journal entry {} has a leg with no strategy attribution",
                    entry.id
                )));
            }
        }
        let debits = entry.side_total(EntrySide::Debit)?;
        let credits = entry.side_total(EntrySide::Credit)?;
        if debits != credits {
            return Err(Error::invalid(format!(
                "journal entry {} is unbalanced: debits {debits} != credits {credits}",
                entry.id
            )));
        }
        self.ids.insert(entry.id.clone());
        self.entries.push(entry);
        Ok(())
    }

    /// All posted entries in posting order.
    pub fn entries(&self) -> &[JournalEntry] {
        &self.entries
    }

    /// Look up one posted entry by id.
    pub fn entry(&self, id: &str) -> Option<&JournalEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// Revenue, costs and net recognised for one strategy from postings only.
    pub fn strategy_totals(&self, centre: ProfitCentre, strategy: &str) -> Result<StrategyTotals> {
        if strategy.trim().is_empty() {
            return Err(Error::invalid("strategy name must not be empty"));
        }
        let mut revenue = Decimal::ZERO;
        let mut costs: BTreeMap<CostCategory, Decimal> = BTreeMap::new();
        for entry in &self.entries {
            for leg in &entry.legs {
                if leg.centre != centre || leg.strategy != strategy {
                    continue;
                }
                match (&leg.account, leg.side) {
                    (Account::Revenue, EntrySide::Credit) => {
                        revenue = revenue
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::Revenue, EntrySide::Debit) => {
                        revenue = revenue
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::CostExpense(category), EntrySide::Debit) => {
                        let current = costs.get(category).copied().unwrap_or(Decimal::ZERO);
                        let next = current
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                        costs.insert(*category, next);
                    }
                    (Account::CostExpense(category), EntrySide::Credit) => {
                        let current = costs.get(category).copied().unwrap_or(Decimal::ZERO);
                        let next = current
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                        costs.insert(*category, next);
                    }
                    _ => {}
                }
            }
        }
        let mut cost_total = Decimal::ZERO;
        let mut non_zero_costs = BTreeMap::new();
        for (category, amount) in costs {
            if !amount.is_zero() {
                cost_total = cost_total
                    .checked_add(amount)
                    .ok_or_else(|| Error::numeric("cost total overflow"))?;
                non_zero_costs.insert(category, amount);
            }
        }
        let net = revenue
            .checked_sub(cost_total)
            .ok_or_else(|| Error::numeric("net P&L overflow"))?;
        Ok(StrategyTotals {
            revenue,
            costs: non_zero_costs,
            cost_total,
            net,
        })
    }

    /// Revenue, costs and net recognised for one profit centre from postings
    /// only, across every strategy of the centre.
    pub fn centre_totals(&self, centre: ProfitCentre) -> Result<StrategyTotals> {
        let mut revenue = Decimal::ZERO;
        let mut costs: BTreeMap<CostCategory, Decimal> = BTreeMap::new();
        for entry in &self.entries {
            for leg in &entry.legs {
                if leg.centre != centre {
                    continue;
                }
                match (&leg.account, leg.side) {
                    (Account::Revenue, EntrySide::Credit) => {
                        revenue = revenue
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::Revenue, EntrySide::Debit) => {
                        revenue = revenue
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::CostExpense(category), EntrySide::Debit) => {
                        let current = costs.get(category).copied().unwrap_or(Decimal::ZERO);
                        let next = current
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                        costs.insert(*category, next);
                    }
                    (Account::CostExpense(category), EntrySide::Credit) => {
                        let current = costs.get(category).copied().unwrap_or(Decimal::ZERO);
                        let next = current
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                        costs.insert(*category, next);
                    }
                    _ => {}
                }
            }
        }
        let mut cost_total = Decimal::ZERO;
        let mut non_zero_costs = BTreeMap::new();
        for (category, amount) in costs {
            if !amount.is_zero() {
                cost_total = cost_total
                    .checked_add(amount)
                    .ok_or_else(|| Error::numeric("cost total overflow"))?;
                non_zero_costs.insert(category, amount);
            }
        }
        let net = revenue
            .checked_sub(cost_total)
            .ok_or_else(|| Error::numeric("net P&L overflow"))?;
        Ok(StrategyTotals {
            revenue,
            costs: non_zero_costs,
            cost_total,
            net,
        })
    }

    /// Total cost posted for one centre under one cost class.
    pub fn cost_for_category(
        &self,
        centre: ProfitCentre,
        category: CostCategory,
    ) -> Result<Decimal> {
        let totals = self.centre_totals(centre)?;
        Ok(totals
            .costs
            .get(&category)
            .copied()
            .unwrap_or(Decimal::ZERO))
    }

    /// Balances for one profit centre from postings only.
    pub fn centre_balances(&self, centre: ProfitCentre) -> Result<CentreBalances> {
        let mut revenue = Decimal::ZERO;
        let mut cash = Decimal::ZERO;
        let mut positions = Decimal::ZERO;
        let mut cost_total = Decimal::ZERO;
        for entry in &self.entries {
            for leg in &entry.legs {
                if leg.centre != centre {
                    continue;
                }
                match (&leg.account, leg.side) {
                    (Account::Revenue, EntrySide::Credit) => {
                        revenue = revenue
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::Revenue, EntrySide::Debit) => {
                        revenue = revenue
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("revenue total overflow"))?;
                    }
                    (Account::Cash, EntrySide::Debit) => {
                        cash = cash
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("cash total overflow"))?;
                    }
                    (Account::Cash, EntrySide::Credit) => {
                        cash = cash
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("cash total overflow"))?;
                    }
                    (Account::Positions, EntrySide::Debit) => {
                        positions = positions
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("positions total overflow"))?;
                    }
                    (Account::Positions, EntrySide::Credit) => {
                        positions = positions
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("positions total overflow"))?;
                    }
                    (Account::CostExpense(_), EntrySide::Debit) => {
                        cost_total = cost_total
                            .checked_add(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                    }
                    (Account::CostExpense(_), EntrySide::Credit) => {
                        cost_total = cost_total
                            .checked_sub(leg.amount)
                            .ok_or_else(|| Error::numeric("cost total overflow"))?;
                    }
                    _ => {}
                }
            }
        }
        let net = revenue
            .checked_sub(cost_total)
            .ok_or_else(|| Error::numeric("net P&L overflow"))?;
        Ok(CentreBalances {
            net,
            cash,
            positions,
            cost_total,
        })
    }

    /// Ledger entry ids that carry revenue or cost postings for one strategy.
    pub fn strategy_posting_ids(&self, centre: ProfitCentre, strategy: &str) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| {
                entry.legs.iter().any(|leg| {
                    leg.centre == centre
                        && leg.strategy == strategy
                        && matches!(leg.account, Account::Revenue | Account::CostExpense(_))
                })
            })
            .map(|entry| entry.id.clone())
            .collect()
    }

    /// Recognise profit strictly from postings with zero attribution residual.
    ///
    /// The claimed total must equal the ledger's net for the strategy, so a
    /// profit figure with no posting behind it is refused. A non-zero
    /// attribution residual is refused before the total is even compared.
    pub fn recognise_profit(
        &self,
        centre: ProfitCentre,
        strategy: &str,
        total: Decimal,
        attribution: &Attribution,
    ) -> Result<RecognisedProfit> {
        attribution.validate(total)?;
        let totals = self.strategy_totals(centre, strategy)?;
        if totals.net != total {
            return Err(Error::guard(format!(
                "reported profit {total} for {} / {strategy} does not match ledger postings of {}; profit with no posting is refused",
                centre.label(),
                totals.net
            )));
        }
        let posting_ids = self.strategy_posting_ids(centre, strategy);
        if !total.is_zero() && posting_ids.is_empty() {
            return Err(Error::guard(format!(
                "reported profit {total} for {} / {strategy} has no ledger posting",
                centre.label()
            )));
        }
        Ok(RecognisedProfit {
            centre,
            strategy: strategy.to_string(),
            total,
            attribution: attribution.clone(),
            posting_ids,
        })
    }

    /// Reconcile a reported net figure against the ledger; a mismatch is
    /// refused.
    pub fn reconcile_reported_profit(
        &self,
        centre: ProfitCentre,
        strategy: &str,
        reported: Decimal,
    ) -> Result<()> {
        let totals = self.strategy_totals(centre, strategy)?;
        if totals.net != reported {
            return Err(Error::guard(format!(
                "reported net {reported} for {} / {strategy} differs from ledger postings {}",
                centre.label(),
                totals.net
            )));
        }
        Ok(())
    }
}
