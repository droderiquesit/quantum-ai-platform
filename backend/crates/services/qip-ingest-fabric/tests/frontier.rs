#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Decimal, Timestamp};
use qip_ingest_fabric::freshness::FreshnessClass;
use qip_ingest_fabric::frontier::{
    CrawlFrontier, DomainLimits, FrontierItem, ItemKind, RetryDecision,
};

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

fn item(
    id: &str,
    domain: &str,
    value: i64,
    freshness: FreshnessClass,
    reputation: i64,
) -> FrontierItem {
    FrontierItem {
        id: id.to_string(),
        locator: format!("https://{domain}/{id}"),
        domain: domain.to_string(),
        source_id: "src-1".to_string(),
        kind: ItemKind::Seed,
        freshness,
        value_of_information: Decimal::from_int(value),
        source_reputation: Decimal::from_int(reputation),
    }
}

#[test]
fn the_frontier_orders_items_by_value_freshness_and_reputation() {
    let mut frontier = CrawlFrontier::new(DomainLimits::default());
    frontier
        .enqueue(item(
            "low",
            "a.test",
            1,
            FreshnessClass::NewsAndPublicWeb,
            5,
        ))
        .expect("enqueue");
    frontier
        .enqueue(item(
            "high-value",
            "a.test",
            9,
            FreshnessClass::RegistriesPatentsProcurement,
            1,
        ))
        .expect("enqueue");
    frontier
        .enqueue(item(
            "fresh-tie",
            "a.test",
            9,
            FreshnessClass::MarketVenueOnChain,
            1,
        ))
        .expect("enqueue");
    frontier
        .enqueue(item(
            "reputation-tie",
            "a.test",
            9,
            FreshnessClass::MarketVenueOnChain,
            4,
        ))
        .expect("enqueue");
    let order: Vec<&str> = frontier
        .pending_in_priority_order()
        .into_iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(
        order,
        vec!["reputation-tie", "fresh-tie", "high-value", "low"],
        "priority must order by value, then freshness urgency, then reputation"
    );
    let lease = frontier
        .claim_next(ts(100))
        .expect("claim succeeds")
        .expect("an item is claimable");
    assert_eq!(
        lease.item_id, "reputation-tie",
        "claim_next takes the highest-priority item"
    );
}

#[test]
fn a_restored_cursor_resumes_without_refetching_completed_items() {
    let limits = DomainLimits::default();
    let mut frontier = CrawlFrontier::new(limits.clone());
    for id in ["a", "b", "c"] {
        frontier
            .enqueue(item(id, "a.test", 5, FreshnessClass::NewsAndPublicWeb, 1))
            .expect("enqueue");
    }
    let lease = frontier.claim("a", ts(100)).expect("claim a");
    frontier.complete(lease).expect("complete a");
    assert!(frontier.is_completed("a"));

    let cursor = frontier.snapshot();
    let json = serde_json::to_string(&cursor).expect("cursor serializes");
    let restored_cursor: qip_ingest_fabric::frontier::FrontierCursor =
        serde_json::from_str(&json).expect("cursor deserializes");
    let mut restored = CrawlFrontier::restore(restored_cursor, limits).expect("restore");
    assert!(
        restored.is_completed("a"),
        "completed work must stay completed across a restart"
    );
    assert_eq!(restored.pending_count(), 2, "uncompleted work resumes");
    assert!(
        restored
            .enqueue(item("a", "a.test", 5, FreshnessClass::NewsAndPublicWeb, 1))
            .is_err(),
        "a completed item must not be re-enqueued for refetch"
    );
    assert!(
        restored.claim("a", ts(200)).is_err(),
        "a completed item cannot be claimed again"
    );
    let next = restored
        .claim_next(ts(200))
        .expect("claim next")
        .expect("pending work is available");
    assert!(
        next.item_id == "b" || next.item_id == "c",
        "resumed work must be one of the uncompleted items, got {}",
        next.item_id
    );
}

#[test]
fn a_domain_rate_limit_breach_is_refused() {
    let limits = DomainLimits {
        max_concurrent: 5,
        max_fetches_per_window: 2,
        window: qip_core::Duration::from_secs(60),
        ..DomainLimits::default()
    };
    let mut frontier = CrawlFrontier::new(limits);
    for id in ["a", "b", "c"] {
        frontier
            .enqueue(item(id, "a.test", 5, FreshnessClass::NewsAndPublicWeb, 1))
            .expect("enqueue");
    }
    let base = ts(1000);
    for id in ["a", "b"] {
        let lease = frontier.claim(id, base).expect("within the rate limit");
        frontier.complete(lease).expect("complete");
    }
    let error = frontier
        .claim("c", base.saturating_add(qip_core::Duration::from_secs(30)))
        .expect_err("a third fetch inside the window must be refused");
    let message = error.to_string();
    assert!(
        message.contains("rate limit"),
        "refusal must name the rate limit, got: {message}"
    );
    let later = base.saturating_add(qip_core::Duration::from_secs(60));
    let lease = frontier
        .claim("c", later)
        .expect("a new window admits the held item");
    assert_eq!(lease.item_id, "c");
}

#[test]
fn concurrency_backoff_and_circuit_breaker_stop_fetches_on_a_domain() {
    let limits = DomainLimits {
        max_concurrent: 1,
        max_fetches_per_window: 20,
        window: qip_core::Duration::from_secs(60),
        max_failures_before_open: 2,
        cooldown: qip_core::Duration::from_secs(300),
        base_backoff: qip_core::Duration::from_secs(10),
        max_retries: 5,
    };
    let mut frontier = CrawlFrontier::new(limits);
    for id in ["a", "b"] {
        frontier
            .enqueue(item(id, "a.test", 5, FreshnessClass::NewsAndPublicWeb, 1))
            .expect("enqueue");
    }
    let base = ts(1000);
    let lease_a = frontier.claim("a", base).expect("claim a");
    let concurrency_error = frontier
        .claim("b", base)
        .expect_err("a second concurrent fetch on the domain is refused");
    assert!(
        concurrency_error.to_string().contains("in flight"),
        "refusal names the concurrency limit: {concurrency_error}"
    );

    let first_failure = frontier.fail(lease_a, base).expect("record failure");
    match first_failure {
        RetryDecision::Deferred { attempt, retry_at } => {
            assert_eq!(attempt, 1);
            assert_eq!(
                retry_at,
                base.saturating_add(qip_core::Duration::from_secs(10)),
                "first failure backs off by the base delay"
            );
        }
        other => panic!("expected deferred retry, got {other:?}"),
    }
    let backoff_error = frontier
        .claim("b", base.saturating_add(qip_core::Duration::from_secs(5)))
        .expect_err("the domain is still in backoff");
    assert!(backoff_error.to_string().contains("backoff"));

    let retry_time = base.saturating_add(qip_core::Duration::from_secs(11));
    let lease_b = frontier.claim("b", retry_time).expect("backoff elapsed");
    let second_failure = frontier.fail(lease_b, retry_time).expect("second failure");
    let open_until = match second_failure {
        RetryDecision::CircuitOpen { until } => until,
        other => panic!("expected the circuit to open, got {other:?}"),
    };
    assert_eq!(
        open_until,
        retry_time.saturating_add(qip_core::Duration::from_secs(300))
    );
    let circuit_error = frontier
        .claim(
            "a",
            retry_time.saturating_add(qip_core::Duration::from_secs(1)),
        )
        .expect_err("an open circuit refuses fetches");
    assert!(circuit_error.to_string().contains("circuit breaker"));

    let after_cooldown = open_until.saturating_add(qip_core::Duration::from_secs(1));
    assert!(
        frontier.claim("a", after_cooldown).is_ok(),
        "the circuit closes after its cooldown"
    );
}

#[test]
fn failed_fetches_back_off_exponentially_and_exhaust_their_retry_budget() {
    let limits = DomainLimits {
        max_concurrent: 2,
        max_fetches_per_window: 20,
        window: qip_core::Duration::from_secs(60),
        max_failures_before_open: 10,
        cooldown: qip_core::Duration::from_secs(300),
        base_backoff: qip_core::Duration::from_secs(10),
        max_retries: 2,
    };
    let mut frontier = CrawlFrontier::new(limits);
    frontier
        .enqueue(item("a", "a.test", 5, FreshnessClass::NewsAndPublicWeb, 1))
        .expect("enqueue");

    let t1 = ts(100);
    let lease = frontier.claim("a", t1).expect("first attempt");
    let first = frontier.fail(lease, t1).expect("first failure");
    let retry_at = match first {
        RetryDecision::Deferred { retry_at, attempt } => {
            assert_eq!(attempt, 1);
            retry_at
        }
        other => panic!("expected deferred retry, got {other:?}"),
    };
    assert_eq!(
        retry_at,
        t1.saturating_add(qip_core::Duration::from_secs(10))
    );

    let t2 = retry_at;
    let lease = frontier.claim("a", t2).expect("second attempt");
    let second = frontier.fail(lease, t2).expect("second failure");
    let retry_at_2 = match second {
        RetryDecision::Deferred { retry_at, attempt } => {
            assert_eq!(attempt, 2);
            retry_at
        }
        other => panic!("expected deferred retry, got {other:?}"),
    };
    assert_eq!(
        retry_at_2,
        t2.saturating_add(qip_core::Duration::from_secs(20)),
        "the second failure doubles the backoff"
    );

    let lease = frontier.claim("a", retry_at_2).expect("third attempt");
    let third = frontier.fail(lease, retry_at_2).expect("third failure");
    assert_eq!(
        third,
        RetryDecision::Exhausted,
        "a retry budget caps attempts instead of retrying forever"
    );
    assert!(frontier.exhausted().contains("a"));
    assert_eq!(frontier.pending_count(), 0);
}
