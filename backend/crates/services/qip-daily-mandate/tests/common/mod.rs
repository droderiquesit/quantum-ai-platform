//! Shared fixtures for the qip-daily-mandate integration tests.
#![allow(dead_code)]

use qip_core::{Decimal, Duration};
use qip_daily_mandate::centre::{ProfitCentre, TradingDay};
use qip_daily_mandate::clock::{CalendarItem, CalendarItemKind, MarketCalendar};
use qip_daily_mandate::hunt::CalendarInspection;
use std::collections::BTreeMap;

/// Parse a fixture decimal.
pub(crate) fn d(text: &str) -> Decimal {
    Decimal::parse(text).expect("fixture decimal parses")
}

/// The fixture UTC day.
pub(crate) fn day() -> TradingDay {
    TradingDay::from_civil(2026, 12, 23).expect("fixture day is valid")
}

/// The 2026-12-17 UTC day, six days before the fixture day.
pub(crate) fn week_start() -> TradingDay {
    TradingDay::from_civil(2026, 12, 17).expect("fixture day is valid")
}

/// A map with the same amount for every profit centre.
pub(crate) fn centre_amounts(amount: Decimal) -> BTreeMap<ProfitCentre, Decimal> {
    ProfitCentre::ALL
        .iter()
        .map(|centre| (*centre, amount))
        .collect()
}

/// A calendar carrying one event of each required class before a 21:00 cut-off.
pub(crate) fn calendar_for(day: TradingDay) -> MarketCalendar {
    let cut_off = day.start().saturating_add(Duration::from_hours(21));
    let items = CalendarItemKind::ALL
        .iter()
        .enumerate()
        .map(|(index, kind)| CalendarItem {
            kind: *kind,
            at: day
                .start()
                .saturating_add(Duration::from_hours(index as i64 + 1)),
            description: format!("{} scheduled event", kind.label()),
        })
        .collect();
    MarketCalendar::new("XNYS", "simulated-venue", day, cut_off, items).expect("fixture calendar")
}

/// One inspected-with-a-note inspection for every calendar item.
pub(crate) fn inspections(calendar: &MarketCalendar) -> Vec<CalendarInspection> {
    calendar
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| CalendarInspection {
            item_index: index,
            kind: item.kind,
            inspected: true,
            note: "checked; no scheduled edge left untested".to_string(),
        })
        .collect()
}
