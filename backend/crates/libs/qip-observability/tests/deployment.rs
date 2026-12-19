//! R12-OBS-7115: the keys every binary stamps on what it exports, and the
//! class census a collector joins on (ADR 0156 §5.6).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_observability::aiops::SignalClass;
use qip_observability::deployment::{
    CELL_ATTRIBUTE, CLASS_ATTRIBUTE, CLASS_SERIES, DEPLOYMENT_ATTRIBUTE, DeploymentKey,
    REGION_ATTRIBUTE, UNCLASSIFIED, signal_class_of,
};
use qip_observability::metrics::labels;
use qip_observability::metrics::{Metrics, names};

fn text<'a>(attributes: &'a [serde_json::Value], key: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|a| a["key"] == key)
        .and_then(|a| a["value"]["stringValue"].as_str())
}

#[test]
fn a_key_with_a_blank_or_ambiguous_part_is_refused() {
    assert!(DeploymentKey::new("qip-api", "europe-west2", "cell-a").is_ok());
    for (s, r, c) in [
        ("", "r", "c"),
        ("s", " ", "c"),
        ("s", "r", ""),
        ("s/x", "r", "c"),
        ("s", "r/x", "c"),
        ("s", "r", "c/x"),
    ] {
        assert!(DeploymentKey::new(s, r, c).is_err(), "{s:?} {r:?} {c:?}");
    }
}

#[test]
fn two_binaries_in_one_region_and_cell_share_their_region_and_cell_entities_and_not_their_node() {
    let api = DeploymentKey::new("qip-api", "europe-west2", "central").unwrap();
    let fast = DeploymentKey::new("qip-fastbrain", "europe-west2", "central").unwrap();
    // Premise: they are two nodes, or the join below proves nothing.
    assert_ne!(api.entity_key(), fast.entity_key());
    let api_entities = api.entities();
    let fast_entities = fast.entities();
    let shared: Vec<_> = api_entities
        .iter()
        .filter(|e| fast_entities.contains(e))
        .map(|e| e.kind.as_str())
        .collect();
    assert_eq!(shared, vec!["region", "cell"]);
    // The same service in two regions must not share a node.
    let other = DeploymentKey::new("qip-api", "us-east4", "central").unwrap();
    assert_ne!(api.entity_key(), other.entity_key());
}

#[test]
fn a_metric_is_classed_by_what_it_measures_and_not_by_which_plane_names_it() {
    let cases = [
        ("qip_event_fabric_serving", SignalClass::Infrastructure),
        ("qip_edge_mesh_circuit", SignalClass::Infrastructure),
        ("qip_cycles_total", SignalClass::Application),
        ("qip_service_requests_total", SignalClass::Application),
        (
            "qip_data_validation_failures_total",
            SignalClass::DataQuality,
        ),
        ("qip_belief_brier_score", SignalClass::ModelHealth),
        ("qip_counterfactuals_scored_total", SignalClass::ModelHealth),
        ("qip_orders_submitted_total", SignalClass::TradingBehaviour),
        // `qip_edge_` is the edge plane, but an order placed is trading.
        (
            "qip_edge_orders_placed_total",
            SignalClass::TradingBehaviour,
        ),
        // `qip_service_saturation_` is a host fact although `qip_service_`
        // is the application's: the longer prefix is listed first.
        ("qip_service_saturation_ratio", SignalClass::Infrastructure),
    ];
    for (metric, class) in cases {
        assert_eq!(signal_class_of(metric), Some(class), "{metric}");
    }
    assert_eq!(signal_class_of("something_else_total"), None);
}

#[test]
fn the_keyed_export_stamps_region_cell_and_deployment_and_counts_each_class() {
    let metrics = Metrics::new("qip-api");
    metrics.count(names::CYCLES_RUN, labels([("plane", "x")]));
    metrics.count(names::ORDERS_SUBMITTED, labels([("plane", "x")]));
    metrics.count("something_else_total", labels([("plane", "x")]));
    let key = DeploymentKey::new("qip-api", "europe-west2", "central").unwrap();
    let body = metrics.snapshot().to_otlp_metrics_keyed(7, &key);
    let resource = body["resourceMetrics"][0]["resource"]["attributes"]
        .as_array()
        .unwrap();
    assert_eq!(text(resource, "service.name"), Some("qip-api"));
    assert_eq!(text(resource, REGION_ATTRIBUTE), Some("europe-west2"));
    assert_eq!(text(resource, CELL_ATTRIBUTE), Some("central"));
    assert_eq!(
        text(resource, DEPLOYMENT_ATTRIBUTE),
        Some("qip-api/europe-west2/central")
    );
    let series = body["resourceMetrics"][0]["scopeMetrics"][0]["metrics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == CLASS_SERIES)
        .expect("the census series is appended");
    let points = series["gauge"]["dataPoints"].as_array().unwrap();
    let count = |class: &str| {
        points
            .iter()
            .find(|p| text(p["attributes"].as_array().unwrap(), CLASS_ATTRIBUTE) == Some(class))
            .map(|p| p["asDouble"].as_f64().unwrap())
    };
    assert_eq!(count("application"), Some(1.0));
    assert_eq!(count("trading_behaviour"), Some(1.0));
    // A class with nothing behind it is reported as zero, not left out.
    assert_eq!(count("model_health"), Some(0.0));
    assert_eq!(count(UNCLASSIFIED), Some(1.0));
    // The unkeyed body is untouched by the keyed one.
    let plain = metrics.snapshot().to_otlp_metrics(7);
    assert!(
        text(
            plain["resourceMetrics"][0]["resource"]["attributes"]
                .as_array()
                .unwrap(),
            REGION_ATTRIBUTE
        )
        .is_none()
    );
}
