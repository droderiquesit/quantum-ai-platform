//! R12-FABRIC-7142 / ADR 0119 §1: the mirror stream set is derived from the
//! catalogue's StreamPolicy, which admits Mirroring::Async only on P0 control
//! and P1 outcome streams. Arbitrage state is on `qip-mesh` links, not the
//! durable fabric.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;

use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::policy::QosClass;
use qip_fabricd::mirror::MirrorConfig;

fn stream(name: &str, class: &str, ack: &str, mirroring: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "qos_class": class,
        "partition_key": "cell",
        "ordering": "per_partition",
        "retention": "event_anchored",
        "replication_factor": 1,
        "mirroring": mirroring,
        "overload_policy": if class == "p4_telemetry" {
            "sample_or_shed"
        } else if matches!(class, "p0_control" | "p1_outcomes") {
            "refuse_producer"
        } else {
            "throttle_with_gap"
        },
        "ack_profile": ack,
        "byte_quota_per_producer": 1_048_576,
        "message_quota_per_producer": 10_000,
        "lag_limit": 1_000,
        "entitlement_dataset": "internal-reflex",
        "entitlement_usage": "trade",
        "seal_age_ms": 500,
        "peak_bytes_per_second": 5_000_000,
        "topics": [],
    })
}

fn catalogue(streams: Vec<serde_json::Value>) -> Catalogue {
    let bytes = serde_json::json!({ "streams": streams, "grants": [] })
        .to_string()
        .into_bytes();
    Catalogue::parse(&bytes).expect("premise: the fixture catalogue parses")
}

/// Mutation (run, failed, restored): replace the `is_async()` filter in
/// `MirrorConfig::from_catalogue` with a predicate admitting every stream —
/// the stream-set equality fails on the non-mirrored P2/P4 streams.
#[test]
fn the_mirror_stream_set_is_derived_from_the_catalogue_policy_and_only_outcome_and_control_streams_are_selected()
 {
    let parsed = catalogue(vec![
        stream("control.halts", "p0_control", "archived", "async"),
        stream("outcomes.fills", "p1_outcomes", "archived", "async"),
        stream("reflex-journal", "p2_market_journal", "leader_only", "none"),
        stream("telemetry", "p4_telemetry", "none", "none"),
    ]);
    let config = MirrorConfig::from_catalogue(["us-east4".to_string()], &parsed)
        .expect("premise: the catalogue declares mirrored P0/P1 streams");
    assert_eq!(
        config.streams(),
        &BTreeSet::from(["control.halts".to_string(), "outcomes.fills".to_string()]),
        "only streams belonging to a policy declaring async mirroring are in the mirror set"
    );
    assert_eq!(
        config.regions(),
        &BTreeSet::from(["us-east4".to_string()]),
        "the region list is the one supplied by committed configuration"
    );
    assert!(
        !config.streams().contains("reflex-journal") && !config.streams().contains("telemetry"),
        "non-mirrored streams entered the mirror set"
    );

    // A catalogue with no `async` declaration has no mirror set at all and is
    // refused rather than producing a mirror that would read as never behind.
    let none = catalogue(vec![
        stream("control.halts", "p0_control", "archived", "none"),
        stream("reflex-journal", "p2_market_journal", "leader_only", "none"),
    ]);
    let refusal = MirrorConfig::from_catalogue(["us-east4".to_string()], &none)
        .expect_err("a catalogue with no async stream built a mirror set");
    assert!(
        refusal.message().contains("Mirroring::Async"),
        "{}",
        refusal.message()
    );
}

/// R12-FABRIC-7142 / ADR 0119 §1: P0/P1 admit the async arm, but every
/// P2-P4 stream is refused by name, so arbitrage and journal state can never
/// enter the mirror catalogue. The legacy `selective`/`full` spellings stay
/// refused with C8.
///
/// Mutation: make `StreamPolicy::new` accept `Mirroring::Async` for every
/// class — the first `expect_err` below fires.
#[test]
fn every_non_outcome_non_control_class_is_refused_async_mirroring_by_name() {
    use qip_events::event_fabric::policy::{Mirroring, StreamPolicy, StreamPolicySpec};

    let spec = |class: QosClass| StreamPolicySpec {
        qos_class: class,
        partition_key: "cell".to_string(),
        ordering: qip_events::event_fabric::policy::Ordering::PerPartition,
        retention: qip_events::RetentionClass::DerivedState,
        replication_factor: 1,
        mirroring: Mirroring::Async {
            targets: vec!["eu-west4".to_string()],
        },
        overload_policy: qip_events::event_fabric::policy::OverloadPolicy::RefuseProducer,
        ack_profile: class.ack_floor(),
        byte_quota_per_producer: 1 << 20,
        message_quota_per_producer: 1_000,
        lag_limit: 10_000,
        entitlement: qip_events::event_fabric::policy::Entitlement::new("market-data", "research")
            .expect("a valid entitlement"),
        seal_age_ms: 60_000,
        peak_bytes_per_second: 1 << 16,
    };

    for class in [QosClass::P0Control, QosClass::P1Outcomes] {
        assert!(
            StreamPolicy::new(spec(class)).is_ok(),
            "premise: {class:?} admits async mirroring"
        );
    }
    for (class, ack) in [
        (QosClass::P2MarketJournal, "leader_only"),
        (QosClass::P3Research, "leader_only"),
        (QosClass::P4Telemetry, "none"),
    ] {
        let refusal = StreamPolicy::new(spec(class))
            .expect_err("a non-outcome, non-control stream entered the mirror catalogue");
        assert!(
            refusal.message().contains(class.as_str()),
            "{}",
            refusal.message()
        );
        let bad = stream("arbitrage.state", class.as_str(), ack, "async");
        let bytes = serde_json::json!({ "streams": [bad], "grants": [] })
            .to_string()
            .into_bytes();
        let err = Catalogue::parse(&bytes).expect_err("P2-P4 async stream parsed");
        assert!(err.to_string().contains(class.as_str()), "{err}");
    }
}
