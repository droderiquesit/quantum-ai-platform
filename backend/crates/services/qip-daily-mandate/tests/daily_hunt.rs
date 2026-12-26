//! R13-CAPITAL-11058: the daily hunt across the eight profit centres.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{calendar_for, d, day, inspections};
use qip_core::error::Result;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::hunt::{
    CalendarInspection, CentreHuntResult, EdgeCandidate, HuntDay, NoEdgeResult,
};

fn candidate(
    centre: ProfitCentre,
    strategy: &str,
    gross: &str,
    costs: &str,
    capital: &str,
    capacity: &str,
) -> EdgeCandidate {
    EdgeCandidate {
        centre,
        strategy: strategy.to_string(),
        description: "fixture edge after every cost".to_string(),
        expected_gross_edge: d(gross),
        expected_costs: d(costs),
        capital_required: d(capital),
        available_capacity: d(capacity),
    }
}

fn no_edge(centre: ProfitCentre) -> CentreHuntResult {
    CentreHuntResult::NoEdge(NoEdgeResult {
        centre,
        checked: vec![
            "calendar events inspected".to_string(),
            "spreads and fees checked".to_string(),
        ],
    })
}

fn fixture_results() -> Vec<CentreHuntResult> {
    vec![
        CentreHuntResult::Edge(candidate(
            ProfitCentre::SystematicAlpha,
            "momentum-v1",
            "100",
            "10",
            "100",
            "500",
        )),
        CentreHuntResult::Edge(candidate(
            ProfitCentre::MarketMaking,
            "spread-v2",
            "50",
            "5",
            "20",
            "100",
        )),
        CentreHuntResult::Edge(candidate(
            ProfitCentre::ArbitrageBasis,
            "basis-v1",
            "20",
            "0",
            "10",
            "100",
        )),
        no_edge(ProfitCentre::TreasuryYield),
        no_edge(ProfitCentre::EventMarkets),
        no_edge(ProfitCentre::MarketCreation),
        no_edge(ProfitCentre::Commerce),
        no_edge(ProfitCentre::PaidIntelligence),
    ]
}

#[test]
fn a_daily_hunt_accepts_one_ranked_candidate_or_explained_no_edge_result_per_centre_and_ranks_by_net_edge_per_cost_and_capital()
 {
    let calendar = calendar_for(day());
    let inspections = inspections(&calendar);
    let hunt = HuntDay::new(day(), fixture_results(), inspections, &calendar)
        .expect("all eight centres returned a valid result and every item was inspected");

    let ranked = hunt.ranked().expect("candidates rank");
    assert_eq!(ranked.len(), 3, "three centres returned candidates");
    assert_eq!(ranked[0].candidate.centre, ProfitCentre::ArbitrageBasis);
    assert_eq!(ranked[0].rank, 1);
    assert_eq!(ranked[0].expected_net_edge, d("20"));
    assert_eq!(
        ranked[0].score,
        d("20").checked_div(d("10")).expect("fixture score"),
        "basis score is net edge 20 over capital 10"
    );
    assert_eq!(ranked[1].candidate.centre, ProfitCentre::MarketMaking);
    assert_eq!(ranked[1].expected_net_edge, d("45"));
    assert_eq!(
        ranked[1].score,
        d("45").checked_div(d("25")).expect("fixture score"),
        "market-making score is net edge 45 over 5 cost + 20 capital"
    );
    assert_eq!(ranked[2].candidate.centre, ProfitCentre::SystematicAlpha);
    assert_eq!(ranked[2].expected_net_edge, d("90"));
    assert_eq!(
        ranked[2].score,
        d("90").checked_div(d("110")).expect("fixture score"),
        "systematic score is net edge 90 over 10 cost + 100 capital"
    );
    assert!(
        ranked[0].score > ranked[1].score && ranked[1].score > ranked[2].score,
        "ranking must be descending by net edge per unit of cost and capital"
    );
    let no_edge_count = hunt
        .results
        .iter()
        .filter(|result| matches!(result, CentreHuntResult::NoEdge(_)))
        .count();
    assert_eq!(
        no_edge_count, 5,
        "every other centre recorded a no-edge search"
    );
}

#[test]
fn a_hunt_with_a_missing_centre_or_an_unexplained_or_invalid_result_is_refused() {
    let calendar = calendar_for(day());
    let cleanliness = inspections(&calendar);

    let mut missing = fixture_results();
    missing.retain(|result| result.centre() != ProfitCentre::Commerce);
    let err = HuntDay::new(day(), missing, cleanliness.clone(), &calendar)
        .expect_err("a missing centre must be refused");
    assert!(err.to_string().contains("commerce"), "{err}");

    let mut empty_no_edge = fixture_results();
    empty_no_edge[3] = CentreHuntResult::NoEdge(NoEdgeResult {
        centre: ProfitCentre::TreasuryYield,
        checked: Vec::new(),
    });
    let err = HuntDay::new(day(), empty_no_edge, cleanliness.clone(), &calendar)
        .expect_err("an empty no-edge result must be refused");
    assert!(err.to_string().contains("no explanation"), "{err}");

    let mut blank_check = fixture_results();
    blank_check[4] = CentreHuntResult::NoEdge(NoEdgeResult {
        centre: ProfitCentre::EventMarkets,
        checked: vec![" ".to_string()],
    });
    assert!(
        HuntDay::new(day(), blank_check, cleanliness.clone(), &calendar).is_err(),
        "a blank check must be refused"
    );

    let mut negative = fixture_results();
    negative[0] = CentreHuntResult::Edge(candidate(
        ProfitCentre::SystematicAlpha,
        "losing-v0",
        "5",
        "5",
        "10",
        "100",
    ));
    let err = HuntDay::new(day(), negative, cleanliness.clone(), &calendar)
        .expect_err("a non-positive net edge must be refused");
    assert!(err.to_string().contains("non-positive"), "{err}");

    let mut over_capacity = fixture_results();
    over_capacity[0] = CentreHuntResult::Edge(candidate(
        ProfitCentre::SystematicAlpha,
        "too-big",
        "100",
        "10",
        "600",
        "500",
    ));
    let err = HuntDay::new(day(), over_capacity, cleanliness.clone(), &calendar)
        .expect_err("a candidate above available capacity must be refused");
    assert!(err.to_string().contains("available capacity"), "{err}");

    let mut no_denominator = fixture_results();
    no_denominator[0] = CentreHuntResult::Edge(candidate(
        ProfitCentre::SystematicAlpha,
        "free-lunch",
        "10",
        "0",
        "0",
        "0",
    ));
    assert!(
        HuntDay::new(day(), no_denominator, cleanliness, &calendar).is_err(),
        "a candidate with no cost or capital must be refused"
    );
}

#[test]
fn an_uninspected_or_unnoted_calendar_item_fails_the_hunt() {
    let calendar = calendar_for(day());
    let base = inspections(&calendar);

    let mut missing_item = base.clone();
    missing_item.remove(0);
    let err = HuntDay::new(day(), fixture_results(), missing_item, &calendar)
        .expect_err("an uninspected calendar item must fail");
    assert!(err.to_string().contains("not inspected"), "{err}");

    let mut unflagged = base.clone();
    if let Some(first) = unflagged.first_mut() {
        first.inspected = false;
    }
    let err = HuntDay::new(day(), fixture_results(), unflagged, &calendar)
        .expect_err("an item recorded as uninspected must fail");
    assert!(err.to_string().contains("uninspected"), "{err}");

    let mut empty_note = base.clone();
    if let Some(first) = empty_note.first_mut() {
        first.note = "   ".to_string();
    }
    let err = HuntDay::new(day(), fixture_results(), empty_note, &calendar)
        .expect_err("an inspection with no note must fail");
    assert!(err.to_string().contains("no note"), "{err}");

    let mut wrong_kind = base;
    if let Some(first) = wrong_kind.first_mut() {
        first.kind = qip_daily_mandate::clock::CalendarItemKind::StatisticalReleases;
        if calendar.items[0].kind == qip_daily_mandate::clock::CalendarItemKind::StatisticalReleases
        {
            first.kind = qip_daily_mandate::clock::CalendarItemKind::Funding;
        }
    }
    assert!(
        HuntDay::new(day(), fixture_results(), wrong_kind, &calendar).is_err(),
        "an inspection naming the wrong item kind must be refused"
    );

    let out_of_range: Vec<CalendarInspection> = vec![CalendarInspection {
        item_index: 99,
        kind: calendar.items[0].kind,
        inspected: true,
        note: "out of range".to_string(),
    }];
    assert!(
        HuntDay::new(day(), fixture_results(), out_of_range, &calendar).is_err(),
        "an inspection of a non-existent item must be refused"
    );

    let hunt = HuntDay::new(day(), fixture_results(), inspections(&calendar), &calendar);
    let _: Result<HuntDay> = hunt;
}
