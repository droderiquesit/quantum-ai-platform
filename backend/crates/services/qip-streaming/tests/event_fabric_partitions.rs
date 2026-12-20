//! R12-FABRIC-9182 (decision 33.429): a stream's declared partition count is
//! the one the broker opens it with, and the process-wide count is only the
//! default for a stream that states none. Until this the broker declared every
//! stream with one global number while the catalogue's own entry said another,
//! so a ledger reading the catalogue and a broker reading the environment could
//! disagree about how many partitions the P1 stream has.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use qip_core::{Clock, SystemClock};
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::policy::StreamPolicy;
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::Broker;
use qip_streaming::event_fabric::service::{SegmentConfigFor, Service, TopiclessStreams};
use qip_transport::event_fabric::auth::IdentityTable;

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("qip-partitions-{}-{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn stream(name: &str, partitions: Option<u32>) -> String {
    let count = partitions.map_or(String::new(), |n| format!(r#""partitions":{n},"#));
    format!(
        r#"{{"name":"{name}",{count}"qos_class":"p4_telemetry","partition_key":"cell",
            "ordering":"per_partition","retention":"derived_state","replication_factor":1,
            "mirroring":"none","overload_policy":"sample_or_shed","ack_profile":"none",
            "byte_quota_per_producer":262144,"message_quota_per_producer":4096,
            "lag_limit":4096,"entitlement_dataset":"qip-test","entitlement_usage":"research",
            "seal_age_ms":5000,"peak_bytes_per_second":262144,"topics":[]}}"#
    )
}

fn declared(default_count: u32, stated: Option<u32>) -> std::collections::BTreeMap<String, u32> {
    let json = format!(
        r#"{{"streams":[{},{}],"grants":[]}}"#,
        stream("telemetry.stated", stated),
        stream("telemetry.unstated", None)
    );
    open(json.as_bytes(), default_count)
}

fn open(json: &[u8], default_count: u32) -> std::collections::BTreeMap<String, u32> {
    let catalogue = Catalogue::parse(json).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let broker = Arc::new(Broker::open(temp_dir(), clock.clone()).unwrap());
    let segments: SegmentConfigFor = Arc::new(move |policy: &StreamPolicy| {
        SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required())
    });
    let service = Service::new(
        broker,
        IdentityTable::parse(&format!(
            "agent:partitions-1 {}\n",
            qip_core::sha256_hex(b"fixture-token-for-the-partitions-test-0000000000")
        ))
        .unwrap(),
        &catalogue,
        default_count,
        segments,
        TopiclessStreams::AdmitAll,
    )
    .unwrap();
    service.broker().declared_streams()
}

#[test]
fn a_stream_is_declared_with_its_own_count_and_one_that_states_none_takes_the_process_default() {
    let counts = declared(2, Some(5));
    assert_eq!(
        counts["telemetry.stated"], 5,
        "the stream's own count was overridden"
    );
    assert_eq!(
        counts["telemetry.unstated"], 2,
        "a stream with no count did not take the default"
    );
    // The default alone must not decide a stream that states its own.
    let other_default = declared(7, Some(5));
    assert_eq!(other_default["telemetry.stated"], 5);
    assert_eq!(other_default["telemetry.unstated"], 7);
}

const COMMITTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../infrastructure/event-fabric/streams.local.json"
);

/// Decision 33.429 on the committed catalogue itself: one non-P1 stream states
/// a count other than the P1 stream's, and the broker opens it with that count
/// while the P1 stream keeps its own. Without this the per-stream path was
/// proved only on a synthetic catalogue, and an `apply_catalogue` that ignored
/// `declaration.partitions` would pass every test against the real file
/// because every committed stream states 1.
///
/// Mutation (fired 2026-12-19, reader r105 asked for it written down):
/// `self.partitions_per_stream` in place of
/// `declaration.partitions.unwrap_or(self.partitions_per_stream)` in
/// `event_fabric/service.rs` fails this test.
#[test]
fn a_non_p1_stream_in_the_committed_catalogue_may_state_another_count_and_p1_keeps_its_own() {
    let mut document: serde_json::Value =
        serde_json::from_slice(&std::fs::read(COMMITTED).unwrap()).unwrap();
    let streams = document["streams"].as_array_mut().unwrap();
    let p1 = streams
        .iter()
        .position(|s| s["qos_class"] == "p1_outcomes")
        .expect("premise: the committed catalogue has a P1 stream");
    let other = streams
        .iter()
        .position(|s| s["qos_class"] != "p1_outcomes")
        .expect("premise: it has a non-P1 stream");
    let p1_count = streams[p1]["partitions"].as_u64().unwrap() as u32;
    let other_count = p1_count + 2;
    streams[other]["partitions"] = serde_json::json!(other_count);
    let p1_name = streams[p1]["name"].as_str().unwrap().to_string();
    let other_name = streams[other]["name"].as_str().unwrap().to_string();
    assert_ne!(p1_name, other_name, "premise: two different streams");
    let counts = open(&serde_json::to_vec(&document).unwrap(), 1);
    assert_eq!(
        counts[&other_name], other_count,
        "the broker ignored the stream's own declared count"
    );
    assert_eq!(
        counts[&p1_name], p1_count,
        "the P1 stream's count moved with another stream's"
    );
}
