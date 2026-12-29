//! `qip-fabricd` driven the way a deployment would drive it: the real
//! composition (`qip_fabricd::start_with_archive`, which `main` calls through
//! `start`), two real listeners on loopback, and the client SDK's production
//! transport, producer and consumer on the other end of a real socket.
//!
//! Before this file the SDK had only ever spoken to scripted transports and
//! the broker library had only ever been called directly. Each was proven
//! and they did not fit. Joining them found five disagreements, each of
//! which is fixed in the libraries and held here by a test whose mutation
//! restores the old behaviour and fails:
//!
//! * a producer sequence the broker counts per record and the SDK counted
//!   per batch, so the batch after any multi-record batch was refused;
//! * a consumer offset the broker counts per batch and the SDK counted per
//!   record, so the batches after a multi-record batch were skipped;
//! * a producer's sequence, which the broker carries across epochs and the
//!   SDK reset to zero, so a restarted producer was refused for good;
//! * a cell identity the grant schema writes `reflex:<cell>`, which the
//!   identities file refused to load;
//! * `archived_through`, an exclusive bound the SDK's quorum wait compared
//!   with `>=`, so a P0 or P1 batch was reported safe one segment early —
//!   and with nothing sealing a quiet partition's segment by age, safe was
//!   never reached honestly at all.
//!
//! Every existing suite passed throughout, because every one of them used
//! one-record batches at offsets where the two counts agree.
//!
//! Nothing here places, amends or cancels an order. The fabric stores and
//! serves batches of bytes other processes wrote.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration as StdDuration, Instant};

use qip_core::error::Result;
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::{Duration, SystemClock};
use qip_events::event_fabric::codec::{
    Batch, ContentHash, DecodeOutcome, MessageType, PayloadCodec, Record, stamp_drain,
};
use qip_events::event_fabric::policy::{BATCH_SCHEMA_VERSION, QosClass};
use qip_events::event_fabric::schema_id::Shape;
use qip_fabricd::config::Config;
use qip_fabricd::{Running, start_with_archive};
use qip_storage::segment::archive::{ARCHIVE_SEGMENT_PREFIX, ArchiveReader};
use qip_storage::{BlobStore, MemoryBlobStore};
use qip_streaming::event_fabric::partition::partition_for;
use qip_transport::breaker::BreakerPolicy;
use qip_transport::event_fabric::auth::BearerToken;
use qip_transport::event_fabric::consumer::{Consumer, ConsumerConfig, SubscriptionEvent};
use qip_transport::event_fabric::producer::{Producer, ProducerConfig};
use qip_transport::event_fabric::protocol::{
    AdminIsolateRequest, AdminReleaseRequest, FetchRequest, MetadataRequest, ProduceRequest,
    ProducerInitRequest, Refusal, Request, Response,
};
use qip_transport::event_fabric::transport::{FabricTransport, HttpTransport, Timeouts};
use qip_transport::http::{ClientLimits, HttpClient};
use qip_transport::retry::{RetryPolicy, ThreadSleeper};

// --- the catalogue this suite serves ------------------------------------------

const CONTROL: &str = "control.test";
const OUTCOMES: &str = "outcomes.test";
const JOURNAL: &str = "journal.test";
const RESEARCH: &str = "research.test";
const TELEMETRY: &str = "telemetry.test";

const CELL_A: &str = "reflex:cell-a";
// A cell whose key routes to a different partition than `cell-a`'s under four
// partitions; the isolation test asserts that premise before relying on it.
const CELL_B: &str = "reflex:cell-d";
const CONTROLLER: &str = "release-controller";
const AUDITOR: &str = "auditor";
const OPERATOR: &str = "operator";
const RESEARCHER: &str = "researcher";
/// An ambient or development agent, by the grant schema's own prefix.
const AGENT: &str = "agent:research-1";

const IDENTITIES: [&str; 7] = [
    CELL_A, CELL_B, CONTROLLER, AUDITOR, OPERATOR, RESEARCHER, AGENT,
];

const PARTITIONS: u32 = 4;

/// How long something that should happen may take on a loaded machine. Only
/// ever the bound on a wait for a condition that is expected to come.
const EVENTUALLY: StdDuration = StdDuration::from_secs(60);

fn stream_json(name: &str, class: &str, retention: &str, overload: &str, ack: &str) -> String {
    format!(
        r#"{{"name":"{name}","qos_class":"{class}","partition_key":"cell",
            "ordering":"per_partition","retention":"{retention}","replication_factor":1,
            "mirroring":"none","overload_policy":"{overload}","ack_profile":"{ack}",
            "byte_quota_per_producer":67108864,"message_quota_per_producer":1000000,
            "lag_limit":1000000,"entitlement_dataset":"qip-test","entitlement_usage":"research",
            "seal_age_ms":20,"peak_bytes_per_second":1048576,"topics":[]}}"#
    )
}

/// The grants every test starts from, as `(identity, stream, permission,
/// key scope)`. The researcher holds research and nothing else, which is the
/// premise FABRIC-018's check starts from.
fn base_grants() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let mut grants = vec![
        (CELL_A, JOURNAL, "produce", "own_key"),
        (CELL_A, OUTCOMES, "produce", "own_key"),
        (CELL_A, CONTROL, "consume", "own_key"),
        (CELL_B, JOURNAL, "produce", "own_key"),
        (CONTROLLER, CONTROL, "produce", "any"),
        (RESEARCHER, RESEARCH, "produce", "any"),
        (RESEARCHER, RESEARCH, "consume", "any"),
        (AGENT, RESEARCH, "produce", "any"),
        (AGENT, TELEMETRY, "produce", "any"),
    ];
    for stream in [CONTROL, OUTCOMES, JOURNAL, RESEARCH, TELEMETRY] {
        grants.push((AUDITOR, stream, "consume", "any"));
        grants.push((OPERATOR, stream, "admin", "any"));
    }
    grants
}

fn catalogue_json(grants: &[(&str, &str, &str, &str)], journal_ack: &str) -> String {
    let streams = [
        stream_json(
            CONTROL,
            "p0_control",
            "irreplaceable",
            "refuse_producer",
            "archived",
        ),
        stream_json(
            OUTCOMES,
            "p1_outcomes",
            "irreplaceable",
            "refuse_producer",
            "archived",
        ),
        stream_json(
            JOURNAL,
            "p2_market_journal",
            "event_anchored",
            "throttle_with_gap",
            journal_ack,
        ),
        stream_json(
            RESEARCH,
            "p3_research",
            "episodic",
            "allow_backlog",
            "leader_only",
        ),
        stream_json(
            TELEMETRY,
            "p4_telemetry",
            "derived_state",
            "sample_or_shed",
            "none",
        ),
    ]
    .join(",");
    let grants = grants
        .iter()
        .map(|(identity, stream, permission, scope)| {
            format!(
                r#"{{"identity":"{identity}","stream":"{stream}","permission":"{permission}","key_scope":"{scope}"}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(r#"{{"streams":[{streams}],"grants":[{grants}]}}"#)
}

/// A token for `identity` at the broker numbered `fabric`: long enough and
/// inside the bearer alphabet. A fixture string in a test, not a credential
/// for anything.
///
/// Different for every broker this suite starts, because the tests run in
/// parallel on kernel-assigned ports: a port one test's broker released can
/// be the port another's is given a moment later, and a client still holding
/// the old address must be refused there rather than answered by a stranger.
fn token(fabric: u64, identity: &str) -> String {
    format!(
        "fixture-token-{fabric}-for-{}-000000000000000000000000",
        identity.replace(':', "-")
    )
}

// --- the fixture ----------------------------------------------------------------

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

/// A blob store whose `put` can be made to block, standing in for an object
/// store that has stopped answering.
#[derive(Debug)]
struct GatedStore {
    inner: MemoryBlobStore,
    open: Mutex<bool>,
    changed: Condvar,
    /// Puts that have arrived, whether or not they have been let through.
    arrived: AtomicU64,
}

impl GatedStore {
    fn new() -> Self {
        Self {
            inner: MemoryBlobStore::new(),
            open: Mutex::new(true),
            changed: Condvar::new(),
            arrived: AtomicU64::new(0),
        }
    }

    fn set_open(&self, open: bool) {
        *self.open.lock().unwrap() = open;
        self.changed.notify_all();
    }
}

impl BlobStore for GatedStore {
    fn put(&self, key: &str, bytes: Vec<u8>) -> Result<()> {
        self.arrived.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.changed.wait(open).unwrap();
        }
        drop(open);
        self.inner.put(key, bytes)
    }
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        self.inner.get(key)
    }
    fn delete(&self, key: &str) -> Result<bool> {
        self.inner.delete(key)
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>> {
        self.inner.list(prefix)
    }
}

struct Fabric {
    number: u64,
    root: PathBuf,
    config: Config,
    archive: Arc<GatedStore>,
    running: Option<Running>,
}

impl Fabric {
    fn start(label: &str) -> Self {
        Self::start_with(label, &catalogue_json(&base_grants(), "leader_only"))
            .expect("the suite's own catalogue starts a broker")
    }

    fn start_with(label: &str, catalogue: &str) -> Result<Self> {
        Self::start_configured(label, catalogue, &[])
    }

    /// [`Self::start_with`], with further configuration variables on top.
    fn start_configured(label: &str, catalogue: &str, extra: &[(&str, &str)]) -> Result<Self> {
        Self::start_configured_on(label, catalogue, extra, false)
    }

    /// A broker whose archive is the Cloud Storage bucket `endpoint` serves,
    /// selected through configuration and opened by `start` as `main` opens
    /// it, not handed a store through the test seam.
    fn start_on_bucket(label: &str, endpoint: &str, token_file: &str) -> Result<Self> {
        Self::start_configured_on(
            label,
            &catalogue_json(&base_grants(), "leader_only"),
            &[
                (qip_fabricd::config::ARCHIVE_BUCKET, "qip-landing-test"),
                (qip_fabricd::config::ARCHIVE_PREFIX, "fabricd-0"),
                (qip_storage::gcp::ENDPOINT_VARIABLE, endpoint),
                (qip_storage::gcp::TOKEN_FILE_VARIABLE, token_file),
            ],
            true,
        )
    }

    /// [`Self::start_on_bucket`] with a second, locked archive bucket beside
    /// the landing (R12-DATA-8125), under its own prefix so the fake bucket,
    /// which keys objects by name alone, can tell the two copies apart.
    fn start_on_bucket_with_locked(label: &str, endpoint: &str, token_file: &str) -> Result<Self> {
        Self::start_configured_on(
            label,
            &catalogue_json(&base_grants(), "leader_only"),
            &[
                (qip_fabricd::config::ARCHIVE_BUCKET, "qip-landing-test"),
                (qip_fabricd::config::ARCHIVE_PREFIX, "fabricd-0"),
                (
                    qip_fabricd::config::LOCKED_ARCHIVE_BUCKET,
                    "qip-locked-test",
                ),
                (qip_fabricd::config::LOCKED_ARCHIVE_PREFIX, "locked-0"),
                (qip_storage::gcp::ENDPOINT_VARIABLE, endpoint),
                (qip_storage::gcp::TOKEN_FILE_VARIABLE, token_file),
            ],
            true,
        )
    }

    /// [`Self::start_configured`]. With `bucket` set the directory archive is
    /// left out of the configuration and no store is passed through the
    /// seam, so the broker archives to whatever the configuration names.
    fn start_configured_on(
        label: &str,
        catalogue: &str,
        extra: &[(&str, &str)],
        bucket: bool,
    ) -> Result<Self> {
        let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "qip-fabricd-{label}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("streams.json"), catalogue).unwrap();
        let identities = IDENTITIES
            .iter()
            .map(|identity| {
                format!(
                    "{identity} {}\n",
                    qip_core::hash::sha256_hex(token(unique, identity).as_bytes())
                )
            })
            .collect::<String>();
        std::fs::write(root.join("identities"), identities).unwrap();

        let mut variables: BTreeMap<String, String> = [
            (qip_fabricd::config::DATA_DIR, root.join("data")),
            (qip_fabricd::config::CATALOGUE, root.join("streams.json")),
            (
                qip_fabricd::config::IDENTITIES_FILE,
                root.join("identities"),
            ),
            (qip_fabricd::config::ARCHIVE_DIR, root.join("archive")),
        ]
        .into_iter()
        .map(|(name, path)| (name.to_string(), path.display().to_string()))
        .chain(
            [
                (qip_fabricd::config::LISTEN, "127.0.0.1:0"),
                (qip_fabricd::config::HEALTH_LISTEN, "127.0.0.1:0"),
                (qip_fabricd::config::PARTITIONS, "4"),
                // The smallest segment the log allows, so a handful of
                // batches seals one.
                (qip_fabricd::config::SEGMENT_BYTES, "4096"),
                (qip_fabricd::config::HOUSEKEEPING_MS, "20"),
                // ADR 0112: an in-process broker that owns both ends of its
                // socket, so plaintext, which only `local` admits.
                (qip_fabricd::config::DEPLOYMENT, "local"),
                (qip_transport::tls::TLS_MODE_VARIABLE, "plaintext"),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_string(), value.to_string())),
        )
        .chain(
            extra
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string())),
        )
        .collect();
        if bucket {
            variables.remove(qip_fabricd::config::ARCHIVE_DIR);
        }
        let archive = Arc::new(GatedStore::new());
        let seam: Option<Arc<dyn BlobStore>> = if bucket { None } else { Some(archive.clone()) };
        let started = Config::parse(&variables).and_then(|config| {
            let running = start_with_archive(&config, Arc::new(SystemClock), seam)?;
            Ok((config, running))
        });
        let (config, running) = match started {
            Ok(started) => started,
            Err(error) => {
                let _ = std::fs::remove_dir_all(&root);
                return Err(error);
            }
        };
        Ok(Self {
            number: unique,
            root,
            config,
            archive,
            running: Some(running),
        })
    }

    fn running(&self) -> &Running {
        self.running.as_ref().expect("the broker is running")
    }

    /// Stop the process's threads and start it again on the same
    /// directories: a new leader epoch over the same partitions.
    fn restart(&mut self) {
        self.running.take().expect("running").stop();
        self.running = Some(
            start_with_archive(
                &self.config,
                Arc::new(SystemClock),
                Some(self.archive.clone()),
            )
            .expect("a broker restarts on the directories it just released"),
        );
    }

    /// [`Self::restart`] after the data directory is deleted: the same
    /// archive, a new empty disk.
    fn restart_on_an_empty_disk(&mut self) {
        self.running.take().expect("running").stop();
        std::fs::remove_dir_all(&self.config.data_dir).expect("the data directory is removed");
        assert!(
            !self.config.data_dir.exists(),
            "premise: the restarted broker finds no local segment"
        );
        self.running = Some(
            start_with_archive(
                &self.config,
                Arc::new(SystemClock),
                Some(self.archive.clone()),
            )
            .expect("a broker starts on an empty disk beside its archive"),
        );
    }

    fn transport(&self, identity: &str) -> HttpTransport {
        HttpTransport::new(
            format!("http://{}", self.running().address()),
            BearerToken::new(token(self.number, identity)).unwrap(),
        )
    }

    fn call(&self, identity: &str, request: Request) -> Result<Response> {
        self.transport(identity).call(request, timeouts())
    }

    fn producer(&self, identity: &str, stream: &str, partition: u32, class: QosClass) -> Producer {
        Producer::new(ProducerConfig {
            transport: Box::new(self.transport(identity)),
            stream: stream.to_string(),
            partition,
            producer_id: identity.to_string(),
            qos_class: class,
            ack_profile: class.ack_floor(),
            retry_policy: patient(),
            breaker_policy: BreakerPolicy::default(),
            clock: Arc::new(SystemClock),
            sleeper: Arc::new(ThreadSleeper),
            retry_seed: 7,
            breaker_seed: 7,
            timeouts: timeouts(),
        })
        .unwrap()
    }

    fn consumer(&self, identity: &str, stream: &str, partition: u32, group: &str) -> Consumer {
        self.consumer_with_credit(identity, stream, partition, group, 1024 * 1024)
    }

    /// A consumer whose every fetch carries `credit` bytes of credit. One
    /// byte of credit is answered with exactly one batch — the broker always
    /// serves at least one — so the consumer has to ask for every offset
    /// itself instead of being handed several batches in one answer.
    fn consumer_with_credit(
        &self,
        identity: &str,
        stream: &str,
        partition: u32,
        group: &str,
        credit: u32,
    ) -> Consumer {
        Consumer::new(ConsumerConfig {
            transport: Box::new(self.transport(identity)),
            stream: stream.to_string(),
            partition,
            group_id: group.to_string(),
            retry_policy: RetryPolicy {
                max_attempts: 1,
                ..RetryPolicy::default()
            },
            breaker_policy: BreakerPolicy::default(),
            clock: Arc::new(SystemClock),
            sleeper: Arc::new(ThreadSleeper),
            retry_seed: 9,
            breaker_seed: 9,
            timeouts: timeouts(),
            fetch_credit_bytes: credit,
        })
        .unwrap()
    }

    fn health(&self, path: &str) -> (u16, String) {
        let response = HttpClient::new(ClientLimits::default())
            .get(&format!("http://{}{path}", self.running().health_address()))
            .expect("the health listener answers");
        (
            response.status,
            String::from_utf8_lossy(&response.body).to_string(),
        )
    }
}

impl Drop for Fabric {
    fn drop(&mut self) {
        // Let a stalled archive go, or the housekeeping thread never joins.
        self.archive.set_open(true);
        if let Some(running) = self.running.take() {
            running.stop();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn timeouts() -> Timeouts {
    Timeouts::new(
        StdDuration::from_secs(10),
        StdDuration::from_secs(60),
        StdDuration::from_secs(60),
    )
}

/// A retry policy that polls for up to a minute, far longer than any test
/// holds the archive stalled, so a wait that ends early ended because it was
/// answered and not because its budget ran out on a loaded machine: what a quorum
/// producer's wait for `archived_through` needs against a real archiver.
fn patient() -> RetryPolicy {
    RetryPolicy {
        max_attempts: 3000,
        initial_backoff: Duration::from_millis(20),
        max_backoff: Duration::from_millis(20),
        multiplier: 1,
        jitter_basis_points: 0,
    }
}

fn own_partition(identity: &str) -> u32 {
    partition_for(identity.strip_prefix("reflex:").unwrap(), PARTITIONS).unwrap()
}

/// A batch of `payloads.len()` records for a stream of `class`, as a writer
/// builds it: not yet stamped by a drain.
fn batch_of(class: QosClass, tag: &str, payloads: &[Vec<u8>]) -> Batch {
    let records = payloads
        .iter()
        .enumerate()
        .map(|(index, payload)| Record {
            event_id: format!("{tag}-{index}"),
            trace_id: None,
            source_timestamp_ns: 1_700_000_000_000_000_000 + index as i64,
            payload: payload.clone(),
        })
        .collect();
    Batch::new(
        MessageType::Data,
        class.batch_schema_id(),
        BATCH_SCHEMA_VERSION,
        PayloadCodec::CanonicalJson,
        records,
    )
    .unwrap()
}

fn payloads_of(batch: &Batch) -> Vec<Vec<u8>> {
    batch.records.iter().map(|r| r.payload.clone()).collect()
}

/// Every batch a fetch response carries, in order.
fn decode_all(hex: &str) -> Vec<Batch> {
    let bytes = qip_core::hash::from_hex(hex).expect("a fetch answers with hex");
    let mut batches = Vec::new();
    let mut rest = bytes.as_slice();
    while !rest.is_empty() {
        let DecodeOutcome::Complete(batch) = Batch::decode(rest).expect("a fetched batch decodes")
        else {
            panic!("a fetch never answers with a torn batch");
        };
        let consumed = batch.encode().unwrap().len();
        batches.push(batch);
        rest = &rest[consumed..];
    }
    batches
}

fn fetch_all(fabric: &Fabric, identity: &str, stream: &str, partition: u32) -> Vec<Batch> {
    let mut batches: Vec<Batch> = Vec::new();
    loop {
        let offset = batches.len() as u64;
        let Response::Fetch(fetched) = fabric
            .call(
                identity,
                Request::Fetch(FetchRequest {
                    stream: stream.to_string(),
                    partition,
                    offset,
                    max_bytes: 1024 * 1024,
                }),
            )
            .unwrap()
        else {
            panic!("a granted fetch is answered with a fetch");
        };
        let more = decode_all(fetched.batches());
        if more.is_empty() {
            return batches;
        }
        batches.extend(more);
    }
}

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + EVENTUALLY;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        std::thread::sleep(StdDuration::from_millis(10));
    }
}

fn refusal_of(response: Response) -> Refusal {
    match response {
        Response::Refused(refusal) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn metadata(fabric: &Fabric, identity: &str, stream: &str, partition: u32) -> (u64, u64, u64) {
    match fabric
        .call(
            identity,
            Request::Metadata(MetadataRequest {
                stream: stream.to_string(),
                partition,
            }),
        )
        .unwrap()
    {
        Response::Metadata(m) => (m.leader_epoch(), m.high_watermark(), m.archived_through()),
        other => panic!("expected metadata, got {other:?}"),
    }
}

// --- FABRIC-015 / the SDK seam --------------------------------------------------

/// The SDK's producer and consumer, over the production HTTP transport,
/// exchange batches of more than one record through the serving broker.
///
/// The failure this prevents was in the tree: both libraries passed their
/// own suites, every one of which used one-record batches, where a record
/// count and a batch count are the same number. After a three-record batch
/// at offset 0 the SDK advanced its sequence by one and the broker by three,
/// so the next batch was refused as behind the deduplication window; and a
/// consumer that received offset 0 asked next for offset 3.
///
/// Mutation (run, failed, restored): `Consumer::advance_past` back to
/// `base_offset + records.len()` — `next_offset` is 3 after the first batch,
/// not 1. And `Producer::send` advancing its sequence by one — batch 1 is
/// refused, "behind the deduplication window".
#[test]
fn the_sdk_and_the_served_broker_agree_on_sequences_and_offsets_for_multi_record_batches() {
    let fabric = Fabric::start("sdk");
    let (status, body) = fabric.health("/healthz");
    assert_eq!(status, 200, "premise: the broker reports ready: {body}");

    let partition = own_partition(CELL_A);
    let sent: Vec<Vec<Vec<u8>>> = vec![
        vec![b"a0".to_vec(), b"a1".to_vec(), b"a2".to_vec()],
        vec![b"b0".to_vec(), b"b1".to_vec()],
        vec![b"c0".to_vec()],
    ];
    assert!(
        sent.iter().any(|records| records.len() > 1),
        "premise: at least one batch carries more than one record"
    );

    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    for (index, records) in sent.iter().enumerate() {
        let ack = producer
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("b{index}"),
                records,
            ))
            .unwrap_or_else(|error| panic!("batch {index} was not acknowledged: {error}"));
        assert_eq!(
            ack.base_offset(),
            index as u64,
            "offsets are dense, one per batch"
        );
    }

    // One byte of credit, so each answer carries one batch and the consumer
    // must compute every next offset itself. With a large credit the broker
    // hands over all three batches in one answer and the consumer never asks
    // for a second offset at all — which is how this assertion first passed
    // against a consumer that still advanced by the record count.
    let mut consumer = fabric.consumer_with_credit(AUDITOR, JOURNAL, partition, "audit", 1);
    consumer.join().unwrap();
    let first = consumer
        .fetch()
        .unwrap()
        .expect("the first batch is delivered");
    assert_eq!(
        first.batch.records.len(),
        3,
        "premise: a three-record batch"
    );
    assert_eq!(
        consumer.next_offset(),
        1,
        "after a three-record batch at offset 0 the next offset is 1, not 3"
    );
    let mut delivered = vec![payloads_of(&first.batch)];
    while let Some(fetched) = consumer.fetch().unwrap() {
        delivered.push(payloads_of(&fetched.batch));
    }
    assert_eq!(
        delivered, sent,
        "every batch is delivered once, in append order"
    );
    assert_eq!(consumer.next_offset(), 3);
}

// --- FABRIC-006 -----------------------------------------------------------------

/// A sequence of records acknowledged on each durable class is replayed
/// byte for byte, in order, by a fresh consumer after the broker restarts —
/// and a restarted producer continues its stream instead of being refused.
///
/// The second half is the failure this prevents and it has happened: the
/// broker carries a producer's sequence across epochs (ADR 0100 §4) and the
/// SDK reset it to zero on `init`, so a producer that restarted after
/// writing anything had its next batch refused as behind the window, for
/// good. P0 and P1 here are produced on a quorum acknowledgement, so this
/// also needs the broker to seal a quiet partition's segment by age and
/// archive it; before `Broker::seal_aged` those two sends never returned.
///
/// Mutation (run, failed, restored): the `producers/init` handler answering
/// `next_sequence: 0` — the post-restart send is refused.
#[test]
fn a_restarted_broker_replays_every_durable_class_byte_for_byte_and_a_restarted_producer_continues()
{
    let mut fabric = Fabric::start("replay");
    let own = own_partition(CELL_A);
    let cases: [(&str, &str, u32, QosClass); 4] = [
        (CONTROLLER, CONTROL, 0, QosClass::P0Control),
        (CELL_A, OUTCOMES, own, QosClass::P1Outcomes),
        (CELL_A, JOURNAL, own, QosClass::P2MarketJournal),
        (RESEARCHER, RESEARCH, 1, QosClass::P3Research),
    ];
    let (epoch_before, _, _) = metadata(&fabric, AUDITOR, JOURNAL, own);

    let mut acknowledged: BTreeMap<&str, Vec<Vec<Vec<u8>>>> = BTreeMap::new();
    for (identity, stream, partition, class) in cases {
        let mut producer = fabric.producer(identity, stream, partition, class);
        producer.init().unwrap();
        for index in 0..3u8 {
            let records = vec![vec![index; 600], vec![index + 100; 600]];
            let ack = producer
                .send(batch_of(class, &format!("{stream}-{index}"), &records))
                .unwrap_or_else(|error| panic!("{stream} batch {index}: {error}"));
            if class.ack_floor() == qip_events::event_fabric::policy::AckProfile::Archived {
                assert!(
                    ack.archived_through() > ack.base_offset(),
                    "{stream}: a quorum acknowledgement covers the batch it acknowledges"
                );
            }
            acknowledged.entry(stream).or_default().push(records);
        }
    }
    assert_eq!(
        acknowledged.len(),
        4,
        "premise: four durable classes were written"
    );

    fabric.restart();
    let (epoch_after, _, _) = metadata(&fabric, AUDITOR, JOURNAL, own);
    assert!(
        epoch_after > epoch_before,
        "premise: this is a new broker incarnation ({epoch_before} then {epoch_after})"
    );

    for (_, stream, partition, _) in cases {
        let replayed: Vec<Vec<Vec<u8>>> = fetch_all(&fabric, AUDITOR, stream, partition)
            .iter()
            .map(payloads_of)
            .collect();
        assert_eq!(
            replayed, acknowledged[stream],
            "{stream}: a fresh consumer replays what was acknowledged, in order"
        );
    }

    // The producer restarts too: a new `Producer` under the same id.
    let mut producer = fabric.producer(CELL_A, JOURNAL, own, QosClass::P2MarketJournal);
    let epoch = producer.init().unwrap();
    assert!(epoch > 1, "the restarted producer fences its predecessor");
    let ack = producer
        .send(batch_of(
            QosClass::P2MarketJournal,
            "after-restart",
            &[b"later".to_vec()],
        ))
        .expect("a restarted producer continues its dense stream");
    assert_eq!(
        ack.base_offset(),
        3,
        "appended after what the log already held"
    );
}

// --- FABRIC-018 -----------------------------------------------------------------

/// Every produce, consume and admin request is authorised against the
/// catalogue's grants for the verified identity, and a grant added to the
/// catalogue is honoured by the running process.
///
/// Asserts its premise first: the researcher *can* use the one stream it is
/// granted, so the refusals below are the ACL and not a broker that refuses
/// everything.
///
/// Mutation (run, failed, restored): `Service::refuse_unless_granted`
/// answering `Ok(None)` unconditionally — the researcher's produce to P1 is
/// acknowledged.
#[test]
fn an_identity_is_refused_whatever_its_grants_do_not_cover_until_the_catalogue_grants_it() {
    let fabric = Fabric::start("acl");
    let (epoch, _, _) = metadata(&fabric, AUDITOR, CONTROL, 0);

    let mut granted = fabric.producer(RESEARCHER, RESEARCH, 0, QosClass::P3Research);
    granted.init().unwrap();
    granted
        .send(batch_of(QosClass::P3Research, "r", &[b"finding".to_vec()]))
        .expect("premise: the researcher may produce to the stream it is granted");

    // Produce, consume and admin on streams it holds no grant on.
    let init = |stream: &str| {
        Request::ProducerInit(ProducerInitRequest {
            stream: stream.to_string(),
            partition: 0,
            producer_id: RESEARCHER.to_string(),
        })
    };
    assert_eq!(
        refusal_of(fabric.call(RESEARCHER, init(OUTCOMES)).unwrap()),
        Refusal::AclDenied
    );
    let mut forged = batch_of(QosClass::P1Outcomes, "forged", &[b"fill".to_vec()]);
    stamp_drain(&mut forged, RESEARCHER, 1, 0);
    let produce = Request::Produce(
        ProduceRequest::new(
            OUTCOMES,
            0,
            qip_core::hash::to_hex(&forged.encode().unwrap()),
        )
        .unwrap(),
    );
    assert_eq!(
        refusal_of(fabric.call(RESEARCHER, produce).unwrap()),
        Refusal::AclDenied
    );
    let fetch_control = || {
        Request::Fetch(FetchRequest {
            stream: CONTROL.to_string(),
            partition: 0,
            offset: 0,
            max_bytes: 4096,
        })
    };
    assert_eq!(
        refusal_of(fabric.call(RESEARCHER, fetch_control()).unwrap()),
        Refusal::AclDenied
    );
    let isolate = Request::AdminIsolate(AdminIsolateRequest {
        stream: RESEARCH.to_string(),
        partition: 0,
        operator: RESEARCHER.to_string(),
        reason: "mine".to_string(),
    });
    assert_eq!(
        refusal_of(fabric.call(RESEARCHER, isolate).unwrap()),
        Refusal::AclDenied,
        "a produce grant on a stream is not an admin grant on it"
    );
    assert_eq!(
        fetch_all(&fabric, AUDITOR, OUTCOMES, 0).len(),
        0,
        "nothing the researcher was refused reached the P1 stream"
    );

    // A cell may write its own key's partition and no other.
    let own = own_partition(CELL_A);
    let other = (0..PARTITIONS).find(|p| *p != own).unwrap();
    let cell_init = |partition: u32| {
        Request::ProducerInit(ProducerInitRequest {
            stream: JOURNAL.to_string(),
            partition,
            producer_id: CELL_A.to_string(),
        })
    };
    assert!(matches!(
        fabric.call(CELL_A, cell_init(own)).unwrap(),
        Response::ProducerInit(_)
    ));
    assert_eq!(
        refusal_of(fabric.call(CELL_A, cell_init(other)).unwrap()),
        Refusal::KeyOutOfScope
    );

    // A token the identities file does not hold is not an identity at all.
    let stranger = HttpTransport::new(
        format!("http://{}", fabric.running().address()),
        BearerToken::new("an-unknown-token-000000000000000000000000".to_string()).unwrap(),
    )
    .call(fetch_control(), timeouts())
    .expect_err("an unrecognised token is not answered");
    assert!(stranger.to_string().contains("401"), "{stranger}");

    // Grant the researcher the P0 stream in the catalogue, and nothing else
    // changes: same process, same leader epoch, no restart.
    let mut grants = base_grants();
    grants.push((RESEARCHER, CONTROL, "consume", "any"));
    std::fs::write(
        &fabric.config.catalogue,
        catalogue_json(&grants, "leader_only"),
    )
    .unwrap();
    wait_until("the running broker honours the new grant", || {
        matches!(
            fabric.call(RESEARCHER, fetch_control()).unwrap(),
            Response::Fetch(_)
        )
    });
    assert_eq!(
        metadata(&fabric, AUDITOR, CONTROL, 0).0,
        epoch,
        "the grant was honoured by the same broker incarnation, not by a restart"
    );
    assert_eq!(
        refusal_of(fabric.call(RESEARCHER, init(CONTROL)).unwrap()),
        Refusal::AclDenied,
        "a consume grant is not a produce grant"
    );
}

// --- FABRIC-024 -----------------------------------------------------------------

/// A batch naming a schema the stream never registered is refused at
/// produce and no consumer receives it; and an incompatible registration is
/// refused by the running broker's registry.
///
/// Mutation (run, failed, restored): `Broker::produce_to` skipping
/// `require_registered_schema` — the batch is acknowledged and fetched.
#[test]
fn an_unregistered_schema_is_refused_before_any_consumer_can_fetch_it() {
    let fabric = Fabric::start("schema");
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of(
            QosClass::P2MarketJournal,
            "ok",
            &[b"registered".to_vec()],
        ))
        .expect("premise: a batch under the stream's registered schema is accepted");

    let mut unregistered = Batch::new(
        MessageType::Data,
        99,
        BATCH_SCHEMA_VERSION,
        PayloadCodec::CanonicalJson,
        vec![Record {
            event_id: "x".to_string(),
            trace_id: None,
            source_timestamp_ns: 1,
            payload: b"unregistered".to_vec(),
        }],
    )
    .unwrap();
    stamp_drain(&mut unregistered, CELL_A, producer.epoch().unwrap(), 1);
    let request = Request::Produce(
        ProduceRequest::new(
            JOURNAL,
            partition,
            qip_core::hash::to_hex(&unregistered.encode().unwrap()),
        )
        .unwrap(),
    );
    assert_eq!(
        refusal_of(fabric.call(CELL_A, request).unwrap()),
        Refusal::SchemaRefused
    );
    let fetched = fetch_all(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(fetched.len(), 1, "only the registered batch is fetchable");
    assert_eq!(payloads_of(&fetched[0]), vec![b"registered".to_vec()]);

    // The registry itself, reached directly rather than through CI: a
    // registration that retypes the stream's shape under the same version is
    // refused, and the same shape under a bumped version is admitted.
    let broker = fabric.running().service().broker();
    let id = QosClass::P2MarketJournal.batch_schema_id();
    let retyped = Shape::of(&"not an object").unwrap();
    let error = broker
        .register_schema(JOURNAL, id, BATCH_SCHEMA_VERSION, retyped.clone())
        .expect_err("an incompatible registration is refused at runtime");
    assert!(error.to_string().contains("version"), "{error}");
    broker
        .register_schema(JOURNAL, id, BATCH_SCHEMA_VERSION + 1, retyped)
        .expect("a deliberate version bump is admitted");
}

/// A record whose body is an event of `topic`, as a writer builds it.
fn event_record(topic: qip_events::topic::Topic, tag: &str) -> Record {
    event_record_at(topic, tag, 1)
}

fn event_record_at(topic: qip_events::topic::Topic, tag: &str, schema_version: u32) -> Record {
    let payload = serde_json::json!({ "tag": tag });
    let at = qip_core::Timestamp::from_secs(1_790_000_000);
    let event = qip_events::AnyEvent {
        event_id: qip_core::EventId::from_string(tag.to_string()),
        topic,
        schema_version,
        occurred_at: at,
        recorded_at: at,
        sequence: 0,
        lineage: qip_core::Lineage::root(
            qip_core::CorrelationId::from_string("COR00000000000000000000009"),
            "fabricd.test",
        ),
        idempotency_key: Some(tag.to_string()),
        payload_hash: qip_core::sha256_hex(
            qip_core::canonical::canonical_json(&payload).as_bytes(),
        ),
        payload,
    };
    Record::from_any_event(&event, PayloadCodec::CanonicalJson).unwrap()
}

fn batch_of_records(class: QosClass, records: Vec<Record>) -> Batch {
    Batch::new(
        MessageType::Data,
        class.batch_schema_id(),
        BATCH_SCHEMA_VERSION,
        PayloadCodec::CanonicalJson,
        records,
    )
    .unwrap()
}

/// R12-FABRIC-8090. A stream whose catalogue entry names topics admits a
/// record of those topics and refuses one of any other, before anything is
/// appended: the batch schema says the batch is well formed, not that what
/// it carries belongs on the stream. A body that cannot be read is refused
/// too, since its topic cannot be checked.
///
/// Mutation: `Broker::produce_to` skipping `require_admitted_topics` — the
/// off-topic batch is acknowledged and the fetch below returns two batches.
#[test]
fn a_record_body_under_an_unregistered_topic_schema_is_refused_before_append() {
    use qip_events::topic::Topic;
    let catalogue = catalogue_json(&base_grants(), "archived");
    let at = catalogue.find(r#""name":"journal.test""#).unwrap();
    let (head, tail) = catalogue.split_at(at);
    let catalogue = format!(
        "{head}{}",
        tail.replacen(
            r#""topics":[]"#,
            r#""topics":["reflex.journal_recorded"]"#,
            1
        )
    );
    assert!(
        catalogue.contains(r#""topics":["reflex.journal_recorded"]"#),
        "premise: the journal stream names its topic"
    );
    let fabric = Fabric::start_with("body-topics", &catalogue).unwrap();
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of_records(
            QosClass::P2MarketJournal,
            vec![event_record(Topic::ReflexJournalRecorded, "tick-1")],
        ))
        .expect("premise: a record of the stream's own topic is accepted");

    let off_topic = producer
        .send(batch_of_records(
            QosClass::P2MarketJournal,
            vec![
                event_record(Topic::ReflexJournalRecorded, "tick-2"),
                event_record(Topic::ReflexOutcomeRecorded, "alert-1"),
            ],
        ))
        .expect_err("a batch carrying another topic is refused whole");
    // The producer SDK words a `SchemaRefused` answer this way; the
    // broker's own sentence (which topic, which stream) stays on its side.
    let refused = "not compatible with the stream's registered schema";
    assert!(off_topic.to_string().contains(refused), "{off_topic}");

    let unreadable = producer
        .send(batch_of(
            QosClass::P2MarketJournal,
            "raw",
            &[b"not an event".to_vec()],
        ))
        .expect_err("a body that cannot be read cannot be admitted");
    assert!(unreadable.to_string().contains(refused), "{unreadable}");

    let fetched = fetch_all(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        fetched.len(),
        1,
        "only the on-topic batch was appended: {fetched:?}"
    );
}

/// R12-FABRIC-8090 (ADR 0156 §1.3). Admission is by `(topic, schema_version)`:
/// a record of an admitted topic at a version the lock does not hold for it
/// is refused before append, naming the version. The same topic at the
/// locked version is accepted first, so the refusal is the version's and not
/// the topic's.
///
/// Mutation: `Broker::require_admitted_topics` comparing topic names only and
/// ignoring the envelope's `schema_version` — the version-99 record is
/// appended and the `expect_err` below fails.
#[test]
fn a_record_at_a_schema_version_the_lock_does_not_hold_for_its_topic_is_refused_before_append() {
    use qip_events::topic::Topic;
    let catalogue = catalogue_json(&base_grants(), "archived");
    let at = catalogue.find(r#""name":"journal.test""#).unwrap();
    let (head, tail) = catalogue.split_at(at);
    let catalogue = format!(
        "{head}{}",
        tail.replacen(
            r#""topics":[]"#,
            r#""topics":["reflex.journal_recorded"]"#,
            1
        )
    );
    let locked = qip_events::registry::locked_descriptors().unwrap();
    assert!(
        locked
            .iter()
            .any(|d| d.topic == Topic::ReflexJournalRecorded && d.version == 1)
            && !locked
                .iter()
                .any(|d| d.topic == Topic::ReflexJournalRecorded && d.version == 99),
        "premise: the lock holds version 1 of the topic and not version 99"
    );
    let fabric = Fabric::start_with("body-versions", &catalogue).unwrap();
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of_records(
            QosClass::P2MarketJournal,
            vec![event_record_at(Topic::ReflexJournalRecorded, "tick-1", 1)],
        ))
        .expect("premise: the topic at the locked version is accepted");

    let wrong_version = producer
        .send(batch_of_records(
            QosClass::P2MarketJournal,
            vec![event_record_at(Topic::ReflexJournalRecorded, "tick-2", 99)],
        ))
        .expect_err("a version the lock does not hold for the topic is refused");
    assert!(
        wrong_version
            .to_string()
            .contains("not compatible with the stream's registered schema"),
        "{wrong_version}"
    );

    let fetched = fetch_all(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        fetched.len(),
        1,
        "only the locked-version batch was appended: {fetched:?}"
    );
}

/// R12-FABRIC-8090 (ADR 0156 §1.4, the half that holds today). A stream that
/// names a topic the lock holds no row for is refused when the catalogue is
/// applied, not streamed unchecked.
///
/// Mutation: `Service::apply_catalogue` treating an empty version set as
/// admitted — the catalogue loads and the `expect_err` fails.
#[test]
fn a_catalogue_topic_with_no_lock_row_is_refused_when_the_catalogue_is_applied() {
    let catalogue = catalogue_json(&base_grants(), "archived");
    let at = catalogue.find(r#""name":"journal.test""#).unwrap();
    let (head, tail) = catalogue.split_at(at);
    let locked = qip_events::registry::locked_descriptors().unwrap();
    let unlocked = qip_events::topic::Topic::ALL
        .iter()
        .copied()
        .find(|t| !t.is_lossy_tolerable() && !locked.iter().any(|d| d.topic == *t))
        .expect("premise: some topic has no lock row");
    let ok = format!(
        "{head}{}",
        tail.replacen(
            r#""topics":[]"#,
            r#""topics":["reflex.journal_recorded"]"#,
            1
        )
    );
    Fabric::start_with("lock-row-present", &ok).expect("premise: a locked topic loads");
    let bad = format!(
        "{head}{}",
        tail.replacen(
            r#""topics":[]"#,
            &format!(r#""topics":["{}"]"#, unlocked.name()),
            1
        )
    );
    let error = Fabric::start_with("lock-row-absent", &bad)
        .err()
        .expect("a topic with no lock row is refused at start-up");
    assert!(error.to_string().contains("schema lock"), "{error}");
}

/// R12-FABRIC-8081 (ADR 0156 §4d). Over mutual TLS an admin request is
/// attributed to the **certificate's name**, read from the server-written
/// peer-identity header, and authorised against the catalogue's admin grants
/// under that name. The request body's `operator` field is a check that must
/// equal it, not a free-text attribution, and the bearer token is not
/// consulted for an admin request that arrives with a verified certificate.
///
/// A matching name is accepted and recorded first. Then, on a partition not
/// yet isolated: a different name in the body is refused and nothing is
/// parked; a workload holding no admin grant is refused whatever it names
/// itself, including the operator's name (the spoof this prevents).
///
/// Mutation: make the service take the operator name from the request body
/// instead of the peer-identity header (`admin` arm of `Service::handle`
/// choosing `r.operator`). The spoofing request is then authorised as
/// `operator`, accepted, and the assertion that it is refused fails.
#[test]
fn an_isolate_request_over_mutual_tls_is_attributed_to_the_certificate_name_and_refused_when_operator_differs()
 {
    use qip_transport::tls::{LinkSecurity, WorkloadIdentity};

    const OUTSIDER: &str = "ledgerd-test";
    let ca = certs::authority("fabric pool");
    let server = certs::leaf(&ca, 2, "localhost");
    let operator_leaf = certs::leaf(&ca, 3, OPERATOR);
    let outsider_leaf = certs::leaf(&ca, 4, OUTSIDER);
    let pki = std::env::temp_dir().join(format!("qip-fabricd-mtls-pki-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pki);
    std::fs::create_dir_all(&pki).unwrap();
    let write = |name: &str, text: String| {
        let path = pki.join(name);
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    };
    let chain = write("chain.pem", server.certificate_pem());
    let key = write("key.pem", server.key_pem());
    let roots = write("roots.pem", ca.certificate_pem());
    let peers = format!("{OPERATOR},{OUTSIDER}");

    let fabric = Fabric::start_configured(
        "mtls-admin",
        &catalogue_json(&base_grants(), "archived"),
        &[
            (qip_transport::tls::TLS_MODE_VARIABLE, "mtls"),
            (qip_transport::tls::TLS_CERTIFICATE_CHAIN_VARIABLE, &chain),
            (qip_transport::tls::TLS_PRIVATE_KEY_VARIABLE, &key),
            (qip_transport::tls::TLS_TRUST_ROOTS_VARIABLE, &roots),
            (qip_fabricd::config::ADMITTED_PEERS, &peers),
        ],
    )
    .expect("a broker with a mutual-TLS listener starts");
    let port = fabric
        .running()
        .address()
        .rsplit(':')
        .next()
        .unwrap()
        .to_string();

    let call = |leaf: &certs::Minted, request: Request| {
        let identity = WorkloadIdentity::from_pem(
            leaf.certificate_pem().as_bytes(),
            leaf.key_pem().as_bytes(),
            ca.certificate_pem().as_bytes(),
        )
        .expect("minted material loads");
        // The bearer token is a *different* identity's: an admin request with
        // a verified certificate must not be authenticated by it.
        HttpTransport::over(
            &LinkSecurity::MutualTls(Arc::new(identity)),
            &format!("localhost:{port}"),
            BearerToken::new(token(fabric.number, CELL_A)).unwrap(),
        )
        .expect("a transport over the link")
        .call(request, timeouts())
    };
    let isolate = |partition: u32, operator: &str| {
        Request::AdminIsolate(AdminIsolateRequest {
            stream: JOURNAL.to_string(),
            partition,
            operator: operator.to_string(),
            reason: "mtls drill".to_string(),
        })
    };
    let (parked, untouched) = (0u32, 1u32);
    let broker = fabric.running().service().broker().clone();

    // 1. The certificate's own name, matching the body: accepted, recorded.
    match call(&operator_leaf, isolate(parked, OPERATOR)) {
        Ok(Response::AdminIsolate(_)) => {}
        other => panic!("premise: a matching name must be accepted, got {other:?}"),
    }
    let log = broker.admin_log().unwrap();
    assert_eq!(
        log.iter()
            .map(|entry| (entry.action.as_str(), entry.operator.as_str()))
            .collect::<Vec<_>>(),
        vec![("isolate", OPERATOR)],
        "the action is recorded under the certificate's name"
    );

    // 2. The operator's certificate naming someone else in the body.
    let differs = call(&operator_leaf, isolate(untouched, "someone-else"));
    assert!(
        differs.is_err(),
        "a body naming a different operator was accepted: {differs:?}"
    );
    // 3. A workload holding no admin grant, naming the operator: the spoof.
    let spoof = call(&outsider_leaf, isolate(untouched, OPERATOR));
    assert!(
        !matches!(spoof, Ok(Response::AdminIsolate(_))),
        "a certificate without an admin grant isolated a partition by naming the operator: \
         {spoof:?}"
    );
    // 4. The same workload naming itself: no grant.
    let own = call(&outsider_leaf, isolate(untouched, OUTSIDER));
    assert!(
        matches!(own, Ok(Response::Refused(Refusal::AclDenied))),
        "{own:?}"
    );
    assert_eq!(
        broker.isolation(JOURNAL, untouched).unwrap(),
        None,
        "nothing was parked by a refused request"
    );
    assert_eq!(broker.admin_log().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&pki);
}

/// R12-OBS-8082 (ADR 0156 §5.5). An acknowledged produce leaves exactly one
/// span, recorded at the request handler, whose attributes are `stream`,
/// `class` and `outcome` and nothing else: never the partition key, the
/// producer id, or an event id. A span attribute is read by whatever the
/// collector builds on it, so an unbounded one is a cardinality bomb in
/// someone else's database.
///
/// The span's existence is asserted first, and the serialised span is searched
/// for the key, the producer and the event's tag, so "never a key" is checked
/// against values that were really on the request.
///
/// Mutation: add the partition key as a span attribute in
/// `DataPlane::finish_span` (`span.set_attribute("key", ..)`). The attribute
/// set is no longer exactly stream, class and outcome and the equality fails.
#[test]
fn an_acknowledged_produce_leaves_one_span_naming_stream_and_class_and_never_a_key_or_producer() {
    use qip_events::topic::Topic;
    let catalogue = catalogue_json(&base_grants(), "archived");
    let fabric = Fabric::start_with("produce-span", &catalogue).unwrap();
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of_records(
            QosClass::P2MarketJournal,
            vec![event_record(Topic::ReflexJournalRecorded, "span-tag-9c1")],
        ))
        .expect("the produce is acknowledged");

    let tracer = fabric.running().observability().tracer.clone();
    let spans: Vec<_> = tracer
        .spans()
        .into_iter()
        .filter(|span| span.name == "fabricd.produce")
        .collect();
    assert_eq!(
        spans.len(),
        1,
        "one acknowledged produce, one span: {spans:?}"
    );
    let span = &spans[0];
    let mut attributes = span.attributes.clone();
    // The tracer stamps every span with the service it belongs to.
    attributes.remove("service.name");
    assert_eq!(
        attributes,
        BTreeMap::from([
            ("class".to_string(), "p2_market_journal".to_string()),
            ("outcome".to_string(), "success".to_string()),
            ("stream".to_string(), JOURNAL.to_string()),
        ]),
        "a produce span carries stream, class and outcome only"
    );
    let serialised = serde_json::to_string(span).unwrap();
    for unbounded in [CELL_A, "cell-a", "span-tag-9c1"] {
        assert!(
            !serialised.contains(unbounded),
            "the span carries {unbounded:?}, which is a key, a producer or an event id: \
             {serialised}"
        );
    }
    // Routes that are not a produce leave none: the init above is a request
    // the handler served and recorded no span for.
    assert!(
        tracer.spans().iter().all(|s| s.name == "fabricd.produce"),
        "only produces are spanned"
    );
}

// --- FABRIC-028 -----------------------------------------------------------------

/// An operator isolates one partition: produce to it is refused naming the
/// operator and the reason, the other partitions keep taking writes, the
/// retained records stay readable, the isolation survives a restart, and a
/// release restores service. Both actions are recorded under the identity
/// whose token was verified.
///
/// Mutation (run, failed, restored): `Broker::produce_to` skipping the
/// isolation check — the produce to the isolated partition is acknowledged.
#[test]
fn an_operator_isolates_one_partition_and_only_that_partition_refuses_produce_until_released() {
    let mut fabric = Fabric::start("isolate");
    let parked = own_partition(CELL_A);
    let open = own_partition(CELL_B);
    assert_ne!(
        parked, open,
        "premise: the two cells' keys route to different partitions"
    );

    let mut a = fabric.producer(CELL_A, JOURNAL, parked, QosClass::P2MarketJournal);
    let mut b = fabric.producer(CELL_B, JOURNAL, open, QosClass::P2MarketJournal);
    a.init().unwrap();
    b.init().unwrap();
    let before = vec![b"before".to_vec()];
    a.send(batch_of(QosClass::P2MarketJournal, "a0", &before))
        .expect("premise: the partition takes writes before it is isolated");
    b.send(batch_of(QosClass::P2MarketJournal, "b0", &before))
        .unwrap();

    let isolate = |operator: &str| {
        Request::AdminIsolate(AdminIsolateRequest {
            stream: JOURNAL.to_string(),
            partition: parked,
            operator: operator.to_string(),
            reason: "suspect feed".to_string(),
        })
    };
    let borrowed = fabric
        .call(OPERATOR, isolate("somebody-else"))
        .expect_err("an isolation under a name other than the verified identity is refused");
    assert!(borrowed.to_string().contains("403"), "{borrowed}");
    match fabric.call(OPERATOR, isolate(OPERATOR)).unwrap() {
        Response::AdminIsolate(isolated) => assert_eq!(isolated.isolated_at_offset, 1),
        other => panic!("expected an isolation, got {other:?}"),
    }

    let refused = a
        .send(batch_of(
            QosClass::P2MarketJournal,
            "a1",
            &[b"during".to_vec()],
        ))
        .expect_err("produce to an isolated partition is refused");
    assert!(
        refused.to_string().contains("isolated by operator")
            && refused.to_string().contains("suspect feed"),
        "the refusal names who and why: {refused}"
    );
    b.send(batch_of(
        QosClass::P2MarketJournal,
        "b1",
        &[b"during".to_vec()],
    ))
    .expect("another partition is unaffected");
    let retained = fetch_all(&fabric, AUDITOR, JOURNAL, parked);
    assert_eq!(
        retained.iter().map(payloads_of).collect::<Vec<_>>(),
        vec![before.clone()],
        "the isolated partition's records are intact and readable, and nothing was added"
    );

    fabric.restart();
    let mut a = fabric.producer(CELL_A, JOURNAL, parked, QosClass::P2MarketJournal);
    a.init().unwrap();
    a.send(batch_of(
        QosClass::P2MarketJournal,
        "a2",
        &[b"restart".to_vec()],
    ))
    .expect_err("a restart does not lift an isolation");

    let release = Request::AdminRelease(AdminReleaseRequest {
        stream: JOURNAL.to_string(),
        partition: parked,
        operator: OPERATOR.to_string(),
    });
    assert!(matches!(
        fabric.call(OPERATOR, release).unwrap(),
        Response::AdminRelease(_)
    ));
    a.send(batch_of(
        QosClass::P2MarketJournal,
        "a3",
        &[b"after".to_vec()],
    ))
    .expect("lifting the isolation restores service");

    let log = fabric.running().service().broker().admin_log().unwrap();
    let actions: Vec<(&str, &str, u32)> = log
        .iter()
        .map(|entry| {
            (
                entry.action.as_str(),
                entry.operator.as_str(),
                entry.partition,
            )
        })
        .collect();
    assert_eq!(
        actions,
        vec![("isolate", OPERATOR, parked), ("release", OPERATOR, parked)],
        "both actions are recorded, attributed, in order, across the restart"
    );
}

// --- FABRIC-012 -----------------------------------------------------------------

/// Sealed segments are archived exactly once each, the open segment never
/// is, and an archive that has stopped answering delays no append — while a
/// producer on a quorum acknowledgement is, correctly, not told its record
/// is safe until the archive has it.
///
/// Mutation (run, failed, restored): `Broker::archive_sealed` taking the
/// partition's produce lock for the duration of the upload — every append
/// to that partition waits on the stalled store and the P2 sends below time
/// out. And `Producer::await_ack_profile` back to `>=` — the P1 send at
/// offset 0 returns while the archive is still stalled.
#[test]
fn sealed_segments_are_archived_exactly_once_and_a_stalled_archive_never_delays_an_append() {
    let fabric = Fabric::start("archive");
    let partition = own_partition(CELL_A);
    fabric.archive.set_open(false);
    let arrived_at_start = fabric.archive.arrived.load(Ordering::SeqCst);

    // A P1 producer on a quorum acknowledgement, on a thread of its own: it
    // must still be waiting for as long as the archive is stalled.
    let quorum_done = Arc::new(AtomicBool::new(false));
    let quorum = {
        let mut producer = fabric.producer(CELL_A, OUTCOMES, partition, QosClass::P1Outcomes);
        let done = quorum_done.clone();
        std::thread::spawn(move || {
            producer.init().unwrap();
            let ack = producer.send(batch_of(QosClass::P1Outcomes, "fill", &[vec![7u8; 64]]));
            done.store(true, Ordering::SeqCst);
            ack
        })
    };

    // P2 takes a leader-only acknowledgement. Forty batches of ~1.5 kB seal
    // a 4 kB segment every few appends, so the archiver has work throughout.
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    let mut sent = Vec::new();
    for index in 0..40u8 {
        let records = vec![vec![index; 1500]];
        producer
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("j{index}"),
                &records,
            ))
            .unwrap_or_else(|error| {
                panic!("append {index} waited on the stalled archive: {error}")
            });
        sent.push(records);
    }
    wait_until("the archiver has reached the stalled store", || {
        fabric.archive.arrived.load(Ordering::SeqCst) > arrived_at_start
    });
    wait_until("the P1 batch has been appended", || {
        metadata(&fabric, AUDITOR, OUTCOMES, partition).1 == 1
    });
    assert_eq!(
        fabric.archive.inner.list("segments/").unwrap().len(),
        0,
        "premise: the archive really is stalled — nothing has been stored"
    );
    let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        (high_watermark, archived_through),
        (40, 0),
        "all forty appends were acknowledged with nothing archived"
    );
    assert!(
        !quorum_done.load(Ordering::SeqCst),
        "a quorum producer is not told its record is safe while the archive has not got it"
    );

    fabric.archive.set_open(true);
    let ack = quorum
        .join()
        .unwrap()
        .expect("the quorum producer is acknowledged once the archive catches up");
    assert!(ack.archived_through() > ack.base_offset());

    let broker = fabric.running().service().broker();
    let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
    assert!(
        sealed.len() >= 5,
        "premise: several segments sealed ({})",
        sealed.len()
    );
    wait_until("every sealed journal segment is archived", || {
        let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
        let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
        // Sealing by age closes the tail too, so in the end everything is.
        archived_through == high_watermark && !sealed.is_empty()
    });

    // Exactly once: one stored object per sealed segment across the two
    // partitions written, each named by the hash of its own bytes.
    let journal_segments = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
    let outcome_segments = broker.sealed_segment_starts(OUTCOMES, partition).unwrap();
    let objects = fabric.archive.inner.list("segments/").unwrap();
    assert_eq!(
        objects.len(),
        journal_segments.len() + outcome_segments.len(),
        "one archived object per sealed segment: {objects:?}"
    );
    for key in &objects {
        let bytes = fabric.archive.inner.get(key).unwrap().unwrap();
        assert!(
            key.ends_with(&qip_core::hash::sha256_hex(&bytes)),
            "{key} is named by its content"
        );
    }
    // The archive pass keeps running; the count must not grow.
    std::thread::sleep(StdDuration::from_millis(100));
    assert_eq!(
        fabric.archive.inner.list("segments/").unwrap().len(),
        objects.len(),
        "a later pass archives nothing a second time"
    );
    assert_eq!(
        fetch_all(&fabric, AUDITOR, JOURNAL, partition)
            .iter()
            .map(payloads_of)
            .collect::<Vec<_>>(),
        sent,
        "archiving changed nothing a consumer reads"
    );
}

/// R12-FABRIC-7040: the broker's own archive pass writes each sealed
/// segment's manifest with the stream's policy entitlement and a replay index
/// that resolves every offset to its record, and the archived object verifies
/// against the manifest's content hash. The stream's catalogue entry declares
/// `qip-test`/`research`, so the manifest must carry that pair and not a label
/// the caller supplied by hand.
///
/// Mutations: make `Broker::archive_sealed` pass an empty `BTreeSet`; the
/// entitlement assertion fails. Replace `replay_index` with an empty vector
/// in `Archiver::archive`; the replay-index assertion fails.
#[test]
fn archived_segment_manifests_carry_the_entitlement_and_a_replay_index() {
    let fabric = Fabric::start("archive-manifest");
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    let mut sent = Vec::new();
    for index in 0..3u8 {
        let payload = vec![index + 1; 700];
        producer
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("manifest-{index}"),
                std::slice::from_ref(&payload),
            ))
            .unwrap();
        sent.push(payload);
    }
    let broker = fabric.running().service().broker();
    wait_until("every sealed journal segment is archived", || {
        let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
        let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
        archived_through == high_watermark && !sealed.is_empty()
    });

    let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
    let store: Arc<dyn BlobStore> = fabric.archive.clone();
    let reader = ArchiveReader::new(store);
    let mut replayed = Vec::new();
    for base_offset in &sealed {
        let manifest = reader
            .indexed_manifest(JOURNAL, partition, *base_offset)
            .unwrap()
            .expect("every sealed segment has an indexed manifest");
        assert_eq!(
            manifest.entitlements,
            BTreeSet::from(["qip-test:research".to_string()]),
            "the manifest must carry the catalogue stream's entitlement"
        );
        assert_eq!(
            manifest.replay_index.len() as u64,
            manifest.record_count,
            "one replay-index entry per record"
        );
        assert_eq!(
            manifest.replay_index.first().map(|(offset, _)| *offset),
            Some(*base_offset),
            "the replay index starts at the segment's base offset"
        );
        for (index, (offset, byte_start)) in manifest.replay_index.iter().enumerate() {
            assert_eq!(
                *offset,
                *base_offset + index as u64,
                "replay-index offsets are contiguous from the base"
            );
            if index > 0 {
                let previous = manifest.replay_index[index - 1].1;
                assert!(
                    *byte_start > previous,
                    "replay-index byte starts advance with each record"
                );
            }
            let batch = reader
                .read_indexed(JOURNAL, partition, *offset)
                .unwrap()
                .expect("the replay index resolves every offset from the archive alone");
            replayed.push(payloads_of(&batch));
        }
        let ContentHash::Sha256(digest) = manifest.content_hash else {
            panic!("the archive manifest names a non-SHA-256 content hash");
        };
        let object_key = format!(
            "{ARCHIVE_SEGMENT_PREFIX}{}",
            qip_core::hash::to_hex(&digest)
        );
        let bytes = fabric
            .archive
            .inner
            .get(&object_key)
            .unwrap()
            .expect("the manifest's content hash names the archived segment");
        manifest
            .verify(&bytes)
            .expect("the archived segment verifies against its manifest hash");
    }
    assert_eq!(
        replayed.into_iter().flatten().collect::<Vec<_>>(),
        sent,
        "the replay index must resolve every archived record in order"
    );
}

// --- FABRIC-073, and the recording sites ------------------------------------------

/// Health and metrics are served from a listener of their own, and when the
/// protocol's listener stops they keep answering and say so.
///
/// Also the one place the broker's metric series are shown to move on a real
/// request: a produce is counted by stream, class and outcome, and a refused
/// one by its reason.
///
/// Mutation (run, failed, restored): `Running::stop_data_plane` not clearing
/// `serving` — health answers 200 `ready` for a broker that serves nothing.
#[test]
fn health_and_metrics_keep_answering_and_report_the_outage_when_the_data_plane_stops() {
    let mut fabric = Fabric::start("health");
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of(QosClass::P2MarketJournal, "m", &[b"one".to_vec()]))
        .unwrap();
    let other = (0..PARTITIONS).find(|p| *p != partition).unwrap();
    let mut out_of_scope = batch_of(QosClass::P2MarketJournal, "n", &[b"two".to_vec()]);
    stamp_drain(&mut out_of_scope, CELL_A, 1, 0);
    let refused = fabric
        .call(
            CELL_A,
            Request::Produce(
                ProduceRequest::new(
                    JOURNAL,
                    other,
                    qip_core::hash::to_hex(&out_of_scope.encode().unwrap()),
                )
                .unwrap(),
            ),
        )
        .unwrap();
    assert_eq!(refusal_of(refused), Refusal::KeyOutOfScope);

    let (status, body) = fabric.health("/healthz");
    assert_eq!(status, 200, "premise: ready while serving: {body}");
    assert!(body.contains(r#""serving":true"#), "{body}");
    let (status, exposition) = fabric.health("/metrics");
    assert_eq!(status, 200);
    let has = |needle: &[&str]| {
        exposition
            .lines()
            .any(|line| needle.iter().all(|part| line.contains(part)))
    };
    assert!(
        has(&[
            "qip_event_fabric_append",
            r#"stream="journal.test""#,
            r#"class="p2_market_journal""#,
            r#"outcome="success""#
        ]),
        "the accepted append is counted:\n{exposition}"
    );
    assert!(
        has(&["qip_event_fabric_refusals", r#"reason="key_out_of_scope""#]),
        "the refused append is counted by its reason:\n{exposition}"
    );
    assert!(
        exposition.contains("qip_event_fabric_serving 1"),
        "the serving gauge is 1 when accepting requests:\n{exposition}"
    );

    fabric.running.as_mut().unwrap().stop_data_plane();
    let dead = fabric
        .call(
            AUDITOR,
            Request::Metadata(MetadataRequest {
                stream: JOURNAL.to_string(),
                partition,
            }),
        )
        .expect_err("premise: the protocol listener no longer answers");
    assert!(!dead.to_string().is_empty());

    let (status, body) = fabric.health("/healthz");
    assert_eq!(
        status, 503,
        "health reports the outage instead of sharing it: {body}"
    );
    assert!(body.contains(r#""serving":false"#), "{body}");
    assert!(body.contains(r#""status":"not_ready""#), "{body}");
    let (status, exposition) = fabric.health("/metrics");
    assert_eq!(status, 200, "metrics are still scrapable");
    assert!(exposition.contains("qip_event_fabric_leader_epoch"));
    assert!(
        exposition.contains("qip_event_fabric_serving 0"),
        "the serving gauge is 0 when the data plane stops:\n{exposition}"
    );
}

// --- FABRIC-034 -----------------------------------------------------------------

/// A subscriber registered on a partition receives each batch appended
/// afterwards, in order, without its own thread ever issuing a fetch.
///
/// Mutation (run, failed, restored): `Consumer::subscribe`'s idle arm
/// returning instead of sleeping and polling again — the fetch thread exits
/// on the first empty answer and nothing appended later is delivered.
#[test]
fn a_subscriber_receives_batches_appended_after_it_subscribed_without_fetching_itself() {
    let fabric = Fabric::start("subscribe");
    let partition = own_partition(CELL_A);
    let consumer = fabric.consumer(AUDITOR, JOURNAL, partition, "live");
    let subscription = consumer.subscribe(2, Duration::from_millis(5)).unwrap();
    // Give the fetch thread time to find the partition empty at least once.
    std::thread::sleep(StdDuration::from_millis(50));
    assert_eq!(
        metadata(&fabric, AUDITOR, JOURNAL, partition).1,
        0,
        "premise: nothing had been appended when the subscription was registered"
    );

    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    let (results, receive) = std::sync::mpsc::channel();
    let receiver = std::thread::spawn(move || {
        for _ in 0..6 {
            match subscription.recv() {
                Some(SubscriptionEvent::Delivered(fetched)) => {
                    results.send(payloads_of(&fetched.batch)).unwrap();
                }
                other => panic!("the subscription ended early: {other:?}"),
            }
        }
    });
    let mut sent = Vec::new();
    for index in 0..6u8 {
        let records = vec![vec![index; 8]];
        producer
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("s{index}"),
                &records,
            ))
            .unwrap();
        sent.push(records);
    }
    let mut delivered = Vec::new();
    for _ in 0..6 {
        delivered.push(
            receive
                .recv_timeout(EVENTUALLY)
                .expect("each appended batch is delivered to the subscriber"),
        );
    }
    receiver.join().unwrap();
    assert_eq!(delivered, sent);
}

// --- FABRIC-015 / FABRIC-041 ------------------------------------------------------

/// Random produce, fetch, consumer-restart and broker-restart sequences
/// against the serving broker: every acknowledged offset is the next dense
/// one and is never reused, every fetched range is a slice of the append
/// order, the leader epoch never decreases along a partition, and a
/// consumer group that commits and is replaced is delivered every
/// acknowledged batch at least once.
///
/// Mutation (run, failed, restored): the `fetch` handler passing
/// `r.offset + 1` to the broker — the first fetched range is not the slice
/// that was asked for.
#[test]
fn random_produce_fetch_and_restart_sequences_keep_offsets_dense_and_fetches_in_append_order() {
    let mut fabric = Fabric::start("property");
    let mut rng = Xoshiro256::seeded(0x00FA_B21C);
    let partitions = [own_partition(CELL_A), own_partition(CELL_B)];
    let cells = [CELL_A, CELL_B];
    // What each partition holds, by offset, as the model.
    let mut model: [Vec<Vec<Vec<u8>>>; 2] = [Vec::new(), Vec::new()];
    let mut producers: Vec<Producer> = Vec::new();
    let reopen = |fabric: &Fabric| -> Vec<Producer> {
        (0..2)
            .map(|i| {
                let mut producer =
                    fabric.producer(cells[i], JOURNAL, partitions[i], QosClass::P2MarketJournal);
                producer.init().unwrap();
                producer
            })
            .collect()
    };
    producers.extend(reopen(&fabric));
    // Batches delivered to the group "ledger-like", across its restarts.
    let mut delivered: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
    let mut restarts = 0;
    let mut fetches = 0;
    let mut last_epoch = 0;

    for step in 0..160u32 {
        let which = (rng.next_u64() % 2) as usize;
        match rng.next_u64() % 10 {
            0..=4 => {
                let count = 1 + (rng.next_u64() % 3) as usize;
                let records: Vec<Vec<u8>> = (0..count)
                    .map(|i| format!("step-{step}-record-{i}").into_bytes())
                    .collect();
                let ack = producers[which]
                    .send(batch_of(
                        QosClass::P2MarketJournal,
                        &format!("p{step}"),
                        &records,
                    ))
                    .unwrap_or_else(|error| panic!("step {step}: append refused: {error}"));
                assert_eq!(
                    ack.base_offset(),
                    model[which].len() as u64,
                    "step {step}: the acknowledged offset is the next dense one, never a reused one"
                );
                model[which].push(records);
            }
            5..=7 => {
                if model[which].is_empty() {
                    continue;
                }
                let from = rng.next_u64() % model[which].len() as u64;
                let max_bytes = 64 + (rng.next_u64() % 4096) as u32;
                let Response::Fetch(fetched) = fabric
                    .call(
                        AUDITOR,
                        Request::Fetch(FetchRequest {
                            stream: JOURNAL.to_string(),
                            partition: partitions[which],
                            offset: from,
                            max_bytes,
                        }),
                    )
                    .unwrap()
                else {
                    panic!("a granted fetch is answered with a fetch");
                };
                let batches = decode_all(fetched.batches());
                assert!(
                    !batches.is_empty(),
                    "step {step}: an offset below the watermark always yields a batch"
                );
                for (index, batch) in batches.iter().enumerate() {
                    let offset = from + index as u64;
                    assert_eq!(batch.base_offset, offset, "step {step}: a contiguous slice");
                    assert_eq!(
                        payloads_of(batch),
                        model[which][offset as usize],
                        "step {step}: offset {offset} holds what was appended there"
                    );
                    assert!(batch.leader_epoch >= 1);
                }
                fetches += 1;
            }
            8 => {
                // A member of the group reads a little, commits, and dies.
                let mut consumer = fabric.consumer_with_credit(
                    AUDITOR,
                    JOURNAL,
                    partitions[which],
                    "ledger-like",
                    1,
                );
                consumer.join().unwrap();
                if !delivered[which].is_empty() {
                    consumer.resume().unwrap();
                }
                for _ in 0..3 {
                    let Some(fetched) = consumer.fetch().unwrap() else {
                        break;
                    };
                    delivered[which].push(fetched.batch.base_offset);
                    consumer.commit(fetched.batch.base_offset).unwrap();
                }
            }
            _ => {
                if restarts == 4 {
                    continue;
                }
                producers.clear();
                fabric.restart();
                producers.extend(reopen(&fabric));
                restarts += 1;
                let (epoch, high_watermark, _) =
                    metadata(&fabric, AUDITOR, JOURNAL, partitions[which]);
                assert!(
                    epoch > last_epoch,
                    "step {step}: each restart is a new leader epoch"
                );
                last_epoch = epoch;
                assert_eq!(
                    high_watermark,
                    model[which].len() as u64,
                    "step {step}: a restart neither loses nor invents an offset"
                );
            }
        }
    }
    assert!(
        restarts >= 2 && fetches >= 10 && model.iter().all(|m| m.len() >= 10),
        "premise: the sequence exercised restarts ({restarts}), fetches ({fetches}) and appends"
    );

    // Along each whole partition: dense offsets, the append order, and a
    // leader epoch and logical timestamp that never go backwards.
    for which in 0..2 {
        let all = fetch_all(&fabric, AUDITOR, JOURNAL, partitions[which]);
        assert_eq!(all.len(), model[which].len());
        let mut previous: Option<&Batch> = None;
        for (offset, batch) in all.iter().enumerate() {
            assert_eq!(batch.base_offset, offset as u64);
            assert_eq!(payloads_of(batch), model[which][offset]);
            if let Some(previous) = previous {
                assert!(batch.leader_epoch >= previous.leader_epoch);
                let stamp =
                    |b: &Batch| (b.logical_timestamp.physical_ns, b.logical_timestamp.logical);
                assert!(
                    stamp(batch) > stamp(previous),
                    "offset {offset}: the logical timestamp advances along the partition"
                );
            }
            previous = Some(batch);
        }
        assert!(
            all.last().unwrap().leader_epoch > all.first().unwrap().leader_epoch,
            "premise: this partition was written under more than one leader epoch"
        );

        // At least once: finish the group's read with one more member, then
        // every acknowledged offset has been delivered to the group.
        let mut consumer =
            fabric.consumer_with_credit(AUDITOR, JOURNAL, partitions[which], "ledger-like", 1);
        consumer.join().unwrap();
        if !delivered[which].is_empty() {
            consumer.resume().unwrap();
        }
        while let Some(fetched) = consumer.fetch().unwrap() {
            delivered[which].push(fetched.batch.base_offset);
            consumer.commit(fetched.batch.base_offset).unwrap();
        }
        for offset in 0..model[which].len() as u64 {
            assert!(
                delivered[which].contains(&offset),
                "partition {which}: offset {offset} was never delivered to the group"
            );
        }
    }
}

/// Creating a topic is declaring it in the catalogue the broker starts on,
/// and a catalogue that gives a durable class an at-most-once
/// acknowledgement does not start a broker.
///
/// Asserts its premise first: the same catalogue with the acknowledgement
/// left at the class's floor starts, and so does the telemetry stream on
/// `none`, so the refusal is about the class and not the file.
///
/// Mutation (run, failed, restored): `StreamPolicy::new` no longer comparing
/// the acknowledgement profile with the class's floor — the broker starts.
#[test]
fn a_broker_does_not_start_on_a_catalogue_that_gives_a_durable_class_an_at_most_once_profile() {
    let sound = Fabric::start_with("floor-ok", &catalogue_json(&base_grants(), "leader_only"))
        .expect("premise: the catalogue starts with every class at its floor");
    assert_eq!(sound.health("/healthz").0, 200);
    drop(sound);

    let error = Fabric::start_with("floor-weak", &catalogue_json(&base_grants(), "none"))
        .err()
        .expect("a P2 stream acknowledging at `none` is refused at start");
    let message = error.to_string();
    assert!(
        message.contains("p2_market_journal") && message.contains("weaker"),
        "the refusal names the class and what is wrong: {message}"
    );
}

// --- FABRIC-110 -----------------------------------------------------------------

/// An agent identity publishes to a P3 and a P4 stream and both are
/// admitted; it publishes to a P0 and a P1 stream and both are refused by
/// the broker's ACL; and no catalogue can grant it otherwise — one that
/// tries does not start a broker, and written under a running broker it
/// changes nothing and is reported.
///
/// Mutation (run, failed, restored): the catalogue's agent rule admitting
/// `P1Outcomes` — a broker starts on the catalogue that grants the agent an
/// outcome stream. And `Service::refuse_unless_granted` answering `Ok(None)`
/// — the agent's produce to P1 is admitted.
#[test]
fn an_agent_identity_publishes_research_and_telemetry_and_is_refused_control_and_outcomes() {
    let fabric = Fabric::start("agent");
    for (stream, class) in [
        (RESEARCH, QosClass::P3Research),
        (TELEMETRY, QosClass::P4Telemetry),
    ] {
        let mut producer = fabric.producer(AGENT, stream, 0, class);
        producer.init().unwrap();
        producer
            .send(batch_of(class, "agent", &[b"finding".to_vec()]))
            .unwrap_or_else(|error| panic!("premise: the agent may publish to {stream}: {error}"));
    }

    for (stream, class) in [
        (CONTROL, QosClass::P0Control),
        (OUTCOMES, QosClass::P1Outcomes),
    ] {
        let init = Request::ProducerInit(ProducerInitRequest {
            stream: stream.to_string(),
            partition: 0,
            producer_id: AGENT.to_string(),
        });
        assert_eq!(
            refusal_of(fabric.call(AGENT, init).unwrap()),
            Refusal::AclDenied,
            "{stream}: an agent cannot establish a producer there"
        );
        let mut batch = batch_of(class, "agent", &[b"not research".to_vec()]);
        stamp_drain(&mut batch, AGENT, 1, 0);
        let produce = Request::Produce(
            ProduceRequest::new(stream, 0, qip_core::hash::to_hex(&batch.encode().unwrap()))
                .unwrap(),
        );
        assert_eq!(
            refusal_of(fabric.call(AGENT, produce).unwrap()),
            Refusal::AclDenied,
            "{stream}: an agent's publish is refused by the ACL"
        );
        assert_eq!(
            fetch_all(&fabric, AUDITOR, stream, 0).len(),
            0,
            "{stream}: nothing the agent sent is on the stream"
        );
    }

    // Nobody can grant it either. The catalogue that tries does not start a
    // broker...
    let mut widened = base_grants();
    widened.push((AGENT, OUTCOMES, "produce", "any"));
    let widened = catalogue_json(&widened, "leader_only");
    let error = Fabric::start_with("agent-widened", &widened)
        .err()
        .expect("a catalogue granting an agent an outcome stream starts no broker");
    assert!(error.to_string().contains("agent identity"), "{error}");

    // ...and under a running broker it is refused whole, reported, and the
    // grants in force stay in force.
    std::fs::write(&fabric.config.catalogue, widened).unwrap();
    wait_until(
        "the running broker reports the catalogue it refused",
        || fabric.health("/healthz").1.contains("agent identity"),
    );
    let init = Request::ProducerInit(ProducerInitRequest {
        stream: OUTCOMES.to_string(),
        partition: 0,
        producer_id: AGENT.to_string(),
    });
    assert_eq!(
        refusal_of(fabric.call(AGENT, init).unwrap()),
        Refusal::AclDenied,
        "a refused catalogue grants nothing"
    );
    assert_eq!(
        fabric.health("/healthz").0,
        200,
        "and the broker keeps serving on the grants it had"
    );
}

/// R12-FABRIC-8090 / FABRIC-022. The service's registry is populated by the
/// composition root from the lock embedded in `qip-events`, not left empty:
/// it holds exactly the lock's rows, and a row the lock does not have is not
/// there. The earlier form asserted `len() == 0`, which is true of a registry
/// nothing ever fills; this one is strictly stronger because it fails for
/// that registry.
///
/// Mutation: `Service::apply_catalogue` skipping `admit_all` — the registry
/// is empty and the first assertion fails.
#[test]
fn the_schema_registry_is_a_production_caller_in_qip_fabricd() {
    let fabric = Fabric::start("schema_registry_production_caller");
    let service = fabric.running().service();
    let registry = service.schema_registry();
    let registry_guard = registry.read().unwrap_or_else(|e| e.into_inner());

    let locked = qip_events::registry::locked_descriptors().expect("the embedded lock parses");
    assert!(
        !locked.is_empty(),
        "premise: the lock holds rows, so an empty registry is a failure"
    );
    let topics: std::collections::BTreeSet<_> = locked.iter().map(|d| d.topic).collect();
    assert_eq!(
        registry_guard.len(),
        topics.len(),
        "the registry holds one descriptor per locked topic"
    );
    for descriptor in registry_guard.iter() {
        let highest = locked
            .iter()
            .filter(|d| d.topic == descriptor.topic)
            .map(|d| d.version)
            .max();
        assert_eq!(
            Some(descriptor.version),
            highest,
            "{} is registered at the lock's highest version",
            descriptor.topic
        );
        assert!(
            locked
                .iter()
                .any(|d| d.topic == descriptor.topic && d.schema_id == descriptor.schema_id),
            "{} carries the lock's schema id",
            descriptor.topic
        );
    }
}

/// Send `head` and then `body` on a fresh connection to `address`, and
/// return the status line's code. Raw, because the SDK never builds a
/// request past its own limits and the point is what the broker does with
/// one that is.
fn raw_post_status(address: &str, declared: usize, body: &[u8]) -> u16 {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(StdDuration::from_secs(30)))
        .unwrap();
    let head = format!(
        "POST /v1/event-fabric/produce HTTP/1.1\r\nHost: {address}\r\n\
         Content-Type: application/json\r\nContent-Length: {declared}\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).unwrap();
    // A peer that refuses on the declared length closes before the body
    // arrives; a write that fails then is the refusal working.
    let _ = stream.write_all(body);
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let answer = String::from_utf8_lossy(&answer);
    answer
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {answer:?}"))
}

/// FABRIC-8074: the protocol listener reads at most
/// `MAXIMUM_REQUEST_BYTES` of body. A request declaring one byte more is
/// refused with 413 before any of it is buffered — sixty-four live
/// connections each allowed an unbounded body is unbounded memory — while a
/// request inside the ceiling but over the transport's 1 MiB default is
/// read and answered by the broker itself, so the ceiling in force is the
/// broker's own and not the library default. The broker keeps serving
/// after both.
///
/// Mutation: drop `max_body: MAXIMUM_REQUEST_BYTES` from the data plane's
/// limits (the default 1 MiB applies) — the in-ceiling request is refused
/// 413 and the in-ceiling assertion fails. Mutation: raise the constant to
/// 64 MiB — the sixteen-mebibyte declaration is no longer refused on its
/// length (the broker waits for a body that never comes and answers 400),
/// and the absolute-bound assertion fails.
#[test]
fn a_request_over_the_brokers_ceiling_is_refused_on_its_declared_length_and_the_broker_keeps_serving()
 {
    let fabric = Fabric::start("ceiling");
    let address = fabric.running().address().to_string();
    let ceiling = qip_fabricd::MAXIMUM_REQUEST_BYTES;
    let default = qip_transport::server::ServerLimits::default().max_body;
    assert!(
        ceiling > 2 * default,
        "premise: the broker's ceiling is above the transport default"
    );

    assert_eq!(
        raw_post_status(&address, ceiling + 1, b""),
        413,
        "one byte over the ceiling is refused on the declaration"
    );
    // The bound is absolute, not whatever the constant says: sixty-four
    // connections at sixteen mebibytes each is already a gibibyte.
    assert_eq!(
        raw_post_status(&address, 16 * 1024 * 1024, b""),
        413,
        "a sixteen-mebibyte declaration is refused whatever the constant was raised to"
    );

    let inside = vec![b'x'; 2 * default];
    let status = raw_post_status(&address, inside.len(), &inside);
    assert_ne!(
        status, 413,
        "a body inside the ceiling reaches the broker, which judges it"
    );
    assert!(
        (400..500).contains(&status),
        "the broker refuses an unauthenticated garbage body itself: {status}"
    );

    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    producer
        .send(batch_of(
            QosClass::P2MarketJournal,
            "after",
            &[b"still-serving".to_vec()],
        ))
        .unwrap();
}

/// FABRIC-7034 through the composition root: with a hot window configured
/// (`QIP_EVENT_FABRIC_HOT_BATCHES`), the housekeeping thread `start` spawns
/// removes each stream's segments past the window — a replaceable stream
/// (telemetry, `derived_state`) and an archive-required one (the journal,
/// `event_anchored`) alike — and the archive-required stream's removed
/// history is still served afterwards, byte for byte, from the archive it
/// was copied to first.
///
/// Mutation: make `archiver::retain` return `Ok(0)` without calling
/// `retain_hot` (the window configured and never applied) — no stream's
/// oldest segment leaves the disk and the telemetry wait times out.
/// Mutation: in `Broker::retain_hot`, `continue` past every
/// archive-required stream — the journal is never trimmed and its wait
/// times out. The hydration assertion is what a trim before archival would
/// break: a batch deleted with no archived copy is not served.
#[test]
fn a_configured_hot_window_removes_segments_past_it_and_archived_history_is_still_served() {
    let fabric = Fabric::start_configured(
        "retention",
        &catalogue_json(&base_grants(), "leader_only"),
        &[(qip_fabricd::config::HOT_BATCHES, "2")],
    )
    .expect("a broker with a hot window starts");
    let broker = fabric.running().service().broker().clone();
    let partition = own_partition(CELL_A);

    // ~1.5 kB a batch into 4 kB segments: a sealed segment every few
    // appends, so forty batches is many segments past a two-batch window.
    let mut journal = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    journal.init().unwrap();
    let mut telemetry = fabric.producer(AGENT, TELEMETRY, 0, QosClass::P4Telemetry);
    telemetry.init().unwrap();
    let mut sent = Vec::new();
    for index in 0..40u8 {
        let records = vec![vec![index; 1500]];
        journal
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("j{index}"),
                &records,
            ))
            .unwrap();
        telemetry
            .send(batch_of(
                QosClass::P4Telemetry,
                &format!("t{index}"),
                &records,
            ))
            .unwrap();
        sent.push(records);
    }
    let oldest = |stream: &str, partition: u32| {
        broker
            .sealed_segment_starts(stream, partition)
            .unwrap()
            .first()
            .copied()
    };
    wait_until("the replaceable telemetry stream is trimmed", || {
        oldest(TELEMETRY, 0).is_some_and(|start| start > 0)
    });
    wait_until("the archive-required journal is trimmed", || {
        oldest(JOURNAL, partition).is_some_and(|start| start > 0)
    });
    let served = fetch_all(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        served.iter().map(payloads_of).collect::<Vec<_>>(),
        sent,
        "every trimmed journal batch is still served, from the archive"
    );
}

/// OBS-9147: the partition-lag series moves because a consumer group
/// committed through the served broker. `FabricdTelemetry::group_lag` had
/// no caller outside its own unit test, so a group could fall arbitrarily
/// far behind with nothing charted.
///
/// Mutation: delete the `self.telemetry.group_lag(..)` call in
/// `DataPlane::record` — no `qip_event_fabric_group_lag` line is exposed
/// after the commit and the lookup panics naming it.
#[test]
fn a_group_commit_through_the_served_broker_moves_the_partition_lag_series() {
    let fabric = Fabric::start("group-lag");
    let mut producer = fabric.producer(RESEARCHER, RESEARCH, 0, QosClass::P3Research);
    producer.init().unwrap();
    for tag in ["a", "b", "c"] {
        producer
            .send(batch_of(QosClass::P3Research, tag, &[b"x".to_vec()]))
            .unwrap();
    }
    let (_, exposition) = fabric.health("/metrics");
    assert!(
        !exposition.contains("qip_event_fabric_group_lag{"),
        "premise: no lag before any group commits:\n{exposition}"
    );

    let mut consumer = fabric.consumer(RESEARCHER, RESEARCH, 0, "lagging");
    consumer.join().unwrap();
    consumer.commit(0).unwrap();
    let (status, exposition) = fabric.health("/metrics");
    assert_eq!(status, 200);
    let line = exposition
        .lines()
        .find(|line| {
            line.starts_with("qip_event_fabric_group_lag{")
                && line.contains(r#"group="lagging""#)
                && line.contains(&format!(r#"stream="{RESEARCH}""#))
                && line.contains(r#"partition="0""#)
        })
        .unwrap_or_else(|| panic!("the commit charts the group's lag:\n{exposition}"));
    // Three batches at offsets 0..=2, committed through 0: two behind.
    assert_eq!(line.rsplit(' ').next(), Some("2"), "{line}");

    consumer.commit(2).unwrap();
    let (_, exposition) = fabric.health("/metrics");
    assert!(
        exposition
            .lines()
            .any(|line| line.starts_with("qip_event_fabric_group_lag{")
                && line.contains(r#"group="lagging""#)
                && line.ends_with(" 0")),
        "a caught-up commit charts zero:\n{exposition}"
    );
}

/// FABRIC-8074: the broker's protocol listener runs under the capped server
/// limits — sixty-four live connections, sixteen of them handshaking — with
/// only the body ceiling changed. The 503 past the cap is driven at the
/// transport's `Server` itself
/// (`qip-transport/tests/server_connection_cap.rs`), because no data-plane
/// route holds a connection long enough to fill sixty-four.
///
/// Mutation: set `max_concurrent: 4096` in `data_plane_limits` — the cap
/// assertion fails.
#[test]
fn the_broker_data_plane_runs_under_the_capped_server_limits() {
    let limits = qip_fabricd::data_plane_limits();
    let defaults = qip_transport::server::ServerLimits::default();
    assert_eq!(limits.max_concurrent, 64, "the connection cap");
    assert_eq!(limits.max_concurrent, defaults.max_concurrent);
    assert_eq!(limits.max_handshaking, defaults.max_handshaking);
    assert_eq!(limits.max_body, qip_fabricd::MAXIMUM_REQUEST_BYTES);
}

/// RES-9170: the broker's disk is gone and the archive is not. A broker
/// started on the empty data directory serves the same offsets from the same
/// bytes, and the next record it accepts continues after them. Before
/// `Broker::rebuild_from_archive` ran at start the new broker's partitions
/// began at offset zero beside an archive holding offsets 0..N, so a
/// replacement disk gave those offsets to new records and the next archive
/// pass wrote their manifests over the old ones.
///
/// Mutation: delete the `archiver::rebuild(&broker)?` call in
/// `start_composed` — the restarted broker's high watermark is 0, `rebuilt()`
/// is empty and the first assertion after the restart fires. Mutation: in
/// `Broker::rebuild_from_archive`, skip the `recover_producers` call after the
/// replay — the history is served right but the writer's next sequence reads
/// zero, and the `next_sequence` assertion fires.
#[test]
fn a_broker_started_on_an_empty_disk_serves_the_archived_offsets_and_continues_after_them() {
    let mut fabric = Fabric::start("rebuild");
    let partition = own_partition(CELL_A);
    let mut journal = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    journal.init().unwrap();
    let mut sent = Vec::new();
    for index in 0..40u8 {
        let records = vec![vec![index; 1500]];
        journal
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("j{index}"),
                &records,
            ))
            .unwrap();
        sent.push(records);
    }
    wait_until("every journal batch is sealed and archived", || {
        metadata(&fabric, AUDITOR, JOURNAL, partition).2 == 40
    });
    assert_eq!(
        fetch_all(&fabric, AUDITOR, JOURNAL, partition).len(),
        40,
        "premise: the journal holds forty batches before its disk goes"
    );

    fabric.restart_on_an_empty_disk();

    assert_eq!(
        fabric
            .running()
            .rebuilt()
            .replayed
            .get(&(JOURNAL.to_string(), partition)),
        Some(&40),
        "the start reports what it rebuilt: {:?}",
        fabric.running().rebuilt()
    );
    assert_eq!(metadata(&fabric, AUDITOR, JOURNAL, partition).1, 40);
    let served = fetch_all(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        served.iter().map(payloads_of).collect::<Vec<_>>(),
        sent,
        "the rebuilt broker serves every archived batch, byte for byte"
    );
    assert_eq!(
        fabric
            .running()
            .service()
            .broker()
            .next_sequence(JOURNAL, partition, CELL_A)
            .unwrap(),
        40,
        "the rebuilt producer table continues the writer's sequence, so a retry of an archived \
         batch is a duplicate and not new"
    );
    let mut journal = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    journal.init().unwrap();
    let ack = journal
        .send(batch_of(
            QosClass::P2MarketJournal,
            "after-rebuild",
            &[vec![200u8; 1500]],
        ))
        .unwrap();
    assert_eq!(
        ack.base_offset(),
        40,
        "the next record continues after the rebuilt offsets rather than reusing them"
    );
}

// --- R12-DATA-10079: the bucket path, end to end ------------------------------------

/// A stateful stand-in for the Cloud Storage JSON API on a loopback port.
///
/// It keeps what is uploaded, answers the object, listing and delete calls
/// `CloudStorageBlobStore` makes, refuses a second creation of one name the
/// way `ifGenerationMatch=0` does, and can be held so that every request
/// waits. Nothing is mocked at the type level: the bytes the broker's
/// archiver sends are the bytes stored here.
mod fake_bucket {
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// The longest a held request waits before it is answered 503, so a test
    /// that panics while the bucket is held cannot hang its own teardown.
    const HOLD_LIMIT: Duration = Duration::from_secs(10);

    #[derive(Default)]
    struct State {
        objects: Mutex<BTreeMap<String, Vec<u8>>>,
        requests: Mutex<Vec<(String, String, bool)>>,
        held: AtomicBool,
        arrived: AtomicUsize,
    }

    pub(super) struct FakeBucket {
        address: String,
        stop: Arc<AtomicBool>,
        state: Arc<State>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl FakeBucket {
        pub(super) fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
            let address = listener
                .local_addr()
                .expect("the listener has an address")
                .to_string();
            listener
                .set_nonblocking(true)
                .expect("the listener can poll");
            let stop = Arc::new(AtomicBool::new(false));
            let state = Arc::new(State::default());
            let thread_stop = stop.clone();
            let thread_state = state.clone();
            let handle = std::thread::spawn(move || {
                while !thread_stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let state = thread_state.clone();
                            std::thread::spawn(move || serve(stream, &state));
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                address,
                stop,
                state,
                handle: Some(handle),
            }
        }

        pub(super) fn url(&self) -> String {
            format!("http://{}", self.address)
        }

        /// Make every request wait (`true`) or answer at once (`false`).
        pub(super) fn hold(&self, held: bool) {
            self.state.held.store(held, Ordering::SeqCst);
        }

        /// Requests that have reached the bucket, held or not.
        pub(super) fn arrived(&self) -> usize {
            self.state.arrived.load(Ordering::SeqCst)
        }

        /// Every stored object name containing `fragment`, in order.
        pub(super) fn keys_containing(&self, fragment: &str) -> Vec<String> {
            self.state
                .objects
                .lock()
                .unwrap()
                .keys()
                .filter(|key| key.contains(fragment))
                .cloned()
                .collect()
        }

        pub(super) fn object(&self, key: &str) -> Option<Vec<u8>> {
            self.state.objects.lock().unwrap().get(key).cloned()
        }

        /// Whether every request carried an `authorization` header.
        pub(super) fn every_request_was_authorised(&self) -> bool {
            let requests = self.state.requests.lock().unwrap();
            !requests.is_empty() && requests.iter().all(|(_, _, authorised)| *authorised)
        }

        /// Upload requests seen, as `(method, target)`.
        pub(super) fn uploads(&self) -> Vec<(String, String)> {
            self.state
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, target, _)| target.starts_with("/upload/"))
                .map(|(method, target, _)| (method.clone(), target.clone()))
                .collect()
        }
    }

    impl Drop for FakeBucket {
        fn drop(&mut self) {
            self.state.held.store(false, Ordering::SeqCst);
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn percent_decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            let hex = bytes
                .get(index + 1..index + 3)
                .and_then(|pair| std::str::from_utf8(pair).ok())
                .and_then(|pair| u8::from_str_radix(pair, 16).ok());
            match (bytes[index], hex) {
                (b'%', Some(value)) => {
                    out.push(value);
                    index += 3;
                }
                (other, _) => {
                    out.push(other);
                    index += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn query_value(query: &str, name: &str) -> Option<String> {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| percent_decode(value))
    }

    fn respond(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
        let mut out = format!(
            "HTTP/1.1 {status} Status\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        out.extend_from_slice(body);
        let _ = stream.write_all(&out);
        let _ = stream.flush();
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }

    fn serve(mut stream: TcpStream, state: &State) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let Some((method, target, authorised, body)) = read_request(&stream) else {
            return;
        };
        state.arrived.fetch_add(1, Ordering::SeqCst);
        state
            .requests
            .lock()
            .unwrap()
            .push((method.clone(), target.clone(), authorised));
        let started = Instant::now();
        while state.held.load(Ordering::SeqCst) {
            if started.elapsed() > HOLD_LIMIT {
                respond(&mut stream, 503, "application/json", b"{}");
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let (path, query) = target.split_once('?').unwrap_or((target.as_str(), ""));
        let mut objects = state.objects.lock().unwrap();
        if method == "POST" && path.starts_with("/upload/storage/v1/b/") {
            let Some(name) = query_value(query, "name") else {
                respond(&mut stream, 400, "application/json", b"{}");
                return;
            };
            let conditional = query_value(query, "ifGenerationMatch").as_deref() == Some("0");
            if conditional && objects.contains_key(&name) {
                respond(&mut stream, 412, "application/json", b"{}");
                return;
            }
            objects.insert(name, body);
            respond(&mut stream, 200, "application/json", b"{}");
            return;
        }
        let object_name = path.split_once("/o/").map(|(_, name)| percent_decode(name));
        match (method.as_str(), object_name) {
            ("GET", Some(name)) => match objects.get(&name) {
                Some(bytes) => respond(&mut stream, 200, "application/octet-stream", bytes),
                None => respond(&mut stream, 404, "application/json", b"{}"),
            },
            ("DELETE", Some(name)) => {
                let status = if objects.remove(&name).is_some() {
                    204
                } else {
                    404
                };
                respond(&mut stream, status, "application/json", b"");
            }
            ("GET", None) if path.ends_with("/o") => {
                let prefix = query_value(query, "prefix").unwrap_or_default();
                let items: Vec<String> = objects
                    .keys()
                    .filter(|key| key.starts_with(&prefix))
                    .map(|key| format!("{{\"name\":\"{key}\"}}"))
                    .collect();
                let listing = format!("{{\"items\":[{}]}}", items.join(","));
                respond(&mut stream, 200, "application/json", listing.as_bytes());
            }
            _ => respond(&mut stream, 400, "application/json", b"{}"),
        }
    }

    fn read_request(stream: &TcpStream) -> Option<(String, String, bool, Vec<u8>)> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let mut parts = line.split_whitespace();
        let method = parts.next()?.to_string();
        let target = parts.next()?.to_string();
        let mut declared = 0usize;
        let mut authorised = false;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).ok()? == 0 {
                break;
            }
            let header = header.trim_end().to_ascii_lowercase();
            if header.is_empty() {
                break;
            }
            if let Some(value) = header.strip_prefix("content-length:") {
                declared = value.trim().parse().unwrap_or(0);
            }
            if let Some(value) = header.strip_prefix("authorization:") {
                authorised = !value.trim().is_empty();
            }
        }
        let mut body = vec![0u8; declared];
        if declared > 0 {
            reader.read_exact(&mut body).ok()?;
        }
        Some((method, target, authorised, body))
    }
}

/// Sealed segments are archived to a Cloud Storage bucket the broker was
/// *configured* with, each exactly once and named by its content, and a
/// bucket that stops answering delays no append.
///
/// The directory-archive tests above never reach `CloudStorageBlobStore`,
/// and `config.rs` only parses a bucket target: before this, the bucket path
/// (`open_archive`'s start-up probe, the HTTP client, the archiver's uploads)
/// was code nobody had run. The fake bucket here is a loopback server holding
/// real state, so what the archiver sent is what is asserted on.
///
/// Mutation (run, failed, restored): in `Broker::archive_sealed`, hold the
/// partition's produce lock across the upload — the forty appends below then
/// block on the held bucket instead of finishing, and the bounded receive
/// panics with "the forty appends did not finish while the bucket was held".
#[test]
fn sealed_segments_reach_a_configured_bucket_once_each_and_a_held_bucket_never_delays_an_append() {
    let bucket = fake_bucket::FakeBucket::start();
    let token =
        std::env::temp_dir().join(format!("qip-fabricd-bucket-token-{}", std::process::id()));
    std::fs::write(&token, "bucket-test-token").unwrap();
    let fabric = Fabric::start_on_bucket("bucket", &bucket.url(), &token.display().to_string())
        .expect("a broker starts on a bucket archive whose probe object round-trips");
    assert!(
        bucket.arrived() >= 3,
        "premise: start-up put, read back and deleted the probe object ({} request(s))",
        bucket.arrived()
    );
    assert!(
        bucket.keys_containing("startup-probe").is_empty(),
        "the probe object was left in the bucket"
    );

    // Hold the bucket, then append: nothing may wait on it.
    bucket.hold(true);
    let arrived_when_held = bucket.arrived();
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    let (appended, completed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut sent = Vec::new();
        let mut failure = None;
        for index in 0..40u8 {
            let records = vec![vec![index; 1500]];
            match producer.send(batch_of(
                QosClass::P2MarketJournal,
                &format!("j{index}"),
                &records,
            )) {
                Ok(_) => sent.push(records),
                Err(error) => {
                    failure = Some(format!("append {index} waited on the held bucket: {error}"));
                    break;
                }
            }
        }
        let _ = appended.send((sent, failure));
    });
    let (sent, failure) = completed
        .recv_timeout(StdDuration::from_secs(5))
        .unwrap_or_else(|_| panic!("the forty appends did not finish while the bucket was held"));
    if let Some(error) = failure {
        panic!("{error}");
    }
    wait_until("the archiver has reached the held bucket", || {
        bucket.arrived() > arrived_when_held
    });
    assert!(
        bucket.keys_containing("segments/").is_empty(),
        "premise: the bucket really is held, so nothing has been stored"
    );
    let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
    assert_eq!(
        (high_watermark, archived_through),
        (40, 0),
        "forty appends were acknowledged with nothing archived"
    );

    bucket.hold(false);
    let broker = fabric.running().service().broker();
    wait_until("every sealed journal segment is in the bucket", || {
        let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
        let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
        archived_through == high_watermark && !sealed.is_empty()
    });

    let sealed = broker.sealed_segment_starts(JOURNAL, partition).unwrap();
    assert!(
        sealed.len() >= 5,
        "premise: several segments sealed ({})",
        sealed.len()
    );
    let objects = bucket.keys_containing("segments/");
    assert_eq!(
        objects.len(),
        sealed.len(),
        "one bucket object per sealed segment: {objects:?}"
    );
    for key in &objects {
        assert!(
            key.starts_with("fabricd-0"),
            "{key} is outside the configured prefix"
        );
        let bytes = bucket.object(key).expect("a listed object is stored");
        assert!(
            key.ends_with(&qip_core::hash::sha256_hex(&bytes)),
            "{key} is named by its content"
        );
    }
    assert!(
        bucket
            .uploads()
            .iter()
            .all(|(method, target)| method == "POST" && target.contains("uploadType=media")),
        "every upload was a single media POST"
    );
    assert!(
        bucket.every_request_was_authorised(),
        "a request reached the bucket with no credential"
    );
    std::thread::sleep(StdDuration::from_millis(100));
    assert_eq!(
        bucket.keys_containing("segments/").len(),
        objects.len(),
        "a later pass archives nothing a second time"
    );
    assert_eq!(
        fetch_all(&fabric, AUDITOR, JOURNAL, partition)
            .iter()
            .map(payloads_of)
            .collect::<Vec<_>>(),
        sent,
        "archiving to the bucket changed nothing a consumer reads"
    );
    let _ = std::fs::remove_file(&token);
}

/// R12-DATA-8125: with a locked archive configured, every sealed segment
/// reaches it from the broker's own write, byte for byte and under the same
/// content-addressed name as the landing copy, and the start-up probe left in
/// it is never deleted (the bucket's retention lock would refuse a delete and
/// fail every start).
///
/// Mutation: in `start_composed`, drop `with_locked_copy` from the archiver
/// thread; the landing fills and the locked prefix stays empty, so the wait
/// below times out.
#[test]
fn every_sealed_segment_reaches_the_locked_archive_byte_for_byte_beside_the_landing() {
    let bucket = fake_bucket::FakeBucket::start();
    let token =
        std::env::temp_dir().join(format!("qip-fabricd-locked-token-{}", std::process::id()));
    std::fs::write(&token, "locked-test-token").unwrap();
    let fabric =
        Fabric::start_on_bucket_with_locked("locked", &bucket.url(), &token.display().to_string())
            .expect("a broker starts with a landing bucket and a locked archive bucket");
    assert_eq!(
        bucket
            .keys_containing("locked-0/fabricd/startup-probe")
            .len(),
        1,
        "premise: the locked archive's probe was written and is not deleted"
    );
    assert!(
        bucket
            .keys_containing("fabricd-0/fabricd/startup-probe")
            .is_empty(),
        "premise: the landing's probe is still deleted"
    );
    let partition = own_partition(CELL_A);
    let mut producer = fabric.producer(CELL_A, JOURNAL, partition, QosClass::P2MarketJournal);
    producer.init().unwrap();
    for index in 0..40u8 {
        producer
            .send(batch_of(
                QosClass::P2MarketJournal,
                &format!("j{index}"),
                &[vec![index; 1500]],
            ))
            .unwrap();
    }
    let broker = fabric.running().service().broker();
    wait_until("every sealed journal segment is archived", || {
        let (_, high_watermark, archived_through) = metadata(&fabric, AUDITOR, JOURNAL, partition);
        archived_through == high_watermark
            && !broker
                .sealed_segment_starts(JOURNAL, partition)
                .unwrap()
                .is_empty()
    });
    let landed: Vec<String> = bucket
        .keys_containing("fabricd-0/segments/")
        .into_iter()
        .map(|key| key.trim_start_matches("fabricd-0/").to_string())
        .collect();
    let kept: Vec<String> = bucket
        .keys_containing("locked-0/segments/")
        .into_iter()
        .map(|key| key.trim_start_matches("locked-0/").to_string())
        .collect();
    assert!(
        landed.len() >= 5,
        "premise: several segments landed ({})",
        landed.len()
    );
    assert_eq!(
        kept, landed,
        "the locked archive holds a different set from the landing"
    );
    for key in &kept {
        assert_eq!(
            bucket.object(&format!("locked-0/{key}")),
            bucket.object(&format!("fabricd-0/{key}")),
            "{key} differs between the landing and the locked archive"
        );
    }
    let _ = std::fs::remove_file(&token);
}

/// Decision 33.338 (R12-SEC-9128). The execution nodes reach the broker on
/// its Reflex interface, so the broker serves the protocol on a second
/// address beside its first. This holds that the second listener is the same
/// door, not a side door: under mutual TLS a certificate the peer list
/// admits gets the same answer on both listeners, and on the second listener
/// a certificate the pool issued to a workload the list does not name is
/// refused, as is a plaintext client. The outsider's refusal on the first
/// listener is asserted too, so the comparison is between two listeners that
/// each refuse it, not one that was never asked.
///
/// Mutation: bind the second listener with `Server::bind` (plaintext) in
/// `start_composed`; the admitted certificate's call on it fails and so
/// does this.
#[test]
fn a_second_listen_address_serves_the_protocol_under_the_same_mutual_tls_admission_as_the_first() {
    use qip_transport::tls::{LinkSecurity, WorkloadIdentity};

    const OUTSIDER: &str = "ledgerd-test";
    let ca = certs::authority("fabric pool");
    let server = certs::leaf(&ca, 2, "localhost");
    let admitted_leaf = certs::leaf(&ca, 3, OPERATOR);
    let outsider_leaf = certs::leaf(&ca, 4, OUTSIDER);
    let pki = std::env::temp_dir().join(format!(
        "qip-fabricd-second-listener-pki-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&pki);
    std::fs::create_dir_all(&pki).unwrap();
    let write = |name: &str, text: String| {
        let path = pki.join(name);
        std::fs::write(&path, text).unwrap();
        path.display().to_string()
    };
    let chain = write("chain.pem", server.certificate_pem());
    let key = write("key.pem", server.key_pem());
    let roots = write("roots.pem", ca.certificate_pem());

    let fabric = Fabric::start_configured(
        "second-listener",
        &catalogue_json(&base_grants(), "archived"),
        &[
            (qip_transport::tls::TLS_MODE_VARIABLE, "mtls"),
            (qip_transport::tls::TLS_CERTIFICATE_CHAIN_VARIABLE, &chain),
            (qip_transport::tls::TLS_PRIVATE_KEY_VARIABLE, &key),
            (qip_transport::tls::TLS_TRUST_ROOTS_VARIABLE, &roots),
            (qip_fabricd::config::ADMITTED_PEERS, OPERATOR),
            (qip_fabricd::config::LISTEN_REFLEX, "127.0.0.1:0"),
        ],
    )
    .expect("a broker with two mutual-TLS protocol listeners starts");
    let port_of = |address: &str| address.rsplit(':').next().unwrap().to_string();
    let first = port_of(fabric.running().address());
    let second = port_of(
        fabric
            .running()
            .reflex_address()
            .expect("the broker reports its second listener"),
    );
    assert_ne!(
        first, second,
        "premise: two listeners, not one reported twice"
    );

    let request = || {
        Request::Metadata(MetadataRequest {
            stream: JOURNAL.to_string(),
            partition: 0,
        })
    };
    let over_tls = |leaf: &certs::Minted, port: &str| {
        let identity = WorkloadIdentity::from_pem(
            leaf.certificate_pem().as_bytes(),
            leaf.key_pem().as_bytes(),
            ca.certificate_pem().as_bytes(),
        )
        .expect("minted material loads");
        HttpTransport::over(
            &LinkSecurity::MutualTls(Arc::new(identity)),
            &format!("localhost:{port}"),
            BearerToken::new(token(fabric.number, AUDITOR)).unwrap(),
        )
        .expect("a transport over the link")
        .call(request(), timeouts())
    };

    let on_first = match over_tls(&admitted_leaf, &first) {
        Ok(Response::Metadata(metadata)) => metadata.leader_epoch(),
        other => panic!("premise: the first listener serves an admitted peer, got {other:?}"),
    };
    match over_tls(&admitted_leaf, &second) {
        Ok(Response::Metadata(metadata)) => assert_eq!(
            metadata.leader_epoch(),
            on_first,
            "the second listener answered from another broker"
        ),
        other => panic!("the second listener refused a peer the first admits: {other:?}"),
    }
    for (port, which) in [(&first, "first"), (&second, "second")] {
        let outsider = over_tls(&outsider_leaf, port);
        assert!(
            !matches!(outsider, Ok(Response::Metadata(_))),
            "the {which} listener served a certificate the peer list does not name: {outsider:?}"
        );
    }
    let plaintext = HttpTransport::new(
        format!("http://127.0.0.1:{second}"),
        BearerToken::new(token(fabric.number, AUDITOR)).unwrap(),
    )
    .call(request(), timeouts());
    assert!(
        !matches!(plaintext, Ok(Response::Metadata(_))),
        "the second listener served a plaintext client: {plaintext:?}"
    );
    let _ = std::fs::remove_dir_all(&pki);
}

/// Decision 33.338 (R12-SEC-9128), round 53 pass 3. The execution nodes
/// reach the broker on its second listener and nowhere else, so that
/// listener stopping is the broker being down for every node. Until this
/// pass health and `Running::wait` watched the first listener alone: the
/// second's thread could end and health still answered 200 `ready`, the
/// `serving` gauge still read 1, and `wait` kept blocking, so `main` never
/// exited and the unit never restarted the broker. This stops the second
/// listener alone, proves the first still answers, so that what health
/// reports is the second's stop and not a general one, and holds health,
/// the gauge and `wait` to it.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte: the
/// listener guard's drop not clearing `serving` (fails at the 503); the
/// second listener's thread holding no guard (fails at the 503); `wait`
/// joining the first listener's thread alone (fails at "wait did not
/// return").
#[test]
fn a_second_listener_that_stops_is_reported_by_health_and_ends_wait() {
    let mut fabric = Fabric::start_configured(
        "second-listener-stops",
        &catalogue_json(&base_grants(), "leader_only"),
        &[(qip_fabricd::config::LISTEN_REFLEX, "127.0.0.1:0")],
    )
    .expect("a broker with a second protocol listener starts");
    let number = fabric.number;
    let answers = move |address: &str| {
        matches!(
            HttpTransport::new(
                format!("http://{address}"),
                BearerToken::new(token(number, AUDITOR)).unwrap(),
            )
            .call(
                Request::Metadata(MetadataRequest {
                    stream: JOURNAL.to_string(),
                    partition: 0,
                }),
                timeouts(),
            ),
            Ok(Response::Metadata(_))
        )
    };
    let first = fabric.running().address().to_string();
    let second = fabric
        .running()
        .reflex_address()
        .expect("the broker reports its second listener")
        .to_string();
    assert!(answers(&first), "premise: the first listener serves");
    assert!(answers(&second), "premise: the second listener serves");
    let (status, body) = fabric.health("/healthz");
    assert_eq!(
        status, 200,
        "premise: ready with both listeners serving: {body}"
    );

    assert!(
        fabric.running.as_mut().unwrap().stop_reflex_listener(),
        "premise: the broker has a second listener to stop"
    );
    assert!(
        !answers(&second),
        "premise: the second listener no longer answers"
    );
    assert!(
        answers(&first),
        "premise: the first listener still answers, so what follows is the second's stop alone"
    );

    let (status, body) = fabric.health("/healthz");
    assert_eq!(
        status, 503,
        "health reports ready while the listener the nodes reach is down: {body}"
    );
    assert!(body.contains(r#""serving":false"#), "{body}");
    assert!(body.contains(r#""status":"not_ready""#), "{body}");
    let (_, exposition) = fabric.health("/metrics");
    assert!(
        exposition.contains("qip_event_fabric_serving 0"),
        "the serving gauge reads 1 with the second listener down:\n{exposition}"
    );

    let mut running = fabric.running.take().expect("running");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let stopped = running.wait();
        let _ = sender.send((stopped, running));
    });
    let (stopped, running) = receiver
        .recv_timeout(StdDuration::from_secs(10))
        .expect("wait did not return when the second listener stopped");
    fabric.running = Some(running);
    assert_eq!(
        stopped,
        qip_fabricd::ProtocolListener::Reflex,
        "wait named the wrong listener"
    );
    assert!(
        !answers(&first),
        "wait returned with the first listener still serving on its own"
    );
}
