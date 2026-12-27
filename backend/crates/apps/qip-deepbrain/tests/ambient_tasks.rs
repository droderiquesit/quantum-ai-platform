//! R12-AMBIENT-10108: ambient models publish research and opportunity tasks
//! to the event fabric. The real `qip-streaming` broker serves an in-process
//! catalogue with a P3 research stream, the deep brain's publisher produces
//! one activated task over loopback HTTP, and the broker holds the typed
//! record on `research.task_published`. `main.rs` wires the build and the
//! per-cycle publish call as the binary's composition root.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use qip_contracts::ambient::{
    AmbientSignal, AttentionRouter, Detection, Disposition, Pathway, RoutingPolicy, SignalClass,
    Trigger,
};
use qip_core::deployment::Deployment;
use qip_core::{Clock, Decimal, Duration as QipDuration, SystemClock, Timestamp, sha256_hex};
use qip_deepbrain::ambient_tasks::{
    FABRIC_PARTITION_VARIABLE, FABRIC_TOKEN_VARIABLE, FABRIC_URL_VARIABLE, IDENTITY,
    ResearchTaskPublished, TaskKind, build, read_fabric, tasks_in_round,
};
use qip_deepbrain::research::ResearchRound;
use qip_events::Topic;
use qip_events::event_fabric::bindings::{RESEARCH_TASK_PUBLISHED, RESEARCH_TASKS_STREAM};
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::codec::{Batch, DecodeOutcome, Provenance};
use qip_events::event_fabric::envelope::{FabricContext, FabricEnvelope};
use qip_events::event_fabric::policy::{QosClass, StreamPolicy};
use qip_events::event_fabric::schema_id::{SchemaId, Shape};
use qip_storage::segment::log::SegmentLogConfig;
use qip_streaming::event_fabric::broker::Broker;
use qip_streaming::event_fabric::service::{SegmentConfigFor, Service, TopiclessStreams};
use qip_transport::event_fabric::auth::{self, IdentityTable};
use qip_transport::server::{Handler, Request, Response, Server, ServerLimits};

const TOKEN: &str = "fixture-token-deepbrain-ambient-tasks-0000000000000000000000";
const CATALOGUE_VARIABLE: &str = qip_desk_ship::CATALOGUE_VARIABLE;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_790_000_000 + secs)
}

fn lookup(pairs: &[(&str, String)]) -> impl Fn(&str) -> Option<String> + use<> {
    let map: std::collections::BTreeMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect();
    move |name: &str| map.get(name).cloned()
}

fn signal(id: &str, class: SignalClass, subject: &str) -> AmbientSignal {
    AmbientSignal::new(
        id,
        class,
        subject,
        6_000,
        Trigger::Event("ambient-weak-signal".to_string()),
        at(0),
        Detection {
            observed_deviation: Decimal::from_int(2),
            expected_baseline: Decimal::from_int(1),
            horizon: QipDuration::ZERO,
            novelty_bp: 6_000,
            affected_entities: vec![subject.to_string()],
            urgency_bp: 6_000,
            wake_targets: vec![Pathway::ResearchTask],
            evidence_ids: vec![format!("evidence:{subject}")],
            expiry: at(300),
        },
    )
    .expect("a valid signal")
}

fn activated_round() -> ResearchRound {
    let opportunity = signal(
        "ambient-1",
        SignalClass::Opportunity,
        "weak-signal:breadth:up",
    );
    let surprise = signal("ambient-2", SignalClass::Surprise, "forecast-miss:AAA");
    let mut router = AttentionRouter::new(
        RoutingPolicy::standard(1, 32, QipDuration::from_secs(60), 8).unwrap(),
    );
    let mut events = router.route(&opportunity, at(1)).unwrap();
    events.extend(router.route(&surprise, at(1)).unwrap());
    assert_eq!(
        events
            .iter()
            .filter(|event| {
                event.pathway == Pathway::ResearchTask
                    && event.disposition == Disposition::Activated
            })
            .count(),
        1,
        "premise: one activated research pathway"
    );
    ResearchRound {
        signals: vec![opportunity, surprise],
        attention_events: events,
        ..ResearchRound::default()
    }
}

/// A catalogue with `research.local` declared on P3 carrying the new topic,
/// and a produce grant for the deep brain's identity. The committed local
/// catalogue carries no P3 research stream yet; the deployed catalogue patch
/// is an infrastructure lane, so this fixture adds the declared stream
/// in memory without touching the committed file.
fn research_catalogue(include_stream: bool, include_topic: bool, include_grant: bool) -> Vec<u8> {
    let committed = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../infrastructure/event-fabric/streams.local.json"),
    )
    .expect("the committed local catalogue");
    let mut root: serde_json::Value = serde_json::from_slice(&committed).unwrap();
    if include_stream {
        let topics = if include_topic {
            vec!["research.task_published"]
        } else {
            vec![]
        };
        root["streams"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "name": RESEARCH_TASKS_STREAM,
                "partitions": 1,
                "qos_class": "p3_research",
                "partition_key": "cell",
                "ordering": "per_partition",
                "retention": "episodic",
                "replication_factor": 1,
                "mirroring": "none",
                "overload_policy": "throttle_with_gap",
                "ack_profile": "leader_only",
                "byte_quota_per_producer": 262144,
                "message_quota_per_producer": 64,
                "lag_limit": 64,
                "entitlement_dataset": "qip-research-tasks",
                "entitlement_usage": "research",
                "seal_age_ms": 1000,
                "peak_bytes_per_second": 262144,
                "topics": topics,
            }));
    }
    if include_grant && include_stream {
        root["grants"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "identity": IDENTITY,
                "stream": RESEARCH_TASKS_STREAM,
                "permission": "produce",
                "key_scope": "own_key",
            }));
    }
    let _: Catalogue = Catalogue::parse(&serde_json::to_vec(&root).unwrap())
        .expect("premise: the fixture catalogue parses");
    serde_json::to_vec(&root).unwrap()
}

fn write_catalogue(bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "qip-deepbrain-ambient-tasks-catalogue-{}-{}.json",
        std::process::id(),
        sha256_hex(bytes).get(..12).unwrap_or("0")
    ));
    std::fs::write(&path, bytes).expect("the fixture catalogue writes");
    path
}

struct DataPlane(Arc<Service>);

impl Handler for DataPlane {
    fn handle(&self, request: &Request) -> Response {
        let handled = self.0.handle(
            request.header(auth::HEADER),
            None,
            &request.path,
            &request.body,
        );
        Response::new(handled.status, "application/json", handled.body)
    }
}

struct Fabric {
    root: PathBuf,
    service: Arc<Service>,
    address: String,
    stop: Arc<AtomicBool>,
    stop_server: Arc<AtomicBool>,
}

impl Fabric {
    fn start(catalogue: Vec<u8>) -> Self {
        let root = std::env::temp_dir().join(format!(
            "qip-deepbrain-ambient-tasks-broker-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let catalogue = Catalogue::parse(&catalogue).unwrap();
        let identities =
            IdentityTable::parse(&format!("{IDENTITY} {}\n", sha256_hex(TOKEN.as_bytes())))
                .unwrap();
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let broker = Arc::new(
            Broker::open(root.join("broker"), clock.clone())
                .unwrap()
                .with_region("europe-west2")
                .unwrap(),
        );
        let segments: SegmentConfigFor = Arc::new(move |policy: &StreamPolicy| {
            SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required())
        });
        let service = Arc::new(
            Service::new(
                broker,
                identities,
                &catalogue,
                1,
                segments,
                TopiclessStreams::AdmitAll,
            )
            .unwrap(),
        );
        let server = Server::bind(
            "127.0.0.1:0",
            Arc::new(DataPlane(service.clone())),
            ServerLimits::default(),
        )
        .unwrap();
        let address = server.local_address().unwrap();
        let stop_server = server.shutdown_handle();
        std::thread::spawn(move || {
            let _ = server.serve();
        });
        Self {
            root,
            service,
            address,
            stop: Arc::new(AtomicBool::new(false)),
            stop_server,
        }
    }

    fn events(&self, stream: &str) -> Vec<qip_events::AnyEvent> {
        let broker = self.service.broker();
        let fetched = broker.fetch(stream, 0, 0, 1024 * 1024).unwrap();
        let bytes = qip_core::hash::from_hex(fetched.batches()).unwrap();
        let mut events = Vec::new();
        let mut rest = bytes.as_slice();
        while !rest.is_empty() {
            let DecodeOutcome::Complete(batch) = Batch::decode(rest).unwrap() else {
                panic!("a fetch never answers with a torn batch");
            };
            let consumed = batch.encode().unwrap().len();
            let context = FabricContext {
                stream: stream.to_string(),
                region: None,
                partition: 0,
                qos_class: QosClass::P3Research,
                auth_context: "test".to_string(),
                provenance: "test".to_string(),
            };
            for index in 0..batch.records.len() {
                if let Ok(envelope) =
                    FabricEnvelope::open(&batch, index, &context, &[RESEARCH_TASK_PUBLISHED])
                {
                    events.push(envelope.event().clone());
                }
            }
            rest = &rest[consumed..];
        }
        events
    }
}

impl Drop for Fabric {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.stop_server.store(true, Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(&self.address);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn an_activated_ambient_task_is_published_over_the_real_broker_as_a_p3_research_record() {
    let catalogue = research_catalogue(true, true, true);
    let catalogue_path = write_catalogue(&catalogue);
    let fabric = Fabric::start(catalogue.clone());
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let lookup = lookup(&[
        (FABRIC_URL_VARIABLE, format!("http://{}", fabric.address)),
        (FABRIC_TOKEN_VARIABLE, TOKEN.to_string()),
        (FABRIC_PARTITION_VARIABLE, "0".to_string()),
        ("QIP_TLS_MODE", "plaintext".to_string()),
        (CATALOGUE_VARIABLE, catalogue_path.display().to_string()),
    ]);
    let (publisher, issued) =
        build(Deployment::Local, &clock, &lookup).expect("the publisher builds");
    assert!(
        issued.is_none(),
        "plaintext local link issues no certificate"
    );
    let mut publisher = publisher.expect("a publisher is configured");
    assert_eq!(publisher.stream(), RESEARCH_TASKS_STREAM);

    let round = activated_round();
    let published = publisher
        .publish_round(&round, at(10))
        .expect("the broker takes the task");
    assert_eq!(published, 1, "one task for one activated research pathway");
    assert_eq!(publisher.sent(), 1);

    let events = fabric.events(RESEARCH_TASKS_STREAM);
    assert_eq!(events.len(), 1, "the broker holds one record on the stream");
    let event = &events[0];
    assert_eq!(event.topic, Topic::ResearchTaskPublished);
    assert_eq!(event.topic.name(), "research.task_published");
    assert_eq!(event.schema_version, 1);
    assert_eq!(event.lineage.producer, "qip-deepbrain.ambient-tasks");
    let decoded = event
        .decode::<ResearchTaskPublished>()
        .expect("the broker record decodes as the task contract");
    let task = decoded.body;
    assert_eq!(task.kind, TaskKind::Opportunity);
    assert_eq!(task.subject, "weak-signal:breadth:up");
    assert_eq!(task.signal_class, SignalClass::Opportunity);
    assert_eq!(task.pathway, Pathway::ResearchTask);
    assert_eq!(task.evidence_ids, vec!["evidence:weak-signal:breadth:up"]);
    assert_eq!(task.originating_models, vec!["ambient-weak-signal"]);
    assert_eq!(task.feedback_link, "ambient-1");
    assert_eq!(
        qip_deepbrain::ambient_tasks::authority_boundary(&task),
        qip_contracts::ambient::AuthorityBoundary::AdvisoryOnly
    );
    assert!(task.task_id.starts_with("task-attention-"));

    // The batch is a P3 record stamped by the writer as Desk provenance.
    let fetched = fabric
        .service
        .broker()
        .fetch(RESEARCH_TASKS_STREAM, 0, 0, 1024 * 1024)
        .unwrap();
    let bytes = qip_core::hash::from_hex(fetched.batches()).unwrap();
    let DecodeOutcome::Complete(batch) = Batch::decode(&bytes).unwrap() else {
        panic!("premise: one complete batch");
    };
    assert_eq!(batch.schema_id, QosClass::P3Research.batch_schema_id());
    assert_eq!(batch.provenance, Some(Provenance::Desk));
    let _ = std::fs::remove_file(catalogue_path);
}

#[test]
fn an_empty_round_publishes_nothing_and_a_round_with_one_task_publishes_once() {
    let catalogue = research_catalogue(true, true, true);
    let catalogue_path = write_catalogue(&catalogue);
    let fabric = Fabric::start(catalogue);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let lookup = lookup(&[
        (FABRIC_URL_VARIABLE, format!("http://{}", fabric.address)),
        (FABRIC_TOKEN_VARIABLE, TOKEN.to_string()),
        (FABRIC_PARTITION_VARIABLE, "0".to_string()),
        ("QIP_TLS_MODE", "plaintext".to_string()),
        (CATALOGUE_VARIABLE, catalogue_path.display().to_string()),
    ]);
    let (mut publisher, _) = build(Deployment::Local, &clock, &lookup).unwrap();
    let mut publisher = publisher.take().unwrap();
    assert_eq!(
        publisher
            .publish_round(&ResearchRound::default(), at(10))
            .unwrap(),
        0
    );
    assert!(fabric.events(RESEARCH_TASKS_STREAM).is_empty());
    let first = activated_round();
    assert_eq!(tasks_in_round(&first).len(), 1);
    assert_eq!(publisher.publish_round(&first, at(10)).unwrap(), 1);
    assert_eq!(fabric.events(RESEARCH_TASKS_STREAM).len(), 1);
    let _ = std::fs::remove_file(catalogue_path);
}

#[test]
fn a_missing_stream_topic_or_grant_refuses_the_publisher_at_start() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    for (include_stream, include_topic, include_grant, needle) in [
        (false, true, true, "declares no such stream"),
        (true, false, true, "does not declare topic"),
        (true, true, false, "holds no produce grant"),
    ] {
        let catalogue = research_catalogue(include_stream, include_topic, include_grant);
        let path = write_catalogue(&catalogue);
        let lookup = lookup(&[
            (FABRIC_URL_VARIABLE, "http://127.0.0.1:9".to_string()),
            (FABRIC_TOKEN_VARIABLE, TOKEN.to_string()),
            ("QIP_TLS_MODE", "plaintext".to_string()),
            (CATALOGUE_VARIABLE, path.display().to_string()),
        ]);
        let error = build(Deployment::Local, &clock, &lookup)
            .expect_err("an uncovered research stream refuses start");
        assert!(
            error.message().contains(needle),
            "refusal should name `{needle}`: {}",
            error.message()
        );
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn the_catalogue_must_be_mounted_when_the_fabric_url_is_set() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let lookup = lookup(&[
        (FABRIC_URL_VARIABLE, "http://127.0.0.1:9".to_string()),
        (FABRIC_TOKEN_VARIABLE, TOKEN.to_string()),
        ("QIP_TLS_MODE", "plaintext".to_string()),
    ]);
    let error = build(Deployment::Local, &clock, &lookup).expect_err("no catalogue refuses start");
    assert!(
        error.message().contains(CATALOGUE_VARIABLE),
        "{}",
        error.message()
    );
    assert_eq!(read_fabric(&|_| None).unwrap().is_none(), true);
}

#[test]
fn the_main_composition_root_builds_the_publisher_and_publishes_each_cycle() {
    let main =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"))
            .expect("src/main.rs is readable");
    assert!(
        main.contains("qip_deepbrain::ambient_tasks::build("),
        "main.rs no longer builds the ambient task publisher"
    );
    assert!(
        main.contains("publisher.publish_round(round, clock.now())"),
        "main.rs no longer hands each research round's tasks to the publisher"
    );
    // The tests here also prove the wire contract's shape independently of
    // main: one task on the P3 research stream with the advisory boundary.
    assert_eq!(RESEARCH_TASK_PUBLISHED.qos_class, QosClass::P3Research);
    assert_eq!(RESEARCH_TASKS_STREAM, "research.local");
}

#[test]
fn the_task_schema_is_locked_in_the_shared_schema_lock() {
    let round = activated_round();
    let task = &tasks_in_round(&round)[0];
    let shape = Shape::of(task).unwrap();
    let schema_id = SchemaId::new(Topic::ResearchTaskPublished.name(), 1, &shape);
    let lock: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../libs/qip-events/schemas.lock.json"),
        )
        .expect("the schema lock reads"),
    )
    .expect("the schema lock parses");
    let row = lock
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["topic"] == "research.task_published" && row["version"] == 1)
        .expect("the schema lock holds the research task row");
    assert_eq!(
        row["type_name"],
        std::any::type_name::<ResearchTaskPublished>()
    );
    assert_eq!(row["schema_id"], schema_id.as_str());
    assert_eq!(row["shape"], serde_json::to_value(&shape).unwrap());
}
