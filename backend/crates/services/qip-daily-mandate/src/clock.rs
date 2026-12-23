//! The daily clock: pre-open, in-session and the daily close.
//!
//! Each UTC day runs three recorded phases. Pre-open loads the recorded
//! exchange and venue calendar (funding, expiries, dividends, earnings,
//! auctions, rebalances, event resolutions and statistical releases),
//! refreshes world state and sets every centre's daily paper grant and loss
//! budget. In-session runs decisions under the Risk Gate. The daily close at
//! the recorded cut-off writes the ledger-reconciled profit report. A day
//! missing any phase fails the audit, and in-session cannot begin before
//! pre-open has loaded the calendar.

use crate::centre::{ProfitCentre, TradingDay};
use crate::ledger::{DailyReport, Ledger, ReportBook, ReportReceipt};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The eight scheduled-event classes the pre-open calendar must load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CalendarItemKind {
    Funding,
    Expiries,
    Dividends,
    Earnings,
    Auctions,
    Rebalances,
    EventResolutions,
    StatisticalReleases,
}

impl CalendarItemKind {
    pub const ALL: [Self; 8] = [
        Self::Funding,
        Self::Expiries,
        Self::Dividends,
        Self::Earnings,
        Self::Auctions,
        Self::Rebalances,
        Self::EventResolutions,
        Self::StatisticalReleases,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Funding => "funding",
            Self::Expiries => "expiries",
            Self::Dividends => "dividends",
            Self::Earnings => "earnings",
            Self::Auctions => "auctions",
            Self::Rebalances => "rebalances",
            Self::EventResolutions => "event resolutions",
            Self::StatisticalReleases => "statistical releases",
        }
    }
}

/// One scheduled event on the daily calendar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarItem {
    pub kind: CalendarItemKind,
    pub at: Timestamp,
    pub description: String,
}

/// The recorded exchange and venue calendar for one day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketCalendar {
    pub exchange: String,
    pub venue: String,
    pub cut_off: Timestamp,
    pub items: Vec<CalendarItem>,
}

impl MarketCalendar {
    /// Build a recorded calendar for a UTC day. Every listed item class must
    /// be present, every item must fall on the day and at or before the
    /// recorded cut-off, and the cut-off must fall on the day.
    pub fn new(
        exchange: &str,
        venue: &str,
        day: TradingDay,
        cut_off: Timestamp,
        items: Vec<CalendarItem>,
    ) -> Result<Self> {
        let exchange = exchange.trim();
        let venue = venue.trim();
        if exchange.is_empty() || venue.is_empty() {
            return Err(Error::invalid(
                "a market calendar must name its exchange and venue",
            ));
        }
        if !day.contains(cut_off) {
            return Err(Error::invalid(format!(
                "cut-off {cut_off} is outside the UTC day {}; the close must be on a recorded clock",
                day.to_date_string()
            )));
        }
        let mut kinds = BTreeSet::new();
        for item in &items {
            if item.description.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "calendar item {} carries no description",
                    item.kind.label()
                )));
            }
            if !day.contains(item.at) {
                return Err(Error::invalid(format!(
                    "calendar item {} at {:?} is outside the UTC day {}",
                    item.kind.label(),
                    item.at,
                    day.to_date_string()
                )));
            }
            if item.at > cut_off {
                return Err(Error::invalid(format!(
                    "calendar item {} at {:?} falls after the recorded cut-off {:?}",
                    item.kind.label(),
                    item.at,
                    cut_off
                )));
            }
            kinds.insert(item.kind);
        }
        for kind in CalendarItemKind::ALL {
            if !kinds.contains(&kind) {
                return Err(Error::invalid(format!(
                    "the calendar for {} omits {}; every listed event class must be loaded \
                     before decisions",
                    day.to_date_string(),
                    kind.label()
                )));
            }
        }
        Ok(Self {
            exchange: exchange.to_string(),
            venue: venue.to_string(),
            cut_off,
            items,
        })
    }
}

/// Pre-open record: the calendar, refreshed world state, paper grants and
/// loss budgets are all recorded before in-session decisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreOpenRecord {
    pub day: TradingDay,
    pub calendar: MarketCalendar,
    pub world_state_refreshed: bool,
    pub paper_grants: BTreeMap<ProfitCentre, Decimal>,
    pub loss_budgets: BTreeMap<ProfitCentre, Decimal>,
}

/// In-session record: pre-open exists and decisions ran under the Risk Gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InSessionRecord {
    pub day: TradingDay,
    pub risk_gate_enforced: bool,
    pub decisions: usize,
}

/// Daily close record: the cut-off and the posted, reconciled report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseRecord {
    pub day: TradingDay,
    pub cut_off: Timestamp,
    pub receipt: ReportReceipt,
}

/// The daily open, in-session and close loop.
#[derive(Debug, Clone, Default)]
pub struct DailyClock {
    pre_opens: BTreeMap<TradingDay, PreOpenRecord>,
    in_sessions: BTreeMap<TradingDay, InSessionRecord>,
    closes: BTreeMap<TradingDay, CloseRecord>,
    reports: ReportBook,
}

impl DailyClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record the pre-open phase. Refuses a missing calendar class, a
    /// calendar for another day, an unrefreshed world state, or a missing or
    /// non-positive paper grant or loss budget for any centre.
    pub fn pre_open(
        &mut self,
        day: TradingDay,
        calendar: MarketCalendar,
        world_state_refreshed: bool,
        paper_grants: BTreeMap<ProfitCentre, Decimal>,
        loss_budgets: BTreeMap<ProfitCentre, Decimal>,
    ) -> Result<&PreOpenRecord> {
        if self.pre_opens.contains_key(&day) {
            return Err(Error::invalid(format!(
                "pre-open for {} is already recorded",
                day.to_date_string()
            )));
        }
        if !world_state_refreshed {
            return Err(Error::denied(format!(
                "pre-open for {} refused: world state has not been refreshed; decisions on a \
                 stale world state are refused",
                day.to_date_string()
            )));
        }
        if !day.contains(calendar.cut_off) {
            return Err(Error::invalid(format!(
                "pre-open for {} refused: cut-off {} is outside the day",
                day.to_date_string(),
                calendar.cut_off
            )));
        }
        let mut kinds = BTreeSet::new();
        for item in &calendar.items {
            if !day.contains(item.at) || item.at > calendar.cut_off {
                return Err(Error::invalid(format!(
                    "pre-open for {} refused: calendar item {} at {} is outside the day or after \
                     the cut-off",
                    day.to_date_string(),
                    item.kind.label(),
                    item.at
                )));
            }
            kinds.insert(item.kind);
        }
        for kind in CalendarItemKind::ALL {
            if !kinds.contains(&kind) {
                return Err(Error::invalid(format!(
                    "pre-open for {} refused: the calendar omits {}; every listed calendar item \
                     is loaded before decisions",
                    day.to_date_string(),
                    kind.label()
                )));
            }
        }
        validate_positive_centres("daily paper grant", &paper_grants, day)?;
        validate_positive_centres("daily loss budget", &loss_budgets, day)?;
        self.pre_opens.insert(
            day,
            PreOpenRecord {
                day,
                calendar,
                world_state_refreshed,
                paper_grants,
                loss_budgets,
            },
        );
        self.pre_opens
            .get(&day)
            .ok_or_else(|| Error::not_found("pre-open record disappeared after insert"))
    }

    /// Record the in-session phase. Refuses a day with no pre-open record and
    /// a session that did not run under the Risk Gate.
    pub fn in_session(
        &mut self,
        day: TradingDay,
        risk_gate_enforced: bool,
        decisions: usize,
    ) -> Result<&InSessionRecord> {
        if !self.pre_opens.contains_key(&day) {
            return Err(Error::invalid(format!(
                "in-session for {} refused: no pre-open record; the calendar, world state and \
                 daily grants must be loaded before any decision",
                day.to_date_string()
            )));
        }
        if self.in_sessions.contains_key(&day) {
            return Err(Error::invalid(format!(
                "in-session for {} is already recorded",
                day.to_date_string()
            )));
        }
        if !risk_gate_enforced {
            return Err(Error::denied(format!(
                "in-session for {} refused: every decision must run under the deterministic \
                 Risk Gate",
                day.to_date_string()
            )));
        }
        self.in_sessions.insert(
            day,
            InSessionRecord {
                day,
                risk_gate_enforced,
                decisions,
            },
        );
        self.in_sessions
            .get(&day)
            .ok_or_else(|| Error::not_found("in-session record disappeared after insert"))
    }

    /// Close the day at the recorded cut-off: compute the daily report from
    /// the ledger, verify it against the ledger and post it. Refuses a day
    /// without a pre-open record, an in-session record, or with a report
    /// break.
    pub fn close(&mut self, day: TradingDay, ledger: &Ledger) -> Result<&CloseRecord> {
        let Some(pre_open) = self.pre_opens.get(&day) else {
            return Err(Error::invalid(format!(
                "daily close for {} refused: no pre-open record",
                day.to_date_string()
            )));
        };
        let cut_off = pre_open.calendar.cut_off;
        if !self.in_sessions.contains_key(&day) {
            return Err(Error::invalid(format!(
                "daily close for {} refused: no in-session record",
                day.to_date_string()
            )));
        }
        if self.closes.contains_key(&day) {
            return Err(Error::invalid(format!(
                "daily close for {} is already recorded",
                day.to_date_string()
            )));
        }
        let report = DailyReport::compute(ledger, day)?;
        let receipt = self.reports.verify_and_post(&report, ledger)?;
        self.closes.insert(
            day,
            CloseRecord {
                day,
                cut_off,
                receipt,
            },
        );
        self.closes
            .get(&day)
            .ok_or_else(|| Error::not_found("close record disappeared after insert"))
    }

    /// Audit a day: it must have a pre-open record, an in-session record and
    /// a close report.
    pub fn audit_day(&self, day: TradingDay) -> Result<()> {
        if !self.pre_opens.contains_key(&day) {
            return Err(Error::invalid(format!(
                "day {} has no pre-open record",
                day.to_date_string()
            )));
        }
        if !self.in_sessions.contains_key(&day) {
            return Err(Error::invalid(format!(
                "day {} has no in-session record",
                day.to_date_string()
            )));
        }
        if !self.closes.contains_key(&day) {
            return Err(Error::invalid(format!(
                "day {} has no daily close report",
                day.to_date_string()
            )));
        }
        Ok(())
    }

    /// True when all three phases and the close report exist for the day.
    pub fn day_is_complete(&self, day: TradingDay) -> bool {
        self.audit_day(day).is_ok()
    }

    pub fn pre_open_record(&self, day: TradingDay) -> Option<&PreOpenRecord> {
        self.pre_opens.get(&day)
    }

    pub fn in_session_record(&self, day: TradingDay) -> Option<&InSessionRecord> {
        self.in_sessions.get(&day)
    }

    pub fn close_record(&self, day: TradingDay) -> Option<&CloseRecord> {
        self.closes.get(&day)
    }

    pub fn reports(&self) -> &ReportBook {
        &self.reports
    }
}

fn validate_positive_centres(
    label: &str,
    values: &BTreeMap<ProfitCentre, Decimal>,
    day: TradingDay,
) -> Result<()> {
    for centre in ProfitCentre::ALL {
        let Some(value) = values.get(&centre) else {
            return Err(Error::invalid(format!(
                "pre-open for {} refused: the {label} for {} is missing",
                day.to_date_string(),
                centre.label()
            )));
        };
        if !value.is_positive() {
            return Err(Error::invalid(format!(
                "pre-open for {} refused: the {label} for {} is {value}; it must be positive",
                day.to_date_string(),
                centre.label()
            )));
        }
    }
    Ok(())
}
