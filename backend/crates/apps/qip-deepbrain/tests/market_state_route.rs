//! R12-CONTRACT-7072: the route owner decision 33.75 names for the tick desk
//! fusion consumer. The edge node's `reflex.feature_digested` records ride on
//! the P2 stream `reflex-journal.local`; a broker batch is opened through the
//! fabric envelope, decoded as `FeatureDigest` and fed to the tick desk's
//! downgrade-only gate. The broker here is the real `qip-streaming` broker and
//! the committed local catalogue, in process; no deployed loop starts the
//! consumer while the tick desk stays off (ADR 0723).

#![allow(clippy::unwrap_used, clippy::expect_used)]
// integration tests may unwrap: a panic is the failure report
// The gate's weights are the literals 0.0 and 1.0, never computed, so exact
// equality is the property under test.
#![allow(clippy::float_cmp)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use qip_contracts::replay::{FeatureDigest, InstrumentDigest};
use qip_core::canonical::canonical_json;
use qip_core::{
    Clock, CorrelationId, Duration, EventId, Lineage, SystemClock, Timestamp, TraceId, sha256_hex,
};
use qip_deepbrain::market_state_route::{
    FEATURE_DIGEST_STREAM, fabric_context, feature_digests_in_batch, feed_tick_desk,
};
use qip_deepbrain::tick_desk::{TickDesk, TickDeskConfig};
use qip_events::AnyEvent;
use qip_events::Topic;
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::codec::{
    Batch, MessageType, PayloadCodec, Provenance, Record, stamp_drain,
};
use qip_events::event_fabric::policy::{BATCH_SCHEMA_VERSION, QosClass, StreamPolicy};
use qip_storage::MemoryBlobStore;
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::Broker;
use qip_streaming::event_fabric::service::{SegmentConfigFor, Service, TopiclessStreams};
use qip_transport::event_fabric::auth::IdentityTable;

const CELL: &str = "reflex:cell-local";
const REGION: &str = "europe-west2";
const TOKEN: &str = "fixture-token-deepbrain-market-state-route-0000000000000";
static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn at(s: i64) -> Timestamp {
    Timestamp::from_secs(1_791_676_800 + s)
}

fn temp_root() -> PathBuf {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "qip-deepbrain-market-state-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("a temporary directory opens");
    path
}

fn digest(cell: &str, pass: u64, subject: &str, applied: u64, pack: Option<&str>) -> FeatureDigest {
    let market_state = pack.map(|integrity| {
        serde_json::from_value(serde_json::json!({
            "kind": "book",
            "from": at(100),
            "to": at(200),
            "horizon": Duration::from_secs(100),
            "feature_lineage": ["reflex.market_event.applied@d"],
            "integrity": serde_json::from_str::<serde_json::Value>(integrity).unwrap(),
        }))
        .expect("a pack fixture decodes")
    });
    FeatureDigest {
        cell: cell.to_string(),
        session: "session".to_string(),
        pass,
        now_ns: at(200).as_nanos(),
        instruments: vec![InstrumentDigest {
            subject: subject.to_string(),
            features: Vec::new(),
        }],
        ticks: 0,
        applied,
        applied_from_ns: if applied > 0 { at(100).as_nanos() } else { 0 },
        applied_to_ns: if applied > 0 { at(200).as_nanos() } else { 0 },
        applied_digest: "d".to_string(),
        market_state,
    }
}

fn record(event_id: &str, schema_version: u32, payload: serde_json::Value) -> Record {
    let payload_hash = sha256_hex(canonical_json(&payload).as_bytes());
    let event = AnyEvent {
        event_id: EventId::from_string(event_id),
        topic: Topic::ReflexFeatureDigested,
        schema_version,
        occurred_at: at(200),
        recorded_at: at(200),
        sequence: 0,
        lineage: Lineage {
            correlation_id: CorrelationId::from_string("COR00000000000000000000077"),
            causation_id: None,
            trace_id: Some(TraceId::new("trace-market-state")),
            producer: "qip-edge-node.outbox".to_string(),
        },
        idempotency_key: Some(event_id.to_string()),
        payload,
        payload_hash,
    };
    Record::from_any_event(&event, PayloadCodec::CanonicalJson).unwrap()
}

fn broker() -> (Arc<Broker>, PathBuf) {
    let root = temp_root();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let broker = Arc::new(
        Broker::open(root.join("broker"), clock.clone())
            .unwrap()
            .with_region(REGION)
            .unwrap(),
    );
    let catalogue = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../infrastructure/event-fabric/streams.local.json"),
    )
    .expect("the committed local catalogue");
    let catalogue = Catalogue::parse(&catalogue).unwrap();
    let identities =
        IdentityTable::parse(&format!("{CELL} {}\n", sha256_hex(TOKEN.as_bytes()))).unwrap();
    let segments: SegmentConfigFor = Arc::new(move |policy: &StreamPolicy| {
        SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required())
    });
    let service = Service::new(
        broker,
        identities,
        &catalogue,
        1,
        segments,
        TopiclessStreams::AdmitAll,
    )
    .unwrap();
    (service.broker().clone(), root)
}

fn produce(
    broker: &Broker,
    producer_epoch: &mut u64,
    next_sequence: &mut u64,
    records: Vec<Record>,
) {
    let mut batch = Batch::new(
        MessageType::Data,
        QosClass::P2MarketJournal.batch_schema_id(),
        BATCH_SCHEMA_VERSION,
        PayloadCodec::CanonicalJson,
        records,
    )
    .unwrap()
    .with_provenance(Provenance::EdgeNode);
    let count = batch.records.len() as u64;
    stamp_drain(&mut batch, CELL, *producer_epoch, *next_sequence);
    broker
        .produce_from(FEATURE_DIGEST_STREAM, 0, batch, Some(CELL))
        .unwrap()
        .expect("the broker takes the batch");
    *next_sequence += count;
}

fn fetch(broker: &Broker) -> Vec<Batch> {
    let fetched = broker.fetch(FEATURE_DIGEST_STREAM, 0, 0, 1 << 20).unwrap();
    let bytes = qip_core::hash::from_hex(fetched.batches()).unwrap();
    let mut rest: &[u8] = &bytes;
    let mut out = Vec::new();
    while !rest.is_empty() {
        match Batch::decode_prefix(rest).unwrap() {
            qip_events::event_fabric::codec::PrefixDecodeOutcome::Complete { batch, consumed } => {
                out.push(batch);
                rest = &rest[consumed..];
            }
            other => panic!("a broker fetch returned a torn batch: {other:?}"),
        }
    }
    out
}

/// The route reads the digest record from the broker's P2 batch, accepts the
/// retired v1 body as an unattested digest (no pack), refuses a newer schema
/// version, and the tick desk's gate removes flagged and unattested inputs
/// while keeping the clean one. Premise: the stream starts empty and the
/// clean record's pack carries no flag.
///
/// Mutations: make `feature_digests_in_batch` skip schema validation; return
/// an empty list; feed the desk without updating the gate; or treat the v1
/// body as clean.
#[test]
fn the_broker_route_feeds_clean_flagged_and_v1_digests_into_the_downgrade_only_gate() {
    let (broker, root) = broker();
    assert!(
        fetch(&broker).is_empty(),
        "premise: the journal stream starts empty"
    );
    let mut producer_epoch = broker
        .init_producer(FEATURE_DIGEST_STREAM, 0, CELL)
        .unwrap();
    let mut next_sequence = 0;
    let clean = digest("cell-clean", 1, "obj-CLEAN", 4, Some("[]"));
    let flagged = digest(
        "cell-flagged",
        1,
        "obj-FLAGGED",
        4,
        Some(r#"[{"sequence_gap":{"stream":"XLON/itch-a/0","missing":2}}]"#),
    );
    produce(
        &broker,
        &mut producer_epoch,
        &mut next_sequence,
        vec![
            record("evt-digest-clean", 2, serde_json::to_value(&clean).unwrap()),
            record(
                "evt-digest-flagged",
                2,
                serde_json::to_value(&flagged).unwrap(),
            ),
        ],
    );
    let batches = fetch(&broker);
    assert_eq!(batches.len(), 1, "premise: one broker batch arrived");
    let context = fabric_context(0, "deepbrain");
    let mut desk = TickDesk::new(
        TickDeskConfig::off(),
        Arc::new(MemoryBlobStore::new()),
        Arc::new(MemoryBlobStore::new()),
    );
    assert!(
        desk.market_state_gate().is_none(),
        "premise: the desk starts with no gate"
    );
    assert_eq!(
        feed_tick_desk(&mut desk, &context, &batches[0]).unwrap(),
        2,
        "two digest records reached the desk"
    );
    let gate = desk
        .market_state_gate()
        .expect("the route activated the gate");
    assert_eq!(gate.input_weight("obj-CLEAN"), 1.0);
    assert_eq!(gate.input_weight("obj-FLAGGED"), 0.0);
    assert_eq!(gate.input_weight("obj-NEVER-SEEN"), 0.0);
    assert!(
        gate.input_weight("obj-CLEAN") <= 1.0,
        "the gate raised a weight"
    );
    // The decoded digests match what the producer encoded, field for field.
    let decoded = feature_digests_in_batch(&context, &batches[0]).unwrap();
    assert_eq!(decoded, vec![clean.clone(), flagged]);

    // A v1 body, the digest before the pack existed and with no `market_state`
    // key, decodes under the v2 binding as unattested (no pack) and reaches the
    // gate without raising any weight.
    let mut v1_payload = serde_json::to_value(digest("cell-v1", 1, "obj-V1", 4, None)).unwrap();
    v1_payload.as_object_mut().unwrap().remove("market_state");
    let v1_body = digest("cell-v1", 1, "obj-V1", 4, None);
    let mut v1_batch = batches[0].clone();
    v1_batch.records = vec![record("evt-digest-v1", 1, v1_payload)];
    assert_eq!(
        feed_tick_desk(&mut desk, &context, &v1_batch).unwrap(),
        1,
        "the retired v1 body is admitted with no pack"
    );
    let gate = desk.market_state_gate().unwrap();
    assert_eq!(
        gate.input_weight("obj-V1"),
        0.0,
        "a v1 digest with no pack is unattested, not clean"
    );
    assert_eq!(
        gate.input_weight("obj-CLEAN"),
        1.0,
        "the clean digest was lost"
    );

    // A record from a newer schema than the v2 binding is refused by the route
    // before the desk sees anything from its batch, and the refusal changes no
    // gate state.
    let mut newer_batch = batches[0].clone();
    newer_batch.records = vec![record(
        "evt-digest-v3",
        3,
        serde_json::to_value(&clean).unwrap(),
    )];
    let refusal = feed_tick_desk(&mut desk, &context, &newer_batch)
        .expect_err("a schema version newer than the binding must be refused");
    assert!(refusal.message().contains("schema version"), "{refusal}");
    let gate = desk.market_state_gate().unwrap();
    assert_eq!(gate.input_weight("obj-CLEAN"), 1.0);
    assert_eq!(gate.input_weight("obj-FLAGGED"), 0.0);
    let decoded_v1 = feature_digests_in_batch(&context, &v1_batch).unwrap();
    assert_eq!(decoded_v1, vec![v1_body]);
    let _ = std::fs::remove_dir_all(root);
}
