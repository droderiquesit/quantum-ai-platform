//! The eight v13.0 profit centres and the UTC trading day.
//!
//! A day is the UTC calendar day. Every date is constructed and validated
//! here so a malformed calendar date cannot silently normalise into a
//! different day and split one day's ledger across two keys.

use qip_core::error::{Error, Result};
use qip_core::{Duration, Timestamp};
use serde::{Deserialize, Serialize};

/// The eight independent v13.0 profit centres (blueprint §34.2).
///
/// The order is fixed and deterministic so maps keyed by centre render in
/// the same order on every replay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
    /// Every profit centre in the fixed order used for all reports.
    pub const ALL: [Self; 8] = [
        Self::SystematicAlpha,
        Self::MarketMaking,
        Self::ArbitrageBasis,
        Self::TreasuryYield,
        Self::EventMarkets,
        Self::MarketCreation,
        Self::Commerce,
        Self::PaidIntelligence,
    ];

    /// Stable lowercase label used in reports, errors and evidence.
    pub const fn label(self) -> &'static str {
        match self {
            Self::SystematicAlpha => "systematic_alpha",
            Self::MarketMaking => "market_making",
            Self::ArbitrageBasis => "arbitrage_basis",
            Self::TreasuryYield => "treasury_yield",
            Self::EventMarkets => "event_markets",
            Self::MarketCreation => "market_creation",
            Self::Commerce => "commerce",
            Self::PaidIntelligence => "paid_intelligence",
        }
    }
}

/// A UTC calendar day at midnight.
///
/// Stored as the start instant of the day. Construction refuses an invalid
/// civil date and a date outside the representable timestamp range rather
/// than wrapping around, because a wrapped day would file losses under a
/// different day and defeat the daily loss budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TradingDay(Timestamp);

impl TradingDay {
    /// Midnight UTC of the named civil date.
    pub fn from_civil(year: i32, month: u32, day: u32) -> Result<Self> {
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(Error::invalid(format!(
                "{year:04}-{month:02}-{day:02} is not a civil date; refusing to normalise it"
            )));
        }
        let start = Timestamp::from_civil_checked(year, month, day).ok_or_else(|| {
            Error::invalid(format!(
                "{year:04}-{month:02}-{day:02} is outside the representable UTC range"
            ))
        })?;
        if start.civil_date() != (year, month, day) {
            return Err(Error::invalid(format!(
                "{year:04}-{month:02}-{day:02} is not a real calendar date; refusing to normalise it"
            )));
        }
        Ok(Self(start))
    }

    /// The UTC day containing an instant.
    pub fn containing(instant: Timestamp) -> Self {
        Self(instant.start_of_day())
    }

    /// The first instant of the day.
    pub const fn start(self) -> Timestamp {
        self.0
    }

    /// The first instant of the next day (exclusive end of this day).
    pub fn end(self) -> Timestamp {
        self.0.saturating_add(Duration::from_days(1))
    }

    /// `YYYY-MM-DD` for reports.
    pub fn to_date_string(self) -> String {
        self.0.to_date_string()
    }

    /// Shift by a whole number of days, refusing overflow.
    pub fn offset(self, days: i64) -> Result<Self> {
        let delta = Duration::from_days_checked(days)
            .ok_or_else(|| Error::invalid("day offset exceeds the supported range"))?;
        let shifted = self
            .0
            .as_nanos()
            .checked_add(delta.as_nanos())
            .ok_or_else(|| Error::invalid("day offset exceeds the supported range"))?;
        Ok(Self(Timestamp::from_nanos(shifted)))
    }

    /// The following UTC day.
    pub fn next(self) -> Result<Self> {
        self.offset(1)
    }

    /// The preceding UTC day.
    pub fn previous(self) -> Result<Self> {
        self.offset(-1)
    }

    /// True when the instant lies inside `[start, end)`.
    pub fn contains(self, instant: Timestamp) -> bool {
        instant >= self.start() && instant < self.end()
    }
}
