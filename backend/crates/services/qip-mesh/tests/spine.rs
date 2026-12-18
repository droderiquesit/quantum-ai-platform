//! The central plane's end of the mesh spine, against a real socket.
//!
//! Two claims are under test and both are about failure rather than about the
//! happy path:
//!
//! * **A capital instruction is not lost.** It is persisted before any attempt
//!   to send it and removed only once the cell has acknowledged it, so a
//!   process that dies in between re-sends rather than forgets. The restart is
//!   simulated the way `qip-transport`'s own spool tests simulate one — the
//!   dispatcher is *dropped* and a new one is opened over the same store —
//!   because a spool tested without a restart is a spool whose single claim is
//!   the one thing untested.
//! * **A delta delivered twice is absorbed once.** The inbox detects a
//!   redelivery only while it still remembers the key; past that window the
//!   consumer's own idempotency is all there is, and that is the state these
//!   tests put it in deliberately.
//! * **On a keyed lane (decision 33.343), "acknowledged" is the cell's word,
//!   and a lane speaks for one cell.** A grant handed to the centre's own
//!   inbox stays spooled until the cell's poll acknowledges it and goes out
//!   again to the next incarnation of that inbox if the instance dies first;
//!   a delta naming another cell is refused at the lane before the shared
//!   inbox ever holds it.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Clock, CorrelationId, Decimal, Duration, Id, Lineage, ManualClock, Timestamp};
use qip_events::{AnyEvent, Envelope, EventBody, Topic};
use qip_mesh::spine::{
    CELL_DELTA_TOPIC, CapitalDispatch, CapitalDispatcher, CellDeltaReceiver, CellDeltaSink,
    DispatcherConfig, HeldReason, delta_belongs_to,
};
use qip_storage::kv::{KeyValueStore, MemoryKeyValueStore};
use qip_transport::breaker::{BreakerPolicy, BreakerState};
use qip_transport::{
    ClientLimits, MemoryDeadLetters, MeshBatch, MeshConfig, MeshEndpoint, MeshInbox, MeshPublisher,
    Method, RecordingSleeper, RemoteSubscriber, RetryPolicy, Sleeper,
};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const CELL: &str = "london-1";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

// --- a loopback server ------------------------------------------------------

/// What the server does with a request.
enum Behaviour {
    /// Hand it to a real mesh endpoint.
    Endpoint(Box<MeshEndpoint>),
    /// Answer this status and nothing else, whatever was asked.
    Always(u16),
    /// One cell's lane on a centre that serves every cell on one port: a
    /// publish is put through [`delta_belongs_to`] for `cell` and refused
    /// with 403 before the endpoint sees it, which is the check decision
    /// 33.343 places at the hop. Everything else goes to the endpoint.
    Lane {
        cell: String,
        endpoint: Box<MeshEndpoint>,
    },
}

struct MeshServer {
    address: String,
    stop: Arc<AtomicBool>,
    served: Arc<AtomicUsize>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl MeshServer {
    fn spawn(behaviour: Behaviour) -> Result<Self> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|error| Error::io(error.to_string()))?;
        let address = listener
            .local_addr()
            .map_err(|error| Error::io(error.to_string()))?
            .to_string();
        listener
            .set_nonblocking(true)
            .map_err(|error| Error::io(error.to_string()))?;

        let stop = Arc::new(AtomicBool::new(false));
        let served = Arc::new(AtomicUsize::new(0));
        let thread_stop = Arc::clone(&stop);
        let thread_served = Arc::clone(&served);
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        thread_served.fetch_add(1, Ordering::SeqCst);
                        serve_one(stream, &behaviour);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            address,
            stop,
            served,
            handle: Some(handle),
        })
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    fn served(&self) -> usize {
        self.served.load(Ordering::SeqCst)
    }
}

impl Drop for MeshServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_one(mut stream: TcpStream, behaviour: &Behaviour) {
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let Some(method) = parts.next().and_then(Method::parse) else {
        return;
    };
    let Some(target) = parts.next().map(str::to_string) else {
        return;
    };

    let mut length = 0usize;
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => return,
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; length];
    if length > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    let (status, payload) = match behaviour {
        Behaviour::Endpoint(endpoint) => {
            let response = endpoint.handle(method, &target, &body);
            (response.status, response.body)
        }
        Behaviour::Always(status) => (*status, b"{\"error\":\"refused\"}".to_vec()),
        Behaviour::Lane { cell, endpoint } => {
            let path = target.split('?').next().unwrap_or(&target);
            match (path == qip_transport::mesh::PUBLISH_PATH)
                .then(|| lane_refusal(cell, &body))
                .flatten()
            {
                Some(detail) => (
                    403,
                    serde_json::json!({ "error": detail })
                        .to_string()
                        .into_bytes(),
                ),
                None => {
                    let response = endpoint.handle(method, &target, &body);
                    (response.status, response.body)
                }
            }
        }
    };
    let mut out = format!(
        "HTTP/1.1 {} OK\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        status,
        qip_transport::EndpointResponse::CONTENT_TYPE,
        payload.len()
    )
    .into_bytes();
    out.extend_from_slice(&payload);
    let _ = stream.write_all(&out);
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// Why a lane refuses this publish, if it does.
fn lane_refusal(cell: &str, body: &[u8]) -> Option<String> {
    let batch: MeshBatch = match serde_json::from_slice(body) {
        Ok(batch) => batch,
        Err(error) => return Some(format!("unreadable batch: {error}")),
    };
    batch.messages.iter().find_map(|message| {
        delta_belongs_to(cell, &message.frame)
            .err()
            .map(|error| error.message().to_string())
    })
}

/// An address nothing is listening on: bound, then dropped.
fn dead_peer() -> Result<String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|error| Error::io(error.to_string()))?;
    let address = listener
        .local_addr()
        .map_err(|error| Error::io(error.to_string()))?
        .to_string();
    drop(listener);
    Ok(format!("http://{address}"))
}

// --- fixtures ---------------------------------------------------------------

fn ladder() -> RetryPolicy {
    RetryPolicy {
        max_attempts: 2,
        initial_backoff: Duration::from_millis(1),
        max_backoff: Duration::from_millis(4),
        multiplier: 2,
        jitter_basis_points: 0,
    }
}

fn mesh_config(name: &str, peer: &str) -> MeshConfig {
    MeshConfig::new(name, peer)
        .with_retry(ladder())
        .with_limits(ClientLimits {
            read_timeout: std::time::Duration::from_millis(500),
            connect_timeout: std::time::Duration::from_millis(500),
            ..ClientLimits::default()
        })
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(ManualClock::new(t(0)))
}

fn sleeper() -> Arc<dyn Sleeper> {
    Arc::new(RecordingSleeper::new())
}

/// The disk that outlives the process.
fn disk() -> Arc<dyn KeyValueStore> {
    Arc::new(MemoryKeyValueStore::new())
}

fn dispatcher(peer: &str, store: Arc<dyn KeyValueStore>) -> Result<CapitalDispatcher> {
    CapitalDispatcher::open(
        DispatcherConfig::new(CELL, mesh_config("capital:london-1", peer)),
        store,
        clock(),
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )
}

/// A dispatcher that keeps each grant until the cell acknowledges it on
/// `lane`, the inbox its peer address serves.
fn lane_dispatcher(
    peer: &str,
    store: Arc<dyn KeyValueStore>,
    lane: &MeshInbox,
) -> Result<CapitalDispatcher> {
    CapitalDispatcher::open(
        DispatcherConfig::new(CELL, mesh_config("capital:london-1", peer))
            .release_on_acknowledgement(lane.clone()),
        store,
        clock(),
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )
}

/// The centre's inbox for this cell, as one incarnation opened at `opened`.
fn lane_inbox(opened: Timestamp) -> Result<MeshInbox> {
    MeshInbox::with_floor("capital:london-1", 64, 256, opened.as_nanos())
}

/// The grants an inbox holds, by signature, read without acknowledging
/// anything: an acknowledgement of 0 lies at or below every floor.
fn grant_signatures(inbox: &MeshInbox) -> Vec<String> {
    inbox
        .read(0, Timestamp::MAX, 64)
        .frames
        .iter()
        .filter_map(|entry| {
            serde_json::from_value::<CapitalEnvelope>(entry.frame.payload.clone())
                .ok()
                .map(|grant| grant.signature().to_string())
        })
        .collect()
}

/// An envelope. The signature is opaque here: what this crate does with a grant
/// is carry it, and whether it verifies is the receiving cell's question.
fn envelope(cell: &str, gross: i64, signature: &str) -> Result<CapitalEnvelope> {
    CapitalEnvelope::new(
        StrategyId::new("mean-reversion-1"),
        cell,
        Decimal::from_int(gross),
        Decimal::from_int(400),
        Decimal::from_int(50_000),
        vec![VenueId::new("XLON")],
        t(0),
        t(7_200),
        "alice@example.com",
        signature,
    )
}

/// What a cell publishes up, from the centre's side of the wire.
///
/// Deliberately a *different type* from `qip_edge::CellStateDelta` carrying the
/// same topic: this crate may not name the edge crate, and the receiver is
/// built so that it does not need to. That the centre can absorb, deduplicate
/// and account for a delta it never decodes is the property, and using a stand-in
/// body here is how the test asserts it rather than assuming it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct OpaqueDelta {
    cell: String,
    sequence: u64,
}

impl EventBody for OpaqueDelta {
    const TOPIC: Topic = CELL_DELTA_TOPIC;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("{}:{}", self.cell, self.sequence))
    }
}

fn delta_frame(sequence: u64, event_id: &str, at: Timestamp) -> Result<AnyEvent> {
    Envelope::new(
        Id::from_string(event_id.to_string()),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!("COR{event_id}")),
            "qip-mesh-tests",
        ),
        OpaqueDelta {
            cell: CELL.to_string(),
            sequence,
        },
    )
    .erase()
}

/// A cell delta in the wire shape `qip_mesh::delta` decodes, naming `cell`.
///
/// The fields `delta_belongs_to` needs to decode and nothing more: the
/// question at a lane is whose delta it is, and the rest of the delta is the
/// receiver's business.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct LaneDelta {
    cell: String,
    region: String,
    sequence: u64,
    at: Timestamp,
    halted: bool,
    utilisation: Vec<serde_json::Value>,
    orders: Vec<serde_json::Value>,
    refusals: Vec<serde_json::Value>,
    reconciliation_breaks: Vec<String>,
}

impl EventBody for LaneDelta {
    const TOPIC: Topic = CELL_DELTA_TOPIC;
    const SCHEMA_VERSION: u32 = qip_contracts::wire::CELL_DELTA_SCHEMA_VERSION;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("{}:{}", self.cell, self.sequence))
    }
}

fn lane_delta_frame(cell: &str, sequence: u64, at: Timestamp) -> Result<AnyEvent> {
    Envelope::new(
        Id::from_string(format!("EVT-LANE-{cell}-{sequence}")),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!("COR-LANE-{cell}-{sequence}")),
            "qip-mesh-tests",
        ),
        LaneDelta {
            cell: cell.to_string(),
            region: "eu-west".to_string(),
            sequence,
            at,
            halted: false,
            utilisation: Vec::new(),
            orders: Vec::new(),
            refusals: Vec::new(),
            reconciliation_breaks: Vec::new(),
        },
    )
    .erase()
}

/// A frame that is not a cell delta at all.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Heartbeat {
    sequence: u64,
}

impl EventBody for Heartbeat {
    const TOPIC: Topic = Topic::ServiceStarted;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("heartbeat:{}", self.sequence))
    }
}

fn heartbeat_frame(sequence: u64, at: Timestamp) -> Result<AnyEvent> {
    Envelope::new(
        Id::from_string(format!("EVT-HEARTBEAT-{sequence}")),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!("COR-HEARTBEAT-{sequence}")),
            "qip-mesh-tests",
        ),
        Heartbeat { sequence },
    )
    .erase()
}

fn cell_publisher(peer: &str) -> Result<MeshPublisher> {
    MeshPublisher::new(
        mesh_config("uplink:london-1", peer),
        clock(),
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )
}

/// A sink that counts what it absorbed and can be told to refuse one frame.
#[derive(Debug, Default)]
struct CountingSink {
    absorbed: Vec<String>,
    refuse: Option<String>,
}

impl CellDeltaSink for CountingSink {
    fn absorb(&mut self, frame: &AnyEvent) -> Result<()> {
        let key = frame.dedup_key();
        if self.refuse.as_ref() == Some(&key) {
            return Err(Error::unavailable(
                "the central plane cannot absorb this delta right now",
            ));
        }
        self.absorbed.push(key);
        Ok(())
    }
}

// --- down: the capital path -------------------------------------------------

#[test]
fn an_envelope_is_committed_only_once_the_cell_has_acknowledged_it() -> Result<()> {
    let inbox = MeshInbox::new("london-1-inbox", 64, 256)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
        inbox.clone(),
    ))))?;
    let store = disk();
    let mut dispatch = dispatcher(&server.url(), Arc::clone(&store))?;

    let outcome = dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    assert!(
        outcome.is_delivered(),
        "the envelope did not reach the cell: {outcome:?}"
    );
    assert_eq!(
        dispatch.pending()?,
        0,
        "an acknowledged envelope was left in the spool, so a restart would send it again"
    );
    assert_eq!(dispatch.spool_stats().committed, 1);

    // And the cell received the grant itself, not a wrapper around it.
    let response = inbox.read(0, Timestamp::MAX, 16);
    assert_eq!(response.frames.len(), 1);
    let carried: CapitalEnvelope = serde_json::from_value(response.frames[0].frame.payload.clone())
        .map_err(|error| Error::schema(error.to_string()))?;
    assert_eq!(carried.cell(), CELL);
    assert_eq!(carried.signature(), "sig-one");
    Ok(())
}

#[test]
fn an_envelope_to_a_cell_that_is_down_stays_in_the_spool_rather_than_being_lost() -> Result<()> {
    // The whole reason the capital path is spooled and the delta path is not. A
    // delta that never arrives is superseded by the next one; a grant that
    // never arrives is authority the cell simply does not have, and nobody
    // finds out until it goes quiet.
    let store = disk();
    let mut dispatch = dispatcher(&dead_peer()?, Arc::clone(&store))?;

    let outcome = dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    match &outcome {
        CapitalDispatch::Held {
            reason: HeldReason::Undelivered { attempts, .. },
            ..
        } => assert_eq!(
            *attempts, 2,
            "the ladder spent the wrong number of attempts"
        ),
        other => panic!("an unreachable cell produced {other:?}"),
    }
    assert_eq!(
        dispatch.pending()?,
        1,
        "an undelivered capital instruction was dropped"
    );
    let backlog = dispatch.backlog()?;
    assert_eq!(
        backlog[0].attempts, 1,
        "the attempt was not persisted, so a restart would reset the retry budget"
    );
    assert!(backlog[0].last_error.is_some());
    Ok(())
}

#[test]
fn a_dispatch_behind_an_already_held_envelope_does_not_jump_the_queue() -> Result<()> {
    // If `dispatch` tried to send this second envelope immediately regardless
    // of the first one still sitting in the spool, a later — possibly
    // narrower — grant could reach the cell ahead of an earlier one that
    // `recover` has not yet delivered. That is the exact reordering the
    // module documentation says the spool exists to prevent, and it is only
    // proven for `recover`'s own loop unless a second `dispatch` call is
    // checked too.
    let store = disk();
    let mut dispatch = dispatcher(&dead_peer()?, Arc::clone(&store))?;

    // Premise: the first envelope is genuinely stuck, not merely persisted.
    let first = dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    assert!(
        matches!(
            first,
            CapitalDispatch::Held {
                reason: HeldReason::Undelivered { .. },
                ..
            }
        ),
        "the first envelope was not actually held, so this test proves nothing: {first:?}"
    );
    let attempts_after_first = dispatch.publisher().stats().attempts;
    assert!(
        attempts_after_first > 0,
        "the first envelope was never attempted"
    );

    let second = dispatch.dispatch(envelope(CELL, 2_000, "sig-two")?, t(11))?;
    assert!(
        matches!(
            second,
            CapitalDispatch::Held {
                reason: HeldReason::Queued,
                ..
            }
        ),
        "the second envelope was sent (or held for its own reason) instead of \
         queuing behind the first: {second:?}"
    );
    assert_eq!(
        dispatch.publisher().stats().attempts,
        attempts_after_first,
        "dispatch attempted a network call for an envelope queued behind an \
         earlier held one"
    );
    assert_eq!(
        dispatch.pending()?,
        2,
        "both envelopes must still be in the spool, in order"
    );

    // And once the cell comes back, `recover` delivers them in the order they
    // were dispatched, not the order a race would have sent them.
    let inbox = MeshInbox::new("london-1-inbox", 64, 256)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
        inbox.clone(),
    ))))?;
    let mut replacement = dispatcher(&server.url(), Arc::clone(&store))?;
    let report = replacement.recover(t(60))?;
    assert_eq!(report.delivered(), 2, "{report:?}");
    let response = inbox.read(0, Timestamp::MAX, 16);
    let signatures: Vec<String> = response
        .frames
        .iter()
        .filter_map(|entry| {
            serde_json::from_value::<CapitalEnvelope>(entry.frame.payload.clone())
                .ok()
                .map(|grant| grant.signature().to_string())
        })
        .collect();
    assert_eq!(signatures, vec!["sig-one", "sig-two"]);
    Ok(())
}

#[test]
fn a_spooled_envelope_survives_a_restart_and_is_delivered_when_the_cell_returns() -> Result<()> {
    // The restart is a *drop*. A spool tested without one proves nothing about
    // the only claim it makes.
    let store = disk();
    let held = {
        let mut dispatch = dispatcher(&dead_peer()?, Arc::clone(&store))?;
        dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
        dispatch.dispatch(envelope(CELL, 2_000, "sig-two")?, t(11))?;
        dispatch.pending()?
    }; // <- the pod dies here.
    assert_eq!(held, 2, "the envelopes were not persisted before sending");

    let inbox = MeshInbox::new("london-1-inbox", 64, 256)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
        inbox.clone(),
    ))))?;
    let mut replacement = dispatcher(&server.url(), Arc::clone(&store))?;
    assert_eq!(
        replacement.spool_stats().recovered,
        2,
        "the replacement did not inherit the previous process's unfinished work"
    );

    let report = replacement.recover(t(60))?;
    assert_eq!(
        report.delivered(),
        2,
        "the backlog was not sent: {report:?}"
    );
    assert_eq!(report.remaining, 0);
    assert_eq!(
        inbox.depth(),
        2,
        "the cell did not receive the grants that outlived the process"
    );

    // In order, because capital instructions to one cell are ordered and a
    // later grant may be a narrower replacement for an earlier one.
    let response = inbox.read(0, Timestamp::MAX, 16);
    let signatures: Vec<String> = response
        .frames
        .iter()
        .filter_map(|entry| {
            serde_json::from_value::<CapitalEnvelope>(entry.frame.payload.clone())
                .ok()
                .map(|grant| grant.signature().to_string())
        })
        .collect();
    assert_eq!(signatures, vec!["sig-one", "sig-two"]);
    Ok(())
}

#[test]
fn a_second_envelope_to_a_down_cell_is_held_without_spending_a_ladder() -> Result<()> {
    // Two independent reasons must both hold this entry back from the wire:
    // an earlier entry is still queued ahead of it (the FIFO ordering
    // `dispatch` now enforces on its own), and — proven below through
    // `recover`, which is the path that actually reaches the breaker for a
    // spooled entry — the circuit to the cell is open. Neither may spend the
    // entry's retry ladder.
    let store = disk();
    let mut dispatch = CapitalDispatcher::open(
        DispatcherConfig::new(CELL, mesh_config("capital:london-1", &dead_peer()?)).with_breaker(
            BreakerPolicy {
                failure_threshold: 1,
                ..BreakerPolicy::default()
            },
            11,
        ),
        Arc::clone(&store),
        clock(),
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )?;

    dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    let after_first = dispatch.publisher().stats().attempts;
    assert_eq!(after_first, 2);
    assert_eq!(dispatch.circuit(), BreakerState::Open);

    let second = dispatch.dispatch(envelope(CELL, 2_000, "sig-two")?, t(11))?;
    assert!(
        matches!(
            second,
            CapitalDispatch::Held {
                reason: HeldReason::Queued,
                ..
            }
        ),
        "the second envelope went to the network, or was held for a reason \
         other than the queue ahead of it: {second:?}"
    );
    assert_eq!(
        dispatch.publisher().stats().attempts,
        after_first,
        "dispatch attempted a network call for an envelope queued behind a held one"
    );
    // Refused before the wire and still persisted: nothing about the queue or
    // the breaker makes a capital instruction disappear.
    assert_eq!(dispatch.pending()?, 2);
    let backlog = dispatch.backlog()?;
    assert_eq!(
        backlog[1].attempts, 0,
        "a call that was never made was counted against the entry's retry budget"
    );

    // `recover` is the path that reaches the breaker for a spooled entry, and
    // the front of the spool is still behind the open circuit: it must be
    // held for that reason specifically, and the ladder still must not spend.
    let report = dispatch.recover(t(12))?;
    assert_eq!(report.outcomes.len(), 1, "{report:?}");
    assert!(
        matches!(
            &report.outcomes[0],
            CapitalDispatch::Held {
                reason: HeldReason::CircuitOpen(_),
                ..
            }
        ),
        "the front of the spool was not refused by the open circuit: {:?}",
        report.outcomes[0]
    );
    assert_eq!(
        dispatch.publisher().stats().attempts,
        after_first,
        "the open circuit was reached and the transport tried anyway"
    );
    Ok(())
}

#[test]
fn an_envelope_the_cell_refuses_is_released_so_it_cannot_block_the_ones_behind_it() -> Result<()> {
    // The one escape from head-of-line blocking, and the reason it is safe: the
    // peer *answered*. The frame and the reason are in the dead-letter sink,
    // where an operator reads them, so releasing the spool entry loses no
    // record — and keeping it would mean one envelope the cell will never
    // accept stops every later grant to that cell, permanently.
    let server = MeshServer::spawn(Behaviour::Always(422))?;
    let store = disk();
    let mut dispatch = dispatcher(&server.url(), Arc::clone(&store))?;

    let outcome = dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    assert_eq!(outcome.code(), "rejected", "{outcome:?}");
    assert_eq!(
        dispatch.pending()?,
        0,
        "a refused envelope stayed at the head of the spool"
    );
    assert_eq!(
        dispatch.publisher().dead_letters().len(),
        1,
        "the refusal was released without being recorded anywhere"
    );

    // The next one goes out normally, which is what "does not block" means.
    let second = dispatch.dispatch(envelope(CELL, 2_000, "sig-two")?, t(11))?;
    assert_eq!(second.code(), "rejected");
    assert!(server.served() >= 2);
    Ok(())
}

#[test]
fn an_envelope_for_another_cell_is_refused_before_anything_is_written() -> Result<()> {
    let store = disk();
    let mut dispatch = dispatcher(&dead_peer()?, Arc::clone(&store))?;
    let error = dispatch
        .dispatch(envelope("tokyo-2", 1_000, "sig-one")?, t(10))
        .expect_err("a dispatcher for one cell sent another cell's capital");
    assert!(error.message().contains("tokyo-2"), "{}", error.message());
    assert_eq!(
        dispatch.pending()?,
        0,
        "a refused envelope was persisted, so a restart would try to deliver it"
    );
    Ok(())
}

// --- down: the keyed lane, released on the cell's acknowledgement ---------

#[test]
fn a_capital_grant_leaves_the_spool_only_after_the_lane_acknowledged_it() -> Result<()> {
    // On the keyed lane the inbox a grant is published into is the centre's
    // own, in the same process as the spool. Committing when that inbox took
    // the grant — what the dispatcher does by default — forgot it at the
    // moment it reached a buffer that dies with the instance, before the cell
    // had seen it; an instance lost in between lost a capital instruction with
    // no copy anywhere. Here it stays spooled through being *shown* and leaves
    // only on the poll that acknowledges it.
    let lane = lane_inbox(t(0))?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
        lane.clone(),
    ))))?;
    let mut dispatch = lane_dispatcher(&server.url(), disk(), &lane)?;

    let outcome = dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))?;
    let position = match outcome {
        CapitalDispatch::Held {
            reason: HeldReason::AwaitingAcknowledgement { position },
            ..
        } => position,
        other => panic!("a grant handed to the lane was not left awaiting the cell: {other:?}"),
    };
    // Premise: it reached the lane, so whatever happens to the spool below is
    // about release and not about a send that failed.
    assert_eq!(grant_signatures(&lane), vec!["sig-one"]);
    assert_eq!(
        dispatch.pending()?,
        1,
        "the grant left the spool when the centre's own inbox took it, so an instance lost \
         before the cell polled would lose it with no copy anywhere"
    );
    assert_eq!(dispatch.spool_stats().committed, 0);
    assert_eq!(
        dispatch.unsent()?,
        0,
        "a grant the lane holds was counted as not yet sent, which would hold every later \
         grant back behind it"
    );

    // The cell is shown the grant; its acknowledgement rides its next poll.
    let mut cell =
        RemoteSubscriber::new(mesh_config("downlink:london-1", &server.url()), sleeper())?;
    assert_eq!(
        cell.poll(t(20))?.len(),
        1,
        "the cell was not shown the grant"
    );
    let shown = dispatch.recover(t(21))?;
    assert_eq!(
        shown.delivered(),
        0,
        "the grant was released when the cell was shown it rather than when it acknowledged \
         it: {shown:?}"
    );
    assert_eq!(dispatch.pending()?, 1);
    assert_eq!(
        dispatch.publisher().stats().attempts,
        1,
        "a grant awaiting the cell was sent again into the inbox that already holds it"
    );

    // The next poll acknowledges it, and the pass after that forgets it.
    cell.poll(t(30))?;
    assert!(
        lane.acknowledged_through() >= position,
        "premise: the cell's second poll acknowledged the grant's position"
    );
    let acknowledged = dispatch.recover(t(31))?;
    assert_eq!(acknowledged.delivered(), 1, "{acknowledged:?}");
    assert_eq!(dispatch.pending()?, 0);
    assert_eq!(dispatch.spool_stats().committed, 1);
    Ok(())
}

#[test]
fn an_unreleased_grant_is_republished_to_the_next_incarnation_of_the_lane() -> Result<()> {
    // The instance dies after the grant reached its inbox and before the
    // cell polled, and the spool survives on a durable target. The handover
    // recorded beside the spool entry names the incarnation it reached, so the
    // next instance's dispatcher sees an entry handed to an inbox that is gone
    // and sends it again. Read by position alone the record would be worse
    // than useless: every position the new inbox assigns lies above the old
    // one's, so its first acknowledgement would release a grant it never held.
    let store = disk();
    let first = lane_inbox(t(0))?;
    let lost_at = {
        let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
            first.clone(),
        ))))?;
        let mut dispatch = lane_dispatcher(&server.url(), Arc::clone(&store), &first)?;
        match dispatch.dispatch(envelope(CELL, 1_000, "sig-one")?, t(10))? {
            CapitalDispatch::Held {
                reason: HeldReason::AwaitingAcknowledgement { position },
                ..
            } => position,
            other => panic!("premise: the grant did not reach the first inbox: {other:?}"),
        }
    }; // <- the instance dies here, its inbox with it, unpolled.

    let second = lane_inbox(t(3_600))?;
    assert!(
        second.floor() > lost_at,
        "premise: the new incarnation numbers above everything the old one assigned"
    );
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(MeshEndpoint::new(
        second.clone(),
    ))))?;
    let mut dispatch = lane_dispatcher(&server.url(), Arc::clone(&store), &second)?;
    assert_eq!(
        dispatch.pending()?,
        1,
        "the spool did not survive the restart"
    );
    assert_eq!(
        dispatch.unsent()?,
        1,
        "the grant was counted as handed over to an inbox that no longer exists"
    );

    let report = dispatch.recover(t(3_610))?;
    assert_eq!(
        report.delivered(),
        0,
        "the grant was released without the new inbox ever holding it: {report:?}"
    );
    assert!(
        matches!(
            report.outcomes.as_slice(),
            [CapitalDispatch::Held {
                reason: HeldReason::AwaitingAcknowledgement { .. },
                ..
            }]
        ),
        "the grant was not handed to the new incarnation: {report:?}"
    );
    assert_eq!(
        grant_signatures(&second),
        vec!["sig-one"],
        "the new incarnation never received the grant the old one died holding"
    );

    // The cell polls the new inbox carrying its cursor from the old one, which
    // the floor puts below everything here, and its next poll acknowledges.
    let shown = second.read(lost_at, Timestamp::MAX, 16);
    assert_eq!(
        shown.frames.len(),
        1,
        "the cell's old cursor discarded the grant"
    );
    second.read(shown.frames[0].position, Timestamp::MAX, 16);
    let acknowledged = dispatch.recover(t(3_620))?;
    assert_eq!(acknowledged.delivered(), 1, "{acknowledged:?}");
    assert_eq!(dispatch.pending()?, 0);
    Ok(())
}

// --- up: cell deltas --------------------------------------------------------

#[test]
fn a_delta_published_by_a_cell_reaches_the_sink_the_centre_supplied() -> Result<()> {
    let mut receiver = CellDeltaReceiver::with_defaults("central", 64)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(receiver.endpoint().clone())))?;
    let mut cell = cell_publisher(&server.url())?;

    cell.publish_frame(delta_frame(1, "EVT-D1", t(10))?, t(10))?;
    cell.publish_frame(delta_frame(2, "EVT-D2", t(11))?, t(11))?;

    let mut sink = CountingSink::default();
    let report = receiver.drain(t(60), 16, &mut sink)?;
    assert!(report.is_clean(), "{report:?}");
    assert_eq!(report.absorbed, 2);
    assert_eq!(
        sink.absorbed,
        vec![
            "position.updated:london-1:1".to_string(),
            "position.updated:london-1:2".to_string()
        ],
        "the deltas did not arrive, or arrived out of the order one publisher sent them"
    );
    assert_eq!(receiver.cursor(), 2);
    Ok(())
}

#[test]
fn the_same_delta_delivered_twice_is_absorbed_once() -> Result<()> {
    // The inbox's own duplicate detection is bounded, so this builds one with a
    // window of a single key and sends an unrelated frame in between: the
    // second copy of the delta is then accepted by the inbox exactly as it
    // would be after a busy hour, and the receiver's own memory is the only
    // thing standing between it and a double count.
    let mut receiver = CellDeltaReceiver::new("central", 64, 1, 256)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(receiver.endpoint().clone())))?;
    let mut cell = cell_publisher(&server.url())?;

    cell.publish_frame(delta_frame(1, "EVT-D1", t(10))?, t(10))?;
    cell.publish_frame(heartbeat_frame(1, t(11))?, t(11))?;
    cell.publish_frame(delta_frame(1, "EVT-D1-REDELIVERED", t(12))?, t(12))?;
    assert_eq!(
        receiver.inbox().depth(),
        3,
        "the inbox absorbed the redelivery itself, so this test would prove nothing"
    );

    let mut sink = CountingSink::default();
    let report = receiver.drain(t(60), 16, &mut sink)?;
    assert_eq!(
        report.absorbed, 1,
        "one delta delivered twice produced {} effects",
        report.absorbed
    );
    assert_eq!(
        report.duplicates.len(),
        1,
        "the redelivery was not recognised"
    );
    assert_eq!(
        report.ignored, 1,
        "the frame that was not a delta was absorbed"
    );
    assert_eq!(sink.absorbed.len(), 1);
    assert_eq!(receiver.stats().duplicates, 1);
    Ok(())
}

#[test]
fn a_delta_the_sink_could_not_absorb_stops_the_drain_instead_of_being_skipped() -> Result<()> {
    // Head-of-line blocking, on purpose. A delta the centre could not absorb is
    // a hole in its view of a cell; moving the cursor past it would leave that
    // hole invisible, and aggregate exposure is the one number that has to be
    // right during an incident.
    let mut receiver = CellDeltaReceiver::with_defaults("central", 64)?;
    let server = MeshServer::spawn(Behaviour::Endpoint(Box::new(receiver.endpoint().clone())))?;
    let mut cell = cell_publisher(&server.url())?;

    cell.publish_frame(delta_frame(1, "EVT-D1", t(10))?, t(10))?;
    cell.publish_frame(delta_frame(2, "EVT-D2", t(11))?, t(11))?;
    cell.publish_frame(delta_frame(3, "EVT-D3", t(12))?, t(12))?;

    let mut sink = CountingSink {
        refuse: Some("position.updated:london-1:2".to_string()),
        ..CountingSink::default()
    };
    let report = receiver.drain(t(60), 16, &mut sink)?;
    assert_eq!(report.absorbed, 1);
    let halt = report
        .halted
        .expect("a refused delta did not stop the drain");
    assert_eq!(halt.key, "position.updated:london-1:2");
    assert_eq!(
        receiver.cursor(),
        1,
        "the cursor moved past a delta nobody absorbed"
    );

    // Once the sink can take it, the drain resumes at the frame it stopped on
    // rather than after it.
    sink.refuse = None;
    let resumed = receiver.drain(t(60), 16, &mut sink)?;
    assert!(resumed.is_clean(), "{resumed:?}");
    assert_eq!(resumed.absorbed, 2);
    assert_eq!(
        sink.absorbed,
        vec![
            "position.updated:london-1:1".to_string(),
            "position.updated:london-1:2".to_string(),
            "position.updated:london-1:3".to_string()
        ]
    );
    Ok(())
}

#[test]
fn a_delta_naming_another_cell_is_refused_on_its_lane_and_never_reaches_the_sink() -> Result<()> {
    // On the keyed lane the hop is authenticated by one cell's token, and the
    // delta inbox behind every lane is one inbox, filed by what each delta
    // says about itself. A delta naming another cell would therefore be one
    // cell writing another's standing — its halt flag, its utilisation — with
    // a credential that was only ever good for its own.
    let mut receiver = CellDeltaReceiver::with_defaults("central", 64)?;
    let server = MeshServer::spawn(Behaviour::Lane {
        cell: CELL.to_string(),
        endpoint: Box::new(receiver.endpoint().clone()),
    })?;
    let mut lane = cell_publisher(&server.url())?;

    // Premise: the lane takes its own cell's delta, so the refusal below is
    // about the name and not about a lane that refuses everything.
    lane.publish_frame(lane_delta_frame(CELL, 1, t(10))?, t(10))?;

    let foreign = lane.publish_frame(lane_delta_frame("tokyo-2", 1, t(11))?, t(11));
    assert!(
        foreign.is_err(),
        "london-1's lane accepted a delta naming tokyo-2: {foreign:?}"
    );
    let refusal = delta_belongs_to(CELL, &lane_delta_frame("tokyo-2", 1, t(11))?)
        .expect_err("a delta naming another cell belonged to this lane");
    assert!(
        refusal.message().contains("naming cell tokyo-2"),
        "{}",
        refusal.message()
    );

    let mut sink = CountingSink::default();
    let report = receiver.drain(t(60), 16, &mut sink)?;
    assert!(report.is_clean(), "{report:?}");
    assert_eq!(
        sink.absorbed,
        vec!["position.updated:london-1:1".to_string()],
        "a delta naming another cell reached the sink through london-1's lane"
    );
    assert_eq!(
        receiver.inbox().stats().accepted,
        1,
        "the foreign delta reached the inbox every cell shares"
    );
    Ok(())
}

#[test]
fn a_frame_that_is_not_a_cell_delta_is_refused_on_a_lane() -> Result<()> {
    // The receiver would only count such a frame and drop it, so refusing it
    // costs nothing that is read; letting it through would let one lane fill
    // the inbox every cell's deltas share with frames nobody reads.
    let receiver = CellDeltaReceiver::with_defaults("central", 64)?;
    let server = MeshServer::spawn(Behaviour::Lane {
        cell: CELL.to_string(),
        endpoint: Box::new(receiver.endpoint().clone()),
    })?;
    let mut lane = cell_publisher(&server.url())?;

    // Premise: the lane is open to its own cell's delta.
    lane.publish_frame(lane_delta_frame(CELL, 1, t(10))?, t(10))?;
    let stray = lane.publish_frame(heartbeat_frame(1, t(11))?, t(11));
    assert!(
        stray.is_err(),
        "a lane accepted a frame that is not a cell delta: {stray:?}"
    );
    assert_eq!(
        receiver.inbox().stats().accepted,
        1,
        "a frame that is not a delta reached the inbox every cell shares"
    );
    Ok(())
}
