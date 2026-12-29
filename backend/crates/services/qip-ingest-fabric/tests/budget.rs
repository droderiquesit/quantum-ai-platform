#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Decimal, Timestamp};
use qip_ingest_fabric::budget::{CrawlGovernor, StopReason};

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

#[test]
fn a_crawl_that_exceeds_its_budget_stops_and_charges_the_consuming_strategy() {
    let mut governor =
        CrawlGovernor::new("crawl-1", Decimal::from_int(10), ts(1_000)).expect("budget");
    let first = governor
        .authorize_step(
            "strat-a",
            Decimal::from_int(10),
            Decimal::from_int(6),
            ts(100),
        )
        .expect("the first step fits the budget");
    assert_eq!(first.remaining, Decimal::from_int(4));
    assert_eq!(governor.spent(), Decimal::from_int(6));
    let charges = governor.charges_for("strat-a");
    assert_eq!(charges.len(), 1, "one crawl step posts one charge");
    assert_eq!(charges[0].amount, Decimal::from_int(6));
    assert_eq!(charges[0].crawl_id, "crawl-1");
    assert!(
        governor.charges_for("strat-b").is_empty(),
        "only the consuming strategy is charged"
    );

    governor
        .record_useful_evidence(2)
        .expect("useful evidence is recorded");
    assert_eq!(
        governor.cost_per_useful_evidence().expect("ratio"),
        Decimal::from_int(3),
        "cost per useful evidence is spend divided by useful items"
    );

    let refusal = governor
        .authorize_step(
            "strat-a",
            Decimal::from_int(10),
            Decimal::from_int(5),
            ts(100),
        )
        .expect_err("a step that would exceed the budget must stop the crawl");
    assert!(refusal.to_string().contains("budget"));
    assert_eq!(governor.stop_reason(), Some(StopReason::BudgetExhausted));
    assert!(governor.is_stopped());
    assert_eq!(
        governor.charges_for("strat-a").len(),
        1,
        "a refused step posts no charge"
    );
    assert!(
        governor
            .authorize_step(
                "strat-a",
                Decimal::from_int(9),
                Decimal::from_int(1),
                ts(100)
            )
            .is_err(),
        "a stopped crawl authorizes no further steps"
    );
    assert!(CrawlGovernor::new("crawl-0", Decimal::ZERO, ts(1_000)).is_err());
    assert!(CrawlGovernor::new("crawl-2", Decimal::from_int(1), ts(1_000)).is_ok());
}

#[test]
fn a_source_whose_marginal_value_is_below_its_cost_is_not_crawled() {
    let mut governor =
        CrawlGovernor::new("crawl-2", Decimal::from_int(100), ts(1_000)).expect("budget");
    let refusal = governor
        .authorize_step(
            "strat-a",
            Decimal::from_int(2),
            Decimal::from_int(3),
            ts(100),
        )
        .expect_err("marginal value below cost is refused");
    assert!(
        refusal.to_string().contains("marginal information value"),
        "refusal names the value-of-information gate: {refusal}"
    );
    assert_eq!(
        governor.stop_reason(),
        Some(StopReason::MarginalValueBelowCost)
    );
    assert_eq!(governor.spent(), Decimal::ZERO);
    assert!(
        governor.charges_for("strat-a").is_empty(),
        "the consuming strategy is not charged for a crawl that did not run"
    );

    let mut tie = CrawlGovernor::new("crawl-3", Decimal::from_int(100), ts(1_000)).expect("budget");
    assert!(
        tie.authorize_step(
            "strat-a",
            Decimal::from_int(3),
            Decimal::from_int(3),
            ts(100)
        )
        .is_err(),
        "value equal to cost gives no edge and is refused"
    );
    assert!(tie.cost_per_useful_evidence().is_err());
}

#[test]
fn a_step_past_the_decision_deadline_is_refused() {
    let mut governor =
        CrawlGovernor::new("crawl-4", Decimal::from_int(50), ts(500)).expect("budget");
    let refusal = governor
        .authorize_step(
            "strat-a",
            Decimal::from_int(50),
            Decimal::from_int(1),
            ts(501),
        )
        .expect_err("a step past the decision deadline is refused");
    assert!(refusal.to_string().contains("deadline"));
    assert_eq!(governor.stop_reason(), Some(StopReason::DeadlinePassed));
    assert!(governor.charges_for("strat-a").is_empty());

    let mut on_time =
        CrawlGovernor::new("crawl-5", Decimal::from_int(50), ts(500)).expect("budget");
    assert!(
        on_time
            .authorize_step(
                "strat-a",
                Decimal::from_int(50),
                Decimal::from_int(1),
                ts(500)
            )
            .is_ok(),
        "the deadline instant itself is still in time"
    );
    assert!(
        on_time.record_useful_evidence(0).is_err(),
        "zero useful evidence is refused"
    );
}
