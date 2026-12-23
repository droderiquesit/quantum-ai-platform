//! Profit centres as independent books.
//!
//! Each of the eight v13.0 profit centres owns its own subledger, expiring
//! capital grant, loss budget, limits and attribution. The failure held out:
//! a centre with no live grant of its own borrowing another centre's grant or
//! loss budget, which would hide which book is the one taking risk.

use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The eight v13.0 profit centres (blueprint §34.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProfitCentre {
    SystematicAlpha,
    MarketMaking,
    ArbitrageBasis,
    TreasuryYield,
    EventMarkets,
    MarketCreation,
    Commerce,
    PaidIntelligence,
}

impl ProfitCentre {
    /// Every profit centre in the order of the blueprint table.
    pub const ALL: [ProfitCentre; 8] = [
        ProfitCentre::SystematicAlpha,
        ProfitCentre::MarketMaking,
        ProfitCentre::ArbitrageBasis,
        ProfitCentre::TreasuryYield,
        ProfitCentre::EventMarkets,
        ProfitCentre::MarketCreation,
        ProfitCentre::Commerce,
        ProfitCentre::PaidIntelligence,
    ];

    /// Stable name used in reports and error messages.
    pub const fn label(self) -> &'static str {
        match self {
            ProfitCentre::SystematicAlpha => "systematic alpha",
            ProfitCentre::MarketMaking => "market making",
            ProfitCentre::ArbitrageBasis => "arbitrage/basis",
            ProfitCentre::TreasuryYield => "treasury yield",
            ProfitCentre::EventMarkets => "event markets",
            ProfitCentre::MarketCreation => "market creation",
            ProfitCentre::Commerce => "commerce",
            ProfitCentre::PaidIntelligence => "paid intelligence",
        }
    }
}

/// Limits that belong to one centre and to no other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreLimits {
    /// Largest gross exposure the centre may carry in paper capital.
    pub max_gross_exposure: Decimal,
    /// Largest single-position exposure the centre may carry.
    pub max_position: Decimal,
    /// Largest paper loss budget for the centre.
    pub max_loss_budget: Decimal,
    /// Largest peak-to-trough drawdown the centre may suffer.
    pub max_drawdown: Decimal,
}

impl CentreLimits {
    /// Refuse non-positive limits: a limit that cannot fire is not a limit.
    pub fn validate(&self) -> Result<()> {
        for (name, value) in [
            ("max_gross_exposure", self.max_gross_exposure),
            ("max_position", self.max_position),
            ("max_loss_budget", self.max_loss_budget),
            ("max_drawdown", self.max_drawdown),
        ] {
            if !value.is_positive() {
                return Err(Error::invalid(format!(
                    "{name} must be positive, found {value}; a non-positive limit cannot constrain risk"
                )));
            }
        }
        Ok(())
    }
}

/// An expiring paper capital grant for one profit centre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalGrant {
    pub centre: ProfitCentre,
    pub capital: Decimal,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub loss_budget: Decimal,
    pub max_drawdown: Decimal,
    pub max_exposure: Decimal,
}

impl CapitalGrant {
    /// Build a grant, refusing values that could never be enforced.
    pub fn new(
        centre: ProfitCentre,
        capital: Decimal,
        issued_at: Timestamp,
        expires_at: Timestamp,
        loss_budget: Decimal,
        max_drawdown: Decimal,
        max_exposure: Decimal,
    ) -> Result<Self> {
        if !capital.is_positive() {
            return Err(Error::invalid(format!(
                "capital grant for {} must be positive, found {capital}",
                centre.label()
            )));
        }
        if expires_at <= issued_at {
            return Err(Error::invalid(format!(
                "capital grant for {} must expire after it is issued ({issued_at} >= {expires_at})",
                centre.label()
            )));
        }
        for (name, value) in [
            ("loss_budget", loss_budget),
            ("max_drawdown", max_drawdown),
            ("max_exposure", max_exposure),
        ] {
            if !value.is_positive() {
                return Err(Error::invalid(format!(
                    "capital grant for {} has a non-positive {name}: {value}",
                    centre.label()
                )));
            }
        }
        Ok(Self {
            centre,
            capital,
            issued_at,
            expires_at,
            loss_budget,
            max_drawdown,
            max_exposure,
        })
    }

    /// A grant is live from issue until, but not including, its expiry.
    pub fn is_live(&self, at: Timestamp) -> bool {
        at >= self.issued_at && at < self.expires_at
    }
}

/// A request to commit paper capital for one strategy of one centre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapitalIntent {
    pub centre: ProfitCentre,
    pub strategy: String,
    pub amount: Decimal,
}

impl CapitalIntent {
    pub fn new(centre: ProfitCentre, strategy: impl Into<String>, amount: Decimal) -> Self {
        Self {
            centre,
            strategy: strategy.into(),
            amount,
        }
    }
}

/// One centre's independent book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreBook {
    pub centre: ProfitCentre,
    pub grant: Option<CapitalGrant>,
    pub limits: Option<CentreLimits>,
    pub loss_budget_remaining: Decimal,
    pub killed: bool,
}

impl CentreBook {
    fn empty(centre: ProfitCentre) -> Self {
        Self {
            centre,
            grant: None,
            limits: None,
            loss_budget_remaining: Decimal::ZERO,
            killed: false,
        }
    }

    /// True only when this centre itself holds a grant live at `at`.
    pub fn has_live_grant(&self, at: Timestamp) -> bool {
        self.grant.as_ref().is_some_and(|grant| grant.is_live(at))
    }
}

/// All eight books, keyed by centre. Every accessor takes the centre and
/// reads only that centre's book, so there is no path by which one centre
/// spends another's grant, limit or loss budget.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CentreBooks {
    books: BTreeMap<ProfitCentre, CentreBook>,
}

impl CentreBooks {
    /// Create one empty independent book for every profit centre.
    pub fn new() -> Self {
        let mut books = BTreeMap::new();
        for centre in ProfitCentre::ALL {
            books.insert(centre, CentreBook::empty(centre));
        }
        Self { books }
    }

    /// Read one centre's book.
    pub fn book(&self, centre: ProfitCentre) -> Result<&CentreBook> {
        self.books.get(&centre).ok_or_else(|| {
            Error::not_found(format!(
                "no book exists for profit centre {}",
                centre.label()
            ))
        })
    }

    /// Read one centre's book for mutation.
    fn book_mut(&mut self, centre: ProfitCentre) -> Result<&mut CentreBook> {
        self.books.get_mut(&centre).ok_or_else(|| {
            Error::not_found(format!(
                "no book exists for profit centre {}",
                centre.label()
            ))
        })
    }

    /// Issue a grant and its limits to exactly one centre. The grant's own
    /// centre field must match, and the grant must be live now: an already
    /// expired grant is refused rather than stored as authority.
    pub fn issue_grant(
        &mut self,
        centre: ProfitCentre,
        grant: CapitalGrant,
        limits: CentreLimits,
        now: Timestamp,
    ) -> Result<()> {
        if grant.centre != centre {
            return Err(Error::invalid(format!(
                "grant for {} cannot be issued to {}; a centre may not borrow another centre's grant",
                grant.centre.label(),
                centre.label()
            )));
        }
        if !grant.is_live(now) {
            return Err(Error::denied(format!(
                "grant for {} is not live at {now}; issue a current expiring grant",
                centre.label()
            )));
        }
        if limits.max_loss_budget < grant.loss_budget {
            return Err(Error::invalid(format!(
                "grant loss budget {} exceeds the centre limit {} for {}",
                grant.loss_budget,
                limits.max_loss_budget,
                centre.label()
            )));
        }
        limits.validate()?;
        let book = self.book_mut(centre)?;
        book.loss_budget_remaining = grant.loss_budget;
        book.grant = Some(grant);
        book.limits = Some(limits);
        Ok(())
    }

    /// Check a capital intent only against that centre's own live grant and
    /// own limits. A centre with no live grant of its own is refused even if
    /// another centre holds one.
    pub fn check_capital_intent(&self, intent: &CapitalIntent, now: Timestamp) -> Result<()> {
        if intent.strategy.trim().is_empty() {
            return Err(Error::invalid("capital intent must name a strategy"));
        }
        if !intent.amount.is_positive() {
            return Err(Error::invalid(format!(
                "capital intent for {} must be positive, found {}",
                intent.strategy, intent.amount
            )));
        }
        let book = self.book(intent.centre)?;
        if book.killed {
            return Err(Error::denied(format!(
                "profit centre {} is stopped; no new capital intent is accepted",
                intent.centre.label()
            )));
        }
        let grant = book.grant.as_ref().ok_or_else(|| {
            Error::denied(format!(
                "profit centre {} has no live expiring grant of its own; a centre may not borrow another's",
                intent.centre.label()
            ))
        })?;
        if !grant.is_live(now) {
            return Err(Error::denied(format!(
                "grant for {} expired at {}; no capital intent is accepted at {now}",
                intent.centre.label(),
                grant.expires_at
            )));
        }
        if grant.centre != intent.centre {
            return Err(Error::denied(format!(
                "grant belongs to {}, not {}; a centre may not borrow another's grant",
                grant.centre.label(),
                intent.centre.label()
            )));
        }
        if intent.amount > grant.capital {
            return Err(Error::denied(format!(
                "capital intent {} exceeds the {} grant capital {}",
                intent.amount,
                intent.centre.label(),
                grant.capital
            )));
        }
        let limits = book.limits.as_ref().ok_or_else(|| {
            Error::denied(format!(
                "profit centre {} has no limits of its own",
                intent.centre.label()
            ))
        })?;
        if intent.amount > limits.max_gross_exposure {
            return Err(Error::denied(format!(
                "capital intent {} exceeds the {} gross exposure limit {}",
                intent.amount,
                intent.centre.label(),
                limits.max_gross_exposure
            )));
        }
        if intent.amount > limits.max_position {
            return Err(Error::denied(format!(
                "capital intent {} exceeds the {} position limit {}",
                intent.amount,
                intent.centre.label(),
                limits.max_position
            )));
        }
        Ok(())
    }

    /// Check an exposure against one centre's own live grant and limits.
    pub fn check_limit(
        &self,
        centre: ProfitCentre,
        exposure: Decimal,
        now: Timestamp,
    ) -> Result<()> {
        if !exposure.is_positive() {
            return Err(Error::invalid(format!(
                "exposure must be positive, found {exposure}"
            )));
        }
        let book = self.book(centre)?;
        let grant = book.grant.as_ref().ok_or_else(|| {
            Error::denied(format!(
                "profit centre {} has no live grant of its own to check a limit against",
                centre.label()
            ))
        })?;
        if !grant.is_live(now) {
            return Err(Error::denied(format!(
                "grant for {} expired at {}; limits cannot be read at {now}",
                centre.label(),
                grant.expires_at
            )));
        }
        let limits = book.limits.as_ref().ok_or_else(|| {
            Error::denied(format!(
                "profit centre {} has no limits of its own",
                centre.label()
            ))
        })?;
        if exposure > limits.max_gross_exposure {
            return Err(Error::denied(format!(
                "exposure {exposure} exceeds the {} gross exposure limit {}",
                centre.label(),
                limits.max_gross_exposure
            )));
        }
        if exposure > limits.max_position {
            return Err(Error::denied(format!(
                "exposure {exposure} exceeds the {} position limit {}",
                centre.label(),
                limits.max_position
            )));
        }
        Ok(())
    }

    /// Consume loss budget from exactly one centre's book.
    ///
    /// Refuses a loss above the remaining budget and leaves the remaining
    /// budget unchanged; no code path transfers budget between centres.
    pub fn consume_loss_budget(&mut self, centre: ProfitCentre, loss: Decimal) -> Result<Decimal> {
        if !loss.is_positive() {
            return Err(Error::invalid(format!(
                "loss to consume must be positive, found {loss}"
            )));
        }
        let book = self.book_mut(centre)?;
        if loss > book.loss_budget_remaining {
            return Err(Error::guard(format!(
                "loss {loss} exceeds the remaining {} loss budget {}; a centre may not borrow another's",
                centre.label(),
                book.loss_budget_remaining
            )));
        }
        let remaining = book
            .loss_budget_remaining
            .checked_sub(loss)
            .ok_or_else(|| Error::numeric("loss budget subtraction overflow"))?;
        book.loss_budget_remaining = remaining;
        Ok(remaining)
    }

    /// Remaining loss budget of one centre.
    pub fn remaining_loss_budget(&self, centre: ProfitCentre) -> Result<Decimal> {
        Ok(self.book(centre)?.loss_budget_remaining)
    }
}

impl Default for CentreBooks {
    fn default() -> Self {
        Self::new()
    }
}
