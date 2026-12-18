//! A capital grant survives the centre instance that held it, end to end.
//!
//! Decision 33.343 serves each cell's lane inbox from `qip-api`'s one Cloud
//! Run port, and a Cloud Run instance's memory goes when the instance goes. A
//! dispatcher that commits its spool entry the moment the inbox accepts a
//! grant has, at that moment, nothing left but a copy in an inbox that may not
//! outlive the next scale-in — and the cell, which had not yet polled, never
//! learns the grant existed. `qip_mesh::spine::Release::OnAcknowledgement`
//! keeps the entry until the cell's own acknowledgement rides back, and
//! republishes it to whichever instance holds the lane next.
//!
//! `qip-mesh`'s own suite proves those mechanics against the inbox. What it
//! cannot see, because a service may not depend on the edge, is the other
//! half: that the republished copy reaches a real cell through a real
//! `CapitalDownlink`, and that a grant the cell had already applied before the
//! instance died renews its capital once rather than twice when it arrives
//! again. That claim spans both crates, so it lives here.
//!
//! The lane is served on a loopback port whose endpoint can be replaced while
//! the address stays put: a restart is a new inbox behind the same URL, which
//! is what the cell's subscriber sees when Cloud Run replaces an instance. The
//! walk's `live` server holds one endpoint for its whole life and so cannot
//! model that.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, ManualClock, ObjectId, dec};
use qip_edge::cell::{Cell, CellConfig};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::mesh::{CapitalDownlink, DownlinkConfig};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_mesh::spine::{CapitalDispatch, CapitalDispatcher, DispatcherConfig, HeldReason};
use qip_storage::kv::{KeyValueStore, MemoryKeyValueStore};
use qip_transport::{
    ClientLimits, EndpointResponse, MemoryDeadLetters, MeshConfig, MeshEndpoint, MeshInbox, Method,
    RecordingSleeper, RetryPolicy, Sleeper,
};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const KEY: &[u8] = b"a-spine-release-envelope-key-for-tests";
const CELL: &str = "london-1";
const REGION: &str = "eu-west";
const STRATEGY: &str = "mean-reversion-1";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

// --- a lane whose instance can be replaced behind one address ---------------

/// One loopback port answering for whichever instance holds the lane now.
struct Lane {
    address: String,
    endpoint: Arc<Mutex<MeshEndpoint>>,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Lane {
    fn serve(inbox: &MeshInbox) -> Result<Self> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|error| Error::io(error.to_string()))?;
        let address = listener
            .local_addr()
            .map_err(|error| Error::io(error.to_string()))?
            .to_string();
        listener
            .set_nonblocking(true)
            .map_err(|error| Error::io(error.to_string()))?;
        let endpoint = Arc::new(Mutex::new(MeshEndpoint::new(inbox.clone())));
        let stop = Arc::new(AtomicBool::new(false));
        let thread_endpoint = Arc::clone(&endpoint);
        let thread_stop = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        serve_one(stream, &thread_endpoint);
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
            endpoint,
            stop,
            handle: Some(handle),
        })
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The instance holding the lane is gone and a new one answers at the
    /// same address with an inbox of its own. Nothing the old inbox held
    /// carries across.
    fn restart(&self, inbox: &MeshInbox) {
        *self.endpoint.lock().unwrap_or_else(PoisonError::into_inner) =
            MeshEndpoint::new(inbox.clone());
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_one(mut stream: TcpStream, endpoint: &Mutex<MeshEndpoint>) {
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
    let response = endpoint
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .handle(method, &target, &body);
    let mut out = format!(
        "HTTP/1.1 {} OK\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        response.status,
        EndpointResponse::CONTENT_TYPE,
        response.body.len()
    )
    .into_bytes();
    out.extend_from_slice(&response.body);
    let _ = stream.write_all(&out);
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Both);
}

// --- fixtures ---------------------------------------------------------------

fn mesh_config(name: &str, peer: &str) -> MeshConfig {
    MeshConfig::new(name, peer)
        .with_retry(RetryPolicy {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(1),
            max_backoff: Duration::from_millis(4),
            multiplier: 2,
            jitter_basis_points: 0,
        })
        .with_limits(ClientLimits {
            read_timeout: std::time::Duration::from_millis(500),
            connect_timeout: std::time::Duration::from_millis(500),
            ..ClientLimits::default()
        })
}

fn sleeper() -> Arc<dyn Sleeper> {
    Arc::new(RecordingSleeper::new())
}

/// The lane inbox one incarnation of the centre opens at `opened`.
fn lane_inbox(opened: Timestamp) -> Result<MeshInbox> {
    MeshInbox::with_floor("capital:london-1", 64, 256, opened.as_nanos())
}

/// The centre's dispatcher for this cell, releasing a grant only once the
/// cell acknowledged it on `lane`.
fn dispatcher(
    peer: &str,
    store: Arc<dyn KeyValueStore>,
    lane: &MeshInbox,
    clock: &Arc<ManualClock>,
) -> Result<CapitalDispatcher> {
    CapitalDispatcher::open(
        DispatcherConfig::new(CELL, mesh_config("capital:london-1", peer))
            .release_on_acknowledgement(lane.clone()),
        store,
        Arc::clone(clock) as Arc<dyn Clock>,
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )
}

/// A grant signed the way the central allocator signs one.
fn grant(gross: &str, expires: i64) -> Result<CapitalEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(STRATEGY),
            CELL,
            qip_core::Decimal::parse(gross)
                .ok_or_else(|| Error::invalid(format!("{gross} is not a decimal")))?,
            dec!("400"),
            dec!("50000"),
            vec![VenueId::new("XLON")],
            t(0),
            t(expires),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    build(&sign_payload(KEY, &unsigned.signing_payload()))
}

/// A cell running one strategy that never fires, under a first grant.
fn deployed_cell() -> Result<Cell> {
    use qip_contracts::signal::SignalKind;
    use qip_strategy::catalogue::FeatureCatalogue;
    use qip_strategy::compile::StrategyCompiler;
    use qip_strategy::ir::{Expr, Rule, StrategySpec};

    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(
        StrategyId::new(STRATEGY),
        ObjectId::from_string("obj-ACME".to_string()),
        Duration::from_secs(30),
    )
    .with_rule(Rule::new(
        "never",
        SignalKind::Enter,
        Expr::Flag(false),
        Expr::Exact(dec!("1")),
        Expr::Statistic(0.5),
        100,
    ));
    let compiled = compiler.compile(&spec)?;
    let program = compiler.into_program();
    let config = CellConfig::new(CELL, REGION).with_venue(VenueId::new("XLON"));
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    let first = VerifiedEnvelope::verify(grant("500", 3_600)?, KEY, CELL, t(5))?;
    cell.deploy(compiled, program, first)?;
    Ok(cell)
}

fn renewals(cell: &Cell) -> usize {
    cell.journal()
        .tally()
        .get("capital_renewed")
        .copied()
        .unwrap_or(0)
}

fn awaiting(outcome: &CapitalDispatch) -> bool {
    matches!(
        outcome,
        CapitalDispatch::Held {
            reason: HeldReason::AwaitingAcknowledgement { .. },
            ..
        }
    )
}

// --- the test ---------------------------------------------------------------

#[test]
fn an_unreleased_grant_is_republished_to_a_new_inbox_and_renews_capital_once() -> Result<()> {
    // Two grants are in flight when the instance holding the lane dies. The
    // cell polled once in between, so it applied the first; its
    // acknowledgement of that poll would have ridden the next one, which
    // never reached the dying instance. The second it never saw. With
    // commit-on-publish both would have left the spool when the old inbox
    // took them, and the second would be gone with that inbox.
    let clock = Arc::new(ManualClock::new(t(10)));
    let store: Arc<dyn KeyValueStore> = Arc::new(MemoryKeyValueStore::new());
    let mut cell = deployed_cell()?;

    let first_inbox = lane_inbox(t(0))?;
    let lane = Lane::serve(&first_inbox)?;
    let mut downlink = CapitalDownlink::connect(
        DownlinkConfig::new(CELL, mesh_config("downlink:london-1", &lane.url())),
        KEY,
        Arc::clone(&clock) as Arc<dyn Clock>,
        sleeper(),
    )?;

    let applied = grant("2000", 7_200)?;
    let unseen = grant("3000", 7_200)?;
    {
        let mut centre = dispatcher(&lane.url(), Arc::clone(&store), &first_inbox, &clock)?;
        let sent = centre.dispatch(applied, t(20))?;
        assert!(
            awaiting(&sent),
            "premise: the first grant was not left awaiting the cell: {sent:?}"
        );

        let polled = downlink.poll(t(30))?;
        assert_eq!(
            polled.verified.len(),
            1,
            "premise: the cell did not verify the first grant: {polled:?}"
        );
        for envelope in polled.verified {
            cell.renew_capital(envelope, t(30))?;
        }
        assert_eq!(renewals(&cell), 1, "premise: the first grant renewed once");

        let sent = centre.dispatch(unseen, t(40))?;
        assert!(
            awaiting(&sent),
            "premise: the second grant was not left awaiting the cell: {sent:?}"
        );
        assert_eq!(
            centre.pending()?,
            2,
            "premise: both grants are still spooled"
        );
    } // <- the instance dies here, its inbox and its dispatcher with it.

    // The next instance opens later, so its inbox numbers above everything
    // the old one assigned and the cell's old cursor lies below its floor.
    let second_inbox = lane_inbox(t(3_000))?;
    lane.restart(&second_inbox);
    let mut centre = dispatcher(&lane.url(), Arc::clone(&store), &second_inbox, &clock)?;
    assert_eq!(
        centre.pending()?,
        2,
        "the spool did not survive the instance"
    );
    let recovered = centre.recover(t(3_010))?;

    // The cell polls the same address with the same subscriber. What it
    // renews is the claim; how the dispatcher accounted for it is checked
    // after, so a dispatcher that skipped the republish fails here, on the
    // grant the cell never got.
    let polled = downlink.poll(t(3_020))?;
    let duplicates = polled.duplicates.len();
    for envelope in polled.verified {
        cell.renew_capital(envelope, t(3_020))?;
    }
    assert_eq!(
        renewals(&cell),
        2,
        "the grant the dying instance held never reached the cell, or the one it had already \
         applied renewed its capital a second time"
    );
    assert_eq!(
        duplicates, 1,
        "the republished copy of the grant the cell had already applied was not recognised"
    );
    assert_eq!(
        recovered.delivered(),
        0,
        "a grant was released though no inbox that still exists ever held it: {recovered:?}"
    );

    // Its next poll acknowledges both, and only then do they leave the spool.
    let again = downlink.poll(t(3_030))?;
    assert!(again.is_empty(), "{again:?}");
    let released = centre.recover(t(3_040))?;
    assert_eq!(released.delivered(), 2, "{released:?}");
    assert_eq!(
        centre.pending()?,
        0,
        "an acknowledged grant is still spooled, so the next instance would send it again"
    );
    Ok(())
}
