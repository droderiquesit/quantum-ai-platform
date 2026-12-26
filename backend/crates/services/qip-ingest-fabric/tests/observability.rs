#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Decimal, Duration};
use qip_ingest_fabric::coverage::{Region, SourceClass};
use qip_ingest_fabric::freshness::FreshnessClass;
use qip_ingest_fabric::observability::IngestionMetrics;

#[test]
fn every_ingestion_metric_is_exported_and_a_fetch_traces_to_its_evidence() {
    let mut metrics = IngestionMetrics::new();
    assert!(
        metrics.cost_per_useful_evidence().is_err(),
        "cost per useful evidence is undefined before evidence exists"
    );

    metrics
        .record_coverage(Region::Europe, "en", SourceClass::NewsAndResearch, 3)
        .expect("coverage");
    metrics
        .record_freshness(FreshnessClass::MarketVenueOnChain, Duration::from_secs(12))
        .expect("freshness");
    metrics
        .record_freshness(FreshnessClass::MarketVenueOnChain, Duration::from_secs(18))
        .expect("freshness");
    metrics.record_fetch();
    metrics.record_fetch();
    metrics.record_fetch_error();
    metrics.record_parse_error();
    metrics
        .record_evidence("src-1", "ev-1", "hash-abc", "https://example.test/a")
        .expect("evidence link");
    metrics
        .record_evidence("src-1", "ev-2", "hash-abc", "https://example.test/a")
        .expect("evidence link");
    metrics.record_cost(Decimal::from_int(10)).expect("cost");
    metrics.record_useful_evidence(4).expect("useful evidence");
    metrics.record_quarantine();
    metrics.record_quarantine();

    assert_eq!(metrics.fetches_total(), 3);
    assert_eq!(metrics.valid_evidence("src-1"), 2);
    assert_eq!(metrics.valid_evidence("src-unknown"), 0);
    assert_eq!(metrics.quarantined_total(), 2);
    assert_eq!(
        metrics.cost_per_useful_evidence().expect("ratio"),
        Decimal::from_int(10)
            .checked_div(Decimal::from_int(4))
            .expect("ratio")
    );

    let exported = metrics.export_prometheus().expect("metrics export");
    for expected in [
        "qip_ingest_coverage_cells{region=\"europe\",language=\"en\",class=\"news_and_research\"} 3",
        "qip_ingest_freshness_lag_seconds{class=\"market_venue_onchain\"} 15.000",
        "qip_ingest_fetches_total 3",
        "qip_ingest_fetch_error_rate 0.333333",
        "qip_ingest_parse_error_rate 0.333333",
        "qip_ingest_valid_evidence{source=\"src-1\"} 2",
        "qip_ingest_cost_per_useful_evidence 2.500000",
        "qip_ingest_quarantined_total 2",
    ] {
        assert!(
            exported.contains(expected),
            "missing metric line {expected:?} in:\n{exported}"
        );
    }

    let links = metrics
        .trace_by_manifest_hash("hash-abc")
        .expect("a fetch traces to its evidence");
    let evidence_ids: Vec<&str> = links.iter().map(|link| link.evidence_id.as_str()).collect();
    assert_eq!(evidence_ids, vec!["ev-1", "ev-2"]);
    assert!(links.iter().all(|link| link.source_id == "src-1"));
    assert!(
        metrics.trace_by_manifest_hash("unknown-hash").is_err(),
        "an unknown manifest hash is refused, not silently empty"
    );
}

#[test]
fn observability_inputs_reject_negative_or_empty_values() {
    let mut metrics = IngestionMetrics::new();
    assert!(
        metrics
            .record_coverage(Region::Africa, "", SourceClass::Commerce, 1)
            .is_err()
    );
    assert!(
        metrics
            .record_coverage(Region::Africa, "en", SourceClass::Commerce, 0)
            .is_err()
    );
    assert!(
        metrics
            .record_freshness(FreshnessClass::NewsAndPublicWeb, Duration::from_secs(-1))
            .is_err()
    );
    assert!(metrics.record_cost(Decimal::from_int(-1)).is_err());
    assert!(
        metrics
            .record_evidence("", "ev", "hash", "locator")
            .is_err()
    );
    assert!(metrics.record_useful_evidence(0).is_err());
}
