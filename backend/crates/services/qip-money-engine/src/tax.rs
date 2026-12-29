//! Jurisdictional tax and duty treatment (blueprint §42.6).
//!
//! Tax lots, withholding, stamp duty and VAT are recorded per jurisdiction on
//! each simulated fill or invoice from a recorded rule. The failure held out:
//! a missing rule silently treated as a zero tax rate, which makes net profit
//! wrong in the jurisdiction that omitted it.

use crate::cost::CostCategory;
use crate::ledger::{Account, EntrySide, JournalEntry, Ledger, Leg};
use crate::profit_centre::ProfitCentre;
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Kind of transaction tax or duty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TaxKind {
    TransactionTax,
    Withholding,
    StampDuty,
    Vat,
    Other,
}

impl TaxKind {
    /// Stable label used in reports and error messages.
    pub const fn label(self) -> &'static str {
        match self {
            TaxKind::TransactionTax => "transaction tax",
            TaxKind::Withholding => "withholding",
            TaxKind::StampDuty => "stamp duty",
            TaxKind::Vat => "VAT",
            TaxKind::Other => "other tax or duty",
        }
    }
}

/// What the rate applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxBase {
    Notional,
    Proceeds,
    Income,
}

/// A recorded tax rule for one jurisdiction and tax kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxRule {
    pub jurisdiction: String,
    pub kind: TaxKind,
    /// Rate as a fraction between 0 and 1.
    pub rate: Decimal,
    pub applies_to: TaxBase,
}

impl TaxRule {
    /// Build and validate a rule.
    pub fn new(
        jurisdiction: impl Into<String>,
        kind: TaxKind,
        rate: Decimal,
        applies_to: TaxBase,
    ) -> Result<Self> {
        let rule = Self {
            jurisdiction: jurisdiction.into(),
            kind,
            rate,
            applies_to,
        };
        rule.validate()?;
        Ok(rule)
    }

    /// Refuse an unnamed jurisdiction or a rate outside the 0 to 1 range.
    pub fn validate(&self) -> Result<()> {
        if self.jurisdiction.trim().is_empty() {
            return Err(Error::invalid("tax rule must name a jurisdiction"));
        }
        if self.rate.is_negative() || self.rate > Decimal::ONE {
            return Err(Error::invalid(format!(
                "tax rate for {} {} must be between 0 and 1, found {}",
                self.jurisdiction,
                self.kind.label(),
                self.rate
            )));
        }
        Ok(())
    }
}

/// A simulated fill or invoice that carries a tax consequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxableEvent {
    pub event_id: String,
    pub centre: ProfitCentre,
    pub strategy: String,
    pub jurisdiction: String,
    pub kind: TaxKind,
    /// Base amount: notional, proceeds or income according to the rule.
    pub amount: Decimal,
    pub at: Timestamp,
}

/// A tax amount posted to the tax subledger and to the general ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxPosting {
    pub event_id: String,
    pub centre: ProfitCentre,
    pub strategy: String,
    pub jurisdiction: String,
    pub kind: TaxKind,
    pub base_amount: Decimal,
    pub tax: Decimal,
    pub ledger_entry_id: String,
}

/// Tax report for one centre, summed from tax postings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxReport {
    pub centre: ProfitCentre,
    pub by_jurisdiction: BTreeMap<(String, TaxKind), Decimal>,
    pub total: Decimal,
}

/// The tax subledger and its recorded rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxBook {
    rules: BTreeMap<(String, TaxKind), TaxRule>,
    postings: Vec<TaxPosting>,
    next_id: u64,
}

impl TaxBook {
    /// An empty tax book with no rules: every taxable event is refused until
    /// a rule is recorded.
    pub fn new() -> Self {
        Self::default()
    }

    /// Record (or replace) a jurisdiction's rule for one tax kind.
    pub fn register_rule(&mut self, rule: TaxRule) -> Result<()> {
        rule.validate()?;
        self.rules
            .insert((rule.jurisdiction.clone(), rule.kind), rule);
        Ok(())
    }

    /// Number of tax postings recorded.
    pub fn posting_count(&self) -> usize {
        self.postings.len()
    }

    /// All tax postings in application order.
    pub fn postings(&self) -> &[TaxPosting] {
        &self.postings
    }

    /// Apply the recorded rule to a simulated fill or invoice and post the tax
    /// to both the tax subledger and the general ledger.
    ///
    /// Refuses a missing rule, an unnamed event or strategy, a non-positive
    /// base, and a rule that computes zero tax: a missing or zero treatment is
    /// never assumed.
    pub fn apply_simulated_fill(
        &mut self,
        event: &TaxableEvent,
        ledger: &mut Ledger,
    ) -> Result<TaxPosting> {
        if event.event_id.trim().is_empty() {
            return Err(Error::invalid("taxable event must have an id"));
        }
        if event.strategy.trim().is_empty() {
            return Err(Error::invalid("taxable event must name a strategy"));
        }
        if event.jurisdiction.trim().is_empty() {
            return Err(Error::invalid("taxable event must name a jurisdiction"));
        }
        if !event.amount.is_positive() {
            return Err(Error::invalid(format!(
                "taxable base for {} must be positive, found {}",
                event.event_id, event.amount
            )));
        }
        let key = (event.jurisdiction.clone(), event.kind);
        let rule = self.rules.get(&key).cloned().ok_or_else(|| {
            Error::denied(format!(
                "no recorded tax rule for {} {}; the treatment is refused rather than assumed to be zero",
                event.jurisdiction,
                event.kind.label()
            ))
        })?;
        let raw_tax = event
            .amount
            .checked_mul(rule.rate)
            .ok_or_else(|| Error::numeric("tax calculation overflow"))?;
        let tax = raw_tax.round_dp(2);
        if !tax.is_positive() {
            return Err(Error::invalid(format!(
                "computed {} for {} is {tax}; a zero tax treatment is refused, not assumed",
                event.kind.label(),
                event.event_id
            )));
        }
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| Error::numeric("tax entry id overflow"))?;
        let entry_id = format!("tax-entry-{}", self.next_id);
        let legs = vec![
            Leg {
                account: Account::CostExpense(CostCategory::Tax),
                side: EntrySide::Debit,
                amount: tax,
                centre: event.centre,
                strategy: event.strategy.clone(),
            },
            Leg {
                account: Account::TaxPayable,
                side: EntrySide::Credit,
                amount: tax,
                centre: event.centre,
                strategy: event.strategy.clone(),
            },
        ];
        ledger.post(JournalEntry {
            id: entry_id.clone(),
            when: event.at,
            narration: format!(
                "{} on {} in {} (base {})",
                event.kind.label(),
                event.event_id,
                event.jurisdiction,
                event.amount
            ),
            legs,
        })?;
        let posting = TaxPosting {
            event_id: event.event_id.clone(),
            centre: event.centre,
            strategy: event.strategy.clone(),
            jurisdiction: event.jurisdiction.clone(),
            kind: event.kind,
            base_amount: event.amount,
            tax,
            ledger_entry_id: entry_id,
        };
        self.postings.push(posting.clone());
        Ok(posting)
    }

    /// Tax report for one centre, summed from its tax postings.
    pub fn tax_report(&self, centre: ProfitCentre) -> Result<TaxReport> {
        let mut by_jurisdiction: BTreeMap<(String, TaxKind), Decimal> = BTreeMap::new();
        let mut total = Decimal::ZERO;
        for posting in self
            .postings
            .iter()
            .filter(|posting| posting.centre == centre)
        {
            let key = (posting.jurisdiction.clone(), posting.kind);
            let current = by_jurisdiction.get(&key).copied().unwrap_or(Decimal::ZERO);
            let next = current
                .checked_add(posting.tax)
                .ok_or_else(|| Error::numeric("tax report overflow"))?;
            by_jurisdiction.insert(key, next);
            total = total
                .checked_add(posting.tax)
                .ok_or_else(|| Error::numeric("tax report overflow"))?;
        }
        Ok(TaxReport {
            centre,
            by_jurisdiction,
            total,
        })
    }

    /// Reconcile the centre's tax report to the ledger's tax expense postings.
    /// A difference is refused.
    pub fn reconcile_tax_to_ledger(
        &self,
        centre: ProfitCentre,
        ledger: &Ledger,
    ) -> Result<TaxReport> {
        let report = self.tax_report(centre)?;
        let ledger_tax = ledger.cost_for_category(centre, CostCategory::Tax)?;
        if report.total != ledger_tax {
            return Err(Error::guard(format!(
                "tax report total {} for {} differs from ledger tax postings {}",
                report.total,
                centre.label(),
                ledger_tax
            )));
        }
        Ok(report)
    }
}
