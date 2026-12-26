//! The paper Money Engine: books, subledgers and double-entry postings.
//!
//! The engine owns one independent book per profit centre, one general ledger
//! and one subledger of cost postings per strategy. Every charge posts to the
//! consuming strategy at consumption. The failure held out: a strategy report
//! that omits a cost line or claims a net figure with no ledger posting.

use crate::cost::{
    Consumption, CostCategory, CostEstimates, CostMeasurement, CostPosting, resolve_measurement,
};
use crate::ledger::{Account, Attribution, EntrySide, JournalEntry, Ledger, Leg, RecognisedProfit};
use crate::profit_centre::{CapitalGrant, CapitalIntent, CentreBooks, CentreLimits, ProfitCentre};
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Identifies one strategy inside one profit centre.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StrategyKey {
    pub centre: ProfitCentre,
    pub strategy: String,
}

impl StrategyKey {
    pub fn new(centre: ProfitCentre, strategy: impl Into<String>) -> Self {
        Self {
            centre,
            strategy: strategy.into(),
        }
    }
}

/// One strategy's net-profit report after every charged cost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyReport {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub revenue: Decimal,
    pub costs: BTreeMap<CostCategory, Decimal>,
    pub estimated_categories: BTreeSet<CostCategory>,
    pub total_costs: Decimal,
    /// Gross trading P&L before costs; never a result on its own.
    pub gross_pnl: Decimal,
    pub net_pnl: Decimal,
}

/// One profit centre's net-profit report across all its strategies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetProfitReport {
    pub centre: ProfitCentre,
    pub revenue: Decimal,
    pub costs: BTreeMap<CostCategory, Decimal>,
    pub total_costs: Decimal,
    pub gross_pnl: Decimal,
    pub net_pnl: Decimal,
    pub strategies: usize,
}

/// The paper Money Engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoneyEngine {
    books: CentreBooks,
    ledger: Ledger,
    estimates: CostEstimates,
    cost_postings: BTreeMap<StrategyKey, Vec<CostPosting>>,
    next_entry: u64,
}

impl MoneyEngine {
    /// A fresh engine with eight independent books, an empty ledger and the
    /// conservative default cost estimates.
    pub fn new() -> Self {
        Self {
            books: CentreBooks::new(),
            ledger: Ledger::new(),
            estimates: CostEstimates::conservative_default(),
            cost_postings: BTreeMap::new(),
            next_entry: 0,
        }
    }

    /// The eight profit-centre books.
    pub fn books(&self) -> &CentreBooks {
        &self.books
    }

    /// Mutable access to the books for grant issuance and loss budgets.
    pub fn books_mut(&mut self) -> &mut CentreBooks {
        &mut self.books
    }

    /// The general ledger.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// Mutable access to the ledger, for tax and close postings.
    pub fn ledger_mut(&mut self) -> &mut Ledger {
        &mut self.ledger
    }

    /// Replace the conservative cost estimates used for unmeasured costs.
    pub fn with_estimates(mut self, estimates: CostEstimates) -> Result<Self> {
        estimates.validate()?;
        self.estimates = estimates;
        Ok(self)
    }

    /// Issue a live expiring grant and limits to one centre.
    pub fn issue_grant(
        &mut self,
        centre: ProfitCentre,
        grant: CapitalGrant,
        limits: CentreLimits,
        now: Timestamp,
    ) -> Result<()> {
        self.books.issue_grant(centre, grant, limits, now)
    }

    /// Check a capital intent against the centre's own live grant and limits.
    pub fn check_capital_intent(&self, intent: &CapitalIntent, now: Timestamp) -> Result<()> {
        self.books.check_capital_intent(intent, now)
    }

    /// Post recognised revenue for one strategy (debit Cash, credit Revenue).
    pub fn book_revenue(
        &mut self,
        centre: ProfitCentre,
        strategy: &str,
        amount: Decimal,
        at: Timestamp,
    ) -> Result<String> {
        if strategy.trim().is_empty() {
            return Err(Error::invalid("revenue must be attributed to a strategy"));
        }
        if !amount.is_positive() {
            return Err(Error::invalid(format!(
                "revenue for {strategy} must be positive, found {amount}"
            )));
        }
        let id = self.next_entry_id("revenue");
        let legs = vec![
            Leg {
                account: Account::Cash,
                side: EntrySide::Debit,
                amount,
                centre,
                strategy: strategy.to_string(),
            },
            Leg {
                account: Account::Revenue,
                side: EntrySide::Credit,
                amount,
                centre,
                strategy: strategy.to_string(),
            },
        ];
        self.ledger.post(JournalEntry {
            id: id.clone(),
            when: at,
            narration: format!("revenue recognised for {strategy}"),
            legs,
        })?;
        Ok(id)
    }

    /// Charge one consumption event to the consuming strategy's subledger and
    /// post the matching double-entry cost entry.
    ///
    /// An unmeasured cost is replaced by the conservative estimate for its
    /// class and marked estimated; it is never zero. A measured cost that is
    /// zero or negative is refused.
    pub fn charge_cost(
        &mut self,
        centre: ProfitCentre,
        strategy: &str,
        consumption: Consumption,
        measurement: CostMeasurement,
        at: Timestamp,
    ) -> Result<CostPosting> {
        if strategy.trim().is_empty() {
            return Err(Error::invalid("cost must be attributed to a strategy"));
        }
        let category = consumption.category();
        let (amount, estimated, reason) =
            resolve_measurement(&self.estimates, category, &measurement)?;
        let entry_id = self.next_entry_id("cost");
        let legs = vec![
            Leg {
                account: Account::CostExpense(category),
                side: EntrySide::Debit,
                amount,
                centre,
                strategy: strategy.to_string(),
            },
            Leg {
                account: Account::Cash,
                side: EntrySide::Credit,
                amount,
                centre,
                strategy: strategy.to_string(),
            },
        ];
        self.ledger.post(JournalEntry {
            id: entry_id.clone(),
            when: at,
            narration: format!("{} cost charged for {strategy}", category.label()),
            legs,
        })?;
        let posting = CostPosting {
            entry_id,
            centre,
            strategy: strategy.to_string(),
            category,
            amount,
            estimated,
            unmeasured_reason: reason,
            at,
        };
        self.cost_postings
            .entry(StrategyKey::new(centre, strategy))
            .or_default()
            .push(posting.clone());
        Ok(posting)
    }

    /// All cost postings recorded for one strategy.
    pub fn cost_postings(&self, centre: ProfitCentre, strategy: &str) -> &[CostPosting] {
        self.cost_postings
            .get(&StrategyKey::new(centre, strategy))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// One strategy's report computed from ledger postings.
    pub fn strategy_report(&self, centre: ProfitCentre, strategy: &str) -> Result<StrategyReport> {
        let totals = self.ledger.strategy_totals(centre, strategy)?;
        let key = StrategyKey::new(centre, strategy);
        let estimated_categories: BTreeSet<CostCategory> = self
            .cost_postings
            .get(&key)
            .into_iter()
            .flatten()
            .filter(|posting| posting.estimated)
            .map(|posting| posting.category)
            .collect();
        Ok(StrategyReport {
            centre,
            strategy: strategy.to_string(),
            revenue: totals.revenue,
            costs: totals.costs,
            estimated_categories,
            total_costs: totals.cost_total,
            gross_pnl: totals.revenue,
            net_pnl: totals.net,
        })
    }

    /// One profit centre's report after every cost, computed from postings.
    pub fn centre_report(&self, centre: ProfitCentre) -> Result<NetProfitReport> {
        let totals = self.ledger.centre_totals(centre)?;
        let strategies: BTreeSet<&str> = self
            .ledger
            .entries()
            .iter()
            .flat_map(|entry| entry.legs.iter())
            .filter(|leg| leg.centre == centre)
            .map(|leg| leg.strategy.as_str())
            .collect();
        let all_strategies: BTreeSet<String> = strategies.into_iter().map(str::to_string).collect();
        Ok(NetProfitReport {
            centre,
            revenue: totals.revenue,
            costs: totals.costs,
            total_costs: totals.cost_total,
            gross_pnl: totals.revenue,
            net_pnl: totals.net,
            strategies: all_strategies.len(),
        })
    }

    /// Reconcile a claimed strategy report against the ledger and the recorded
    /// cost postings. Any cost line with no matching posting, any removed
    /// posting, or any difference in revenue or net fails the reconciliation.
    pub fn verify_cost_accounting(
        &self,
        centre: ProfitCentre,
        strategy: &str,
        claimed: &StrategyReport,
    ) -> Result<()> {
        if claimed.centre != centre || claimed.strategy != strategy {
            return Err(Error::invalid(format!(
                "claimed report is for {} / {}, not {} / {strategy}",
                claimed.centre.label(),
                claimed.strategy,
                centre.label()
            )));
        }
        let actual = self.strategy_report(centre, strategy)?;
        if claimed.revenue != actual.revenue
            || claimed.costs != actual.costs
            || claimed.total_costs != actual.total_costs
            || claimed.gross_pnl != actual.gross_pnl
            || claimed.net_pnl != actual.net_pnl
        {
            return Err(Error::guard(format!(
                "claimed report for {} / {strategy} does not reconcile to ledger postings (claimed net {}, ledger net {})",
                centre.label(),
                claimed.net_pnl,
                actual.net_pnl
            )));
        }
        let key = StrategyKey::new(centre, strategy);
        for posting in self.cost_postings.get(&key).into_iter().flatten() {
            let entry = self.ledger.entry(&posting.entry_id).ok_or_else(|| {
                Error::guard(format!(
                    "cost posting {} for {} has no ledger entry",
                    posting.entry_id, strategy
                ))
            })?;
            let carried = entry.legs.iter().any(|leg| {
                leg.centre == centre
                    && leg.strategy == strategy
                    && leg.side == EntrySide::Debit
                    && leg.account == Account::CostExpense(posting.category)
                    && leg.amount == posting.amount
            });
            if !carried {
                return Err(Error::guard(format!(
                    "cost posting {} for {} is not carried by its ledger entry",
                    posting.entry_id, strategy
                )));
            }
        }
        Ok(())
    }

    /// Recognise profit only from postings with zero attribution residual.
    pub fn recognise_profit(
        &self,
        centre: ProfitCentre,
        strategy: &str,
        total: Decimal,
        attribution: &Attribution,
    ) -> Result<RecognisedProfit> {
        self.ledger
            .recognise_profit(centre, strategy, total, attribution)
    }

    /// Reconcile a reported net figure against the ledger.
    pub fn reconcile_reported_profit(
        &self,
        centre: ProfitCentre,
        strategy: &str,
        reported: Decimal,
    ) -> Result<()> {
        self.ledger
            .reconcile_reported_profit(centre, strategy, reported)
    }

    fn next_entry_id(&mut self, prefix: &str) -> String {
        self.next_entry = self.next_entry.wrapping_add(1);
        format!("{prefix}-{}", self.next_entry)
    }
}

impl Default for MoneyEngine {
    fn default() -> Self {
        Self::new()
    }
}
