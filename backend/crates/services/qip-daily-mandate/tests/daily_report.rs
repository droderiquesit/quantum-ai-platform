//! R13-LEDGER-11063: the ledger-reconciled daily profit report.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{d, day};
use qip_core::Decimal;
use qip_core::error::Error;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::ledger::{DailyReport, Ledger, ReportBook};

fn fixture_ledger() -> Ledger {
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            day(),
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("100"),
            d("3"),
            d("2"),
            d("50"),
            "simulated fill one",
        )
        .expect("balanced fill");
    ledger
        .record_fill(
            day(),
            ProfitCentre::MarketMaking,
            "spread-v1",
            d("-20"),
            d("1"),
            d("0"),
            d("10"),
            "simulated fill two",
        )
        .expect("balanced fill");
    ledger
        .record_lawful_revenue(
            day(),
            ProfitCentre::MarketMaking,
            "spread-v1",
            "simulated rebate",
            d("10"),
        )
        .expect("balanced lawful revenue");
    ledger
}

#[test]
fn the_daily_report_is_computed_from_the_ledger_and_posted_only_after_reconciliation() {
    let ledger = fixture_ledger();
    let report = DailyReport::compute(&ledger, day()).expect("report computes");

    assert_eq!(report.day, day());
    assert_eq!(report.per_centre_net_profit.len(), ProfitCentre::ALL.len());
    assert_eq!(
        report.per_centre_net_profit[&ProfitCentre::SystematicAlpha],
        d("95"),
        "100 gross less 3 fees and 2 costs is 95"
    );
    assert_eq!(
        report.per_centre_net_profit[&ProfitCentre::MarketMaking],
        d("-11"),
        "-20 gross less 1 fee plus 10 lawful revenue is -11"
    );
    assert_eq!(report.firm_net_profit, d("84"));
    assert_eq!(
        report.per_centre_costs[&ProfitCentre::SystematicAlpha],
        d("5")
    );
    assert_eq!(report.per_centre_costs[&ProfitCentre::MarketMaking], d("1"));
    assert_eq!(report.firm_costs, d("6"));
    assert_eq!(
        report.per_centre_cash_change[&ProfitCentre::SystematicAlpha],
        d("95")
    );
    assert_eq!(
        report.per_centre_cash_change[&ProfitCentre::MarketMaking],
        d("-11")
    );
    assert_eq!(report.firm_cash_change, d("84"));
    assert_eq!(report.simulated_fills, 2);
    assert_eq!(report.ledger_digest, ledger.digest());

    let mut reports = ReportBook::new();
    let receipt = reports
        .verify_and_post(&report, &ledger)
        .expect("the reconciled report posts");
    assert_eq!(receipt.firm_net_profit, d("84"));
    assert_eq!(receipt.ledger_digest, ledger.digest());
    assert_eq!(receipt.report, report);
    assert_eq!(reports.receipts().len(), 1);
    assert_eq!(reports.receipt_for(day()), Some(&receipt));
    assert!(reports.breaks().is_empty());
    assert!(reports.incidents().is_empty());

    let again = reports
        .verify_and_post(&report, &ledger)
        .expect_err("a day is posted once");
    assert!(again.to_string().contains("already posted"), "{again}");
    assert_eq!(reports.receipts().len(), 1);
}

#[test]
fn a_one_unit_break_blocks_the_report_and_opens_an_incident_naming_the_field_and_centre() {
    let ledger = fixture_ledger();
    let report = DailyReport::compute(&ledger, day()).expect("report computes");

    let mut altered_firm = report.clone();
    altered_firm.firm_net_profit = report
        .firm_net_profit
        .checked_add(Decimal::ONE)
        .expect("fixture addition");
    let mut reports = ReportBook::new();
    let blocked = reports
        .verify_and_post(&altered_firm, &ledger)
        .expect_err("a one-unit difference blocks the report");
    assert!(matches!(blocked, Error::Guard(_)), "{blocked:?}");
    assert!(blocked.to_string().contains("blocked"), "{blocked}");
    assert!(blocked.to_string().contains("incident-0"), "{blocked}");
    assert_eq!(reports.receipts().len(), 0, "a break never posts a receipt");
    assert_eq!(reports.breaks().len(), 1);
    let recorded = &reports.breaks()[0];
    assert_eq!(recorded.day, day());
    assert_eq!(recorded.centre, None);
    assert_eq!(recorded.field, "firm_net_profit");
    assert_eq!(recorded.reported, d("85"));
    assert_eq!(recorded.expected, d("84"));
    assert_eq!(recorded.difference, Decimal::ONE);
    assert_eq!(recorded.incident_id, "incident-0");
    assert_eq!(reports.incidents().len(), 1);
    assert_eq!(reports.incidents()[0].id, "incident-0");

    let mut altered_centre = report.clone();
    altered_centre
        .per_centre_net_profit
        .insert(ProfitCentre::SystematicAlpha, d("96"));
    let mut centre_reports = ReportBook::new();
    let blocked = centre_reports
        .verify_and_post(&altered_centre, &ledger)
        .expect_err("a one-unit centre difference blocks the report");
    assert!(matches!(blocked, Error::Guard(_)), "{blocked:?}");
    assert_eq!(centre_reports.breaks().len(), 1);
    let recorded = &centre_reports.breaks()[0];
    assert_eq!(recorded.centre, Some(ProfitCentre::SystematicAlpha));
    assert_eq!(recorded.field, "per_centre_net_profit");
    assert_eq!(recorded.reported, d("96"));
    assert_eq!(recorded.expected, d("95"));
    assert_eq!(recorded.difference, Decimal::ONE);
    assert_eq!(centre_reports.incidents().len(), 1);
    assert_eq!(centre_reports.receipts().len(), 0);

    // The honest report still posts after a refused report; the break stays.
    let receipt = reports
        .verify_and_post(&report, &ledger)
        .expect("honest report posts after the break");
    assert_eq!(receipt.firm_net_profit, d("84"));
    assert_eq!(reports.receipts().len(), 1);
    assert_eq!(reports.breaks().len(), 1);
    assert_eq!(reports.incidents().len(), 1);
}

#[test]
fn invalid_ledger_entries_for_fees_and_revenue_are_refused_and_leave_the_ledger_unchanged() {
    let mut ledger = Ledger::new();
    assert!(
        ledger
            .record_fill(
                day(),
                ProfitCentre::SystematicAlpha,
                "momentum-v1",
                d("10"),
                d("-1"),
                d("0"),
                d("10"),
                "negative fee",
            )
            .is_err(),
        "a negative fee must be refused"
    );
    assert!(
        ledger
            .record_fill(
                day(),
                ProfitCentre::SystematicAlpha,
                "momentum-v1",
                d("10"),
                d("0"),
                d("-1"),
                d("10"),
                "negative cost",
            )
            .is_err(),
        "a negative cost must be refused"
    );
    assert!(
        ledger
            .record_lawful_revenue(
                day(),
                ProfitCentre::SystematicAlpha,
                "momentum-v1",
                "invented",
                Decimal::ZERO,
            )
            .is_err(),
        "zero revenue must be refused"
    );
    assert!(
        ledger
            .record_fill(
                day(),
                ProfitCentre::SystematicAlpha,
                "momentum-v1",
                d("10"),
                d("1"),
                d("1"),
                d("10"),
                " ",
            )
            .is_err(),
        "a fill without a description must be refused"
    );
    assert!(
        ledger.transactions().is_empty(),
        "refused entries post nothing"
    );
}
