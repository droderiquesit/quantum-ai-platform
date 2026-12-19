//! The desk's ledger records, carried to `qip-ledgerd` over the event fabric.
//!
//! Until this existed `Platform` turned every booked desk fill into a P1
//! [`OutcomeRecord`](qip_contracts::reflex::OutcomeRecord) and queued it
//! (`DeskLedgerFeed`), and **nothing in production took it**: the queue filled
//! to its 10,000-record bound, every fill after that was counted
//! `qip_desk_fills_unledgered_total{reason="capacity"}`, and the double-entry
//! ledger booked every cell's fills and none of the desk's.
//!
//! # Ack after delivery, never before
//!
//! [`DeskShipper::ship`] peeks the platform's pending records, builds the
//! fabric records ([`qip_kernel::desk_fabric`]), has a producer deliver them,
//! and only when the fabric has acknowledged the batch calls
//! `Platform::acknowledge_desk_outcomes`. A failed delivery therefore leaves
//! every record pending, and the retry resends the same bytes: the same event
//! ids, the same chain positions, so the producer's idempotence and the
//! ledger's duplicate rule (ADR 0105: chain position and digest) absorb the
//! repeat. A crash between the fabric's acknowledgement and the platform's
//! costs one resend and no posting. `Platform::take_desk_outcomes` is
//! destructive and is not used here for that reason.
//!
//! # Why a worker thread
//!
//! A P1 producer does not return until the broker has archived the batch
//! (`AckProfile::Archived`), which is at least the stream's seal age —
//! seconds under the producer's retry ladder when the broker is slow, and a
//! full timeout ladder when it is down. Run inline, that is the fast brain's
//! cycle loop parked behind a network call after every fill. So the producer
//! lives on a thread of its own ([`WORKER_THREAD`]) and the cycle loop's part
//! is a non-blocking exchange: collect what finished, acknowledge it, hand
//! over at most one batch more. Only [`DeskShipper::flush`] waits, once, on
//! shutdown, for a bound it is given.
//!
//! # What is not sent
//!
//! * A record the ledger would refuse. Every record is opened as the
//!   `FabricEnvelope` the ledger opens it as *before* the producer is touched
//!   (as `qip-edge-node`'s `FabricSink` does, R12-CONTRACT-7089): the broker
//!   would acknowledge it and the ledger, which never skips a record it
//!   cannot read, would stall the partition for ever. It is held back, left
//!   pending, counted `qip_desk_ship_total{outcome="refused"}` once, and put
//!   on the platform's capture problems so a person sees it.
//! * A record past a hole in the chain. If the feed was full when a fill was
//!   booked, that fill's record was never queued; the records behind it would
//!   arrive at a ledger that parks the chain on the discontinuity. They wait,
//!   named, rather than park it.
//! * Anything after a fence. A newer producer epoch owns the partition
//!   (another desk process); nothing this one sends will be accepted again.
//!   Shipping stops, the desk keeps trading, and the platform says why.
//!
//! # Configuration, and why an unset endpoint is not a refusal to start
//!
//! The variables are the edge node's, with the same meaning
//! ([`FABRIC_URL_VARIABLE`], [`FABRIC_TOKEN_VARIABLE`],
//! [`FABRIC_PARTITION_VARIABLE`]); the token comes through `qip_core::secret`'s
//! `_FILE` indirection only. A configured but invalid endpoint stops the
//! process. An **unset** endpoint does not: a developer's local desk has no
//! fabric, and refusing to start would make the desk unusable there. It is
//! instead loud — the start-up banner says `NOT SHIPPED`,
//! `qip_desk_ship_configured` reads `0`, and `qip_desk_outcomes_pending`
//! climbs — and bounded: the feed holds at most `DESK_OUTBOX_CAPACITY`
//! records, past which each fill is counted
//! `qip_desk_fills_unledgered_total{reason="capacity"}` and the book carries
//! on following the venue.

use qip_core::Clock;
use qip_core::error::{Error, Result};
use qip_core::sha256_hex;
use qip_events::event_fabric::bindings;
use qip_events::event_fabric::catalogue::{Catalogue, Permission};
use qip_events::event_fabric::codec::{Batch, Record};
use qip_events::event_fabric::envelope::{FabricContext, FabricEnvelope};
use qip_events::event_fabric::policy::QosClass;
use qip_kernel::Platform;
use qip_kernel::desk_fabric::{fabric_record, operations_batch, p1_batch};
use qip_kernel::desk_ledger::DeskOutcome;
use qip_observability::metrics::{Metrics, labels, names};
use qip_transport::breaker::BreakerPolicy;
use qip_transport::event_fabric::auth::BearerToken;
use qip_transport::event_fabric::producer::{Producer, ProducerConfig};
use qip_transport::event_fabric::transport::{HttpTransport, Timeouts};
use qip_transport::tls::LinkSecurity;
use qip_transport::{RetryPolicy, ThreadSleeper};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::time::{Duration, Instant};

/// The fabric endpoint, `https://host:port` over mutual TLS (ADR 0112), or
/// `http://host:port` on a `local` deployment that chose plaintext. The same
/// name and meaning as `qip-edge-node`'s. Unset: the desk's records are not
/// shipped.
pub const FABRIC_URL_VARIABLE: &str = "QIP_FABRIC_URL";
/// The bearer token the fabric checks, directly or through `_FILE`.
pub const FABRIC_TOKEN_VARIABLE: &str = "QIP_FABRIC_TOKEN";
/// The partition the desk's chain is produced to.
pub const FABRIC_PARTITION_VARIABLE: &str = "QIP_FABRIC_PARTITION";
/// The stream catalogue the broker serves, as a file the process can read
/// (decisions 33.438 and 33.449, R12-LEDGER-5018). Required wherever
/// [`FABRIC_URL_VARIABLE`] is set: `build` refuses to start a shipper with a
/// fabric URL and no catalogue, and with it set the file must be readable and
/// valid, and the shipper does not start unless the desk's `reflex:<chain>` identity holds a produce grant on
/// the stream it ships to ([`refuse_uncovered_stream`]). A shipper bound to a
/// stream its grant does not cover is refused by the broker batch by batch
/// while the link looks up, so the refusal belongs at start.
pub const CATALOGUE_VARIABLE: &str = "QIP_DESK_SHIP_CATALOGUE_PATH";

/// The fast brain's producer id, which is its desk chain: one desk, one id. A
/// second process starting against the same partition under the same id
/// fences this one, which is the intent — two desks writing one chain is a
/// forked ledger. Every other process ships under its own chain
/// ([`ShipSettings::shipper_for`]).
pub const PRODUCER_ID: &str = qip_kernel::desk_ledger::DESK_CELL;

/// The region stamped on the envelopes opened before a send. The desk is the
/// centre's own book, and the ledger reads as `central`.
pub const DESK_REGION: &str = "central";

/// The worker thread's name.
pub const WORKER_THREAD: &str = "qip-desk-ship";

/// Records per batch. It bounds both what one failed delivery repeats and what
/// the platform clones per call.
pub const BATCH_RECORDS: usize = 256;

/// Payload bytes per batch. The broker charges each producer's payload bytes
/// against a per-second quota (262,144 in `infrastructure/event-fabric/
/// streams.local.json`), and refuses a batch that alone exceeds it for ever,
/// not for a second: a desk record is about a kilobyte of canonical JSON, so
/// 256 of them were over the quota, and a queue past a couple of hundred
/// records never delivered a single one. Half the quota, so a batch fits with
/// room for the one behind it; the acceptance suite refuses a value above the
/// catalogue's quota.
pub const BATCH_PAYLOAD_BYTES: usize = 131_072;

/// The longest the producer waits on any one call that leaves the process.
/// Explicit rather than the transport's default (2s connect, 15s read, 30s
/// write): the worker is off the cycle loop, but a wedged call also delays
/// every delivery behind it, and a shutdown flush waits for the call in
/// flight.
const CALL_TIMEOUTS: Timeouts = Timeouts::new(
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(10),
);

/// The first wait after a failed delivery, doubled per consecutive failure.
const BACKOFF_FLOOR: Duration = Duration::from_millis(500);
/// The longest wait between attempts.
const BACKOFF_CEILING: Duration = Duration::from_secs(30);
/// Added to the wait a broker names for its quota window, so the retry lands
/// after the window has turned and not on its last millisecond.
const THROTTLE_MARGIN: Duration = Duration::from_millis(25);

/// Read the fabric settings through `lookup`. `None` when no endpoint is set.
/// A partition without an endpoint, or an endpoint that is not a bare
/// `scheme://host:port`, is refused: a value that reads as a destination and
/// delivers nowhere is worse than an absent one.
pub fn read_settings(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<ShipSettings>> {
    let set = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
    match set(FABRIC_URL_VARIABLE) {
        Some(url) => ShipSettings::read(url.trim(), lookup).map(Some),
        None if set(FABRIC_PARTITION_VARIABLE).is_some() => Err(Error::invalid(format!(
            "configuration: {FABRIC_PARTITION_VARIABLE} is set and {FABRIC_URL_VARIABLE} is \
             not; a partition nothing produces to reads as a destination. Set \
             {FABRIC_URL_VARIABLE} or unset the partition"
        ))),
        None => Ok(None),
    }
}

/// Where the fabric is and how the desk authenticates to it.
#[derive(Debug)]
pub struct ShipSettings {
    pub url: String,
    pub partition: u32,
    token: BearerToken,
    /// The same token read a second time, for the operations producer's own
    /// transport: a [`BearerToken`] is deliberately not `Clone`.
    operations_token: BearerToken,
}

impl ShipSettings {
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
        let resolve = || {
            BearerToken::resolve(
                FABRIC_TOKEN_VARIABLE,
                lookup(FABRIC_TOKEN_VARIABLE),
                lookup(&format!(
                    "{FABRIC_TOKEN_VARIABLE}{}",
                    qip_core::secret::FILE_SUFFIX
                )),
            )
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))
        };
        let token = resolve()?;
        let operations_token = resolve()?;
        Ok(Self {
            url: url.to_string(),
            partition,
            token,
            operations_token,
        })
    }

    /// The shipper, with its producer on the P1 outcomes stream.
    ///
    /// `link` is the security the composition root chose (ADR 0112) and the
    /// endpoint's scheme must agree with it: refused rather than upgraded or
    /// downgraded, because the configuration that wrote the URL believed the
    /// link was the other kind.
    pub fn shipper(self, clock: Arc<dyn Clock>, link: &LinkSecurity) -> Result<DeskShipper> {
        self.shipper_for(PRODUCER_ID, clock, link)
    }

    /// [`Self::shipper`] for the desk on `chain`
    /// ([`qip_kernel::config::PlatformConfig::desk_chain`]), which is also the
    /// producer id the broker fences by and the `reflex:<chain>` identity the
    /// fabric grants own-key produce to. One chain, one producer: a second
    /// process shipping under the same id fences the first.
    pub fn shipper_for(
        self,
        chain: &str,
        clock: Arc<dyn Clock>,
        link: &LinkSecurity,
    ) -> Result<DeskShipper> {
        self.shipper_checked(chain, clock, link, None)
    }

    /// [`Self::shipper_for`], refusing to start when `catalogue` is given and
    /// its grants do not cover the shipper's stream for the `reflex:<chain>`
    /// identity ([`DeskShipper::shipping_covered`]). [`build`] is the caller:
    /// it passes the catalogue [`CATALOGUE_VARIABLE`] names.
    pub fn shipper_checked(
        self,
        chain: &str,
        clock: Arc<dyn Clock>,
        link: &LinkSecurity,
        catalogue: Option<&Catalogue>,
    ) -> Result<DeskShipper> {
        self.shipper_checked_for(chain, clock, link, catalogue, None)
    }

    /// [`Self::shipper_checked`] for the service `workload` names
    /// (`qip-fastbrain`): when `catalogue` declares the desk-operations stream
    /// the desk's ledger operations leave the outcomes stream for it, on a
    /// producer of their own, and the shipper refuses to start unless the
    /// catalogue grants `desk-operations-<service>` produce on that stream
    /// (decisions 33.473 and 33.476). A catalogue that does not declare the
    /// stream leaves the operations where they were, which is what every
    /// environment does while the flag is off.
    pub fn shipper_checked_for(
        self,
        chain: &str,
        clock: Arc<dyn Clock>,
        link: &LinkSecurity,
        catalogue: Option<&Catalogue>,
        workload: Option<&str>,
    ) -> Result<DeskShipper> {
        qip_kernel::desk_ledger::validate_chain(chain)?;
        let scheme = format!("{}://", link.scheme());
        let Some(authority) = self.url.strip_prefix(&scheme) else {
            return Err(Error::invalid(format!(
                "configuration: {FABRIC_URL_VARIABLE}={} and the fabric link is {}; the \
                 endpoint's scheme must be `{scheme}` for this link",
                self.url,
                link.describe()
            )));
        };
        let seed = u64::from_str_radix(sha256_hex(chain.as_bytes()).get(..16).unwrap_or("0"), 16)
            .unwrap_or(0);
        let class = QosClass::P1Outcomes;
        let producer = Producer::new(ProducerConfig {
            transport: Box::new(HttpTransport::over(link, authority, self.token)?),
            stream: bindings::REFLEX_OUTCOMES_STREAM.to_string(),
            partition: self.partition,
            producer_id: chain.to_string(),
            qos_class: class,
            ack_profile: class.ack_floor(),
            retry_policy: RetryPolicy::default(),
            breaker_policy: BreakerPolicy::default(),
            clock: Arc::clone(&clock),
            sleeper: Arc::new(ThreadSleeper),
            retry_seed: seed,
            breaker_seed: seed.wrapping_add(1),
            timeouts: CALL_TIMEOUTS,
        })?;
        let destination = format!("{} over {}", self.url, link.describe());
        let operations = match (catalogue, workload) {
            (Some(catalogue), Some(workload))
                if catalogue.stream(bindings::DESK_OPERATIONS_STREAM).is_some() =>
            {
                let identity = operations_identity(workload);
                refuse_uncovered_stream(catalogue, &identity, bindings::DESK_OPERATIONS_STREAM)?;
                let class = QosClass::P2MarketJournal;
                Some(Producer::new(ProducerConfig {
                    transport: Box::new(HttpTransport::over(
                        link,
                        authority,
                        self.operations_token,
                    )?),
                    stream: bindings::DESK_OPERATIONS_STREAM.to_string(),
                    partition: self.partition,
                    producer_id: chain.to_string(),
                    qos_class: class,
                    ack_profile: class.ack_floor(),
                    retry_policy: RetryPolicy::default(),
                    breaker_policy: BreakerPolicy::default(),
                    clock: Arc::clone(&clock),
                    sleeper: Arc::new(ThreadSleeper),
                    retry_seed: seed.wrapping_add(2),
                    breaker_seed: seed.wrapping_add(3),
                    timeouts: CALL_TIMEOUTS,
                })?)
            }
            _ => None,
        };
        match catalogue {
            Some(catalogue) => {
                refuse_uncovered_stream(catalogue, &format!("reflex:{chain}"), producer.stream())?;
                DeskShipper::shipping_with_operations(
                    producer,
                    operations,
                    DESK_REGION,
                    destination,
                )
            }
            None => DeskShipper::shipping_with_operations(
                producer,
                operations,
                DESK_REGION,
                destination,
            ),
        }
    }
}

/// The grant identity a service ships its ledger operations under
/// (decision 33.476): `qip-fastbrain` is `desk-operations-fastbrain`, one per
/// service because the SAN-to-account table refuses two SANs for one identity.
pub fn operations_identity(workload: &str) -> String {
    format!(
        "desk-operations-{}",
        workload.strip_prefix("qip-").unwrap_or(workload)
    )
}

/// The catalogue [`CATALOGUE_VARIABLE`] names, or `None` when it is unset.
/// A path that cannot be read or a file that does not parse is refused: a
/// check asked for and not run is not a check that passed.
pub fn read_catalogue(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<Catalogue>> {
    let Some(path) = lookup(CATALOGUE_VARIABLE).filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let bytes = std::fs::read(path.trim()).map_err(|error| {
        Error::invalid(format!(
            "configuration: {CATALOGUE_VARIABLE}={path} cannot be read: {error}"
        ))
    })?;
    Catalogue::parse(&bytes).map(Some).map_err(|error| {
        Error::invalid(format!(
            "configuration: {CATALOGUE_VARIABLE}={path} is not a valid stream catalogue: {}",
            error.message()
        ))
    })
}

/// The desk shipper a composition root starts with, and the issued workload
/// certificate its link holds, which the caller keeps alive.
///
/// `workload` names the process to the certificate authority; `chain` is its
/// desk's chain ([`ShipSettings::shipper_for`]); `lookup` is how the caller
/// reads its configuration — the environment, in a binary — so this crate
/// reads none itself.
///
/// Unset endpoint: a shipper that only reports that it ships nothing. The
/// process still starts, because a developer's local desk has no fabric and a
/// refusal would make it unusable there; what makes that safe is that it is
/// loud (the banner, `qip_desk_ship_configured`) and bounded (the feed's
/// 10,000-record queue, past which fills are counted unledgered and healed
/// from the event log when room opens). Set but invalid: refused, as
/// everything configured wrongly is. ADR 0112: mutual TLS with this process's
/// workload certificate unless the deployment is `local` and said
/// `plaintext`. No fallback.
pub fn build(
    workload: &str,
    chain: &str,
    deployment: qip_core::deployment::Deployment,
    clock: &Arc<dyn Clock>,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<(DeskShipper, Option<qip_transport::cas::CasIdentity>)> {
    use qip_transport::tls::{TlsSource, WorkloadIdentity};
    let Some(settings) = read_settings(lookup)? else {
        return Ok((DeskShipper::unshipped(FABRIC_URL_VARIABLE), None));
    };
    // Read before the link is built, so a catalogue that cannot be read stops
    // the start before a workload certificate is requested.
    let catalogue = read_catalogue(lookup)?;
    // Decision 33.449: fail closed. A shipper pointed at a fabric with no
    // catalogue to check its grant against is a shipper nobody can say is
    // covered, and the broker's refusal would arrive batch by batch at the
    // first fill. With no fabric URL nothing ships and nothing needs checking.
    if catalogue.is_none() {
        return Err(Error::invalid(format!(
            "configuration: {FABRIC_URL_VARIABLE} is set and {CATALOGUE_VARIABLE} is not; the desk \
             shipper does not start without the stream catalogue to check its produce grant \
             against. Mount the catalogue and name its path in {CATALOGUE_VARIABLE}"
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
                workload,
                Arc::clone(clock),
            )?;
            if let Some(error) = started.status().last_error() {
                eprintln!(
                    "{workload}: no workload certificate yet; the fabric link refuses until one \
                     arrives and the desk's records stay pending. The CA said: {error}"
                );
            }
            let link = LinkSecurity::issued(started.identity());
            issued = Some(started);
            link
        }
        None => LinkSecurity::Plaintext,
    };
    Ok((
        settings.shipper_checked_for(
            chain,
            Arc::clone(clock),
            &link,
            catalogue.as_ref(),
            Some(workload),
        )?,
        issued,
    ))
}

/// The queue of desk ledger records the shipper drains, and the places it
/// reports to. `Platform` is the production implementation; the seam exists so
/// a test can put a real platform behind a view that hands the shipper a
/// record the platform itself would never queue (a fill not marked simulated,
/// a hole in the chain), which is the only way to drive the shipper's refusal
/// end to end.
pub trait DeskQueue {
    /// How many records are queued and not acknowledged.
    fn pending_len(&self) -> usize;
    /// Up to `limit` of the oldest queued records, without removing any.
    fn peek(&self, limit: usize) -> Vec<DeskOutcome>;
    /// Drop every record through chain position `through_sequence`. Called only
    /// once the fabric has acknowledged them.
    fn acknowledge(&mut self, through_sequence: u64) -> Result<usize>;
    /// The desk's ledger operations not yet acknowledged (ADR 0123). Empty
    /// by default: a queue that books no operation ships none.
    fn pending_operations(&self) -> Vec<qip_contracts::ledger_operation::LedgerOperation> {
        Vec::new()
    }
    /// Drop the operations the fabric has acknowledged, by id.
    fn acknowledge_operations(&mut self, _operation_ids: &[String]) -> usize {
        0
    }
    /// Surface a problem beside the platform's other capture problems.
    fn note_problem(&mut self, problem: String);
    /// Where the shipper's series are recorded.
    fn metrics(&self) -> Arc<Metrics>;
}

impl DeskQueue for Platform {
    fn pending_len(&self) -> usize {
        self.pending_desk_outcomes().len()
    }

    fn peek(&self, limit: usize) -> Vec<DeskOutcome> {
        let pending = self.pending_desk_outcomes();
        pending[..pending.len().min(limit)].to_vec()
    }

    fn acknowledge(&mut self, through_sequence: u64) -> Result<usize> {
        self.acknowledge_desk_outcomes(through_sequence)
    }

    fn pending_operations(&self) -> Vec<qip_contracts::ledger_operation::LedgerOperation> {
        self.pending_desk_operations().to_vec()
    }

    fn acknowledge_operations(&mut self, operation_ids: &[String]) -> usize {
        self.acknowledge_desk_operations(operation_ids)
    }

    fn note_problem(&mut self, problem: String) {
        self.note_desk_ship_problem(problem);
    }

    fn metrics(&self) -> Arc<Metrics> {
        self.telemetry().metrics.clone()
    }
}

/// What a [`DeskShipper::ship`] call found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipOutcome {
    /// Nothing is pending and nothing is in flight.
    Idle,
    /// A batch was acknowledged by the fabric in this call and dropped from
    /// the platform's queue.
    Shipped,
    /// A batch is with the producer; its result is collected by a later call.
    InFlight,
    /// The fabric did not take a batch (or the shipper is backing off after
    /// one that failed). The records stay pending and are resent.
    Deferred,
    /// The next record cannot be sent: the ledger would refuse it, or the
    /// chain has a hole before it. It stays pending.
    Refused,
    /// A newer producer owns the partition. Shipping has stopped.
    Fenced,
    /// No fabric is configured; records only queue.
    Unshipped,
}

/// What one [`DeskShipper::ship`] call did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShipReport {
    pub outcome: ShipOutcome,
    /// Records dropped from the platform's queue in this call, because the
    /// fabric acknowledged them.
    pub acknowledged: usize,
    /// Records still pending after the call.
    pub pending: usize,
    pub in_flight: bool,
    /// The reason, for an outcome that has one.
    pub detail: Option<String>,
}

/// What the worker found when it tried a batch.
#[derive(Debug)]
enum Done {
    Delivered {
        through: u64,
        operations: Vec<String>,
    },
    /// The broker refused for quota and said how long to wait. Not a failure:
    /// the batch is sound and the broker is up, so the wait is the broker's
    /// own and the failure count (which climbs the back-off ladder) is left
    /// alone.
    Throttled {
        why: String,
        wait: Duration,
    },
    Deferred(String),
    Fenced(String),
}

#[derive(Debug)]
struct Job {
    batch: Batch,
    through: u64,
    /// The operation ids this batch carries, for an operations batch (ADR
    /// 0123); empty for a batch of chain records.
    operations: Vec<String>,
}

/// What the shipper needs of the producer after the producer has moved to its
/// thread, to open envelopes the way the ledger will.
#[derive(Debug)]
struct Route {
    stream: String,
    partition: u32,
    producer_id: String,
    /// Where the desk's ledger operations go when they have a stream of their
    /// own (decision 33.473); `None` keeps them on the outcomes stream.
    operations: Option<OperationsRoute>,
}

/// The desk-operations stream's producer, as the shipper needs it after the
/// producer has moved to its thread.
#[derive(Debug)]
struct OperationsRoute {
    stream: String,
    partition: u32,
}

#[derive(Debug)]
struct Shipping {
    route: Route,
    region: String,
    jobs: SyncSender<Job>,
    results: Receiver<Done>,
    /// The chain position of the batch with the worker, if any.
    in_flight: Option<u64>,
    /// The operation ids of the operations batch with the worker, if that is
    /// what is out (ADR 0123). At most one batch of either kind is out.
    operations_in_flight: Option<Vec<String>>,
    /// The chain position the next record must carry, once one has been
    /// delivered. `None` until then: after a restart the first pending record
    /// is whatever the platform's chain continues at.
    next_expected: Option<u64>,
    /// The chain position last reported refused, so a record that stays
    /// refused is counted and put before a person once and not once a cycle.
    refused_at: Option<u64>,
    fenced: bool,
    worker_lost: bool,
    failures: u32,
    not_before: Option<Instant>,
}

#[derive(Debug)]
enum Mode {
    Unshipped { variable: &'static str },
    Shipping(Box<Shipping>),
}

/// Ships the desk's pending ledger records. See the module documentation.
#[derive(Debug)]
pub struct DeskShipper {
    mode: Mode,
    destination: String,
    described: bool,
}

/// Refuse a stream `identity` holds no produce grant on in `catalogue`.
///
/// A shipper whose binding names a stream its grant does not cover is
/// acknowledged by nobody: the broker refuses every batch, the desk's
/// records queue behind a link that looks up, and the failure is found at the
/// first fill instead of at start. The check is the start's, and both of its
/// outcomes are tested: the grant present, and absent (decision 33.430,
/// R12-LEDGER-5018). Only a `produce` grant counts; consuming or administering
/// a stream does not let a shipper write to it.
pub fn refuse_uncovered_stream(catalogue: &Catalogue, identity: &str, stream: &str) -> Result<()> {
    if catalogue.stream(stream).is_none() {
        return Err(Error::denied(format!(
            "the desk shipper is bound to stream '{stream}' and the catalogue it was handed \
             declares no such stream; it does not start rather than ship to one the broker \
             will refuse"
        )));
    }
    let covered = catalogue.grants().iter().any(|grant| {
        grant.identity == identity
            && grant.stream == stream
            && grant.permission == Permission::Produce
    });
    if !covered {
        return Err(Error::denied(format!(
            "identity '{identity}' holds no produce grant on stream '{stream}'; the desk \
             shipper does not start bound to a stream its grant does not cover"
        )));
    }
    Ok(())
}

impl DeskShipper {
    /// A shipper with no fabric: records queue, and every report and the
    /// metrics say so.
    pub fn unshipped(variable: &'static str) -> Self {
        Self {
            mode: Mode::Unshipped { variable },
            destination: String::new(),
            described: false,
        }
    }

    /// [`Self::shipping`], after refusing a producer whose stream `identity`
    /// holds no produce grant on in `catalogue` ([`refuse_uncovered_stream`]).
    pub fn shipping_covered(
        producer: Producer,
        region: impl Into<String>,
        destination: impl Into<String>,
        catalogue: &Catalogue,
        identity: &str,
    ) -> Result<Self> {
        refuse_uncovered_stream(catalogue, identity, producer.stream())?;
        Self::shipping(producer, region, destination)
    }

    /// A shipper delivering through `producer`, which must be the P1 outcomes
    /// producer: one pointed at another stream would put the desk's fills
    /// where the ledger never reads them.
    pub fn shipping(
        producer: Producer,
        region: impl Into<String>,
        destination: impl Into<String>,
    ) -> Result<Self> {
        Self::shipping_with_operations(producer, None, region, destination)
    }

    /// [`Self::shipping`], with the desk's ledger operations on a producer of
    /// their own bound to the desk-operations stream (decision 33.473) when
    /// `operations` is given. The fills stay on the P1 outcomes stream; the
    /// operations leave it, so the ledger reads them from the second stream.
    pub fn shipping_with_operations(
        producer: Producer,
        operations: Option<Producer>,
        region: impl Into<String>,
        destination: impl Into<String>,
    ) -> Result<Self> {
        if let Some(operations) = &operations {
            if operations.stream() != bindings::DESK_OPERATIONS_STREAM {
                return Err(Error::invalid(format!(
                    "the desk ships its ledger operations to {}; it was handed a producer for {}",
                    bindings::DESK_OPERATIONS_STREAM,
                    operations.stream()
                )));
            }
            if operations.producer_id() != producer.producer_id() {
                return Err(Error::invalid(
                    "the desk's operations producer carries another producer id than its fills: an \
                     operation is checked against the chain it came from",
                ));
            }
        }
        let region = region.into();
        if region.trim().is_empty() {
            return Err(Error::invalid(
                "the desk shipper needs a region: every envelope it sends is attributed to one",
            ));
        }
        if producer.stream() != bindings::REFLEX_OUTCOMES_STREAM {
            return Err(Error::invalid(format!(
                "the desk ships its fills to {}; it was handed a producer for {}",
                bindings::REFLEX_OUTCOMES_STREAM,
                producer.stream()
            )));
        }
        let route = Route {
            stream: producer.stream().to_string(),
            partition: producer.partition(),
            producer_id: producer.producer_id().to_string(),
            operations: operations.as_ref().map(|operations| OperationsRoute {
                stream: operations.stream().to_string(),
                partition: operations.partition(),
            }),
        };
        let (jobs, job_rx) = std::sync::mpsc::sync_channel::<Job>(1);
        let (done_tx, results) = std::sync::mpsc::channel::<Done>();
        // Detached: dropping the shipper closes the job channel, which ends the
        // worker after the call it is in; joining here would hang a shutdown on
        // an unreachable fabric.
        std::thread::Builder::new()
            .name(WORKER_THREAD.to_string())
            .spawn(move || work(producer, operations, &job_rx, &done_tx))
            .map_err(|error| {
                Error::io(format!("cannot start the {WORKER_THREAD} thread: {error}"))
            })?;
        Ok(Self {
            mode: Mode::Shipping(Box::new(Shipping {
                route,
                region,
                jobs,
                results,
                in_flight: None,
                operations_in_flight: None,
                next_expected: None,
                refused_at: None,
                fenced: false,
                worker_lost: false,
                failures: 0,
                not_before: None,
            })),
            destination: destination.into(),
            described: false,
        })
    }

    /// The start-up banner line: where the desk's records go, or loudly that
    /// they go nowhere.
    pub fn banner(&self) -> String {
        match &self.mode {
            Mode::Unshipped { variable } => format!(
                "desk outcomes: NOT SHIPPED ({variable} unset); the desk's fills queue for the \
                 ledger up to {} records, past which each is counted \
                 qip_desk_fills_unledgered_total{{reason=\"capacity\"}} and qip-ledgerd never \
                 sees it",
                qip_kernel::desk_ledger::DESK_OUTBOX_CAPACITY
            ),
            Mode::Shipping(shipping) => format!(
                "desk outcomes: shipping to {} as producer {} on {}:{}",
                self.destination,
                shipping.route.producer_id,
                shipping.route.stream,
                shipping.route.partition
            ),
        }
    }

    /// Whether a fabric is configured.
    pub fn is_shipping(&self) -> bool {
        matches!(self.mode, Mode::Shipping(_))
    }

    /// Collect what the worker finished, acknowledge it on the platform, and
    /// hand the worker at most one batch more. Never waits on the fabric.
    ///
    /// `Err` only for an inconsistency the shipper cannot repair — the
    /// platform refusing an acknowledgement for a batch the shipper itself
    /// took from it. A delivery that failed is a [`ShipReport`], not an
    /// error: the desk keeps trading and the records stay pending.
    pub fn ship(&mut self, platform: &mut dyn DeskQueue) -> Result<ShipReport> {
        self.step(platform, Wait::No)
    }

    /// The final, bounded attempt on the way out: keep shipping until nothing
    /// is pending, something refuses, or `budget` is spent. Waits for the
    /// batch in flight, which [`Self::ship`] never does, and ignores the
    /// back-off, because this is the last chance this process has.
    pub fn flush(&mut self, platform: &mut dyn DeskQueue, budget: Duration) -> Result<ShipReport> {
        let deadline = Instant::now() + budget;
        let mut acknowledged = 0usize;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let mut report = self.step(platform, Wait::Final(remaining))?;
            acknowledged += report.acknowledged;
            report.acknowledged = acknowledged;
            let finished = report.pending == 0 && !report.in_flight;
            let stuck = matches!(
                report.outcome,
                ShipOutcome::Refused
                    | ShipOutcome::Fenced
                    | ShipOutcome::Unshipped
                    | ShipOutcome::Deferred
            );
            if finished || stuck || Instant::now() >= deadline {
                return Ok(report);
            }
        }
    }

    fn step(&mut self, platform: &mut dyn DeskQueue, wait: Wait) -> Result<ShipReport> {
        let metrics = platform.metrics();
        if !self.described {
            self.described = true;
            metrics.describe(
                names::DESK_SHIP,
                "delivery of the desk's ledger records to the event fabric, by outcome: shipped, \
                 deferred, refused (held back so the ledger's partition is not stalled), fenced",
            );
            metrics.describe(
                names::DESK_OUTCOMES_PENDING,
                "desk ledger records booked and not yet acknowledged as delivered to the fabric",
            );
            metrics.describe(
                names::DESK_SHIP_CONFIGURED,
                "1 when the desk has a fabric to ship its ledger records to, 0 when it only queues them",
            );
        }
        metrics.gauge(
            names::DESK_SHIP_CONFIGURED,
            labels([]),
            if self.is_shipping() { 1.0 } else { 0.0 },
        );
        let report = match &mut self.mode {
            Mode::Unshipped { variable } => ShipReport {
                outcome: ShipOutcome::Unshipped,
                acknowledged: 0,
                pending: platform.pending_len(),
                in_flight: false,
                detail: Some(format!("{variable} is unset")),
            },
            Mode::Shipping(shipping) => shipping.step(platform, wait)?,
        };
        metrics.gauge(
            names::DESK_OUTCOMES_PENDING,
            labels([]),
            report.pending as f64,
        );
        Ok(report)
    }
}

#[derive(Clone, Copy, Debug)]
enum Wait {
    /// The cycle loop: never wait.
    No,
    /// Shutdown: wait up to this long for the batch in flight, and ignore
    /// the back-off.
    Final(Duration),
}

impl Shipping {
    fn step(&mut self, platform: &mut dyn DeskQueue, wait: Wait) -> Result<ShipReport> {
        let mut acknowledged = 0usize;
        let mut shipped = false;
        let mut failed: Option<(ShipOutcome, String)> = None;

        // 1. What the worker finished.
        if self.busy() {
            let first = match wait {
                Wait::No => self.results.try_recv().map_err(|e| match e {
                    TryRecvError::Empty => RecvTimeoutError::Timeout,
                    TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
                }),
                Wait::Final(budget) => self.results.recv_timeout(budget),
            };
            match first {
                Ok(done) => {
                    self.settle(platform, done, &mut acknowledged, &mut shipped, &mut failed)?
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.lose_worker(platform, &mut failed),
            }
        }

        // 2. At most one batch more.
        let mut refused: Option<String> = None;
        if self.fenced {
            // Nothing to do, and nothing to count again.
        } else if self.worker_lost || self.busy() {
            // The worker is gone, or busy with the batch already out.
        } else if matches!(wait, Wait::No)
            && self.not_before.is_some_and(|until| Instant::now() < until)
        {
            failed.get_or_insert((
                ShipOutcome::Deferred,
                "backing off after a failed delivery".to_string(),
            ));
        } else {
            refused = self.hand_over(platform)?;
        }

        let pending = platform.pending_len() + platform.pending_operations().len();
        let in_flight = self.busy();
        let (outcome, detail) = if self.fenced {
            (
                ShipOutcome::Fenced,
                Some("a newer producer owns the partition".to_string()),
            )
        } else if let Some(why) = refused {
            (ShipOutcome::Refused, Some(why))
        } else if let Some((outcome, why)) = failed {
            (outcome, Some(why))
        } else if shipped {
            (ShipOutcome::Shipped, None)
        } else if in_flight {
            (ShipOutcome::InFlight, None)
        } else {
            (ShipOutcome::Idle, None)
        };
        Ok(ShipReport {
            outcome,
            acknowledged,
            pending,
            in_flight,
            detail,
        })
    }

    fn settle(
        &mut self,
        platform: &mut dyn DeskQueue,
        done: Done,
        acknowledged: &mut usize,
        shipped: &mut bool,
        failed: &mut Option<(ShipOutcome, String)>,
    ) -> Result<()> {
        let metrics = platform.metrics();
        let expected = self.in_flight.take();
        let operations_expected = self.operations_in_flight.take();
        match done {
            Done::Delivered {
                operations: delivered,
                ..
            } if !delivered.is_empty() => {
                if operations_expected.as_ref() != Some(&delivered) {
                    return Err(Error::invalid(format!(
                        "the desk worker delivered operations {delivered:?} but the batch in \
                         flight was {operations_expected:?}"
                    )));
                }
                *acknowledged += platform.acknowledge_operations(&delivered);
                self.failures = 0;
                self.not_before = None;
                *shipped = true;
                metrics.count(names::DESK_SHIP, labels([("outcome", "shipped")]));
            }
            Done::Delivered { through, .. } => {
                if expected != Some(through) {
                    return Err(Error::invalid(format!(
                        "the desk worker delivered through chain position {through} but the \
                         batch in flight ended at {expected:?}"
                    )));
                }
                // The only place a desk record leaves the queue: the fabric
                // has it. Recording that, and dropping the records, can fail
                // (the platform journals the acknowledgement before it applies
                // it, and a full or failing log refuses the write). The fabric
                // already holds the batch, so nothing is lost either way: the
                // records stay pending and are resent, which the producer's
                // idempotence and the ledger's chain-position dedupe absorb. It
                // must not end the desk, which is trading, so it is counted,
                // surfaced and retried under the usual back-off instead of
                // returned.
                match platform.acknowledge(through) {
                    Ok(dropped) => {
                        *acknowledged += dropped;
                        self.next_expected = through.checked_add(1);
                        self.failures = 0;
                        self.not_before = None;
                        *shipped = true;
                        metrics.count(names::DESK_SHIP, labels([("outcome", "shipped")]));
                    }
                    Err(error) => {
                        self.failures = self.failures.saturating_add(1);
                        self.not_before = Some(Instant::now() + backoff(self.failures));
                        metrics.count(names::DESK_SHIP, labels([("outcome", "unlogged")]));
                        let why = format!(
                            "the fabric holds the desk's ledger records through chain position \
                             {through}, but the platform could not record the acknowledgement: {}",
                            error.message()
                        );
                        if self.failures == 1 {
                            platform.note_problem(format!(
                                "{why}; they stay pending and are resent, and the ledger \
                                 absorbs the duplicate"
                            ));
                        }
                        *failed = Some((ShipOutcome::Deferred, why));
                    }
                }
            }
            Done::Throttled { why, wait } => {
                // The broker's wait, plus a little for the clock it measures
                // the window on to have moved, and never longer than the
                // ceiling a failure waits.
                self.not_before =
                    Some(Instant::now() + (wait + THROTTLE_MARGIN).min(BACKOFF_CEILING));
                metrics.count(names::DESK_SHIP, labels([("outcome", "deferred")]));
                *failed = Some((ShipOutcome::Deferred, why));
            }
            Done::Deferred(why) => {
                self.failures = self.failures.saturating_add(1);
                self.not_before = Some(Instant::now() + backoff(self.failures));
                metrics.count(names::DESK_SHIP, labels([("outcome", "deferred")]));
                if self.failures == 1 {
                    platform.note_problem(format!(
                        "the desk's ledger records were not delivered to the event fabric ({why}); \
                         they stay pending and are resent"
                    ));
                }
                *failed = Some((ShipOutcome::Deferred, why));
            }
            Done::Fenced(why) => {
                self.fenced = true;
                metrics.count(names::DESK_SHIP, labels([("outcome", "fenced")]));
                platform.note_problem(format!(
                    "the desk stopped shipping its ledger records: {why}. A newer desk process \
                     owns the partition; this one keeps trading and its records stay pending"
                ));
            }
        }
        Ok(())
    }

    fn lose_worker(
        &mut self,
        platform: &mut dyn DeskQueue,
        failed: &mut Option<(ShipOutcome, String)>,
    ) {
        self.in_flight = None;
        self.operations_in_flight = None;
        self.worker_lost = true;
        let why = "the desk shipper's worker thread ended".to_string();
        platform
            .metrics()
            .count(names::DESK_SHIP, labels([("outcome", "deferred")]));
        platform.note_problem(format!(
            "{why}; the desk's ledger records stay pending until the process restarts"
        ));
        *failed = Some((ShipOutcome::Deferred, why));
    }

    /// Whether a batch of either kind is with the worker.
    fn busy(&self) -> bool {
        self.in_flight.is_some() || self.operations_in_flight.is_some()
    }

    /// Build, preflight and hand over the pending operations as one batch.
    /// An operation the ledger's envelope check would refuse holds the batch
    /// back loudly, as a chain record does.
    fn hand_over_operations(
        &mut self,
        platform: &mut dyn DeskQueue,
        operations: &[qip_contracts::ledger_operation::LedgerOperation],
    ) -> Result<Option<String>> {
        // An operation from another desk's chain under this producer's id
        // would be booked as this desk's; the same configuration fault the
        // chain check in `prepare` holds back.
        if let Some(stray) = operations
            .iter()
            .find(|operation| operation.origin != self.route.producer_id)
        {
            let why = format!(
                "the desk's ledger operation {} is from desk chain `{}` and this shipper \
                 produces for `{}`; the platform's desk_chain and the shipper's chain must be \
                 the same name",
                stray.operation_id, stray.origin, self.route.producer_id
            );
            platform
                .metrics()
                .count(names::DESK_SHIP, labels([("outcome", "refused")]));
            platform.note_problem(why.clone());
            return Ok(Some(why));
        }
        let built: Result<Vec<Record>> = operations
            .iter()
            .map(qip_kernel::desk_fabric::operation_record)
            .collect();
        let checked = built.and_then(|records| {
            let (batch, stream, partition, class) = match &self.route.operations {
                Some(route) => (
                    operations_batch(records)?,
                    route.stream.clone(),
                    route.partition,
                    QosClass::P2MarketJournal,
                ),
                None => (
                    p1_batch(records)?,
                    self.route.stream.clone(),
                    self.route.partition,
                    QosClass::P1Outcomes,
                ),
            };
            let mut check = batch.clone();
            check.producer_id = self.route.producer_id.clone();
            let context = FabricContext {
                stream,
                region: Some(self.region.clone()),
                partition,
                qos_class: class,
                auth_context: format!("producer:{}", self.route.producer_id),
                provenance: "qip-fastbrain.desk".to_string(),
            };
            let binding = match class {
                QosClass::P2MarketJournal => bindings::DESK_OPERATION_RECORDED,
                _ => bindings::LEDGER_OPERATION_RECORDED,
            };
            FabricEnvelope::open_all(&check, &context, &[binding])?;
            Ok(batch)
        });
        let batch = match checked {
            Ok(batch) => batch,
            Err(error) => {
                let why = format!(
                    "the desk's ledger operations are held back: {}. They stay pending; a \
                     person should look",
                    error.message()
                );
                platform
                    .metrics()
                    .count(names::DESK_SHIP, labels([("outcome", "refused")]));
                platform.note_problem(why.clone());
                return Ok(Some(why));
            }
        };
        let ids: Vec<String> = operations
            .iter()
            .map(|operation| operation.operation_id.clone())
            .collect();
        match self.jobs.try_send(Job {
            batch,
            through: 0,
            operations: ids.clone(),
        }) {
            Ok(()) => {
                self.operations_in_flight = Some(ids);
                Ok(None)
            }
            Err(TrySendError::Full(_)) => Err(Error::invalid(
                "the desk worker's queue was full with nothing in flight",
            )),
            Err(TrySendError::Disconnected(_)) => {
                self.worker_lost = true;
                Ok(Some("the desk shipper's worker thread ended".to_string()))
            }
        }
    }

    /// Build, preflight and hand over the next batch. `Ok(Some(why))` when the
    /// next record is held back.
    fn hand_over(&mut self, platform: &mut dyn DeskQueue) -> Result<Option<String>> {
        // The desk's operations go first: there are few, and the funding of
        // a book is the fact its fills are drawn against (ADR 0123).
        let operations = platform.pending_operations();
        if !operations.is_empty() {
            return self.hand_over_operations(platform, &operations);
        }
        let candidates = platform.peek(BATCH_RECORDS);
        if candidates.is_empty() {
            return Ok(None);
        }
        let (batch, through) = match self.prepare(&candidates) {
            Ok(prepared) => prepared,
            Err((sequence, why)) => {
                let why = format!(
                    "desk record at chain position {sequence} is held back and every record \
                     behind it waits: {why}. It stays pending; a person should look, because \
                     sending it would let the broker acknowledge a record the ledger cannot \
                     read and stall the ledger's partition for ever"
                );
                if self.refused_at != Some(sequence) {
                    self.refused_at = Some(sequence);
                    platform
                        .metrics()
                        .count(names::DESK_SHIP, labels([("outcome", "refused")]));
                    platform.note_problem(why.clone());
                }
                return Ok(Some(why));
            }
        };
        self.refused_at = None;
        match self.jobs.try_send(Job {
            batch,
            through,
            operations: Vec::new(),
        }) {
            Ok(()) => {
                self.in_flight = Some(through);
                Ok(None)
            }
            Err(TrySendError::Full(_)) => Err(Error::invalid(
                "the desk worker's queue was full with nothing in flight",
            )),
            Err(TrySendError::Disconnected(_)) => {
                self.worker_lost = true;
                platform.note_problem(
                    "the desk shipper's worker thread ended; the desk's ledger records stay \
                     pending until the process restarts"
                        .to_string(),
                );
                Ok(Some("the desk shipper's worker thread ended".to_string()))
            }
        }
    }

    /// R12-CONTRACT-7089, as `FabricSink` does it: open every record as the
    /// envelope the ledger will open it as before the producer is touched.
    /// The first record that would be refused cuts the batch; `Err((index,
    /// why))` when that is the first record.
    fn preflight(&self, records: Vec<Record>) -> std::result::Result<Batch, (usize, String)> {
        let context = FabricContext {
            stream: self.route.stream.clone(),
            region: Some(self.region.clone()),
            partition: self.route.partition,
            qos_class: QosClass::P1Outcomes,
            auth_context: format!("producer:{}", self.route.producer_id),
            provenance: "qip-fastbrain.desk".to_string(),
        };
        let mut probe = p1_batch(records.clone()).map_err(|e| (0, e.message().to_string()))?;
        probe.producer_id = self.route.producer_id.clone();
        let mut sendable = 0usize;
        let mut first_refusal: Option<String> = None;
        for index in 0..probe.records.len() {
            match FabricEnvelope::open(&probe, index, &context, &bindings::ALL) {
                Ok(_) => sendable += 1,
                Err(error) => {
                    first_refusal = Some(error.message().to_string());
                    break;
                }
            }
        }
        if sendable == 0 {
            return Err((
                0,
                first_refusal
                    .unwrap_or_else(|| "the ledger's envelope check refused it".to_string()),
            ));
        }
        let mut kept = records;
        kept.truncate(sendable);
        let batch = p1_batch(kept).map_err(|e| (0, e.message().to_string()))?;
        let mut check = batch.clone();
        check.producer_id = self.route.producer_id.clone();
        FabricEnvelope::open_all(&check, &context, &bindings::ALL)
            .map_err(|e| (0, e.message().to_string()))?;
        Ok(batch)
    }

    /// The longest prefix of `candidates` the ledger would take, as a batch,
    /// and the chain position it ends at. `Err((sequence, why))` when not even
    /// the first can be sent.
    fn prepare(
        &self,
        candidates: &[DeskOutcome],
    ) -> std::result::Result<(Batch, u64), (u64, String)> {
        let head = candidates
            .first()
            .map(|o| o.record.entry.sequence)
            .unwrap_or_default();
        let mut records = Vec::with_capacity(candidates.len());
        let mut payload_bytes = 0usize;
        let mut previous: Option<u64> = None;
        for outcome in candidates {
            let sequence = outcome.record.entry.sequence;
            // A record from another desk's chain under this producer's id
            // would be accepted by the broker and forked into this chain by
            // the ledger. Configuration, not data, puts one here — a
            // platform built on one chain handed to a shipper for another —
            // so it is held back loudly, not sent.
            if outcome.record.cell != self.route.producer_id {
                if records.is_empty() {
                    return Err((
                        sequence,
                        format!(
                            "the record is on desk chain `{}` and this shipper produces for \
                             `{}`; the platform's desk_chain and the shipper's chain must be \
                             the same name",
                            outcome.record.cell, self.route.producer_id
                        ),
                    ));
                }
                break;
            }
            let expected = match previous {
                Some(last) => last.checked_add(1),
                None => self.next_expected,
            };
            if let Some(expected) = expected
                && sequence != expected
            {
                if records.is_empty() {
                    return Err((
                        sequence,
                        format!(
                            "the chain has a hole: position {expected} was expected next and \
                             position {sequence} is next in the queue (a fill booked while the \
                             feed was full has no queued record); the ledger parks a chain on \
                             a discontinuity"
                        ),
                    ));
                }
                break;
            }
            match fabric_record(outcome) {
                Ok(record) => {
                    // The first record always goes: a record over the byte
                    // budget on its own is the broker's refusal to make, not
                    // a reason to hold the whole chain behind it.
                    if !records.is_empty()
                        && payload_bytes + record.payload.len() > BATCH_PAYLOAD_BYTES
                    {
                        break;
                    }
                    payload_bytes += record.payload.len();
                    records.push(record);
                }
                Err(error) => {
                    if records.is_empty() {
                        return Err((sequence, error.message().to_string()));
                    }
                    break;
                }
            }
            previous = Some(sequence);
        }
        if records.is_empty() {
            return Err((head, "no record could be built".to_string()));
        }

        let batch = self.preflight(records).map_err(|(index, why)| {
            (
                candidates[index.min(candidates.len() - 1)]
                    .record
                    .entry
                    .sequence,
                why,
            )
        })?;
        let sendable = batch.records.len();
        let through = candidates[sendable - 1].record.entry.sequence;
        Ok((batch, through))
    }
}

/// The wait after `failures` consecutive failed deliveries.
fn backoff(failures: u32) -> Duration {
    let doubled = BACKOFF_FLOOR.saturating_mul(1u32 << failures.saturating_sub(1).min(10));
    doubled.min(BACKOFF_CEILING)
}

/// The worker: one producer, one batch at a time, off the cycle loop.
fn work(
    mut producer: Producer,
    mut operations: Option<Producer>,
    jobs: &Receiver<Job>,
    done: &std::sync::mpsc::Sender<Done>,
) {
    while let Ok(job) = jobs.recv() {
        // An operations batch goes to the operations producer when there is
        // one, and a fills batch never does: the two streams are two
        // producers with two epochs and two dense sequences.
        let target = match (&mut operations, job.operations.is_empty()) {
            (Some(operations), false) => operations,
            _ => &mut producer,
        };
        let result = deliver(target, job);
        if done.send(result).is_err() {
            break;
        }
    }
}

fn deliver(producer: &mut Producer, job: Job) -> Done {
    let fenced = |producer: &Producer, error: &Error| {
        producer
            .is_fenced()
            .then(|| Done::Fenced(error.message().to_string()))
    };
    // An epoch is taken on first use; `init` is the broker's statement of
    // where this producer's dense sequence continues.
    if producer.epoch().is_none()
        && let Err(error) = producer.init()
    {
        return fenced(producer, &error)
            .unwrap_or_else(|| Done::Deferred(error.message().to_string()));
    }
    if producer.is_fenced() {
        return Done::Fenced(format!(
            "producer {} on {}:{} holds an epoch a newer producer has fenced",
            producer.producer_id(),
            producer.stream(),
            producer.partition()
        ));
    }
    match producer.send(job.batch) {
        Ok(_) => Done::Delivered {
            through: job.through,
            operations: job.operations,
        },
        Err(error) => fenced(producer, &error).unwrap_or_else(|| match producer.quota_wait() {
            Some(wait) => Done::Throttled {
                why: error.message().to_string(),
                wait,
            },
            None => Done::Deferred(error.message().to_string()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    const FAKE_BEARER: &str = "obviously-fake-desk-test-bearer-0123456789";

    #[test]
    fn an_unset_endpoint_is_no_fabric_and_a_lone_partition_is_refused() {
        assert!(
            read_settings(&lookup(&[]))
                .expect("unset is allowed")
                .is_none()
        );
        let error = read_settings(&lookup(&[(FABRIC_PARTITION_VARIABLE, "3")]))
            .expect_err("a partition nothing produces to is a stray value");
        assert!(error.message().starts_with("configuration:"));
    }

    #[test]
    fn a_configured_but_invalid_endpoint_is_refused_at_start() {
        for url in [
            "fabricd:7100",
            "http://fabricd:7100/v1",
            "http://fabricd:7100/",
        ] {
            let error = read_settings(&lookup(&[
                (FABRIC_URL_VARIABLE, url),
                (FABRIC_TOKEN_VARIABLE, FAKE_BEARER),
            ]))
            .expect_err(url);
            assert!(error.message().starts_with("configuration:"), "{url}");
        }
        // A configured endpoint with no token is refused too, naming the _FILE form.
        let error = read_settings(&lookup(&[(FABRIC_URL_VARIABLE, "http://fabricd:7100")]))
            .expect_err("no token");
        assert!(error.message().contains("_FILE"), "{}", error.message());
        // And the premise: the same endpoint with a token is accepted.
        let settings = read_settings(&lookup(&[
            (FABRIC_URL_VARIABLE, "http://fabricd:7100"),
            (FABRIC_TOKEN_VARIABLE, FAKE_BEARER),
            (FABRIC_PARTITION_VARIABLE, "2"),
        ]))
        .expect("valid")
        .expect("configured");
        assert_eq!(settings.partition, 2);
    }

    #[test]
    fn an_endpoint_whose_scheme_disagrees_with_the_link_is_refused() {
        let clock: Arc<dyn Clock> = Arc::new(qip_core::ManualClock::new(
            qip_core::Timestamp::from_secs(1_800_000_000),
        ));
        let tls_endpoint = read_settings(&lookup(&[
            (FABRIC_URL_VARIABLE, "https://fabricd:7100"),
            (FABRIC_TOKEN_VARIABLE, FAKE_BEARER),
        ]))
        .expect("https is accepted")
        .expect("configured");
        assert!(
            tls_endpoint
                .shipper(Arc::clone(&clock), &LinkSecurity::plaintext_for_tests())
                .is_err(),
            "an https endpoint was downgraded onto a plaintext link"
        );
        let plaintext = read_settings(&lookup(&[
            (FABRIC_URL_VARIABLE, "http://fabricd:7100"),
            (FABRIC_TOKEN_VARIABLE, FAKE_BEARER),
        ]))
        .expect("valid")
        .expect("configured");
        assert!(
            plaintext
                .shipper(clock, &LinkSecurity::plaintext_for_tests())
                .expect("the endpoint over the link it names builds a shipper")
                .is_shipping()
        );
    }

    #[test]
    fn the_unshipped_banner_names_the_variable_and_the_queue_bound() {
        let banner = DeskShipper::unshipped(FABRIC_URL_VARIABLE).banner();
        assert!(
            banner.starts_with("desk outcomes: NOT SHIPPED (QIP_FABRIC_URL unset)"),
            "{banner}"
        );
        assert!(banner.contains("10000"), "{banner}");
    }

    // --- the refusal path, driven on the shipper's own parts -----------------

    use qip_core::{Timestamp, dec};
    use qip_events::event_fabric::codec::PayloadCodec;
    use qip_execution_engine::order::Side;
    use qip_kernel::desk_ledger::DeskLedgerFeed;
    use qip_kernel::platform::FillBooked;

    fn queued(count: usize) -> Vec<DeskOutcome> {
        let mut feed = DeskLedgerFeed::new();
        for n in 0..count {
            feed.admit(
                &FillBooked {
                    order_id: format!("o{n}"),
                    fill_id: "f1".to_string(),
                    object_id: "obj-ACME".to_string(),
                    venue: "paper-xnys".to_string(),
                    side: Side::Buy,
                    quantity: dec!("10"),
                    price: dec!("100"),
                    costs: dec!("1.5"),
                    at: Timestamp::from_secs(1_760_000_100 + n as i64),
                    simulated: true,
                },
                "central-desk",
                "cycle",
            )
            .expect("admitted");
        }
        feed.pending().to_vec()
    }

    fn idle_shipper() -> DeskShipper {
        // Never sent to: nothing here calls `ship`, so the address is only a
        // string the transport holds.
        let class = QosClass::P1Outcomes;
        let producer = Producer::new(ProducerConfig {
            transport: Box::new(HttpTransport::new(
                "http://127.0.0.1:9",
                BearerToken::new(FAKE_BEARER.to_string()).expect("a well-formed token"),
            )),
            stream: bindings::REFLEX_OUTCOMES_STREAM.to_string(),
            partition: 0,
            producer_id: PRODUCER_ID.to_string(),
            qos_class: class,
            ack_profile: class.ack_floor(),
            retry_policy: RetryPolicy::default(),
            breaker_policy: BreakerPolicy::default(),
            clock: Arc::new(qip_core::ManualClock::new(Timestamp::from_secs(
                1_760_000_000,
            ))),
            sleeper: Arc::new(ThreadSleeper),
            retry_seed: 1,
            breaker_seed: 2,
            timeouts: CALL_TIMEOUTS,
        })
        .expect("a producer");
        DeskShipper::shipping(producer, DESK_REGION, "test").expect("a shipper")
    }

    fn shipping_of(shipper: &mut DeskShipper) -> &mut Shipping {
        match &mut shipper.mode {
            Mode::Shipping(shipping) => shipping,
            Mode::Unshipped { .. } => unreachable!("built with a producer"),
        }
    }

    /// `record` re-encoded with its payload edited and its hash left alone:
    /// what a record corrupted after it was built looks like.
    fn corrupted(record: &Record) -> Record {
        let mut event = record
            .decode_payload(PayloadCodec::CanonicalJson)
            .expect("decodes");
        event.payload["session"] = serde_json::json!(99);
        Record::from_any_event(&event, PayloadCodec::CanonicalJson).expect("re-encodes")
    }

    #[test]
    fn a_record_the_ledger_would_refuse_is_cut_from_the_batch_before_the_producer_is_touched() {
        // The failure this prevents: the broker acknowledging a record whose
        // payload does not match its hash, and the ledger — which never skips
        // a record it cannot read — stalling the partition behind it for ever.
        let outcomes = queued(3);
        let good: Vec<Record> = outcomes
            .iter()
            .map(|o| fabric_record(o).expect("builds"))
            .collect();
        let mut shipper = idle_shipper();
        let shipping = shipping_of(&mut shipper);

        let whole = shipping
            .preflight(good.clone())
            .expect("premise: untampered passes");
        assert_eq!(whole.records.len(), 3);

        let cut = shipping
            .preflight(vec![good[0].clone(), corrupted(&good[1]), good[2].clone()])
            .expect("the record before the bad one still ships");
        assert_eq!(
            cut.records.len(),
            1,
            "the batch was not cut at the bad record"
        );

        let refused = shipping
            .preflight(vec![corrupted(&good[0]), good[1].clone()])
            .expect_err("a bad first record leaves nothing to send");
        assert!(!refused.1.is_empty());
    }

    #[test]
    fn a_hole_in_the_chain_holds_the_records_behind_it() {
        // The failure this prevents: sending position 5 when 3 was next, which
        // the ledger parks the desk's chain on.
        let outcomes = queued(6);
        let mut shipper = idle_shipper();
        let shipping = shipping_of(&mut shipper);
        shipping.next_expected = Some(3);

        let error = shipping
            .prepare(&outcomes[5..])
            .expect_err("position 5 is not 3");
        assert_eq!(error.0, 5);
        assert!(error.1.contains("hole"), "{}", error.1);

        let (batch, through) = shipping.prepare(&outcomes[3..]).expect("3 is next");
        assert_eq!((batch.records.len(), through), (3, 5));

        // A hole inside the candidates cuts the batch there.
        let with_hole = vec![outcomes[3].clone(), outcomes[5].clone()];
        let (batch, through) = shipping.prepare(&with_hole).expect("3 ships");
        assert_eq!((batch.records.len(), through), (1, 3));
    }

    #[test]
    fn a_non_simulated_outcome_is_held_back_by_the_shipper() {
        let mut outcomes = queued(2);
        if let qip_contracts::reflex::Decision::Filled { simulated, .. } =
            &mut outcomes[0].record.entry.decision
        {
            *simulated = false;
        }
        let mut shipper = idle_shipper();
        let error = shipping_of(&mut shipper)
            .prepare(&outcomes)
            .expect_err("a live fill is never built into a record");
        assert_eq!(error.0, 0);
        assert!(error.1.contains("not marked simulated"), "{}", error.1);
    }

    #[test]
    fn the_back_off_doubles_to_a_ceiling() {
        assert_eq!(backoff(1), BACKOFF_FLOOR);
        assert_eq!(backoff(2), BACKOFF_FLOOR * 2);
        assert_eq!(backoff(40), BACKOFF_CEILING);
    }

    /// A transport that answers a produce with the broker's quota refusal and
    /// everything else with what a producer needs to start.
    struct QuotaTransport {
        retry_after_ms: u64,
    }

    impl qip_transport::event_fabric::transport::FabricTransport for QuotaTransport {
        fn call(
            &mut self,
            request: qip_transport::event_fabric::protocol::Request,
            _timeouts: Timeouts,
        ) -> Result<qip_transport::event_fabric::protocol::Response> {
            use qip_transport::event_fabric::protocol::{
                ProducerInitResponse, Refusal, Request, Response,
            };
            Ok(match request {
                Request::ProducerInit(_) => Response::ProducerInit(ProducerInitResponse {
                    producer_epoch: 1,
                    next_sequence: 0,
                }),
                _ => Response::Refused(Refusal::Quota {
                    retry_after_ms: self.retry_after_ms,
                }),
            })
        }
    }

    /// The failure this prevents: the broker names how long its quota window
    /// has left and the shipper discards the number, climbing its own ladder
    /// instead. The worker maps a quota refusal to `Throttled` with the
    /// broker's wait; any other refusal stays `Deferred`.
    ///
    /// Mutation: have `deliver` return `Deferred` whatever `quota_wait` says —
    /// the match fails.
    #[test]
    fn a_quota_refusal_becomes_a_throttle_carrying_the_brokers_wait() {
        let class = QosClass::P1Outcomes;
        let mut producer = Producer::new(ProducerConfig {
            transport: Box::new(QuotaTransport {
                retry_after_ms: 700,
            }),
            stream: bindings::REFLEX_OUTCOMES_STREAM.to_string(),
            partition: 0,
            producer_id: PRODUCER_ID.to_string(),
            qos_class: class,
            ack_profile: class.ack_floor(),
            retry_policy: RetryPolicy::default(),
            breaker_policy: BreakerPolicy::default(),
            clock: Arc::new(qip_core::ManualClock::new(Timestamp::from_secs(
                1_760_000_000,
            ))),
            sleeper: Arc::new(ThreadSleeper),
            retry_seed: 1,
            breaker_seed: 2,
            timeouts: CALL_TIMEOUTS,
        })
        .expect("a producer");
        let outcomes = queued(1);
        let mut shipper = idle_shipper();
        let (batch, through) = shipping_of(&mut shipper)
            .prepare(&outcomes)
            .expect("a sendable batch");
        match deliver(
            &mut producer,
            Job {
                batch,
                through,
                operations: Vec::new(),
            },
        ) {
            Done::Throttled { wait, .. } => assert_eq!(wait, Duration::from_millis(700)),
            other => panic!("a quota refusal was not a throttle: {other:?}"),
        }
    }

    /// A throttle waits the broker's number plus the margin and does not
    /// count against the ladder.
    ///
    /// Mutation: count the failure in the `Throttled` arm — `failures` is 1.
    #[test]
    fn a_throttle_waits_the_brokers_hint_and_does_not_climb_the_ladder() {
        struct Quiet(Arc<Metrics>);
        impl DeskQueue for Quiet {
            fn pending_len(&self) -> usize {
                0
            }
            fn peek(&self, _limit: usize) -> Vec<DeskOutcome> {
                Vec::new()
            }
            fn acknowledge(&mut self, _through: u64) -> Result<usize> {
                Ok(0)
            }
            fn note_problem(&mut self, _problem: String) {}
            fn metrics(&self) -> Arc<Metrics> {
                self.0.clone()
            }
        }
        let mut shipper = idle_shipper();
        let mut queue = Quiet(Arc::new(Metrics::new("test")));
        let (mut acknowledged, mut shipped, mut failed) = (0usize, false, None);
        let before = Instant::now();
        shipping_of(&mut shipper)
            .settle(
                &mut queue,
                Done::Throttled {
                    why: "quota".to_string(),
                    wait: Duration::from_millis(700),
                },
                &mut acknowledged,
                &mut shipped,
                &mut failed,
            )
            .expect("settles");
        let shipping = shipping_of(&mut shipper);
        assert_eq!(shipping.failures, 0, "a throttle climbed the ladder");
        let until = shipping.not_before.expect("a wait was set");
        assert!(
            until >= before + Duration::from_millis(700) + THROTTLE_MARGIN
                && until
                    < before
                        + Duration::from_millis(700)
                        + THROTTLE_MARGIN
                        + Duration::from_secs(2),
            "the wait is not the broker's number"
        );
        assert!(matches!(failed, Some((ShipOutcome::Deferred, _))));
    }
}
