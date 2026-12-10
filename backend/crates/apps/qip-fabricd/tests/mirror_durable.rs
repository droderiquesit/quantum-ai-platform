//! The mirror's durable checkpoint on one host (ADR 0119 slice 4, local
//! double of the regional Spanner row): what a restarted mirror resumes
//! from, what a corrupt or unwritable position does, and the file
//! `qip event-fabric mirror-lag` reads.
//!
//! Every test asserts its premise first: a position read back after a restart
//! is only evidence if the same mirror, restarted without the directory,
//! would have begun at zero.

#![allow(clippy::unwrap_used, clippy::expect_used)]
// integration tests may unwrap: a panic is the failure report
// Exact comparison is the assertion: every gauge here is a whole count or a
// whole number of seconds off a manual clock, so a tolerance would only let a
// value the mirror computed wrongly pass.
#![allow(clippy::float_cmp)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use qip_core::error::{Error, Result};
use qip_core::{Clock, Duration, ManualClock, Timestamp};
use qip_events::event_fabric::codec::{Batch, MessageType, PayloadCodec, Record, stamp_drain};
use qip_events::event_fabric::policy::{
    AckProfile, Entitlement, Mirroring, Ordering as StreamOrdering, OverloadPolicy, QosClass,
    StreamPolicy, StreamPolicySpec,
};
use qip_events::event_fabric::schema_id::Shape;
use qip_fabricd::mirror::{Mirror, MirrorConfig, MirrorTarget};
use qip_fabricd::telemetry::FabricdTelemetry;
use qip_observability::metrics::Metrics;
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::Broker;

const REGION: &str = "us-east4";
const STREAM: &str = "outcomes.test";
const TARGET_STREAM: &str = "us-east4.outcomes.test";

static DIRS: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let unique = DIRS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-fabricd-mirror-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The policy both sides declare. `Mirroring::None` on the copy as on the
/// source: the policy arm that would select a stream for mirroring is still
/// refused (C8), and this suite does not reach for it.
fn policy() -> StreamPolicy {
    StreamPolicy::new(StreamPolicySpec {
        qos_class: QosClass::P1Outcomes,
        partition_key: "cell".to_string(),
        ordering: StreamOrdering::PerPartition,
        retention: qip_events::RetentionClass::DerivedState,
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

fn broker(label: &str, clock: Arc<dyn Clock>, stream: &str) -> Broker {
    let broker = Broker::open(temp_dir(label), clock.clone()).unwrap();
    broker
        .declare_stream(stream, 1, policy(), SegmentLogConfig::new(clock))
        .unwrap();
    broker
        .register_schema(stream, 1, 1, Shape::of(&1u32).unwrap())
        .unwrap();
    broker
}

/// Produce one batch to the source as cell `cell-a` would, returning the
/// offset the source acknowledged it at.
fn produce(source: &Broker, sequence: u64) -> u64 {
    let mut batch = Batch::new(
        MessageType::Data,
        1,
        1,
        PayloadCodec::CanonicalJson,
        vec![Record {
            event_id: format!("fill-{sequence}"),
            trace_id: None,
            source_timestamp_ns: 1,
            payload: vec![7; 16],
        }],
    )
    .unwrap();
    stamp_drain(&mut batch, "cell-a", 1, sequence);
    source
        .produce_to(STREAM, 0, batch)
        .expect("the source broker answered")
        .expect("the source broker acknowledged the produce")
        .base_offset()
}

/// The link to the target region, with a switch a test can throw. A cut
/// link refuses every produce the way an unreachable peer would: with an
/// error, and without the target ever seeing the batch.
struct Link<'a> {
    target: &'a Broker,
    cut: AtomicBool,
}

impl MirrorTarget for Link<'_> {
    fn produce_copy(&self, stream: &str, partition: u32, batch: Batch) -> Result<u64> {
        if self.cut.load(Ordering::SeqCst) {
            return Err(Error::io("the link to the target region is cut"));
        }
        self.target.produce_copy(stream, partition, batch)
    }
}

fn checkpoint_dir(label: &str) -> PathBuf {
    temp_dir(&format!("checkpoint-{label}"))
}

fn config() -> MirrorConfig {
    MirrorConfig::new([REGION.to_string()], [STREAM.to_string()]).unwrap()
}

fn new_mirror(clock: Arc<dyn Clock>) -> Mirror {
    Mirror::new(
        &config(),
        REGION,
        &BTreeMap::from([(STREAM.to_string(), 1)]),
        clock,
    )
    .unwrap()
}

const FILE: &str = "us-east4.outcomes.test.p0.checkpoint";

/// A restarted mirror resumes from the acknowledged position instead of
/// offset zero, and copies exactly what was committed since.
///
/// Mutation (run, failed, restored): delete the `read_checkpoint` call in
/// `Mirror::with_durable_checkpoints` — the restarted mirror begins at zero
/// and the `next_offset, 3` assertion fails.
#[test]
fn a_restarted_mirror_resumes_from_its_durable_checkpoint_and_copies_only_what_is_new() {
    let clock = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 12, 9)));
    let shared: Arc<dyn Clock> = clock.clone();
    let source = broker("d-source", shared.clone(), STREAM);
    let target = broker("d-target", shared.clone(), TARGET_STREAM);
    let link = Link {
        target: &target,
        cut: AtomicBool::new(false),
    };
    let telemetry = FabricdTelemetry::new(Arc::new(Metrics::new("qip-fabricd")));
    let dir = checkpoint_dir("resume");
    for sequence in 0..3 {
        produce(&source, sequence);
    }
    clock.advance(Duration::from_secs(1));

    let mut first = new_mirror(shared.clone())
        .with_durable_checkpoints(&dir)
        .unwrap();
    let report = first.pass(&source, &link, &telemetry);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(report.copied, 3, "premise: the first mirror copied three");
    drop(first);

    // Premise: without the directory a restarted mirror starts at zero.
    assert_eq!(
        new_mirror(shared.clone())
            .checkpoint(STREAM, 0)
            .unwrap()
            .next_offset,
        0
    );

    let mut second = new_mirror(shared.clone())
        .with_durable_checkpoints(&dir)
        .unwrap();
    assert_eq!(second.checkpoint(STREAM, 0).unwrap().next_offset, 3);
    for sequence in 3..5 {
        produce(&source, sequence);
    }
    let report = second.pass(&source, &link, &telemetry);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(
        (report.copied, report.duplicates),
        (2, 0),
        "the restart re-fetched history instead of resuming"
    );
    assert_eq!(
        target.metadata(TARGET_STREAM, 0).unwrap().high_watermark(),
        5
    );
    let line = std::fs::read_to_string(dir.join(FILE)).unwrap();
    assert!(
        line.starts_with(
            "qip-mirror-checkpoint v1 next_offset=5 source_committed=5 last_batch_hash="
        ),
        "{line}"
    );
}

/// With the link cut the file still states the position and the bound the
/// source last answered, which is what `mirror-lag` computes the lag from.
///
/// Mutation (run, failed, restored): delete the `persist` call in
/// `Mirror::pass` — the file keeps `source_committed=3` and the assertion on
/// `source_committed=5` fails.
#[test]
fn a_cut_link_still_records_the_source_bound_beside_the_position() {
    let clock = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 12, 9)));
    let shared: Arc<dyn Clock> = clock.clone();
    let source = broker("c-source", shared.clone(), STREAM);
    let target = broker("c-target", shared.clone(), TARGET_STREAM);
    let link = Link {
        target: &target,
        cut: AtomicBool::new(false),
    };
    let telemetry = FabricdTelemetry::new(Arc::new(Metrics::new("qip-fabricd")));
    let dir = checkpoint_dir("cut");
    let mut mirror = new_mirror(shared).with_durable_checkpoints(&dir).unwrap();
    for sequence in 0..3 {
        produce(&source, sequence);
    }
    clock.advance(Duration::from_secs(1));
    assert_eq!(mirror.pass(&source, &link, &telemetry).copied, 3);
    link.cut.store(true, Ordering::SeqCst);
    for sequence in 3..5 {
        produce(&source, sequence);
    }
    let cut = mirror.pass(&source, &link, &telemetry);
    assert_eq!(cut.copied, 0, "premise: nothing crossed the cut link");
    let line = std::fs::read_to_string(dir.join(FILE)).unwrap();
    assert!(
        line.starts_with(
            "qip-mirror-checkpoint v1 next_offset=3 source_committed=5 last_batch_hash="
        ),
        "{line}"
    );
}

/// A checkpoint file that exists and does not parse refuses the mirror,
/// whatever way it is broken; a restart from zero would re-send history.
///
/// Mutation (run, failed, restored): make `DurableCheckpoint::decode` accept
/// a missing trailing newline — the `no newline` case stops being refused.
#[test]
fn a_corrupt_checkpoint_file_refuses_construction_in_every_shape() {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 12, 9)));
    let hash = "a".repeat(64);
    let good = format!(
        "qip-mirror-checkpoint v1 next_offset=3 source_committed=5 last_batch_hash={hash}\n"
    );
    let cases = [
        ("no newline", good.trim_end().to_string()),
        ("empty", String::new()),
        ("two lines", format!("{good}{good}")),
        ("wrong version", good.replace("v1", "v2")),
        (
            "signed number",
            good.replace("next_offset=3", "next_offset=+3"),
        ),
        ("bad hash", good.replace(&hash, &"A".repeat(64))),
        (
            "hash at zero",
            good.replace("next_offset=3", "next_offset=0"),
        ),
        ("extra field", good.replace('\n', " x=1\n")),
        (
            "reordered",
            good.replace(
                "next_offset=3 source_committed=5",
                "source_committed=5 next_offset=3",
            ),
        ),
    ];
    // Premise: the unbroken line is accepted, so each refusal below is the
    // breakage and not the format.
    let dir = checkpoint_dir("corrupt-ok");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(FILE), &good).unwrap();
    assert!(
        new_mirror(clock.clone())
            .with_durable_checkpoints(&dir)
            .is_ok()
    );
    for (name, content) in cases {
        let dir = checkpoint_dir(&format!("corrupt-{}", name.replace(' ', "-")));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), content).unwrap();
        let refused = new_mirror(clock.clone()).with_durable_checkpoints(&dir);
        assert!(refused.is_err(), "{name} was accepted");
    }
}

/// A checkpoint write that fails fails the lane and leaves the in-memory
/// position behind the target, so nothing claims a position no restart could
/// recover; the re-send once the directory is back is answered as a
/// duplicate and the target never holds a record twice.
///
/// Mutation (run, failed, restored): drop the `?` on `write_checkpoint` in
/// `copy` (`.ok()`) — the lane carries on past the failed write, all three copies
/// reach the target and the `high_watermark, 1` premise assertion fails.
#[test]
fn a_checkpoint_write_failure_fails_the_lane_and_the_position_does_not_advance() {
    let clock = Arc::new(ManualClock::new(Timestamp::from_civil(2026, 12, 9)));
    let shared: Arc<dyn Clock> = clock.clone();
    let source = broker("w-source", shared.clone(), STREAM);
    let target = broker("w-target", shared.clone(), TARGET_STREAM);
    let link = Link {
        target: &target,
        cut: AtomicBool::new(false),
    };
    let telemetry = FabricdTelemetry::new(Arc::new(Metrics::new("qip-fabricd")));
    let dir = checkpoint_dir("unwritable");
    let mut mirror = new_mirror(shared).with_durable_checkpoints(&dir).unwrap();
    for sequence in 0..3 {
        produce(&source, sequence);
    }
    clock.advance(Duration::from_secs(1));
    // The directory becomes a regular file: every write under it fails.
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::fs::write(&dir, b"not a directory").unwrap();
    let report = mirror.pass(&source, &link, &telemetry);
    assert!(
        !report.failures.is_empty(),
        "the write failure was swallowed"
    );
    assert_eq!(
        target.metadata(TARGET_STREAM, 0).unwrap().high_watermark(),
        1,
        "premise: the first copy reached the target before the write failed"
    );
    assert_eq!(
        mirror.checkpoint(STREAM, 0).unwrap().next_offset,
        0,
        "the position advanced past a write that failed"
    );
    std::fs::remove_file(&dir).unwrap();
    let report = mirror.pass(&source, &link, &telemetry);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert_eq!(
        target.metadata(TARGET_STREAM, 0).unwrap().high_watermark(),
        3
    );
    assert_eq!(mirror.checkpoint(STREAM, 0).unwrap().next_offset, 3);
}
