//! R13-CAPITAL-11057: the daily pre-open, in-session and close loop.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{calendar_for, centre_amounts, d, day};
use qip_core::Duration;
use qip_core::error::{Error, Result};
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::clock::{CalendarItem, CalendarItemKind, DailyClock, MarketCalendar};
use qip_daily_mandate::ledger::{DailyReport, Ledger};
use std::collections::BTreeMap;

fn pre_open_day(clock: &mut DailyClock) -> Result<()> {
    clock.pre_open(
        day(),
        calendar_for(day()),
        true,
        centre_amounts(d("100")),
        centre_amounts(d("25")),
    )?;
    Ok(())
}

#[test]
fn a_complete_day_runs_pre_open_in_session_and_close_and_passes_the_audit() {
    let mut clock = DailyClock::new();
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            day(),
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("40"),
            d("2"),
            d("3"),
            d("100"),
            "simulated fill on the day",
        )
        .expect("balanced fill");

    let pre = clock
        .pre_open(
            day(),
            calendar_for(day()),
            true,
            centre_amounts(d("100")),
            centre_amounts(d("25")),
        )
        .expect("pre-open records the full calendar and budgets");
    let kinds: Vec<CalendarItemKind> = pre.calendar.items.iter().map(|item| item.kind).collect();
    for required in CalendarItemKind::ALL {
        assert!(
            kinds.contains(&required),
            "pre-open must load {} before decisions",
            required.label()
        );
    }
    assert_eq!(pre.paper_grants.len(), ProfitCentre::ALL.len());
    assert_eq!(pre.loss_budgets.len(), ProfitCentre::ALL.len());
    assert!(pre.world_state_refreshed, "world state is refreshed");

    let session = clock
        .in_session(day(), true, 3)
        .expect("in-session runs after pre-open under the Risk Gate");
    assert!(session.risk_gate_enforced, "the Risk Gate must be enforced");
    assert_eq!(session.decisions, 3);

    let close = clock
        .close(day(), &ledger)
        .expect("the daily close writes the profit report");
    assert_eq!(
        close.receipt.report,
        DailyReport::compute(&ledger, day()).expect("report"),
        "the close report is computed from the ledger"
    );
    assert_eq!(
        close.receipt.firm_net_profit,
        d("35"),
        "the close reports net profit 35 after fees and costs"
    );

    clock
        .audit_day(day())
        .expect("a complete day passes the audit");
    assert!(clock.day_is_complete(day()));
    assert_eq!(clock.reports().receipts().len(), 1);
    assert!(
        clock.reports().breaks().is_empty(),
        "a reconciled close opens no break"
    );
}

#[test]
fn a_day_missing_pre_open_in_session_or_close_fails_the_audit_and_blocks_the_next_phase() {
    let day = day();
    let mut clock = DailyClock::new();
    let ledger = Ledger::new();

    let missing_pre = clock.audit_day(day).expect_err("no phases yet");
    assert!(
        missing_pre.to_string().contains("pre-open"),
        "{missing_pre}"
    );
    assert!(
        clock.in_session(day, true, 0).is_err(),
        "in-session cannot run without pre-open"
    );
    assert!(
        clock.close(day, &ledger).is_err(),
        "close cannot run without pre-open"
    );

    pre_open_day(&mut clock).expect("pre-open");
    let missing_session = clock.audit_day(day).expect_err("no in-session yet");
    assert!(
        missing_session.to_string().contains("in-session"),
        "{missing_session}"
    );
    assert!(
        clock.close(day, &ledger).is_err(),
        "close cannot run without in-session"
    );

    clock.in_session(day, true, 0).expect("in-session");
    let missing_close = clock.audit_day(day).expect_err("no close yet");
    assert!(
        missing_close.to_string().contains("daily close report"),
        "{missing_close}"
    );
    assert!(!clock.day_is_complete(day));

    clock.close(day, &ledger).expect("close");
    clock.audit_day(day).expect("complete day passes");
    assert!(clock.day_is_complete(day));
}

#[test]
fn pre_open_refuses_a_missing_calendar_class_world_state_refresh_grant_or_budget() {
    let day = day();
    let cut_off = day.start().saturating_add(Duration::from_hours(21));
    let full_items: Vec<CalendarItem> = CalendarItemKind::ALL
        .iter()
        .enumerate()
        .map(|(index, kind)| CalendarItem {
            kind: *kind,
            at: day
                .start()
                .saturating_add(Duration::from_hours(index as i64 + 1)),
            description: format!("{} event", kind.label()),
        })
        .collect();

    let without_auctions: Vec<CalendarItem> = full_items
        .iter()
        .filter(|item| item.kind != CalendarItemKind::Auctions)
        .cloned()
        .collect();
    let missing_class =
        MarketCalendar::new("XNYS", "simulated-venue", day, cut_off, without_auctions)
            .expect_err("a calendar missing a class must be refused");
    assert!(
        missing_class.to_string().contains("auctions"),
        "{missing_class}"
    );

    let late = MarketCalendar::new(
        "XNYS",
        "simulated-venue",
        day,
        cut_off,
        vec![CalendarItem {
            kind: CalendarItemKind::Funding,
            at: cut_off.saturating_add(Duration::from_secs(1)),
            description: "after the close".to_string(),
        }],
    );
    assert!(late.is_err(), "an item after the cut-off must be refused");

    let outside = MarketCalendar::new(
        "XNYS",
        "simulated-venue",
        day,
        day.start().saturating_add(Duration::from_hours(24)),
        full_items.clone(),
    );
    assert!(
        outside.is_err(),
        "a cut-off outside the day must be refused"
    );

    let mut clock = DailyClock::new();
    let refused = clock
        .pre_open(
            day,
            calendar_for(day),
            false,
            centre_amounts(d("100")),
            centre_amounts(d("25")),
        )
        .expect_err("an unrefreshed world state must be refused");
    assert!(matches!(refused, Error::Denied(_)), "{refused:?}");
    assert!(
        clock.pre_open_record(day).is_none(),
        "a refused pre-open leaves no record"
    );

    let mut grants = centre_amounts(d("100"));
    grants.remove(&ProfitCentre::Commerce);
    let missing_grant = clock
        .pre_open(
            day,
            calendar_for(day),
            true,
            grants,
            centre_amounts(d("25")),
        )
        .expect_err("a missing centre grant must be refused");
    assert!(
        missing_grant.to_string().contains("commerce"),
        "{missing_grant}"
    );

    let mut budgets: BTreeMap<ProfitCentre, qip_core::Decimal> = centre_amounts(d("25"));
    budgets.insert(ProfitCentre::MarketCreation, qip_core::Decimal::ZERO);
    let zero_budget = clock
        .pre_open(
            day,
            calendar_for(day),
            true,
            centre_amounts(d("100")),
            budgets,
        )
        .expect_err("a zero loss budget must be refused");
    assert!(
        zero_budget.to_string().contains("loss budget"),
        "{zero_budget}"
    );

    pre_open_day(&mut clock).expect("a valid pre-open");
    let no_gate = clock
        .in_session(day, false, 1)
        .expect_err("in-session without the Risk Gate must be refused");
    assert!(matches!(no_gate, Error::Denied(_)), "{no_gate:?}");
}
