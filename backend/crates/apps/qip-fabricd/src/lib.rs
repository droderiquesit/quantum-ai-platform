//! Event fabric composition root: the in-tree single-node broker, sole writer
//! of every partition's batch chain and holder of its own segment-roll clock
//! (ADR 0100 § 1, § 2). Not a spool: the producer-side durable spool is
//! `apps/qip-edge-node::event_fabric`, behind the existing
//! `qip_edge::journal::Mirror` seam.
//!
//! [`start`] is the whole composition, and `main` does nothing but read the
//! environment and call it, so the test that drives a real listener drives
//! the same function a deployment would. The order inside it is the
//! composition-root order every binary here holds to, and each step exists
//! because of what goes wrong without it:
//!
//! 1. **The catalogue and the identities file are read and refused first.**
//!    A broker that opened its data directory and then found its catalogue
//!    unparseable has bumped a leader epoch for a process that never served.
//! 2. **Storage is proven writable before anything is bound.** `Broker::open`
//!    persists the leader epoch, the archive directory takes and returns a
//!    probe object, and every declared partition is opened so that a segment
//!    that cannot be recovered stops the start rather than the first produce.
//! 3. **Every listener is bound.** The protocol's, its second one where
//!    `QIP_EVENT_FABRIC_LISTEN_REFLEX` asks for it (decision 33.338), and
//!    health's own.
//! 4. **Only then does it serve**, and only then does health say ready.
//!
//! # What this process is not
//!
//! It holds no order type, no venue and no autonomy level: it stores and
//! serves batches of records other processes wrote. The paper-trading
//! boundary's three layers are in Terraform, in the trading composition
//! roots and in `qip-edge`'s types, and nothing here can reach any of them.
//!
//! By default it is one broker with one disk (ADR 0100 §3): no follower, no
//! replication, no failover. With `QIP_EVENT_FABRIC_MANAGED_LOG=spanner` it
//! is seated at ADR 0111's managed consensus: every P0 and P1 batch is
//! committed by a Spanner transaction, under a leadership lease the database
//! fences, before its producer is answered; two or three instances per
//! region contend for each partition's lease, and the ones that do not hold
//! it follow the committed log onto their own disks. P2 to P4 stay on the
//! local path (ADR 0111 §2).
//! And it is not deployed: ADR 0010 keeps it out of the image matrix until
//! its placement is decided (ADR 0099 C8).

pub mod archiver;
pub mod bench;
pub mod config;
pub mod health;
pub mod mirror;
pub mod openobserve;
pub mod quorum;
pub mod spanner;
pub mod telemetry;

use std::io::Read;
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use qip_core::Clock;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_events::event_fabric::catalogue::Catalogue;
use qip_events::event_fabric::policy::StreamPolicy;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_observability::trace::{SpanKind, Tracer};
use qip_storage::gcp::GcpAccess;
use qip_storage::segment::archive::Archiver;
use qip_storage::segment::log::SegmentLogConfig;
use qip_storage::{BlobStore, CloudStorageBlobStore, CloudStorageConfig, FileBlobStore};
use qip_streaming::event_fabric::broker::Broker;
use qip_streaming::event_fabric::managed::ManagedLog;
use qip_streaming::event_fabric::service::{Handled, SegmentConfigFor, Service, TopiclessStreams};
use qip_transport::cas::CasIdentity;
use qip_transport::event_fabric::auth::{self, IdentityTable};
use qip_transport::event_fabric::protocol::Route;
use qip_transport::server::{
    AdmissionClass, Handler, Method, Request, Response, Server, ServerLimits,
};
use qip_transport::tls::{PeerNames, TlsServer, TlsSource, WorkloadIdentity};

use crate::config::{ArchiveTarget, Config, ManagedBackend, ManagedConfig};
use crate::health::Health;
use crate::quorum::{StreamClasses, TimedManagedLog};
use crate::telemetry::FabricdTelemetry;

/// The largest catalogue read. The committed one is a few kilobytes; a file
/// past this is not the file that was meant.
const MAXIMUM_CATALOGUE_BYTES: u64 = 1024 * 1024;

/// The largest request body the protocol listener reads: a batch of four
/// mebibytes, hex-encoded, plus its envelope.
///
/// ponytail: one fixed ceiling for every route, well under the protocol's
/// own 64 MiB produce limit, because each connection may buffer this much
/// and sixty-four of them may be live (FABRIC-063). Raise it, per route, if
/// a producer ever needs to send a larger batch.
pub const MAXIMUM_REQUEST_BYTES: usize = 8 * 1024 * 1024 + 4096;

/// The key the archive's start-up probe is written under.
const ARCHIVE_PROBE_KEY: &str = "fabricd/startup-probe";

/// Read `path` whole, refusing a file larger than `limit`.
fn read_bounded(path: &Path, limit: u64, what: &str) -> Result<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(|e| {
        Error::io(format!(
            "{what} {} could not be opened: {e}",
            path.display()
        ))
    })?;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::io(format!("{what} {} could not be read: {e}", path.display())))?;
    if bytes.len() as u64 > limit {
        return Err(Error::invalid(format!(
            "{what} {} is larger than {limit} bytes; check the path names the right file",
            path.display()
        )));
    }
    Ok(bytes)
}

fn parse_catalogue(path: &Path, bytes: &[u8]) -> Result<Catalogue> {
    Catalogue::parse(bytes).map_err(|error| {
        let message = format!(
            "the stream catalogue {}: {}",
            path.display(),
            error.message()
        );
        error.relabelled(message)
    })
}

/// Prove the archive takes a write and gives it back, before the process
/// says it is ready. An archive directory on a read-only or full volume
/// would otherwise be discovered by the first sealed segment, with every
/// quorum producer already waiting on it.
fn prove_archive_writable(store: &dyn BlobStore, leader_epoch: u64) -> Result<()> {
    let probe = leader_epoch.to_string().into_bytes();
    store.put(ARCHIVE_PROBE_KEY, probe.clone())?;
    if store.get(ARCHIVE_PROBE_KEY)?.as_deref() != Some(probe.as_slice()) {
        return Err(Error::io(
            "the archive did not return the probe object it was just given; refusing to start \
             on an archive that cannot be read back",
        ));
    }
    store.delete(ARCHIVE_PROBE_KEY)?;
    Ok(())
}

/// Open the configured archive target. A bucket the configuration cannot
/// reach — no endpoint, no credential — is refused here, and
/// `prove_archive_writable` then proves it takes and returns an object, so a
/// bucket that exists but this broker may not write is refused at start too.
fn open_archive(target: &ArchiveTarget, clock: Arc<dyn Clock>) -> Result<Arc<dyn BlobStore>> {
    // The prefix is configurable; the class is not (ADR 0156 §3.2). An
    // archive store is made only for the declared, immutable archive role, so
    // a build whose list lost it, or declared it overwritable, stops here
    // rather than writing sealed segments somewhere unclassified.
    qip_storage::classes::archive_class(
        qip_storage::classes::DECLARED,
        qip_storage::classes::FABRIC_ARCHIVE_ROLE,
    )?;
    match target {
        ArchiveTarget::Directory(directory) => Ok(Arc::new(FileBlobStore::open(directory)?)),
        ArchiveTarget::CloudStorage {
            bucket,
            prefix,
            endpoint,
            metadata_server,
            token_file,
        } => {
            let metadata = metadata_server.then_some("1");
            let access = GcpAccess::from_values(
                Some(endpoint),
                metadata,
                token_file.as_deref(),
                None,
                clock,
            )?;
            let store = CloudStorageBlobStore::new(
                CloudStorageConfig::new(bucket.clone())
                    .with_prefix(prefix.clone())
                    .with_access(access),
            )?;
            if !store.is_available() {
                return Err(Error::unavailable(format!(
                    "the archive bucket {bucket} cannot be reached: {}",
                    store.requirement()
                )));
            }
            Ok(Arc::new(store))
        }
    }
}

/// Open the locked archive bucket, when one is configured, with the landing
/// bucket's endpoint and credential (R12-DATA-8125). Proven writable by a
/// write and read-back that **never deletes**: the bucket's retention lock
/// refuses a delete, and a probe that tried would fail every start.
fn open_locked_archive(
    config: &Config,
    clock: Arc<dyn Clock>,
) -> Result<Option<Arc<dyn BlobStore>>> {
    let Some(locked) = &config.locked_archive else {
        return Ok(None);
    };
    let ArchiveTarget::CloudStorage {
        prefix,
        endpoint,
        metadata_server,
        token_file,
        ..
    } = &config.archive
    else {
        return Err(Error::invalid(
            "a locked archive is configured with a directory archive; refusing to start",
        ));
    };
    let metadata = metadata_server.then_some("1");
    let access =
        GcpAccess::from_values(Some(endpoint), metadata, token_file.as_deref(), None, clock)?;
    let store = CloudStorageBlobStore::new(
        CloudStorageConfig::new(locked.clone())
            .with_prefix(
                config
                    .locked_archive_prefix
                    .clone()
                    .unwrap_or_else(|| prefix.clone()),
            )
            .with_access(access),
    )?;
    if !store.is_available() {
        return Err(Error::unavailable(format!(
            "the locked archive bucket {locked} cannot be reached: {}",
            store.requirement()
        )));
    }
    Ok(Some(Arc::new(store)))
}

/// The key the locked archive's start-up probe is written under. Rewritten on
/// every start with the same body and never deleted.
const LOCKED_PROBE_KEY: &str = "fabricd/startup-probe";

/// Prove the locked archive takes a write and returns it, without deleting.
fn prove_locked_archive_writable(store: &dyn BlobStore) -> Result<()> {
    let probe = b"qip-fabricd locked archive probe".to_vec();
    store.put(LOCKED_PROBE_KEY, probe.clone())?;
    if store.get(LOCKED_PROBE_KEY)?.as_deref() != Some(probe.as_slice()) {
        return Err(Error::io(
            "the locked archive did not return the probe object it was just given; refusing to \
             start on a locked archive that cannot be read back",
        ));
    }
    Ok(())
}

/// Connection slots held back for callers the catalogue grants a P0 or P1
/// stream (R12-FABRIC-8089): a quarter of the transport's default cap of 64.
///
/// Before this the cap was class-blind. Every stream quota could hold while
/// enough telemetry producers held every connection slot, and a cell's fill
/// or the controller's grant was answered 503 at the accept loop — starved
/// by traffic that is allowed to be shed, without a single quota having been
/// crossed. A quarter is enough for every P0/P1 identity a region runs (a
/// handful of cells, one controller, one ledger) to hold a connection at
/// once while three quarters of the pool stays open to everyone.
pub const PRIORITY_RESERVED_CONNECTIONS: usize = 16;

/// What a catalogue stream that names no topic admits on this deployment
/// (ADR 0215): nothing, unless the deployment is `local`. `local` is the one
/// deployment that may run a reproducible key or a plaintext link (ADR 0110
/// decision 5, ADR 0112), and an open stream joins that list for the same
/// reason: an in-process fixture declares its streams topic-less and
/// produces raw payloads, and a deployed broker must not. Every deployment
/// that is not `local` — the four Terraform environments and any variant
/// added later — closes such a stream, so the fail-closed arm is the one a
/// new variant falls into.
pub fn topicless_streams(deployment: Deployment) -> TopiclessStreams {
    match deployment {
        Deployment::Local => TopiclessStreams::AdmitAll,
        _ => TopiclessStreams::AdmitNone,
    }
}

/// The protocol listener's limits: the transport's defaults — among them
/// the connection cap, past which a connection is answered 503 rather than
/// queued — with the body ceiling raised to the broker's own and
/// [`PRIORITY_RESERVED_CONNECTIONS`] of the cap held for P0/P1 callers.
pub fn data_plane_limits() -> ServerLimits {
    ServerLimits {
        max_body: MAXIMUM_REQUEST_BYTES,
        reserved_for_priority: PRIORITY_RESERVED_CONNECTIONS,
        ..ServerLimits::default()
    }
}

/// The protocol listener's handler: every request goes to the [`Service`],
/// and what it did is recorded here, at the seam where it became known.
struct DataPlane {
    service: Arc<Service>,
    telemetry: Arc<FabricdTelemetry>,
    tracer: Arc<Tracer>,
    clock: Arc<dyn Clock>,
}

impl DataPlane {
    /// Close the span of one produce with exactly three attributes: the
    /// `stream`, its QoS `class` and the `outcome`. Never a partition key, a
    /// producer id, an event id or an order id: those are unbounded, and a
    /// span attribute is read by whatever the collector builds on it. A stream
    /// the catalogue does not declare is recorded as `undeclared`, as the
    /// metrics do, so a caller's typo cannot mint an attribute value.
    fn finish_span(&self, mut span: qip_observability::trace::ActiveSpan, handled: &Handled) {
        let seen = &handled.observation;
        let class = seen.class.map_or("undeclared", |class| class.as_str());
        let stream = match (&seen.stream, seen.class) {
            (Some(stream), Some(_)) => stream.as_str(),
            _ => "undeclared",
        };
        span.set_attribute("stream", stream);
        span.set_attribute("class", class);
        span.set_attribute("outcome", seen.outcome);
        if seen.outcome == "error" {
            span.finish_with_error("the produce failed");
        } else {
            span.finish();
        }
    }

    fn record(&self, handled: &Handled, elapsed_ms: f64) {
        let seen = &handled.observation;
        // A group's lag is known where its checkpoint moves (a commit) or is
        // read (a lag query), and the service sets it only on success, so a
        // refused commit writes nothing. Only a declared stream is labelled:
        // a stream name the catalogue does not hold never mints a series.
        if matches!(seen.route, Some(Route::GroupCommit | Route::GroupLag))
            && let (Some(group), Some(stream), Some(partition), Some(lag), Some(_)) = (
                &seen.group,
                &seen.stream,
                seen.partition,
                seen.lag,
                seen.class,
            )
        {
            self.telemetry.group_lag(group, stream, partition, lag);
        }
        if seen.route != Some(Route::Produce) {
            return;
        }
        // A produce to a stream the catalogue does not declare has no class;
        // it is counted under one literal rather than under the caller's
        // own stream name, which would be a label an unauthenticated typo
        // could mint.
        let class = seen.class.map_or("undeclared", |class| class.as_str());
        let stream = match (&seen.stream, seen.class) {
            (Some(stream), Some(_)) => stream.as_str(),
            _ => "undeclared",
        };
        self.telemetry.append(stream, class, seen.outcome);
        self.telemetry.append_latency_ms(class, elapsed_ms);
        if let Some(reason) = seen.reason {
            self.telemetry.refusal(class, reason);
        }
        if let (Some(partition), Some(high_watermark), Some(archived_through), Some(_)) = (
            seen.partition,
            seen.high_watermark,
            seen.archived_through,
            seen.class,
        ) {
            self.telemetry
                .high_watermark(stream, partition, high_watermark);
            self.telemetry
                .archived_through(stream, partition, archived_through);
        }
    }
}

impl Handler for DataPlane {
    /// R12-FABRIC-8089: the caller's class from its credential alone — the
    /// body is unread here, and that is the point. The service decides from
    /// the catalogue's grants, so nothing a producer sends can class it.
    fn admission_class(&self, request: &Request) -> AdmissionClass {
        self.service.admission_class(
            request.header(auth::HEADER),
            request.header(qip_transport::server::PEER_IDENTITY_HEADER),
        )
    }

    fn handle(&self, request: &Request) -> Response {
        if request.method != Method::Post {
            return Response::json(
                405,
                r#"{"error":"every event-fabric route is a POST with a JSON body"}"#,
            );
        }
        let started = self.clock.now();
        // A span around an append (R12-OBS-8082, ADR 0156 §5.5), recorded
        // here at the request handler and not inside the `Broker` library, so
        // the library keeps no tracing dependency and a produce that never
        // reached the handler leaves none. Started before the service runs so
        // its duration is the handler's; dropped unfinished, and so recorded
        // nowhere, for every other route.
        let span = (request.path == Route::Produce.path())
            .then(|| self.tracer.start("fabricd.produce", SpanKind::Server));
        let handled = self.service.handle(
            request.header(auth::HEADER),
            request.header(qip_transport::server::PEER_IDENTITY_HEADER),
            &request.path,
            &request.body,
        );
        // Nanoseconds to milliseconds for a latency histogram: a statistic,
        // so an f64, and the one place this crate crosses from integers.
        let elapsed_ms = (self.clock.now().as_nanos() - started.as_nanos()) as f64 / 1_000_000.0;
        self.record(&handled, elapsed_ms);
        if let Some(span) = span {
            self.finish_span(span, &handled);
        }
        Response::new(handled.status, "application/json", handled.body)
    }
}

/// The health listener's handler. Holds the health state and the metric
/// registry and nothing that can reach a stream (FABRIC-073).
struct HealthPlane {
    health: Arc<Health>,
    metrics: Arc<Metrics>,
}

impl Handler for HealthPlane {
    fn handle(&self, request: &Request) -> Response {
        self.health.respond(&self.metrics, request)
    }
}

/// The file whose presence in the data directory drains the broker's
/// leadership (RES-8103): an operator or a pre-stop hook creates it, and the
/// lease thread hands every lease back on its next pass and stops renewing.
/// The thread removes the file once it has acted, and a broker removes any
/// it finds at start, so a drain lasts one process and not every restart.
/// A file rather than a signal because the process holds no handler for one
/// (`unsafe` is forbidden), and the data directory is the one place this
/// binary already owns the filesystem of.
pub const DRAIN_FILE: &str = "DRAIN";

/// A protocol listener beside the first (decision 33.338): its address as
/// bound, the flag that stops it and the thread serving it.
struct SecondListener {
    address: String,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Which protocol listener stopped serving, as [`Running::wait`] reports it.
/// A name rather than the address: `main` prints the name of the
/// configuration variable that listener was bound from ([`config::LISTEN`]
/// or [`config::LISTEN_REFLEX`]), not an address, and reads nothing from the
/// key-holding `Running` to do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolListener {
    /// The listener on [`config::LISTEN`].
    First,
    /// The second listener, on [`config::LISTEN_REFLEX`] (decision 33.338).
    Reflex,
}

/// The first protocol listener to stop, and the signal [`Running::wait`]
/// waits on.
#[derive(Debug, Default)]
struct ListenerExits {
    first: Mutex<Option<ProtocolListener>>,
    stopped: Condvar,
}

/// Held by a protocol listener's thread while it serves, and dropped when
/// that thread ends by any path: a stop, `serve` returning an error, or a
/// panic unwinding it. Dropping it is what tells health, the `serving`
/// gauge and [`Running::wait`] that the listener has stopped.
///
/// Before round 53's third pass only the first listener was observed:
/// [`Running::wait`] joined its thread alone, and nothing cleared `serving`
/// when a listener's thread ended on its own. A second listener that died
/// left health answering 200 `ready` and `wait` blocking, while every
/// execution node, which reaches the broker on its Reflex address alone,
/// was refused.
struct ListenerGuard {
    listener: ProtocolListener,
    health: Arc<Health>,
    telemetry: Arc<FabricdTelemetry>,
    exits: Arc<ListenerExits>,
}

impl Drop for ListenerGuard {
    fn drop(&mut self) {
        self.health.set_serving(false);
        self.telemetry.serving(false);
        let mut first = self.exits.first.lock().unwrap_or_else(|e| e.into_inner());
        if first.is_none() {
            *first = Some(self.listener);
        }
        self.exits.stopped.notify_all();
    }
}

/// A started broker: its addresses, and the handles that stop it.
pub struct Running {
    address: String,
    /// The second protocol listener, when the configuration names one.
    reflex: Option<SecondListener>,
    health_address: String,
    service: Arc<Service>,
    health: Arc<Health>,
    metrics: Arc<Metrics>,
    telemetry: Arc<FabricdTelemetry>,
    /// The metrics registry, the tracer the data plane records its produce
    /// spans on, and the logger: the surface the OTLP drain exports from
    /// when it is configured (`main`), and that a test reads spans from.
    observability: Telemetry,
    stop_data: Arc<AtomicBool>,
    stop_health: Arc<AtomicBool>,
    stop_housekeeping: Arc<AtomicBool>,
    /// Set by [`Running::drain`] or by the operator's [`DRAIN_FILE`]; read by
    /// the lease thread, which then hands leases back instead of renewing.
    draining: Arc<AtomicBool>,
    rebuilt: qip_streaming::event_fabric::broker::RebuildReport,
    data_thread: Option<JoinHandle<()>>,
    /// Which protocol listener stopped first, set by its [`ListenerGuard`].
    exits: Arc<ListenerExits>,
    other_threads: Vec<JoinHandle<()>>,
    /// The listener's certificate and its renewal loop, under
    /// `QIP_TLS_MODE=cas`. Held here because dropping it stops the loop, and
    /// a broker whose loop stopped would serve until its certificate lapsed
    /// and then refuse everyone with nothing renewing it.
    issued: Option<CasIdentity>,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Running")
            .field("address", &self.address)
            .field(
                "reflex_address",
                &self.reflex.as_ref().map(|reflex| &reflex.address),
            )
            .field("health_address", &self.health_address)
            .finish_non_exhaustive()
    }
}

/// Set `flag` and make one connection to `address`, which is what wakes a
/// blocking accept loop so that it reads the flag.
fn stop_listener(flag: &AtomicBool, address: &str) {
    flag.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(address);
}

impl Running {
    /// The address the fabric protocol is served on, as bound.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The second address the fabric protocol is served on, as bound, when
    /// `QIP_EVENT_FABRIC_LISTEN_REFLEX` names one.
    pub fn reflex_address(&self) -> Option<&str> {
        self.reflex.as_ref().map(|reflex| reflex.address.as_str())
    }

    /// The address health and metrics are served on, as bound.
    pub fn health_address(&self) -> &str {
        &self.health_address
    }

    /// The partitions this start rebuilt from the archive, and how many
    /// batches each was given back; empty on a broker whose disk was intact.
    pub fn rebuilt(&self) -> &qip_streaming::event_fabric::broker::RebuildReport {
        &self.rebuilt
    }

    /// The protocol handler, for a caller in the same process.
    pub fn service(&self) -> &Arc<Service> {
        &self.service
    }

    pub fn health(&self) -> &Arc<Health> {
        &self.health
    }

    pub fn metrics(&self) -> &Arc<Metrics> {
        &self.metrics
    }

    /// The telemetry surface this broker records on: its metrics, the spans
    /// its data plane records, and its log. Cheap to clone; the drain takes
    /// a clone.
    pub fn observability(&self) -> &Telemetry {
        &self.observability
    }

    /// Drain leadership (RES-8103): stop leading every managed partition and
    /// hand each lease back, so a follower takes over now rather than a TTL
    /// from now. The broker stays up and keeps following, so a P2-P4 stream
    /// and the health plane are unaffected; it does not take a lease again
    /// until the process restarts.
    ///
    /// An error means the broker is not seated at a managed log, so there is
    /// no leadership to hand over.
    pub fn drain(&self) -> Result<qip_streaming::event_fabric::broker::ReleaseReport> {
        self.draining.store(true, Ordering::SeqCst);
        self.service.broker().relinquish_leases()
    }

    /// Stop serving the protocol and leave health and metrics up, reporting
    /// that the protocol is no longer served (FABRIC-073).
    pub fn stop_data_plane(&mut self) {
        self.health.set_serving(false);
        self.telemetry.serving(false);
        stop_listener(&self.stop_data, &self.address);
        if let Some(thread) = self.data_thread.take() {
            let _ = thread.join();
        }
        // Both protocol listeners, or a stopped data plane would still be
        // served on the second.
        if let Some(reflex) = self.reflex.as_mut() {
            stop_listener(&reflex.stop, &reflex.address);
            if let Some(thread) = reflex.thread.take() {
                let _ = thread.join();
            }
        }
    }

    /// Stop every thread and release both ports and the data directory.
    pub fn stop(mut self) {
        self.stop_data_plane();
        self.stop_housekeeping.store(true, Ordering::SeqCst);
        stop_listener(&self.stop_health, &self.health_address);
        for thread in self.other_threads.drain(..) {
            let _ = thread.join();
        }
        if let Some(issued) = self.issued.take() {
            issued.stop();
        }
    }

    /// Stop the second protocol listener alone and join its thread, leaving
    /// the first serving; `false` when the broker has none. The seam a test
    /// ends that listener through, standing in for its thread dying on its
    /// own while the first lives on: `main` never calls it.
    pub fn stop_reflex_listener(&mut self) -> bool {
        let Some(reflex) = self.reflex.as_mut() else {
            return false;
        };
        stop_listener(&reflex.stop, &reflex.address);
        if let Some(thread) = reflex.thread.take() {
            let _ = thread.join();
        }
        true
    }

    /// Block until either protocol listener stops, which in a deployment is
    /// when the process is killed or a listener's thread ends; then stop the
    /// other, so the broker is not left serving on one address while health
    /// says it serves on none, and say which stopped first. `main` exits
    /// non-zero on the return, so the unit's `Restart=on-failure` starts the
    /// broker again with both. This joined the first listener's thread
    /// alone until round 53's third pass, so a dead second listener left
    /// the process waiting and the nodes refused.
    pub fn wait(&mut self) -> ProtocolListener {
        let stopped = {
            let mut first = self.exits.first.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(listener) = *first {
                    break listener;
                }
                first = self
                    .exits
                    .stopped
                    .wait(first)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        self.stop_data_plane();
        stopped
    }
}

/// How a stream's partitions open their segment logs: archive-required
/// exactly when the stream's policy says so, rolled at the configured size
/// or the segment log's own default.
fn segment_config(clock: Arc<dyn Clock>, segment_bytes: Option<u64>) -> SegmentConfigFor {
    Arc::new(move |policy: &StreamPolicy| {
        let config =
            SegmentLogConfig::new(clock.clone()).with_archive_required(policy.archive_required());
        match segment_bytes {
            Some(bytes) => config.with_roll_after_bytes(bytes),
            None => config,
        }
    })
}

/// Pick up a changed catalogue: declare what it adds and replace the grants
/// in force. A catalogue that does not parse, or that the broker refuses,
/// changes nothing — the grants in force stay in force — and the refusal is
/// what this returns, for the health body to carry until the file is
/// corrected.
fn reload_catalogue(
    config: &Config,
    service: &Service,
    classes: &StreamClasses,
    applied_catalogue: &mut Vec<u8>,
) -> Result<()> {
    let bytes = read_bounded(
        &config.catalogue,
        MAXIMUM_CATALOGUE_BYTES,
        "the stream catalogue",
    )?;
    if bytes == *applied_catalogue {
        return Ok(());
    }
    let catalogue = parse_catalogue(&config.catalogue, &bytes)?;
    service.apply_catalogue(&catalogue, &qip_events::registry::locked_descriptors()?)?;
    // Only once the broker has taken it: a refused catalogue changes no
    // label, as it changes no grant.
    classes.replace(&catalogue);
    *applied_catalogue = bytes;
    Ok(())
}

/// Start the broker described by `config`, archiving to the directory or
/// Cloud Storage bucket it names. See the crate documentation for the order and why it is the order.
pub fn start(config: &Config, clock: Arc<dyn Clock>) -> Result<Running> {
    start_with_archive(config, clock, None)
}

/// [`start`], archiving to `archive` instead of the configured target when
/// one is given. The seam a test stalls the archive through; `main`
/// never passes one.
pub fn start_with_archive(
    config: &Config,
    clock: Arc<dyn Clock>,
    archive: Option<Arc<dyn BlobStore>>,
) -> Result<Running> {
    start_with_seams(config, clock, archive, None)
}

/// Open the managed log `config` names (ADR 0111). Only Spanner exists.
fn open_managed_log(managed: &ManagedConfig, clock: Arc<dyn Clock>) -> Result<Arc<dyn ManagedLog>> {
    match &managed.backend {
        ManagedBackend::Spanner {
            database,
            endpoint,
            metadata_server,
            token_file,
        } => {
            let access = GcpAccess::from_values(
                Some(endpoint),
                metadata_server.then_some("1"),
                token_file.as_deref(),
                None,
                clock,
            )?;
            let rpc = spanner::HttpSpannerRpc::new(access)?;
            Ok(Arc::new(spanner::SpannerManagedLog::new(
                Arc::new(rpc),
                database,
                &managed.region,
            )))
        }
    }
}

/// [`start_with_archive`], and with `managed` as the managed log instead of
/// the one the configuration names. The seam the failover and chaos suites
/// put two brokers on one in-memory managed log through; `main` never passes
/// one. A managed log supplied to a configuration that names none is
/// refused: the instance name and lease length come from the configuration,
/// and a seam that silently invented them would test a broker no deployment
/// runs.
pub fn start_with_seams(
    config: &Config,
    clock: Arc<dyn Clock>,
    archive: Option<Arc<dyn BlobStore>>,
    managed: Option<Arc<dyn ManagedLog>>,
) -> Result<Running> {
    start_composed(config, clock, archive, None, managed, None)
}

/// [`start_with_archive`], with `locked` as the locked archive instead of the
/// bucket the configuration names (R12-DATA-8125). The seam the archive
/// suites read the locked copy back through; `main` passes none and the
/// configuration's own bucket is opened. A locked store supplied to a
/// configuration that names none is refused, as a managed log is.
pub fn start_with_locked_archive(
    config: &Config,
    clock: Arc<dyn Clock>,
    archive: Option<Arc<dyn BlobStore>>,
    locked: Arc<dyn BlobStore>,
) -> Result<Running> {
    start_composed(config, clock, archive, Some(locked), None, None)
}

/// [`start`] for a listener whose certificate Certificate Authority Service
/// issues (`QIP_TLS_MODE=cas`, ADR 0112 §2). `issued` is the identity and
/// renewal loop `main` started; the listener presents whatever certificate
/// it holds at each handshake, so renewals reach new connections with no
/// restart, and the broker reports not-ready whenever it holds none.
pub fn start_issued(
    config: &Config,
    clock: Arc<dyn Clock>,
    issued: CasIdentity,
) -> Result<Running> {
    start_composed(config, clock, None, None, None, Some(issued))
}

fn start_composed(
    config: &Config,
    clock: Arc<dyn Clock>,
    archive: Option<Arc<dyn BlobStore>>,
    locked: Option<Arc<dyn BlobStore>>,
    managed: Option<Arc<dyn ManagedLog>>,
    issued: Option<CasIdentity>,
) -> Result<Running> {
    let catalogue_bytes = read_bounded(
        &config.catalogue,
        MAXIMUM_CATALOGUE_BYTES,
        "the stream catalogue",
    )?;
    let catalogue = parse_catalogue(&config.catalogue, &catalogue_bytes)?;
    let identities = IdentityTable::load(&config.identities_file)?;

    let archive_store: Arc<dyn BlobStore> = match archive {
        Some(store) => store,
        None => open_archive(&config.archive, clock.clone())?,
    };
    let locked_store: Option<Arc<dyn BlobStore>> = match (locked, &config.locked_archive) {
        (Some(store), Some(_)) => Some(store),
        (Some(_), None) => {
            return Err(Error::invalid(
                "a locked archive was supplied to a configuration that names none; set \
                 QIP_EVENT_FABRIC_LOCKED_ARCHIVE_BUCKET",
            ));
        }
        (None, Some(_)) => open_locked_archive(config, clock.clone())?,
        (None, None) => None,
    };
    // The registry is built before the broker, and holds nothing yet: the
    // managed log the broker is seated at is wrapped in the quorum timer
    // below, which records into it. Building it opens nothing, so storage
    // is still proven before anything is bound or reported healthy.
    let observability = Telemetry::foreground("qip-fabricd", clock.clone());
    let metrics = observability.metrics.clone();
    let telemetry = Arc::new(FabricdTelemetry::new(metrics.clone()));
    let classes = StreamClasses::from_catalogue(&catalogue);
    let timed = |log: Arc<dyn ManagedLog>| -> Arc<dyn ManagedLog> {
        Arc::new(TimedManagedLog::new(
            log,
            telemetry.clone(),
            classes.clone(),
            clock.clone(),
        ))
    };
    // Every broker reads its archive back (FABRIC-8079): an offset whose
    // local segment is gone hydrates from the archive, verified, rather than
    // reading as the end of the partition.
    let broker =
        Broker::open(&config.data_dir, clock.clone())?.with_archive_reader(archive_store.clone());
    let broker = match &config.region {
        Some(region) => broker.with_region(region)?,
        None => broker,
    };
    let broker = match (&config.managed, managed) {
        (Some(settings), Some(log)) => broker.with_managed_log(timed(log), &settings.instance)?,
        (Some(settings), None) => broker.with_managed_log(
            timed(open_managed_log(settings, clock.clone())?),
            &settings.instance,
        )?,
        (None, Some(_)) => {
            return Err(Error::invalid(
                "a managed log was supplied to a configuration that names none; set \
                 QIP_EVENT_FABRIC_MANAGED_LOG and the instance it runs as",
            ));
        }
        (None, None) => broker,
    };
    // Rendezvous placement (ADR 0111 Amendment 1 §2): with the region's
    // instances named, this one contends at once only for the partitions it
    // is preferred for. Without them every instance contends for everything,
    // as a single broker does.
    let broker = match &config.managed {
        Some(settings) if !settings.instances.is_empty() => {
            broker.with_placement(settings.instances.clone(), settings.placement_grace_ms)?
        }
        _ => broker,
    };
    let broker = Arc::new(broker);
    prove_archive_writable(archive_store.as_ref(), broker.leader_epoch())?;
    if let Some(store) = &locked_store {
        prove_locked_archive_writable(store.as_ref())?;
    }
    let service = Arc::new(Service::new(
        broker.clone(),
        identities,
        &catalogue,
        config.partitions,
        segment_config(clock.clone(), config.segment_bytes),
        topicless_streams(config.deployment),
    )?);
    // Before anything is served: a partition on a replaced disk is rebuilt
    // from the archive, so it continues the offsets the archive holds rather
    // than reusing them (RES-9170).
    let rebuilt = archiver::rebuild(&broker)?;
    for (stream, partition_count) in broker.declared_streams() {
        for partition in 0..partition_count {
            broker.metadata(&stream, partition)?;
        }
    }

    telemetry.leader_epoch(broker.leader_epoch());
    let health = Arc::new(Health::new(broker.leader_epoch()));
    health.storage_proven();
    // One lease pass before serving, so an instance that can lead starts
    // leading rather than refusing its first P0/P1 produce for a third of a
    // TTL. A pass that cannot reach the database is reported, not fatal: the
    // P2-P4 streams this broker also serves do not depend on it.
    if let Some(settings) = &config.managed {
        // A DRAIN file found here belongs to the process that was stopped:
        // a drain lasts for the process lifetime, as `Running::drain` says,
        // so the restarted broker leads again. Removed before the first
        // lease pass, or that pass takes leases the thread then hands back.
        match std::fs::remove_file(config.data_dir.join(DRAIN_FILE)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(qip_core::error::Error::io(format!(
                    "cannot clear the {DRAIN_FILE} file a previous process left in {}: {error}; \
                     remove it by hand, or this broker would drain for good",
                    config.data_dir.display()
                )));
            }
        }
        let report = broker.tend_leases(settings.lease_ttl_ms);
        if let Ok(report) = &report {
            telemetry.leases(report);
        }
        health.lease_pass(&report);
    }

    let data_plane = Arc::new(DataPlane {
        service: service.clone(),
        telemetry: telemetry.clone(),
        tracer: observability.tracer.clone(),
        clock,
    });
    let data_limits = data_plane_limits();
    // ADR 0112: the protocol listener is mutual TLS whenever the
    // configuration carries a certificate, which outside a `local`
    // deployment it must. Loaded here — after storage is proven, before the
    // port is bound — and a certificate that will not load stops the broker:
    // there is no fallback to the plaintext listener below.
    //
    // Under `cas` the identity is the one `main` started issuance for, and
    // the readiness gate is its status: a broker with no current
    // certificate refuses every handshake (the identity presents nothing)
    // and says so on `/health`. A `cas` configuration handed no issued
    // identity is refused rather than bound with no certificate source.
    let server_config = match (&config.listener_tls, &issued) {
        (Some(TlsSource::Files(paths)), _) => {
            Some(WorkloadIdentity::from_files(paths)?.server_config()?)
        }
        (Some(TlsSource::Issued(_)), Some(issued)) => {
            health.require_certificate(issued.status());
            Some(issued.identity().server_config()?)
        }
        (Some(TlsSource::Issued(_)), None) => {
            return Err(Error::invalid(
                "QIP_TLS_MODE=cas and no issued identity was handed to the broker; start it \
                 with `start_issued` after `qip_storage::gcp::workload_certificate::\
                 workload_certificate`, as `main` does",
            ));
        }
        (None, _) => None,
    };
    let tls_server = match server_config {
        Some(server_config) => Some(TlsServer {
            config: server_config,
            peers: PeerNames::new(config.admitted_peers.clone())?,
        }),
        None => None,
    };
    // Every protocol listener is bound by this one function, so the second
    // (decision 33.338) cannot be configured to admit what the first does
    // not: the same handler, the same limits, the same certificate and peer
    // list, or plaintext on both where a `local` deployment chose it. Each
    // listener caps its own connections, so a burst from the execution nodes
    // on the second cannot take the slots the central producers use on the
    // first.
    let bind_data_plane = |address: &str| -> Result<Server> {
        match &tls_server {
            Some(tls) => Server::bind_tls(address, data_plane.clone(), data_limits, tls.clone()),
            None => Server::bind(address, data_plane.clone(), data_limits),
        }
    };
    let data = bind_data_plane(&config.listen)?;
    // Bound here, with the first, before health is told the broker serves: a
    // second address that cannot be bound stops the start rather than
    // leaving the nodes a URL with nothing behind it.
    let reflex = match config.reflex_listen {
        Some(address) => Some(bind_data_plane(&address.to_string())?),
        None => None,
    };
    let probe = Server::bind(
        &config.health_listen,
        Arc::new(HealthPlane {
            health: health.clone(),
            metrics: metrics.clone(),
        }),
        ServerLimits::default(),
    )?;
    let address = data.local_address()?;
    let health_address = probe.local_address()?;
    let stop_data = data.shutdown_handle();
    let stop_health = probe.shutdown_handle();
    let stop_housekeeping = Arc::new(AtomicBool::new(false));
    let reflex = match reflex {
        Some(server) => Some((server.local_address()?, server.shutdown_handle(), server)),
        None => None,
    };

    health.set_serving(true);
    telemetry.serving(true);
    // Each protocol listener's thread holds a guard whose drop, however the
    // thread ends, marks the broker not serving and wakes `Running::wait`:
    // a broker serving on one of two addresses is not serving the nodes
    // that reach it on the other.
    let exits = Arc::new(ListenerExits::default());
    let guard = |listener| ListenerGuard {
        listener,
        health: health.clone(),
        telemetry: telemetry.clone(),
        exits: exits.clone(),
    };
    let data_guard = guard(ProtocolListener::First);
    let data_thread = std::thread::spawn(move || {
        let _serving = data_guard;
        let _ = data.serve();
    });
    let reflex = reflex.map(|(address, stop, server)| {
        let reflex_guard = guard(ProtocolListener::Reflex);
        SecondListener {
            address,
            stop,
            thread: Some(std::thread::spawn(move || {
                let _serving = reflex_guard;
                let _ = server.serve();
            })),
        }
    });
    let health_thread = std::thread::spawn(move || {
        let _ = probe.serve();
    });
    // Two threads, not one loop doing both: an archive that has stopped
    // answering holds its thread inside one upload for as long as it likes,
    // and a grant an operator is trying to add or withdraw must not wait
    // behind it.
    let interval = Duration::from_millis(config.housekeeping_ms);
    let archive_thread = {
        let service = service.clone();
        let health = health.clone();
        let telemetry = telemetry.clone();
        let stop = stop_housekeeping.clone();
        // Indexed, so a segment can be read back once its local copy is
        // retained away or the disk holding it is gone (FABRIC-8079).
        let archiver = Archiver::new(archive_store).with_manifest_index();
        let archiver = match locked_store {
            Some(store) => archiver.with_locked_copy(store),
            None => archiver,
        };
        let hot_batches = config.hot_batches;
        std::thread::spawn(move || {
            let seals = archiver::SealCounts::default();
            while !stop.load(Ordering::SeqCst) {
                let outcome = archiver::pass(service.broker(), &archiver, &telemetry, &seals)
                    .and_then(|archived| {
                        archiver::retain(service.broker(), hot_batches, &telemetry)
                            .map(|_| archived)
                    });
                health.archive_pass(&outcome);
                std::thread::sleep(interval);
            }
        })
    };
    // ADR 0111's lease loop, on a thread of its own: a Spanner round trip
    // that stalls holds this thread, never the produce path's.
    let draining = Arc::new(AtomicBool::new(false));
    let lease_thread = config.managed.as_ref().map(|settings| {
        let broker = service.broker().clone();
        let health = health.clone();
        let telemetry = telemetry.clone();
        let stop = stop_housekeeping.clone();
        let draining = draining.clone();
        let drain_file = config.data_dir.join(DRAIN_FILE);
        let ttl_ms = settings.lease_ttl_ms;
        let renew_every = Duration::from_millis(ttl_ms / 3);
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(renew_every);
                if drain_file.exists() {
                    draining.store(true, Ordering::SeqCst);
                    // The file is a request, answered once. Left in the
                    // persistent data directory it would drain the restarted
                    // process too, and an upgrade that drains each broker in
                    // turn would leave every one of them draining for good.
                    // If the removal fails the flag above already holds for
                    // this process; the start-up removal clears it for the
                    // next.
                    let _ = std::fs::remove_file(&drain_file);
                }
                // Every pass of a draining broker hands back whatever it
                // holds, rather than once: a renewal that was already in
                // flight when the drain began can have taken a lease after
                // the first release, and this is what returns it.
                if draining.load(Ordering::SeqCst) {
                    let _ = broker.relinquish_leases();
                    // Still follow, without a lease: the doc on
                    // `Running::drain` promises a broker that keeps up, and
                    // the health body and the series must say it leads
                    // nothing rather than repeat the last pre-drain count.
                    let report = broker.follow_leases();
                    if let Ok(report) = &report {
                        telemetry.leases(report);
                    }
                    health.lease_pass(&report);
                    continue;
                }
                let report = broker.tend_leases(ttl_ms);
                if let Ok(report) = &report {
                    telemetry.leases(report);
                }
                health.lease_pass(&report);
            }
        })
    });
    let catalogue_thread = {
        let config = config.clone();
        let service = service.clone();
        let health = health.clone();
        let stop = stop_housekeeping.clone();
        let classes = classes.clone();
        let mut applied_catalogue = catalogue_bytes;
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                health.catalogue_check(&reload_catalogue(
                    &config,
                    &service,
                    &classes,
                    &mut applied_catalogue,
                ));
                std::thread::sleep(interval);
            }
        })
    };

    Ok(Running {
        address,
        reflex,
        health_address,
        service,
        health,
        metrics,
        telemetry,
        observability,
        stop_data,
        stop_health,
        stop_housekeeping,
        draining,
        rebuilt,
        data_thread: Some(data_thread),
        exits,
        other_threads: [health_thread, archive_thread, catalogue_thread]
            .into_iter()
            .chain(lease_thread)
            .collect(),
        issued,
    })
}
