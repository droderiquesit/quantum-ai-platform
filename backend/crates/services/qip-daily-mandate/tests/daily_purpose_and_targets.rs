//! R13-CAPITAL-11055 and R13-CAPITAL-11056: purpose, budget claims and targets.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{d, day};
use qip_core::Decimal;
use qip_core::error::Error;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::ledger::{DailyReport, Ledger, ReportBook};
use qip_daily_mandate::mandate::{
    ActivityKind, BudgetDecision, BudgetRequest, NetProfitPath, judge_budget_request,
};
use qip_daily_mandate::targets::{DailyTargets, TargetBook, TargetSet};
use std::collections::BTreeMap;

fn request(kind: ActivityKind, path: Option<NetProfitPath>) -> BudgetRequest {
    BudgetRequest {
        id: format!("req-{}", kind.label().replace(' ', "-")),
        day: day(),
        kind,
        centre: Some(ProfitCentre::SystematicAlpha),
        cost: d("12"),
        path,
    }
}

#[test]
fn every_budget_request_without_a_lawful_net_positive_path_is_refused() {
    for kind in ActivityKind::ALL {
        let none = judge_budget_request(&request(kind, None)).expect_err("no path must be refused");
        assert!(
            matches!(none, Error::Denied(_)),
            "a missing path must be denied, got {none:?}"
        );
        assert!(
            none.to_string().contains("no path to net profit"),
            "refusal must name the missing path: {none}"
        );

        let zero_path = NetProfitPath {
            lawful: true,
            expected_net_profit: Decimal::ZERO,
            rationale: "no edge yet".to_string(),
        };
        assert!(
            judge_budget_request(&request(kind, Some(zero_path))).is_err(),
            "a zero expected net profit is not net-positive"
        );

        let negative_path = NetProfitPath {
            lawful: true,
            expected_net_profit: d("-3"),
            rationale: "losing after costs".to_string(),
        };
        assert!(
            judge_budget_request(&request(kind, Some(negative_path))).is_err(),
            "a negative expected net profit must be refused"
        );

        let unlawful_path = NetProfitPath {
            lawful: false,
            expected_net_profit: d("50"),
            rationale: "would be profitable but unlawful".to_string(),
        };
        let refused = judge_budget_request(&request(kind, Some(unlawful_path)))
            .expect_err("an unlawful path must be refused");
        assert!(
            refused.to_string().contains("unlawful"),
            "refusal must name the unlawful path: {refused}"
        );

        let empty_rationale = NetProfitPath {
            lawful: true,
            expected_net_profit: d("5"),
            rationale: "   ".to_string(),
        };
        assert!(
            judge_budget_request(&request(kind, Some(empty_rationale))).is_err(),
            "an unexplained path must be refused"
        );
    }

    assert!(
        NetProfitPath::new(false, d("10"), "unlawful").is_err(),
        "the constructor refuses an unlawful path"
    );
    assert!(
        NetProfitPath::new(true, Decimal::ZERO, "flat").is_err(),
        "the constructor refuses a non-positive path"
    );

    let mut negative_cost = request(
        ActivityKind::Capability,
        Some(NetProfitPath::new(true, d("10"), "edge").expect("valid path")),
    );
    negative_cost.cost = d("-1");
    assert!(
        judge_budget_request(&negative_cost).is_err(),
        "a negative cost must be refused"
    );
    let mut unnamed = request(
        ActivityKind::Model,
        Some(NetProfitPath::new(true, d("10"), "edge").expect("valid path")),
    );
    unnamed.id = "  ".to_string();
    assert!(
        judge_budget_request(&unnamed).is_err(),
        "a budget request without an id must be refused"
    );
}

#[test]
fn a_budget_request_with_a_lawful_positive_net_profit_path_is_granted_for_every_activity_kind() {
    for kind in ActivityKind::ALL {
        let path = NetProfitPath::new(true, d("25"), "net edge after all costs and capacity")
            .expect("a lawful positive path is valid");
        let decision: BudgetDecision = judge_budget_request(&request(kind, Some(path)))
            .expect("a lawful positive path is granted");
        assert!(decision.granted, "{kind:?} must be granted with a path");
        assert!(
            decision.reason.contains("lawful path"),
            "grant must state why: {}",
            decision.reason
        );
        assert!(
            decision.reason.contains("25"),
            "grant must name the path edge"
        );
    }
}

#[test]
fn targets_are_recorded_for_every_centre_and_the_firm_as_daily_seven_and_thirty_day_goals() {
    let targets = TargetSet::new(d("10"), d("50"), d("200")).expect("a valid target set");
    let centres: BTreeMap<ProfitCentre, TargetSet> = ProfitCentre::ALL
        .iter()
        .map(|centre| (*centre, targets.clone()))
        .collect();
    let record = DailyTargets::new(day(), centres.clone(), targets.clone())
        .expect("all eight centres and the firm are present");

    let mut book = TargetBook::new();
    book.record(record).expect("the day's targets are recorded");
    let stored = book.require_day(day()).expect("the day's targets load");
    assert_eq!(stored.centres.len(), ProfitCentre::ALL.len());
    assert_eq!(stored.firm, targets);
    for centre in ProfitCentre::ALL {
        assert_eq!(stored.for_centre(centre).expect("centre target"), &targets);
    }

    assert!(
        book.record(
            DailyTargets::new(day(), centres.clone(), targets.clone()).expect("valid record")
        )
        .is_err(),
        "a second record for the same day must be refused"
    );

    let mut incomplete = centres.clone();
    incomplete.remove(&ProfitCentre::Commerce);
    assert!(
        DailyTargets::new(day(), incomplete, targets.clone()).is_err(),
        "a record missing a centre must be refused"
    );

    assert!(
        TargetSet::new(d("-1"), d("50"), d("200")).is_err(),
        "a negative daily target must be refused"
    );
    assert!(
        TargetSet::new(d("10"), d("50"), d("-200")).is_err(),
        "a negative rolling target must be refused"
    );

    let empty = TargetBook::new();
    assert!(
        empty.require_day(day()).is_err(),
        "a day without recorded targets must fail"
    );
}

#[test]
fn a_target_is_never_booked_and_a_report_that_adds_the_goal_to_profit_is_blocked() {
    let mut ledger = Ledger::new();
    ledger
        .record_fill(
            day(),
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            d("100"),
            d("5"),
            d("5"),
            d("200"),
            "simulated fill fixture",
        )
        .expect("balanced simulated fill");
    let booked_before = ledger.digest();

    let goal = TargetSet::new(d("500"), d("2000"), d("8000")).expect("valid goals");
    let centres: BTreeMap<ProfitCentre, TargetSet> = ProfitCentre::ALL
        .iter()
        .map(|centre| (*centre, goal.clone()))
        .collect();
    let mut book = TargetBook::new();
    book.record(DailyTargets::new(day(), centres, goal.clone()).expect("valid targets"))
        .expect("targets recorded");

    assert_eq!(
        ledger
            .net_profit(ProfitCentre::SystematicAlpha, day())
            .expect("ledger profit"),
        d("90"),
        "the realised profit comes only from the ledger posting"
    );
    assert_eq!(
        ledger.digest(),
        booked_before,
        "recording a goal must not post anything to the ledger"
    );

    let report = DailyReport::compute(&ledger, day()).expect("the report computes");
    assert_eq!(
        report.firm_net_profit,
        d("90"),
        "the report must carry the ledger profit, not the goal"
    );
    assert_eq!(
        report
            .per_centre_net_profit
            .get(&ProfitCentre::SystematicAlpha),
        Some(&d("90")),
        "the centre's realised profit is 90, never the 500 goal"
    );

    let mut altered = report.clone();
    altered.firm_net_profit = report
        .firm_net_profit
        .checked_add(goal.daily)
        .expect("fixture addition");
    let mut reports = ReportBook::new();
    let refused = reports
        .verify_and_post(&altered, &ledger)
        .expect_err("adding an unrealised goal to profit must be blocked");
    assert!(
        matches!(refused, Error::Guard(_)),
        "a goal in profit must trip the guard, got {refused:?}"
    );
    assert_eq!(reports.breaks().len(), 1, "the break must be recorded");
    assert_eq!(
        reports.breaks()[0].difference,
        d("500"),
        "the break is exactly the goal added without a posting"
    );
    assert_eq!(reports.incidents().len(), 1, "an incident must be opened");
    assert_eq!(
        reports.receipts().len(),
        0,
        "no receipt may be posted for a break"
    );

    let receipt = reports
        .verify_and_post(&report, &ledger)
        .expect("the honest report posts");
    assert_eq!(
        receipt.firm_net_profit,
        d("90"),
        "the posted report carries realised profit only"
    );
}
