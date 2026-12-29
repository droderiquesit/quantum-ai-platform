#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Duration, Timestamp};
use qip_ingest_fabric::coverage::SourceClass;
use qip_ingest_fabric::freshness::{FreshnessClass, FreshnessMonitor, assess, class_for};

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

#[test]
fn an_observation_past_its_class_target_is_stale_and_rejected_as_fresh() {
    assert_eq!(
        class_for(SourceClass::MarketAndReference),
        FreshnessClass::MarketVenueOnChain
    );
    assert_eq!(
        class_for(SourceClass::MacroAndOfficialStatistics),
        FreshnessClass::OfficialStatisticsCentralBanks
    );
    assert_eq!(FreshnessClass::ALL.len(), 6);
    assert!(
        FreshnessClass::ALL
            .iter()
            .all(|class| !class.target().is_zero() && !class.cadence().is_zero()),
        "every freshness class declares a positive target and cadence"
    );

    let target = FreshnessClass::MarketVenueOnChain.target();
    assert_eq!(target, Duration::from_secs(60));

    let stale = assess(
        FreshnessClass::MarketVenueOnChain,
        ts(1_000),
        ts(1_000).saturating_add(Duration::from_secs(3_600)),
    )
    .expect("assessment");
    assert!(stale.stale, "an hour-old market observation is stale");
    assert_eq!(stale.lag, Duration::from_secs(3_600));
    assert_eq!(stale.target, target);

    let mut monitor = FreshnessMonitor::new();
    let refused = monitor
        .admit_as_fresh(
            "src-exchange",
            SourceClass::MarketAndReference,
            ts(1_000),
            ts(1_000).saturating_add(Duration::from_secs(3_600)),
        )
        .expect_err("a stale observation must not be admitted as fresh input");
    assert!(
        refused.to_string().contains("exceeds"),
        "refusal names the exceeded target: {refused}"
    );
    let fresh = monitor
        .admit_as_fresh(
            "src-exchange",
            SourceClass::MarketAndReference,
            ts(1_000),
            ts(1_000).saturating_add(Duration::from_secs(10)),
        )
        .expect("a fresh observation is admitted");
    assert!(!fresh.stale);
    assert_eq!(fresh.lag, Duration::from_secs(10));

    assert!(
        assess(FreshnessClass::NewsAndPublicWeb, ts(2_000), ts(1_000)).is_err(),
        "retrieval before publication is refused, not clamped"
    );
}

#[test]
fn the_freshness_lag_series_is_exported_per_source_class() {
    let mut monitor = FreshnessMonitor::new();
    let published = ts(10_000);
    monitor
        .observe(
            "src-exchange",
            SourceClass::MarketAndReference,
            published,
            published.saturating_add(Duration::from_secs(10)),
        )
        .expect("observation");
    monitor
        .observe(
            "src-news",
            SourceClass::NewsAndResearch,
            published,
            published.saturating_add(Duration::from_secs(1_800)),
        )
        .expect("observation");
    monitor
        .observe(
            "src-news-2",
            SourceClass::PublicWebAndCommunities,
            published,
            published.saturating_add(Duration::from_secs(600)),
        )
        .expect("observation");
    assert_eq!(monitor.samples().len(), 3);
    let exported = monitor.export_series();
    assert!(
        exported.contains("qip_ingest_freshness_lag_seconds{class=\"market_venue_onchain\",source=\"src-exchange\"} 10.000"),
        "market lag sample missing: {exported}"
    );
    assert!(
        exported.contains("qip_ingest_freshness_lag_seconds{class=\"news_public_web\",source=\"src-news\"} 1800.000"),
        "news lag sample missing: {exported}"
    );
    assert!(
        exported.contains("source=\"src-news-2\"} 600.000"),
        "second news source lag missing: {exported}"
    );
    assert_eq!(
        exported.lines().count(),
        3,
        "the series exports one line per measured observation"
    );
}
