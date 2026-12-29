//! FABRIC-7034: each stream keeps the hot window its retention class
//! declares, not one window for every stream.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use qip_core::{Clock, ManualClock, Timestamp};
use qip_events::RetentionClass;
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::codec::{Batch, MessageType, PayloadCodec, Record, stamp_drain};
use qip_events::event_fabric::policy::{
    AckProfile, Entitlement, Mirroring, Ordering as Ord_, OverloadPolicy, QosClass, StreamPolicy,
    StreamPolicySpec,
};
use qip_events::event_fabric::schema_id::Shape;
use qip_storage::MemoryBlobStore;
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::{Broker, policy_window};

const BATCHES: u64 = 24;

static DIRS: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let unique = DIRS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-retention-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn policy(retention: qip_events::RetentionClass) -> StreamPolicy {
    StreamPolicy::new(StreamPolicySpec {
        qos_class: QosClass::P1Outcomes,
        partition_key: "cell".to_string(),
        ordering: Ord_::PerPartition,
        retention,
        replication_factor: 1,
        mirroring: Mirroring::None,
        overload_policy: OverloadPolicy::RefuseProducer,
        ack_profile: AckProfile::Archived,
        byte_quota_per_producer: 1 << 24,
        message_quota_per_producer: 1 << 20,
        lag_limit: 1 << 20,
        entitlement: Entitlement::new("qip-test", "research").unwrap(),
        seal_age_ms: 60_000,
        peak_bytes_per_second: 1 << 24,
    })
    .unwrap()
}

fn declare(
    broker: &Broker,
    clock: Arc<dyn Clock>,
    stream: &str,
    retention: qip_events::RetentionClass,
    archived: bool,
) {
    broker
        .declare_stream(
            stream,
            1,
            policy(retention),
            SegmentLogConfig::new(clock)
                .with_archive_required(archived)
                .with_roll_after_bytes(1),
        )
        .unwrap();
    broker
        .register_schema(stream, 1, 1, Shape::of(&1u32).unwrap())
        .unwrap();
    produce(broker, stream, 0..BATCHES);
}

fn produce(broker: &Broker, stream: &str, sequences: std::ops::Range<u64>) {
    for sequence in sequences {
        let mut batch = Batch::new(
            MessageType::Data,
            1,
            1,
            PayloadCodec::CanonicalJson,
            vec![Record {
                event_id: format!("{stream}-{sequence}"),
                trace_id: None,
                source_timestamp_ns: 1,
                payload: vec![u8::try_from(sequence).unwrap(); 1024],
            }],
        )
        .unwrap();
        stamp_drain(&mut batch, "cell-a", 1, sequence);
        broker.produce_to(stream, 0, batch).unwrap().unwrap();
    }
}

fn local(broker: &Broker, stream: &str, offset: u64) -> bool {
    !broker
        .fetch(stream, 0, offset, 1)
        .map(|response| response.batches().to_string())
        .unwrap_or_default()
        .is_empty()
}

/// A transient stream (§22.1's ring, retained nowhere) keeps only the batch
/// the next produce chains to, while a derived-state stream under the same
/// operator window keeps the whole window.
///
/// Mutation: make `hot_window` return `keep_batches` for every class — the
/// transient stream keeps offsets its class has already let go and the
/// first assertion fails.
#[test]
fn a_stream_with_a_short_retention_class_is_trimmed_while_a_long_one_is_kept() {
    let store = Arc::new(MemoryBlobStore::new());
    let dir = temp_dir("classes");
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 10, 11)));
    let broker = Broker::open(&dir, clock.clone())
        .unwrap()
        .with_archive_reader(store);
    declare(
        &broker,
        clock.clone(),
        "ticks",
        qip_events::RetentionClass::Transient,
        false,
    );
    // Derived state is not archived, so nothing below can be hydrated back:
    // what a fetch serves after retention is exactly what is on local disk.
    declare(
        &broker,
        clock,
        "features",
        qip_events::RetentionClass::DerivedState,
        false,
    );
    // Premise: before retention every offset of both streams is served.
    for offset in 0..BATCHES {
        assert!(local(&broker, "ticks", offset) && local(&broker, "features", offset));
    }

    // Segments roll at the log's minimum size, a few batches each, so the
    // window is wide enough for whole segments to fall on either side of it.
    let keep = 12;
    assert!(
        broker.retain_hot(keep).unwrap() > 0,
        "premise: something was trimmed"
    );
    let newest = BATCHES - 1;
    // Offsets inside the long window but in sealed segments the short
    // window lets go of.
    for offset in (BATCHES - keep)..(BATCHES - 4) {
        assert!(
            !local(&broker, "ticks", offset),
            "the transient stream still serves offset {offset}, inside a window its class does not keep"
        );
        assert!(
            local(&broker, "features", offset),
            "the derived-state stream lost offset {offset} inside its window"
        );
    }
    assert!(
        local(&broker, "ticks", newest),
        "the newest transient batch is kept"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// R12-FABRIC-7034: a stream whose class is a span (EventAnchored's rolling
/// ninety days) lets go of sealed segments older than the span even when the
/// operator's batch window would keep them, while a count-only class under
/// the same window keeps them — and a segment inside the span stays.
///
/// Mutation: make `age_limit` return `None` for every class (or drop the
/// age block in `retain_hot`) — the anchored stream keeps the old offsets and
/// the first age assertion fails.
#[test]
fn a_time_bounded_stream_drops_sealed_segments_older_than_its_retention() {
    let store = Arc::new(MemoryBlobStore::new());
    let dir = temp_dir("age");
    let manual = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 10, 11)));
    let clock: Arc<dyn Clock> = manual.clone();
    let archiver =
        qip_storage::segment::archive::Archiver::new(store.clone()).with_manifest_index();
    let broker = Broker::open(&dir, clock.clone())
        .unwrap()
        .with_archive_reader(store);
    for (stream, class) in [
        ("anchored", qip_events::RetentionClass::EventAnchored),
        ("features", qip_events::RetentionClass::DerivedState),
    ] {
        declare(&broker, clock.clone(), stream, class, stream == "anchored");
    }
    // Ninety-one days on: the first batches' segments are older than the
    // rolling window. Newer batches seal later, inside it.
    manual.advance(qip_core::Duration::from_days(91));
    for stream in ["anchored", "features"] {
        produce(&broker, stream, BATCHES..BATCHES + 8);
    }
    let window = 10_000; // far wider than the log: count alone trims nothing
    assert!(
        local(&broker, "features", 0),
        "premise: the old offsets are served before retention"
    );
    // Not yet archived: the stream is archive-required, so age alone must
    // not delete a segment nobody could hydrate back.
    assert_eq!(
        broker.retain_hot(window).unwrap(),
        0,
        "an unarchived segment was deleted for its age"
    );
    assert!(local(&broker, "anchored", 0), "premise: still served");
    broker.archive_sealed(&archiver).unwrap();
    // Six sealed segments of four batches were sealed 91 days ago and are
    // archived; the segment sealed after the advance is inside the window.
    // (A fetch cannot tell: it hydrates a deleted segment from the archive.)
    assert_eq!(
        broker.retain_hot(window).unwrap(),
        6,
        "the anchored stream's aged, archived segments were not all removed, or one inside the \
         window was"
    );

    assert!(
        local(&broker, "features", 0),
        "a count-only class lost an offset inside its batch window"
    );
    assert!(
        local(&broker, "anchored", BATCHES + 7),
        "the newest anchored batch was lost"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// R12-FABRIC-7034: the broker's own archive guard holds even where the
/// segment log's guard is switched off, so a single mutation removing the
/// broker guard deletes history and fails this test. A group with no
/// checkpoint reads an archive-required class from the archive; the local
/// copy is removed only once the segment is archived and indexed.
///
/// Mutation: replace `if archive_required` in `Broker::retain` with
/// `if false` — the aged offsets are deleted before archival and the zero /
/// local assertions fail.
#[test]
fn the_brokers_archive_guard_alone_holds_an_unarchived_aged_segment() {
    let store = Arc::new(MemoryBlobStore::new());
    let dir = temp_dir("broker-guard");
    let manual = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 10, 11)));
    let clock: Arc<dyn Clock> = manual.clone();
    let broker = Broker::open(&dir, clock.clone())
        .unwrap()
        .with_archive_reader(store);
    let anchored = policy(RetentionClass::EventAnchored);
    assert!(
        anchored.archive_required(),
        "premise: the class is archived"
    );
    broker
        .declare_stream(
            "anchored",
            1,
            anchored,
            SegmentLogConfig::new(clock)
                // Deliberately off: the broker policy still requires archive.
                .with_archive_required(false)
                .with_roll_after_bytes(1),
        )
        .unwrap();
    broker
        .register_schema("anchored", 1, 1, Shape::of(&1u32).unwrap())
        .unwrap();
    produce(&broker, "anchored", 0..BATCHES);
    manual.advance(qip_core::Duration::from_days(91));
    produce(&broker, "anchored", BATCHES..BATCHES + 8);
    assert_eq!(
        broker.retain_by_policy().unwrap(),
        0,
        "an unarchived segment was deleted for its age"
    );
    for offset in 0..BATCHES {
        assert!(
            local(&broker, "anchored", offset),
            "the broker's archive guard let offset {offset} go before archival"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// R12-FABRIC-7034, owner ruling 2026-11-29: both committed catalogues bound
/// every stream's hot window by its `lag_limit`, and the `Retention::For` and
/// transient arms use the committed lag limits too — a larger operator window
/// is cut to `lag_limit`, a smaller one is kept, and transient keeps one
/// batch. The fixed-span class (`FallbackSeries`) reaches `Retention::For`.
///
/// Mutation: ignore `lag_limit` in `policy_window` (return the operator
/// window or `None`) and the wider-window and no-window assertions fail;
/// drop the transient arm and its assertion fails.
#[test]
fn committed_catalogues_bound_every_stream_and_the_for_and_transient_arms_by_lag_limit() {
    for file in ["streams.local.json", "streams.managed.json"] {
        let path = format!(
            "{}/../../../../infrastructure/event-fabric/{file}",
            env!("CARGO_MANIFEST_DIR")
        );
        let bytes = std::fs::read(&path).expect("premise: the committed catalogue is readable");
        let catalogue = Catalogue::parse(&bytes).expect("the committed catalogue parses");
        assert!(
            !catalogue.streams().is_empty(),
            "{file}: premise: it declares streams"
        );
        for (name, declaration) in catalogue.streams() {
            let policy = &declaration.policy;
            let lag = policy.lag_limit();
            assert!(lag >= 1, "{file}: {name}: lag limit is positive");
            assert_eq!(
                policy_window(policy.retention(), None, lag),
                lag,
                "{file}: {name}: no operator window keeps lag_limit hot"
            );
            assert_eq!(
                policy_window(policy.retention(), Some(lag + 1_000), lag),
                lag,
                "{file}: {name}: a wider operator window trails past lag_limit"
            );
            assert_eq!(
                policy_window(policy.retention(), Some(lag.saturating_sub(1).max(1)), lag),
                lag.saturating_sub(1).max(1),
                "{file}: {name}: a narrower window is not widened to lag_limit"
            );
            // Retention::For (FallbackSeries) and transient arms on this
            // committed catalogue's lag limit.
            assert_eq!(
                policy_window(RetentionClass::FallbackSeries, None, lag),
                lag,
                "{file}: {name}: a fixed-span stream is not bounded by lag_limit"
            );
            assert_eq!(
                policy_window(RetentionClass::FallbackSeries, Some(lag + 1_000), lag),
                lag,
                "{file}: {name}: a fixed-span stream trails past lag_limit"
            );
            assert_eq!(
                policy_window(RetentionClass::Transient, None, lag),
                1,
                "{file}: {name}: a transient stream keeps more than one batch"
            );
            assert_eq!(
                policy_window(RetentionClass::Transient, Some(lag + 1_000), lag),
                1,
                "{file}: {name}: a transient stream trails past its ring"
            );
        }
    }
}
