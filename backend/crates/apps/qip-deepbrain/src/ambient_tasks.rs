//! The deep brain's publisher of ambient research and opportunity tasks to
//! the event fabric (R12-AMBIENT-10108, ADR 0478).
//!
//! The ambient models and the attention router already produce
//! [`AmbientSignal`]s and [`AttentionEvent`]s: a surprise, a precursor run or
//! a weak-signal breadth becomes an activated `ResearchTask` pathway in the
//! sweep's [`ResearchRound`](crate::research::ResearchRound). Before this
//! module those activations lived only in the sweep's in-process journal — a
//! surprise nobody outside this process could act on.
//!
//! Here every activated research-task pathway becomes one typed
//! [`ResearchTaskPublished`] record on the P3 research stream
//! [`RESEARCH_TASKS_STREAM`](qip_events::event_fabric::bindings::RESEARCH_TASKS_STREAM),
//! carried by the same broker, token and TLS link the deep brain's other
//! fabric producer uses (`QIP_FABRIC_URL`, `QIP_FABRIC_TOKEN`,
//! `QIP_FABRIC_TOKEN_FILE`, `QIP_FABRIC_PARTITION`). The task is advice for
//! the research desk and the receiving brain; it grants no execution
//! authority and the record carries [`AuthorityBoundary::AdvisoryOnly`].
//!
//! # Fail closed
//!
//! With `QIP_FABRIC_URL` unset the publisher is absent and the start-up
//! banner says so. With it set the publisher refuses to start unless the
//! broker's stream catalogue names `research.local` carrying
//! `research.task_published`, grants the deep brain's identity `produce` on
//! it, and the TLS link agrees with the endpoint's scheme. A publisher bound
//! to a stream no grant covers would be refused by the broker batch by batch;
//! the refusal belongs at start. The deployed catalogue and endpoint are
//! infrastructure paths: this build adds the code seam, and the lane patch
//! adds the stream declaration and grant.

use crate::research::ResearchRound;
use qip_contracts::ambient::{
    AmbientSignal, AttentionEvent, AuthorityBoundary, Disposition, Pathway, SignalClass, Trigger,
};
use qip_core::canonical::canonical_json;
use qip_core::error::{Error, Result};
use qip_core::{Clock, CorrelationId, EventId, Lineage, Timestamp, TraceId, sha256_hex};
use qip_events::event_fabric::bindings::{RESEARCH_TASK_PUBLISHED, RESEARCH_TASKS_STREAM};
use qip_events::event_fabric::catalogue::Permission;
use qip_events::event_fabric::codec::{Batch, MessageType, PayloadCodec, Provenance, Record};
use qip_events::event_fabric::policy::{BATCH_SCHEMA_VERSION, QosClass};
use qip_events::{AnyEvent, EventBody, Topic};
use qip_transport::breaker::BreakerPolicy;
use qip_transport::event_fabric::auth::BearerToken;
use qip_transport::event_fabric::producer::{Producer, ProducerConfig};
use qip_transport::event_fabric::transport::{HttpTransport, Timeouts};
use qip_transport::tls::{LinkSecurity, TlsSource, WorkloadIdentity};
use qip_transport::{RetryPolicy, ThreadSleeper};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

/// The fabric endpoint, `https://host:port` over mutual TLS (ADR 0112), or
/// `http://host:port` on a `local` deployment that chose plaintext.
pub const FABRIC_URL_VARIABLE: &str = "QIP_FABRIC_URL";
/// The bearer token the fabric checks, directly or through `_FILE`.
pub const FABRIC_TOKEN_VARIABLE: &str = "QIP_FABRIC_TOKEN";
/// The partition the research tasks are produced to.
pub const FABRIC_PARTITION_VARIABLE: &str = "QIP_FABRIC_PARTITION";
/// The fabric identity the deep brain presents on its token (decision 33.490):
/// the same identity its desk shipper holds, now granted produce on the
/// research stream too.
pub const IDENTITY: &str = "reflex:desk-deep";
/// The broker's producer id for this stream. One deep brain produces under
/// this id; a second incarnation fences it, as for every fabric producer.
pub const PRODUCER_ID: &str = "qip-deepbrain-ambient-tasks";
/// The producer named on every task record's lineage.
pub const PRODUCER_ORIGIN: &str = "qip-deepbrain.ambient-tasks";
/// The largest batch sent in one produce call, in payload bytes, so a sweep
/// with many tasks cannot exceed a stream's byte quota in one refusal.
const BATCH_PAYLOAD_BYTES: usize = 65_536;
/// The longest the publisher waits on any one call that leaves the process.
const CALL_TIMEOUTS: Timeouts = Timeouts::new(
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(10),
);

/// What kind of task an ambient activation raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    /// A question to research: a surprise, assumption or other deviation the
    /// router sent to the research pathway.
    Research,
    /// An opportunity to investigate: the router sent an `Opportunity`
    /// signal to the research pathway.
    Opportunity,
}

impl TaskKind {
    /// The kind one signal's activation becomes.
    pub fn of(signal: &AmbientSignal) -> Self {
        match signal.class() {
            SignalClass::Opportunity => Self::Opportunity,
            SignalClass::Surprise
            | SignalClass::Risk
            | SignalClass::Assumption
            | SignalClass::Capital => Self::Research,
        }
    }
}

/// One research or opportunity task the ambient mesh published to the
/// event fabric. A self-contained record: the receiving brain or desk can
/// decode it without this process's journal, and both the signal that raised
/// it and the attention event that activated it travel whole for replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchTaskPublished {
    /// Stable task identity, unique to the attention event that activated it.
    pub task_id: String,
    /// Whether the task is an opportunity or a research question.
    pub kind: TaskKind,
    /// The signal's subject.
    pub subject: String,
    /// The signal's class.
    pub signal_class: SignalClass,
    /// The pathway the router activated (`ResearchTask`).
    pub pathway: Pathway,
    /// The signal's severity, in basis points.
    pub severity_bp: u32,
    /// The signal's novelty, in basis points.
    pub novelty_bp: u32,
    /// The signal's urgency, in basis points.
    pub urgency_bp: u32,
    /// What raised the signal: a scheduled model or an event detector.
    pub triggered_by: Trigger,
    /// The entities the deviation affects.
    pub affected_entities: Vec<String>,
    /// The evidence ids that let a reader replay the signal.
    pub evidence_ids: Vec<String>,
    /// The detectors that raised the signal, from the attention event.
    pub originating_models: Vec<String>,
    /// The priority the router ranked the activation by, in basis points.
    pub priority_bp: u32,
    /// The key an advisory completion is filed under.
    pub feedback_link: String,
    /// When the signal was detected.
    pub detected_at: Timestamp,
    /// When the signal stops mattering.
    pub expires_at: Timestamp,
    /// The whole signal, so the task is replayable without a join.
    pub signal: AmbientSignal,
    /// The whole attention event that activated the research pathway.
    pub attention: AttentionEvent,
}

impl EventBody for ResearchTaskPublished {
    const TOPIC: Topic = Topic::ResearchTaskPublished;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(self.task_id.clone())
    }
}

/// Every activated research-task pathway in `round`, in routing order, one
/// task per attention event. Deferred, shed, expired, clustered and
/// quarantined events raised no task, and an event whose signal is not in the
/// round (a signal deferred from an earlier sweep) is skipped rather than
/// invented.
pub fn tasks_in_round(round: &ResearchRound) -> Vec<ResearchTaskPublished> {
    let mut tasks = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for event in &round.attention_events {
        if event.pathway != Pathway::ResearchTask || event.disposition != Disposition::Activated {
            continue;
        }
        let Some(signal) = round
            .signals
            .iter()
            .find(|signal| signal.id() == event.signal_id)
        else {
            continue;
        };
        let task_id = format!("task-{}", event.id);
        if !seen.insert(task_id.clone()) {
            continue;
        }
        tasks.push(ResearchTaskPublished {
            task_id,
            kind: TaskKind::of(signal),
            subject: signal.subject().to_string(),
            signal_class: signal.class(),
            pathway: event.pathway,
            severity_bp: signal.severity_bp(),
            novelty_bp: signal.novelty_bp(),
            urgency_bp: signal.urgency_bp(),
            triggered_by: signal.trigger().clone(),
            affected_entities: signal.affected_entities().to_vec(),
            evidence_ids: signal.evidence_ids().to_vec(),
            originating_models: event.originating_models.clone(),
            priority_bp: event.priority_bp,
            feedback_link: event.feedback_link.clone(),
            detected_at: signal.detected_at(),
            expires_at: signal.expiry(),
            signal: signal.clone(),
            attention: event.clone(),
        });
    }
    tasks
}

/// Where the fabric is and how this publisher authenticates to it.
#[derive(Debug)]
pub struct FabricSettings {
    pub url: String,
    pub partition: u32,
    token: BearerToken,
}

/// Read the fabric settings through `lookup`. `None` when no endpoint is
/// set. A partition without an endpoint, or an endpoint that is not a bare
/// `scheme://host:port`, is refused.
pub fn read_fabric(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<FabricSettings>> {
    let set = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
    match set(FABRIC_URL_VARIABLE) {
        Some(url) => FabricSettings::read(url.trim(), lookup).map(Some),
        None if set(FABRIC_PARTITION_VARIABLE).is_some() => Err(Error::invalid(format!(
            "configuration: {FABRIC_PARTITION_VARIABLE} is set and {FABRIC_URL_VARIABLE} is \
             not; a partition nothing produces to reads as a destination. Set \
             {FABRIC_URL_VARIABLE} or unset the partition"
        ))),
        None => Ok(None),
    }
}

impl FabricSettings {
    fn read(url: &str, lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        if !(url.starts_with("http://") || url.starts_with("https://"))
            || url.trim_end_matches('/') != url
            || url.matches('/').count() > 2
        {
            return Err(Error::invalid(format!(
                "configuration: {FABRIC_URL_VARIABLE}={url} must be a scheme and authority, \
                 `https://host:port` (or `http://` on a local deployment), with no path; the \
                 producer appends each route"
            )));
        }
        let partition = match lookup(FABRIC_PARTITION_VARIABLE).filter(|v| !v.trim().is_empty()) {
            Some(value) => value.trim().parse::<u32>().map_err(|_| {
                Error::invalid(format!(
                    "configuration: {FABRIC_PARTITION_VARIABLE}={value} is not a partition number"
                ))
            })?,
            None => 0,
        };
        let token = BearerToken::resolve(
            FABRIC_TOKEN_VARIABLE,
            lookup(FABRIC_TOKEN_VARIABLE),
            lookup(&format!(
                "{FABRIC_TOKEN_VARIABLE}{}",
                qip_core::secret::FILE_SUFFIX
            )),
        )
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
        Ok(Self {
            url: url.to_string(),
            partition,
            token,
        })
    }
}

/// The publisher, holding one producer on the P3 research stream.
#[derive(Debug)]
pub struct AmbientTaskPublisher {
    producer: Producer,
    url: String,
    sent: u64,
}

impl AmbientTaskPublisher {
    /// The stream this publisher writes to.
    pub fn stream(&self) -> &str {
        self.producer.stream()
    }

    /// How many task records the broker has acknowledged since start.
    pub fn sent(&self) -> u64 {
        self.sent
    }

    /// Publish every activated research-task pathway in `round` to the
    /// research stream and return how many tasks were acknowledged. A round
    /// with no activated research task sends nothing and returns zero.
    pub fn publish_round(&mut self, round: &ResearchRound, now: Timestamp) -> Result<usize> {
        let tasks = tasks_in_round(round);
        if tasks.is_empty() {
            return Ok(0);
        }
        let mut records = Vec::with_capacity(tasks.len());
        for task in &tasks {
            records.push(task_record(task, now)?);
        }
        let mut group: Vec<Record> = Vec::new();
        let mut bytes = 0usize;
        for record in records {
            let size = record.payload.len();
            if !group.is_empty() && bytes.saturating_add(size) > BATCH_PAYLOAD_BYTES {
                self.send_batch(std::mem::take(&mut group))?;
                bytes = 0;
            }
            bytes = bytes.saturating_add(size);
            group.push(record);
        }
        if !group.is_empty() {
            self.send_batch(group)?;
        }
        Ok(tasks.len())
    }

    fn send_batch(&mut self, records: Vec<Record>) -> Result<()> {
        let count = records.len() as u64;
        let batch = Batch::new(
            MessageType::Data,
            RESEARCH_TASK_PUBLISHED.qos_class.batch_schema_id(),
            BATCH_SCHEMA_VERSION,
            PayloadCodec::CanonicalJson,
            records,
        )?
        .with_provenance(Provenance::Desk);
        if self.producer.epoch().is_none() || self.producer.is_fenced() {
            self.producer.init()?;
        }
        self.producer.send(batch)?;
        self.sent += count;
        Ok(())
    }
}

/// Build the publisher the composition root starts with, and the issued
/// workload certificate its link holds, which the caller keeps alive.
///
/// Unset `QIP_FABRIC_URL`: no publisher, and nothing else is read. Set but
/// invalid, or set without the broker catalogue (and a produce grant on the
/// research stream for [`IDENTITY`]): refused, so a misconfigured node does
/// not start and silently drop every task. The catalogue is the same
/// `QIP_DESK_SHIP_CATALOGUE_PATH` the desk shipper checks against.
pub fn build(
    deployment: qip_core::deployment::Deployment,
    clock: &Arc<dyn Clock>,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<(
    Option<AmbientTaskPublisher>,
    Option<qip_transport::cas::CasIdentity>,
)> {
    let Some(settings) = read_fabric(lookup)? else {
        return Ok((None, None));
    };
    let catalogue = qip_desk_ship::read_catalogue(lookup)?;
    let Some(catalogue) = catalogue else {
        return Err(Error::invalid(format!(
            "configuration: {FABRIC_URL_VARIABLE} is set and {} is not; the ambient task \
             publisher does not start without the stream catalogue to check its produce grant \
             against. Mount the catalogue and name its path in {}",
            qip_desk_ship::CATALOGUE_VARIABLE,
            qip_desk_ship::CATALOGUE_VARIABLE
        )));
    };
    let Some(stream) = catalogue.stream(RESEARCH_TASKS_STREAM) else {
        return Err(Error::denied(format!(
            "the ambient task publisher is bound to stream '{RESEARCH_TASKS_STREAM}' and the \
             catalogue it was handed declares no such stream; it does not start rather than \
             ship to one the broker will refuse"
        )));
    };
    if !stream.topics.contains(&Topic::ResearchTaskPublished) {
        return Err(Error::denied(format!(
            "stream '{RESEARCH_TASKS_STREAM}' does not declare topic '{}' in the catalogue; \
             the broker would refuse every task batch",
            Topic::ResearchTaskPublished.name()
        )));
    }
    if !catalogue.grants().iter().any(|grant| {
        grant.identity == IDENTITY
            && grant.stream == RESEARCH_TASKS_STREAM
            && grant.permission == Permission::Produce
    }) {
        return Err(Error::denied(format!(
            "identity '{IDENTITY}' holds no produce grant on stream '{RESEARCH_TASKS_STREAM}'; \
             the ambient task publisher does not start bound to a stream its grant does not cover"
        )));
    }
    let source = qip_transport::tls::link_source(deployment, lookup)
        .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    let mut issued = None;
    let link = match &source {
        Some(TlsSource::Files(paths)) => {
            LinkSecurity::MutualTls(Arc::new(WorkloadIdentity::from_files(paths)?))
        }
        Some(TlsSource::Issued(tls)) => {
            let started = qip_storage::gcp::workload_certificate::workload_certificate(
                tls,
                "qip-deepbrain",
                Arc::clone(clock),
            )?;
            if let Some(error) = started.status().last_error() {
                eprintln!(
                    "qip-deepbrain: no workload certificate yet; ambient task publishing \
                     refuses until one arrives. The CA said: {error}"
                );
            }
            let link = LinkSecurity::issued(started.identity());
            issued = Some(started);
            link
        }
        None => LinkSecurity::Plaintext,
    };
    let scheme = format!("{}://", link.scheme());
    let Some(authority) = settings.url.strip_prefix(&scheme) else {
        return Err(Error::invalid(format!(
            "configuration: {FABRIC_URL_VARIABLE}={} and the fabric link is {}; the endpoint's \
             scheme must be `{scheme}` for this link",
            settings.url,
            link.describe()
        )));
    };
    let authority = authority.to_string();
    let seed = u64::from_str_radix(
        sha256_hex(PRODUCER_ID.as_bytes()).get(..16).unwrap_or("0"),
        16,
    )
    .unwrap_or(0);
    let producer = Producer::new(ProducerConfig {
        transport: Box::new(HttpTransport::over(&link, &authority, settings.token)?),
        stream: RESEARCH_TASKS_STREAM.to_string(),
        partition: settings.partition,
        producer_id: PRODUCER_ID.to_string(),
        qos_class: QosClass::P3Research,
        ack_profile: QosClass::P3Research.ack_floor(),
        retry_policy: RetryPolicy::default(),
        breaker_policy: BreakerPolicy::default(),
        clock: Arc::clone(clock),
        sleeper: Arc::new(ThreadSleeper),
        retry_seed: seed,
        breaker_seed: seed.wrapping_add(1),
        timeouts: CALL_TIMEOUTS,
    })?;
    Ok((
        Some(AmbientTaskPublisher {
            producer,
            url: settings.url,
            sent: 0,
        }),
        issued,
    ))
}

/// One start-up line for the publisher.
pub fn banner(publisher: Option<&AmbientTaskPublisher>) -> String {
    match publisher {
        Some(publisher) => format!(
            "publishing research tasks to {} on {} as {IDENTITY}",
            publisher.stream(),
            publisher.url
        ),
        None => format!(
            "not published ({FABRIC_URL_VARIABLE} unset); tasks stay in the ambient journal"
        ),
    }
}

fn task_record(task: &ResearchTaskPublished, now: Timestamp) -> Result<Record> {
    let event_id = EventId::from_string(format!("evt-{}", task.task_id));
    let payload = serde_json::to_value(task)?;
    let payload_hash = sha256_hex(canonical_json(&payload).as_bytes());
    let event = AnyEvent {
        event_id,
        topic: Topic::ResearchTaskPublished,
        schema_version: 1,
        occurred_at: task.detected_at,
        recorded_at: now,
        sequence: 0,
        lineage: Lineage {
            correlation_id: CorrelationId::from_string(format!(
                "ambient-task-{}",
                task.attention.feedback_link
            )),
            causation_id: None,
            trace_id: Some(TraceId::new(format!("trace-{}", task.attention.id))),
            producer: PRODUCER_ORIGIN.to_string(),
        },
        idempotency_key: Some(task.task_id.clone()),
        payload,
        payload_hash,
    };
    Record::from_any_event(&event, PayloadCodec::CanonicalJson)
}

/// One task's advisory boundary, for a reader that decodes the task.
pub const fn authority_boundary(task: &ResearchTaskPublished) -> AuthorityBoundary {
    task.attention.authority
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_contracts::ambient::{ActivationReason, AttentionBudget, AttentionRouter, Detection};
    use qip_core::{Decimal, Duration};

    fn at(secs: i64) -> Timestamp {
        Timestamp::from_secs(1_790_000_000 + secs)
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
                horizon: Duration::ZERO,
                novelty_bp: 6_000,
                affected_entities: vec![subject.to_string()],
                urgency_bp: 6_000,
                wake_targets: vec![Pathway::ResearchTask],
                evidence_ids: vec![format!("evidence:{subject}")],
                expiry: at(300),
            },
        )
        .expect("a valid ambient signal")
    }

    fn activated_event(id: &str, signal: &AmbientSignal) -> AttentionEvent {
        AttentionEvent {
            id: id.to_string(),
            signal_id: signal.id().to_string(),
            pathway: Pathway::ResearchTask,
            disposition: Disposition::Activated,
            at: at(10),
            reason: ActivationReason {
                class: signal.class(),
                trigger: signal.trigger().clone(),
            },
            originating_models: vec!["ambient-weak-signal".to_string()],
            budget: AttentionBudget {
                per_window: 32,
                spent: 1,
            },
            priority_bp: signal.severity_bp(),
            authority: AuthorityBoundary::AdvisoryOnly,
            feedback_link: signal.id().to_string(),
        }
    }

    #[test]
    fn only_activated_research_task_pathways_become_tasks_and_keep_their_kind_and_provenance() {
        let opportunity = signal(
            "ambient-1",
            SignalClass::Opportunity,
            "weak-signal:breadth:up",
        );
        let research = signal("ambient-2", SignalClass::Surprise, "forecast-miss:AAA");
        let deferred = signal(
            "ambient-3",
            SignalClass::Opportunity,
            "weak-signal:breadth:down",
        );
        let mut deferred_event = activated_event("attention-2", &deferred);
        deferred_event.disposition = Disposition::Deferred;
        let mut specialist = activated_event("attention-3", &research);
        specialist.pathway = Pathway::SpecialistActivation;
        let round = ResearchRound {
            signals: vec![
                opportunity.clone(),
                research.clone(),
                deferred,
                signal("ambient-4", SignalClass::Risk, "unmatched"),
            ],
            attention_events: vec![
                activated_event("attention-1", &opportunity),
                deferred_event,
                specialist,
                activated_event(
                    "attention-4",
                    &signal("ambient-4", SignalClass::Risk, "unmatched"),
                ),
            ],
            ..ResearchRound::default()
        };
        let tasks = tasks_in_round(&round);
        assert_eq!(tasks.len(), 2, "one task per activated research pathway");
        assert_eq!(tasks[0].task_id, "task-attention-1");
        assert_eq!(tasks[0].kind, TaskKind::Opportunity);
        assert_eq!(tasks[0].subject, "weak-signal:breadth:up");
        assert_eq!(tasks[0].signal_class, SignalClass::Opportunity);
        assert_eq!(tasks[0].pathway, Pathway::ResearchTask);
        assert_eq!(tasks[0].affected_entities, vec!["weak-signal:breadth:up"]);
        assert_eq!(
            tasks[0].evidence_ids,
            vec!["evidence:weak-signal:breadth:up"]
        );
        assert_eq!(tasks[0].originating_models, vec!["ambient-weak-signal"]);
        assert_eq!(
            authority_boundary(&tasks[0]),
            AuthorityBoundary::AdvisoryOnly
        );
        assert_eq!(tasks[1].task_id, "task-attention-4");
        assert_eq!(tasks[1].signal_class, SignalClass::Risk);
        assert_eq!(tasks[1].kind, TaskKind::Research);
        assert_eq!(tasks[1].subject, "unmatched");
        assert!(
            tasks
                .iter()
                .all(|task| task.pathway == Pathway::ResearchTask)
        );
    }

    #[test]
    fn an_activated_research_pathway_with_no_signal_in_the_round_is_not_invented() {
        let missing = signal(
            "ambient-9",
            SignalClass::Opportunity,
            "deferred-from-earlier",
        );
        let round = ResearchRound {
            signals: Vec::new(),
            attention_events: vec![activated_event("attention-9", &missing)],
            ..ResearchRound::default()
        };
        assert!(tasks_in_round(&round).is_empty());
    }

    #[test]
    fn a_surprise_routed_to_a_specialist_is_not_published_as_a_research_task() {
        let surprise = signal("ambient-1", SignalClass::Surprise, "jump:AAA");
        let mut router = AttentionRouter::new(
            qip_contracts::ambient::RoutingPolicy::standard(1, 32, Duration::from_secs(60), 8)
                .unwrap(),
        );
        let events = router.route(&surprise, at(0)).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].pathway, Pathway::SpecialistActivation);
        let round = ResearchRound {
            signals: vec![surprise],
            attention_events: events,
            ..ResearchRound::default()
        };
        assert!(tasks_in_round(&round).is_empty());
    }

    #[test]
    fn an_unset_fabric_is_no_publisher_and_a_partial_fabric_configuration_is_refused() {
        let lookup = |pairs: &[(&str, &str)]| {
            let map: std::collections::BTreeMap<String, String> = pairs
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect();
            move |name: &str| map.get(name).cloned()
        };
        let clock: Arc<dyn Clock> = Arc::new(qip_core::SystemClock);
        let (publisher, issued) = build(
            qip_core::deployment::Deployment::Local,
            &clock,
            &lookup(&[]),
        )
        .expect("unset fabric is allowed");
        assert!(publisher.is_none() && issued.is_none());
        let error = build(
            qip_core::deployment::Deployment::Local,
            &clock,
            &lookup(&[(FABRIC_URL_VARIABLE, "http://127.0.0.1:9200")]),
        )
        .expect_err("no token or catalogue");
        assert!(
            error.message().contains(FABRIC_TOKEN_VARIABLE),
            "the refusal names the missing token: {}",
            error.message()
        );
        let error = build(
            qip_core::deployment::Deployment::Local,
            &clock,
            &lookup(&[(FABRIC_PARTITION_VARIABLE, "0")]),
        )
        .expect_err("partition without endpoint");
        assert!(error.message().contains(FABRIC_URL_VARIABLE));
    }
}
