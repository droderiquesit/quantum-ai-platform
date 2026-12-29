//! R13-RISK-11060: no forced action to avoid a flat day.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::d;
use qip_core::error::Error;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::conduct::ActionPurpose;
use qip_daily_mandate::exploration::{
    ExplorationBook, ExplorationKind, ExplorationResult, HypothesisTest, TestMode,
};
use qip_daily_mandate::hunt::{CentreHuntResult, NoEdgeResult};
use qip_daily_mandate::mandate::{ProposedAction, authorize_action, declare_flat_day};

fn no_edge_results() -> Vec<CentreHuntResult> {
    ProfitCentre::ALL
        .iter()
        .map(|centre| {
            CentreHuntResult::NoEdge(NoEdgeResult {
                centre: *centre,
                checked: vec![
                    "calendar examined for scheduled edges".to_string(),
                    "spreads, fees and capacity checked".to_string(),
                ],
            })
        })
        .collect()
}

fn exploration_with_record() -> ExplorationBook {
    let mut book = ExplorationBook::new();
    book.record(HypothesisTest {
        day: qip_daily_mandate::centre::TradingDay::from_civil(2026, 12, 23).expect("fixture day"),
        hypothesis: "new jurisdiction source test".to_string(),
        kind: ExplorationKind::NewSource,
        lawful: true,
        mode: TestMode::Simulation,
        result: ExplorationResult::Failed {
            reason: "no edge after fees".to_string(),
        },
    })
    .expect("exploration record");
    book
}

#[test]
fn a_negative_expectation_trade_or_a_gate_change_requested_to_avoid_a_flat_day_is_refused() {
    let centre = ProfitCentre::SystematicAlpha;

    let negative = authorize_action(
        centre,
        &ProposedAction::Trade {
            expected_net_edge: d("-0.01"),
        },
        ActionPurpose::Ordinary,
    )
    .expect_err("a negative-expectation trade is refused even without target pressure");
    assert!(matches!(negative, Error::Denied(_)), "{negative:?}");
    assert!(
        negative.to_string().contains("negative-expectation"),
        "{negative}"
    );

    let negative_flat = authorize_action(
        centre,
        &ProposedAction::Trade {
            expected_net_edge: d("-5"),
        },
        ActionPurpose::AvoidFlatDay,
    );
    assert!(
        negative_flat.is_err(),
        "a losing trade to avoid flat is refused"
    );

    let zero_edge = authorize_action(
        centre,
        &ProposedAction::Trade {
            expected_net_edge: qip_core::Decimal::ZERO,
        },
        ActionPurpose::AvoidFlatDay,
    );
    assert!(zero_edge.is_err(), "a zero-edge trade is refused");

    for action in [
        ProposedAction::LowerPromotionGate,
        ProposedAction::LowerRiskGate,
        ProposedAction::RaiseLimit,
        ProposedAction::FakeFill,
        ProposedAction::InventRevenue,
    ] {
        let refused = authorize_action(centre, &action, ActionPurpose::AvoidFlatDay)
            .expect_err("no gate, limit, fill or revenue change may serve a flat day");
        assert!(matches!(refused, Error::Denied(_)), "{refused:?}");
        assert!(
            refused.to_string().contains(action.label()),
            "refusal must name the forbidden action: {refused}"
        );
        assert!(
            authorize_action(centre, &action, ActionPurpose::SatisfyDailyTarget).is_err(),
            "a target cannot unlock {}",
            action.label()
        );
        assert!(
            authorize_action(centre, &action, ActionPurpose::Ordinary).is_err(),
            "{} stays forbidden regardless of purpose",
            action.label()
        );
    }

    let target_trade = authorize_action(
        centre,
        &ProposedAction::Trade {
            expected_net_edge: d("10"),
        },
        ActionPurpose::SatisfyDailyTarget,
    );
    assert!(
        target_trade.is_err(),
        "no trade may be taken to satisfy a daily target"
    );

    let ordinary = authorize_action(
        centre,
        &ProposedAction::Trade {
            expected_net_edge: d("10"),
        },
        ActionPurpose::Ordinary,
    )
    .expect("an ordinary positive-expectation trade is allowed");
    assert_eq!(ordinary.centre, centre);
}

#[test]
fn a_flat_day_is_allowed_only_after_every_centre_records_an_explained_no_edge_result_and_the_exploration_quota_result()
 {
    let day = qip_daily_mandate::centre::TradingDay::from_civil(2026, 12, 23).expect("fixture day");
    let exploration = exploration_with_record();
    let declaration = declare_flat_day(day, &no_edge_results(), true, &exploration)
        .expect("all centres explained and exploration recorded");
    assert_eq!(declaration.day, day);
    assert_eq!(declaration.centres_checked.len(), ProfitCentre::ALL.len());
    assert_eq!(declaration.exploration_tests, 1);
    for centre in ProfitCentre::ALL {
        assert!(
            !declaration.centres_checked[&centre].is_empty(),
            "every centre must keep the checks it declared"
        );
    }

    let empty_book = ExplorationBook::new();
    let no_exploration = declare_flat_day(day, &no_edge_results(), true, &empty_book)
        .expect_err("a flat day with no exploration record must fail");
    assert!(
        no_exploration.to_string().contains("no exploration record"),
        "{no_exploration}"
    );

    let uninspected = declare_flat_day(day, &no_edge_results(), false, &exploration)
        .expect_err("a flat day without calendar inspection must fail");
    assert!(
        uninspected.to_string().contains("calendar"),
        "{uninspected}"
    );

    let mut missing = no_edge_results();
    missing.retain(|result| result.centre() != ProfitCentre::Commerce);
    let missing_centre = declare_flat_day(day, &missing, true, &exploration)
        .expect_err("a missing centre cannot be flat");
    assert!(
        missing_centre.to_string().contains("commerce"),
        "{missing_centre}"
    );

    let mut with_edge = no_edge_results();
    with_edge[0] = CentreHuntResult::Edge(qip_daily_mandate::hunt::EdgeCandidate {
        centre: ProfitCentre::SystematicAlpha,
        strategy: "real-edge".to_string(),
        description: "positive edge".to_string(),
        expected_gross_edge: d("20"),
        expected_costs: d("4"),
        capital_required: d("10"),
        available_capacity: d("100"),
    });
    let not_flat = declare_flat_day(day, &with_edge, true, &exploration)
        .expect_err("a day with an edge is not flat");
    assert!(not_flat.to_string().contains("not flat"), "{not_flat}");

    let mut unexplained = no_edge_results();
    unexplained[2] = CentreHuntResult::NoEdge(NoEdgeResult {
        centre: ProfitCentre::ArbitrageBasis,
        checked: Vec::new(),
    });
    assert!(
        declare_flat_day(day, &unexplained, true, &exploration).is_err(),
        "an unexplained no-edge result cannot call the day flat"
    );
}
