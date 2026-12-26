//! R13-CAPITAL-11059: the daily exploration quota.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::{d, day};
use qip_core::error::Error;
use qip_daily_mandate::centre::TradingDay;
use qip_daily_mandate::exploration::{
    ExplorationBook, ExplorationKind, ExplorationResult, HypothesisTest, StrategyPipeline, TestMode,
};

fn test(
    hypothesis: &str,
    kind: ExplorationKind,
    mode: TestMode,
    result: ExplorationResult,
) -> HypothesisTest {
    HypothesisTest {
        day: day(),
        hypothesis: hypothesis.to_string(),
        kind,
        lawful: true,
        mode,
        result,
    }
}

#[test]
fn a_day_with_at_least_one_recorded_new_lawful_hypothesis_passes_the_quota_and_the_best_enters_the_pipeline()
 {
    let mut book = ExplorationBook::new();
    let mut pipeline = StrategyPipeline::new();

    book.record(test(
        "new official-statistics source in a new jurisdiction",
        ExplorationKind::NewSource,
        TestMode::Simulation,
        ExplorationResult::PromotedToPipeline {
            expected_net_edge: d("12"),
        },
    ))
    .expect("first new lawful hypothesis");
    book.record(test(
        "collateral cost reduction on treasury roll",
        ExplorationKind::CostReduction,
        TestMode::Shadow,
        ExplorationResult::PromotedToPipeline {
            expected_net_edge: d("20"),
        },
    ))
    .expect("second new lawful hypothesis");
    book.record(test(
        "event-market product idea that failed",
        ExplorationKind::Product,
        TestMode::Simulation,
        ExplorationResult::Failed {
            reason: "no executable edge after fees and latency".to_string(),
        },
    ))
    .expect("failed hypothesis is recorded with its reason");

    assert_eq!(
        book.audit_day(day())
            .expect("the day has exploration records"),
        3
    );

    let promoted = book
        .promote_best(day(), &mut pipeline)
        .expect("promotion succeeds")
        .expect("a promoted result exists");
    assert_eq!(
        promoted.hypothesis, "collateral cost reduction on treasury roll",
        "the best promoted result enters the strategy pipeline"
    );
    assert_eq!(promoted.expected_net_edge, d("20"));
    assert_eq!(pipeline.entries().len(), 1);
    assert_eq!(pipeline.entries()[0], promoted);

    assert!(
        book.failed_hypotheses()
            .contains("event-market product idea that failed"),
        "the failure is recorded so it is not paid for twice"
    );
    let retry = book
        .record(test(
            "event-market product idea that failed",
            ExplorationKind::Product,
            TestMode::Shadow,
            ExplorationResult::PromotedToPipeline {
                expected_net_edge: d("5"),
            },
        ))
        .expect_err("a recorded failure cannot be paid for twice");
    assert!(matches!(retry, Error::Denied(_)), "{retry:?}");
    assert!(retry.to_string().contains("twice"), "{retry}");
    assert!(retry.to_string().contains("failed"), "{retry}");

    let repeat = book
        .record(test(
            "new official-statistics source in a new jurisdiction",
            ExplorationKind::NewSource,
            TestMode::Simulation,
            ExplorationResult::Failed {
                reason: "retest".to_string(),
            },
        ))
        .expect_err("an existing hypothesis is not new");
    assert!(repeat.to_string().contains("already tested"), "{repeat}");
    assert_eq!(
        book.tests_for_day(day()).len(),
        3,
        "refusals record nothing"
    );
}

#[test]
fn a_day_with_no_exploration_record_fails_the_quota_and_promote_best_is_refused() {
    let book = ExplorationBook::new();
    let mut pipeline = StrategyPipeline::new();
    let err = book
        .audit_day(day())
        .expect_err("a day with no exploration record fails");
    assert!(err.to_string().contains("no exploration record"), "{err}");
    assert!(
        book.promote_best(day(), &mut pipeline).is_err(),
        "promotion from a day with no exploration record must be refused"
    );
    assert!(pipeline.entries().is_empty());

    let other_day = TradingDay::from_civil(2026, 12, 24).expect("next fixture day");
    let mut with_failure = ExplorationBook::new();
    with_failure
        .record(HypothesisTest {
            day: day(),
            hypothesis: "a failed idea".to_string(),
            kind: ExplorationKind::StrategyVariant,
            lawful: true,
            mode: TestMode::Simulation,
            result: ExplorationResult::Failed {
                reason: "costs exceeded edge".to_string(),
            },
        })
        .expect("failure records");
    assert!(
        with_failure.audit_day(other_day).is_err(),
        "the record must be for the day being audited"
    );
    assert_eq!(
        with_failure
            .promote_best(day(), &mut pipeline)
            .expect("the day passed the quota"),
        None,
        "a day of failures promotes nothing"
    );
    assert!(pipeline.entries().is_empty());
}

#[test]
fn an_unlawful_or_unexplained_exploration_hypothesis_is_refused() {
    let mut book = ExplorationBook::new();

    let unlawful = HypothesisTest {
        day: day(),
        hypothesis: "unlawful scraping idea".to_string(),
        kind: ExplorationKind::NewSource,
        lawful: false,
        mode: TestMode::Simulation,
        result: ExplorationResult::PromotedToPipeline {
            expected_net_edge: d("99"),
        },
    };
    let err = book
        .record(unlawful)
        .expect_err("unlawful hypothesis refused");
    assert!(matches!(err, Error::Denied(_)), "{err:?}");
    assert!(err.to_string().contains("not lawful"), "{err}");

    let unnamed = test(
        "   ",
        ExplorationKind::StrategyVariant,
        TestMode::Simulation,
        ExplorationResult::Failed {
            reason: "no hypothesis".to_string(),
        },
    );
    assert!(
        book.record(unnamed).is_err(),
        "an empty hypothesis is refused"
    );

    let zero_edge = test(
        "idea with no edge",
        ExplorationKind::MarketOrJurisdiction,
        TestMode::Shadow,
        ExplorationResult::PromotedToPipeline {
            expected_net_edge: qip_core::Decimal::ZERO,
        },
    );
    assert!(
        book.record(zero_edge).is_err(),
        "a promoted result must carry a positive net edge"
    );

    let unexplained_failure = test(
        "idea that failed with no reason",
        ExplorationKind::Product,
        TestMode::Simulation,
        ExplorationResult::Failed {
            reason: "  ".to_string(),
        },
    );
    assert!(
        book.record(unexplained_failure).is_err(),
        "a failure must state why"
    );

    assert!(
        book.audit_day(day()).is_err(),
        "refused records must not satisfy the quota"
    );
}
