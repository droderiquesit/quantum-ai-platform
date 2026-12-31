//! The mesh backbone, proven at the API's own seam over real sockets.
//!
//! Everything a deployed cell does here is done by the *cell's* types from
//! `qip-edge` — the uplink that publishes a genuine `CellStateDelta`, the
//! downlink that polls and verifies a grant — against listeners the API
//! bound. That is the point of the suite: `qip_mesh::delta` mirrors the wire
//! shape rather than sharing a declaration with the edge crate, and only a
//! frame the edge crate itself produced can prove the mirror right.
//!
//! The properties under test are the ones the diagram-gap audit said could
//! never fire in a deployment:
//!
//! * a delta a cell publishes is drained and ingested by a serving binary,
//!   and delivered twice it is ingested **once**;
//! * a reconciliation break crossing the wire trips the platform's kill
//!   switch, scoped to the reporting cell;
//! * a capital envelope the centre dispatches survives the durable spool,
//!   reaches a real downlink, and verifies under the operator key the trust
//!   module installed.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test
// the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]

use qip_api::auth::{Authenticator, Credential, RateLimiter, Role};
use qip_api::cells::CellRegistry;
use qip_api::http::{Method, Request, Response};
use qip_api::mesh::{CellAddress, MeshBackbone, MeshSettings, PendingGrant};
use qip_api::routes::Api;
use qip_api::{Handler, harden_central};
use qip_contracts::capital::{CapitalEnvelope, Utilisation};
use qip_contracts::intent::Contributor;
use qip_contracts::message::BookSide;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_contracts::wire::{FillRecord, FillShare};
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Context, Decimal, ManualClock, ObjectId};
use qip_edge::envelope::sign_payload;
use qip_edge::mesh::{
    CapitalDownlink, CellStateDelta, CellUplink, DeltaOrder, DownlinkConfig, StrategyUtilisation,
    UplinkConfig,
};
use qip_kernel::{Platform, PlatformConfig};
use qip_risk::AggregateFigures;
use qip_storage::ChainArchive;
use qip_storage::kv::MemoryKeyValueStore;
use qip_transport::retry::{Sleeper, ThreadSleeper};
use qip_transport::{ClientLimits, MemoryDeadLetters, MeshConfig, RetryPolicy};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration as StdDuration;

/// R12-MODEL-4021: a promotion that names a distilled student to the cells
/// is refused unless its clearance names that student, and a clearance names
/// one only after the adversarial suite ran on the student's own outputs.
/// These tests are about what follows such a promotion, so they run the
/// promotion tests with the student on a window the teacher scores, through
/// the provider the platform serves by, and assert the student held.
fn clear_student(
    registry: &mut qip_ai::registry::ModelRegistry,
    artifact: &qip_ai::serving::ModelArtifact,
    student: &qip_strategy::model::DistilledModel,
    now: qip_core::Timestamp,
) -> qip_core::error::Result<()> {
    use qip_ai::serving::ModelProvider as _;
    let features = registry
        .get(&artifact.reference)
        .ok_or_else(|| qip_core::error::Error::not_found("the card to clear"))?
        .features
        .clone();
    let served = qip_training::serve::InTreeProvider.serve(artifact)?;
    let (mut rows, mut targets, mut times) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..64_usize {
        let row: Vec<f64> = (0..features.len())
            .map(|j| ((i * (j + 3)) as f64 * 0.37).sin())
            .collect();
        targets.push(served.score(&row)?);
        rows.push(row);
        times.push(now.saturating_add(qip_core::Duration::from_mins(i as i64)));
    }
    let recorded = qip_training::dataset::TrainingDataset::new(
        "student-window",
        features,
        rows,
        targets,
        times,
    )?;
    let tests = qip_kernel::central::models::run_promotion_tests_with_student(
        &qip_training::serve::InTreeProvider,
        registry,
        artifact,
        &recorded,
        Some(student),
        now,
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the teacher passed its promotion tests on the student's window"
    );
    assert!(
        tests
            .results
            .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
            .is_some_and(|test| test.passed),
        "premise: the student held under attack: {:?}",
        tests
            .results
            .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
    );
    Ok(())
}

const CELL: &str = "london-1";
const REGION: &str = "eu-west";
const STRATEGY: &str = "mean-reversion-1";
/// Exactly the plane's 32-byte floor, so `harden_central` installs it.
const ENVELOPE_KEY: &str = "a-real-key-from-the-secret-store";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// ADR 0392: run the four promotion tests on `teacher`'s artifact over a
/// recorded window of the two features every fixture here is fitted on —
/// sixty later rows of the same process — and assert the premise that it
/// passed them, so a refusal further on is about the promotion.
fn tested(
    registry: &mut qip_ai::registry::ModelRegistry,
    teacher: &qip_training::local::TrainedTeacher,
) -> qip_core::error::Result<()> {
    use qip_training::serve::InTreeProvider;
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    let mut times = Vec::new();
    for i in 200..260usize {
        let a = (i as f64 * 0.37).sin();
        let b = (i as f64 * 0.11).cos();
        let residual = ((i * 7919) % 13) as f64 / 13.0 * 0.02 - 0.01;
        rows.push(vec![a, b]);
        targets.push(0.5 * a - 0.25 * b + 0.1 + residual);
        times.push(start().saturating_add(qip_core::Duration::from_mins(i as i64)));
    }
    let recorded = qip_training::dataset::TrainingDataset::new(
        format!("{}-recorded", teacher.name()),
        teacher.feature_names().to_vec(),
        rows,
        targets,
        times,
    )?;
    let artifact = InTreeProvider::pack(teacher)?;
    let tests = qip_kernel::central::models::run_promotion_tests(
        &InTreeProvider,
        registry,
        &artifact,
        &recorded,
        start(),
    )?;
    assert_eq!(
        tests.gap(&artifact.digest),
        None,
        "premise: the fit passed its four promotion tests"
    );
    Ok(())
}

fn at(offset: Duration) -> Timestamp {
    start().saturating_add(offset)
}

fn sleeper() -> Arc<dyn Sleeper> {
    Arc::new(ThreadSleeper)
}

/// Tight ladders and timeouts: every peer here is a loopback in this
/// process, so a retry that waits seconds would only slow the suite down
/// without proving anything a millisecond ladder does not.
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
            connect_timeout: StdDuration::from_millis(500),
            read_timeout: StdDuration::from_secs(1),
            write_timeout: StdDuration::from_millis(500),
            ..ClientLimits::default()
        })
}

struct Rig {
    api: Api,
    platform: Arc<Mutex<Platform>>,
    mesh: Arc<Mutex<MeshBackbone>>,
    /// Where the cell's `QIP_MESH_PEER` would point, read from the bound
    /// socket rather than assumed.
    cell_peer: String,
}

/// Assemble a serving API with the mesh backbone on ephemeral loopback
/// ports, the way `main` does it from the environment.
fn rig(inbox_capacity: usize) -> Result<Rig> {
    rig_with(inbox_capacity, PlatformConfig::default())
}

/// The same rig under a configuration the test states — the arbitrage policy
/// `main` would have read from `QIP_ARBITRAGE_POLICY_PATH` — set before the
/// trust root is installed, as `main` orders it, so the plane
/// `harden_central` rebuilds carries the policy too.
fn rig_with(inbox_capacity: usize, config: PlatformConfig) -> Result<Rig> {
    rig_full(inbox_capacity, config, None, None)
}

/// The same rig with the chain archive `main` wires through
/// `Api::with_archive`, so a test can read what `POST /cycle` handed to the
/// store and not only what the platform still holds in memory.
fn rig_full(
    inbox_capacity: usize,
    config: PlatformConfig,
    archive: Option<Arc<ChainArchive>>,
    regions: Option<RegionMembership>,
) -> Result<Rig> {
    rig_over(
        inbox_capacity,
        config,
        archive,
        regions,
        qip_financial::universe::Universe::new(),
    )
}

/// The same rig over a universe the test states, so a cycle has instruments
/// to measure, reason about and size.
fn rig_over(
    inbox_capacity: usize,
    config: PlatformConfig,
    archive: Option<Arc<ChainArchive>>,
    regions: Option<RegionMembership>,
    universe: qip_financial::universe::Universe,
) -> Result<Rig> {
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        qip_observability::Telemetry::silent(),
        universe,
        qip_risk::limits::LimitSet::conservative_default(),
    )?;
    // The trust root first, exactly as `main` orders it: the key installed
    // here is the key the downlink in these tests verifies against.
    harden_central(
        &mut platform,
        Some(ENVELOPE_KEY),
        qip_core::deployment::Deployment::Local,
    )?;

    let settings = MeshSettings {
        cells: vec![CellAddress {
            cell: CELL.to_string(),
            address: "127.0.0.1:0".to_string(),
        }],
        inbox_capacity,
        spool_capacity: 64,
        regions,
    };
    let mesh = MeshBackbone::open(
        &settings,
        Arc::new(MemoryKeyValueStore::new()),
        clock.clone() as Arc<dyn Clock>,
        // The same trust root the plane was hardened with above — one key,
        // one rotation, and the downlinks in these tests verify policy and
        // capital against the same secret, exactly as a deployment does.
        Some(ENVELOPE_KEY.as_bytes().to_vec()),
    )?;
    let cell_peer = mesh
        .cell_address(CELL)
        .ok_or_else(|| Error::not_found("the bound cell address"))?
        .to_string();
    let mesh = Arc::new(Mutex::new(mesh));

    let platform = Arc::new(Mutex::new(platform));
    let authenticator = Arc::new(Authenticator::new(vec![Credential::from_token(
        "operator@example.com",
        Role::Operator,
        "operator-token".to_string(),
        start(),
        start().saturating_add(Duration::from_days(30)),
    )]));
    let api = Api::new(
        platform.clone(),
        authenticator,
        Arc::new(RateLimiter::new(Duration::from_secs(60), 1_000)),
        clock.clone(),
    )
    .with_cells(Arc::new(CellRegistry::default()))
    .with_mesh(mesh.clone());
    let api = match archive {
        Some(archive) => api.with_archive(archive),
        None => api,
    };

    Ok(Rig {
        api,
        platform,
        mesh,
        cell_peer,
    })
}

fn request(method: Method, path: &str) -> Request {
    let mut headers = BTreeMap::new();
    headers.insert(
        "authorization".to_string(),
        "Bearer operator-token".to_string(),
    );
    Request {
        method,
        path: path.to_string(),
        query: BTreeMap::new(),
        headers,
        body: Vec::new(),
        peer: "127.0.0.1:1".to_string(),
    }
}

fn body_json(response: &Response) -> Result<serde_json::Value> {
    serde_json::from_slice(&response.body).map_err(|error| {
        Error::schema(format!(
            "the response body is not JSON: {error}: {}",
            String::from_utf8_lossy(&response.body)
        ))
    })
}

fn run_cycle(rig: &Rig) -> Result<serde_json::Value> {
    let response = rig.api.handle(&request(Method::Post, "/api/v1/cycle"));
    assert_eq!(response.status, 202, "the cycle request was refused");
    body_json(&response)
}

fn mesh_status(rig: &Rig) -> Result<serde_json::Value> {
    let response = rig.api.handle(&request(Method::Get, "/api/v1/mesh"));
    assert_eq!(response.status, 200);
    body_json(&response)
}

fn uplink(rig: &Rig, name: &str) -> Result<CellUplink> {
    CellUplink::connect(
        UplinkConfig::new(
            CELL,
            REGION,
            mesh_config(name, &format!("http://{}", rig.cell_peer)),
        ),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
        Box::new(MemoryDeadLetters::new(16)),
    )
}

fn delta(utilisation_orders_sent: u64) -> CellStateDelta {
    CellStateDelta {
        // Stamped by the uplink, which refuses a delta naming another cell.
        cell: String::new(),
        region: String::new(),
        sequence: 0,
        at: start(),
        halted: false,
        utilisation: vec![StrategyUtilisation {
            strategy: StrategyId::new(STRATEGY),
            utilisation: Utilisation {
                gross_committed: Decimal::from_int(250_000),
                realised_loss: Decimal::from_int(0),
                orders_sent: utilisation_orders_sent,
            },
            envelope_expires_at: at(Duration::from_hours(8)),
        }],
        // A real netted order, not an empty vector. This suite exists because
        // "only a frame the edge crate itself produced can prove the mirror
        // right", and a delta carrying no order proves nothing about
        // `DeltaOrder` — the half of the mirror most likely to drift, since it
        // is the half that gained a field.
        orders: vec![DeltaOrder {
            order_id: "london-1-1".to_string(),
            strategy: StrategyId::new(STRATEGY),
            object_id: ObjectId::from_string("ACME"),
            venue: VenueId::new("XLON"),
            // Net +60 is a buy, and a buy takes the ask: the side and the
            // contributor signs agree the way the cell now writes them.
            side: BookSide::Ask,
            quantity: Decimal::from_int(60),
            price: Decimal::from_int(100),
            simulated: true,
            contributors: vec![
                Contributor {
                    strategy: StrategyId::new(STRATEGY),
                    signed_size: Decimal::from_int(100),
                    inputs: vec![("book_pressure{levels=5}".to_string(), 11)],
                },
                Contributor {
                    strategy: StrategyId::new("momentum-2"),
                    signed_size: Decimal::from_int(-40),
                    inputs: vec![("momentum{}".to_string(), 9)],
                },
            ],
        }],
        // The venue's report on that order, as the cell attributes it. This
        // is what the centre bills; the order above is only what was sent.
        fills: vec![FillRecord {
            order_id: "london-1-1".to_string(),
            object_id: ObjectId::from_string("ACME"),
            venue: VenueId::new("XLON"),
            side: BookSide::Ask,
            quantity: Decimal::from_int(60),
            price: Decimal::from_int(100),
            simulated: true,
            at: start(),
            shares: vec![FillShare {
                strategy: StrategyId::new(STRATEGY),
                quantity: Decimal::from_int(60),
            }],
        }],
        fills_omitted: 0,
        refusals: Vec::new(),
        refusals_omitted: 0,
        reconciliation_breaks: Vec::new(),
        reconciliation_breaks_omitted: 0,
        crosses: Vec::new(),
        crosses_omitted: 0,
        episodes: Vec::new(),
        episodes_omitted: 0,
        positions: Vec::new(),
        positions_omitted: 0,
        positions_as_of: 0,
    }
}

/// The same delta with its order still resting: sent, accepted, unfilled.
fn unfilled_delta(utilisation_orders_sent: u64) -> CellStateDelta {
    let mut delta = delta(utilisation_orders_sent);
    delta.fills.clear();
    delta
}

fn signed_grant() -> Result<CapitalEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(STRATEGY),
            CELL,
            Decimal::from_int(1_000_000),
            Decimal::from_int(100_000),
            Decimal::from_int(50_000),
            vec![VenueId::new("XLON")],
            start(),
            at(Duration::from_hours(8)),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    build(&sign_payload(
        ENVELOPE_KEY.as_bytes(),
        &unsigned.signing_payload(),
    ))
}

/// R12-REFLEX-6012 (ADR 0207): an episode a cell classified rides its delta
/// over the real socket, through the drain's decode and the sink's report,
/// into the central plane's store. Mutation (run, failed here, restored):
/// drop `.with_episodes(..)` from `IngestSink::absorb` — the store stays
/// empty after the cycle.
#[test]
fn a_cells_regional_episode_crosses_the_wire_into_the_central_store() -> Result<()> {
    use qip_contracts::regional_episode::{EpisodeKind, RegionalEpisode};
    let rig = rig(64)?;
    let episode = RegionalEpisode::new(
        CELL.to_string(),
        REGION.to_string(),
        EpisodeKind::Anomaly,
        start(),
        "the order-entry channel reports a fill on order london-1-9 and the cell has no open \
         order under that id"
            .to_string(),
    )?
    .with_occurred_at(start());
    let mut carrying = delta(14);
    carrying.episodes = vec![episode.clone()];
    let sent = uplink(&rig, "uplink")?.publish(carrying, start())?;
    assert!(
        sent.is_delivered(),
        "the delta did not reach the inbox: {sent:?}"
    );
    {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        assert!(
            platform.central().episodes(CELL).is_empty(),
            "premise: the plane held an episode for this cell before the drain"
        );
    }

    let cycle = run_cycle(&rig)?;
    assert_eq!(cycle["mesh"]["drained"]["absorbed"], 1, "{cycle}");

    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    assert_eq!(
        platform.central().episodes(CELL),
        &[episode][..],
        "the episode the cell reported is not in the central store"
    );
    Ok(())
}

#[test]
fn a_delta_published_twice_by_a_restarted_cell_is_one_ingestion() -> Result<()> {
    let rig = rig(64)?;

    // Two uplinks with one identity: a cell that restarted after publishing
    // re-derives the same sequence and re-sends the same delta. Both sends
    // are real sockets against the API's own listener.
    let sent = uplink(&rig, "uplink")?.publish(delta(14), start())?;
    assert!(
        sent.is_delivered(),
        "the first delta did not reach the API's inbox: {sent:?}"
    );
    let resent = uplink(&rig, "uplink-restarted")?.publish(delta(14), start())?;
    assert!(
        resent.is_delivered(),
        "the redelivery was refused rather than absorbed: {resent:?}"
    );

    // The premise, before the drain: the plane knows nothing about the cell,
    // so whatever it knows afterwards came over the wire.
    {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        assert!(
            platform
                .central()
                .utilisation(CELL, &StrategyId::new(STRATEGY))
                .is_none(),
            "the plane already held this cell's utilisation before anything crossed"
        );
    }

    let cycle = run_cycle(&rig)?;
    assert_eq!(
        cycle["mesh"]["drained"]["absorbed"], 1,
        "one delta in two deliveries must be one absorption: {cycle}"
    );

    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    let absorbed = platform
        .central()
        .utilisation(CELL, &StrategyId::new(STRATEGY))
        .ok_or_else(|| Error::not_found("the utilisation the delta carried"))?;
    assert_eq!(
        absorbed.orders_sent, 14,
        "the utilisation the plane holds is not the one the cell reported"
    );
    drop(platform);

    // A later cycle finds nothing new: the ingestion happened once, not once
    // per cycle that could see the frame.
    let again = run_cycle(&rig)?;
    assert_eq!(again["mesh"]["drained"]["absorbed"], 0, "{again}");
    let status = mesh_status(&rig)?;
    assert_eq!(
        status["counters"]["reports_ingested"], 1,
        "two deliveries produced two ingestions: {status}"
    );
    // The order the delta carried was decoded at the centre, over real
    // sockets, out of bytes the edge crate's own serializer produced. Until
    // the fixture carried an order this counter was zero and `DeltaOrder` —
    // the half of the mirror that gained a field — crossed the wire in no test
    // anywhere.
    assert_eq!(
        status["counters"]["orders_reported"], 1,
        "the netted order did not survive the decode at the centre: {status}"
    );
    Ok(())
}

#[test]
fn a_redelivery_the_inbox_has_forgotten_is_still_one_ingestion_at_the_drain() -> Result<()> {
    // A small inbox whose dedup window forgets quickly, so the redelivery
    // below is *accepted onto the inbox again* and only the receiver's own
    // absorption memory stands between it and a second ingestion. This is
    // the layer the transport documentation says must exist, proven at the
    // API's drain.
    let rig = rig(8)?;

    let first = uplink(&rig, "uplink")?.publish(delta(14), start())?;
    assert!(first.is_delivered());
    let drained = run_cycle(&rig)?;
    assert_eq!(drained["mesh"]["drained"]["absorbed"], 1);

    // A restarted cell's uplink re-derives sequences from one, so this
    // chatter is sequences 1 through 8: the first is recognised by the inbox
    // window, the rest are new. Cycles interleave so the bounded inbox never
    // overflows — the point is to age the first key out of the window, not
    // to fill the queue.
    let mut chatter = uplink(&rig, "uplink")?;
    for _ in 0..8 {
        let sent = chatter.publish(delta(15), start())?;
        assert!(sent.is_delivered(), "a chatter delta was refused: {sent:?}");
    }
    let drained = run_cycle(&rig)?;
    assert_eq!(
        drained["mesh"]["drained"]["absorbed"], 7,
        "sequences two to eight: the restated sequence one is the inbox window's to absorb: \
         {drained}"
    );
    // The ninth key is what pushes sequence one out of the eight-key window.
    let sent = chatter.publish(delta(15), start())?;
    assert!(sent.is_delivered());
    let drained = run_cycle(&rig)?;
    assert_eq!(drained["mesh"]["drained"]["absorbed"], 1, "{drained}");

    // The redelivery of the very first delta, from a rebuilt uplink. The
    // inbox has forgotten its key, so it is queued again in earnest.
    let redelivered = uplink(&rig, "uplink-rebuilt")?.publish(delta(14), start())?;
    assert!(redelivered.is_delivered());

    let cycle = run_cycle(&rig)?;
    let status = mesh_status(&rig)?;
    assert!(
        status["receiver"]["duplicates"].as_u64().unwrap_or(0) >= 1,
        "the receiver never saw the redelivery, so this test lost its premise: {status} / {cycle}"
    );
    // Sequence 1 was ingested exactly once, however many times it arrived:
    // nine distinct deltas crossed (sequences 1..=9), and nothing more.
    assert_eq!(
        status["counters"]["reports_ingested"], 9,
        "a redelivery past the inbox window was ingested twice: {status}"
    );
    Ok(())
}

#[test]
fn a_reconciliation_break_crossing_the_wire_halts_that_cell_and_only_that_cell() -> Result<()> {
    let rig = rig(64)?;

    let mut broken = delta(14);
    broken
        .reconciliation_breaks
        .push("OBJEQUITY1: the cell holds 100 and the venue confirms 60".to_string());
    let sent = uplink(&rig, "uplink")?.publish(broken, start())?;
    assert!(sent.is_delivered());

    let cycle = run_cycle(&rig)?;
    assert_eq!(
        cycle["mesh"]["drained"]["halted_cells"][0], CELL,
        "the ingestion did not report the halt: {cycle}"
    );

    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    let switch = platform.autonomy().kill_switch();
    assert!(
        switch.halted_scopes().contains(&CELL),
        "the reconciliation break crossed the wire and tripped nothing"
    );
    assert!(
        !switch.is_globally_tripped(),
        "one cell's bookkeeping failure must not halt the whole platform"
    );
    Ok(())
}

#[test]
fn a_dispatched_envelope_survives_the_spool_and_verifies_at_a_real_downlink() -> Result<()> {
    let rig = rig(64)?;
    let grant = signed_grant()?;

    let mut mesh = rig
        .mesh
        .lock()
        .map_err(|_| Error::invalid("the mesh lock is poisoned"))?;
    let dispatched = mesh.dispatch(
        vec![PendingGrant {
            cell: CELL.to_string(),
            envelope: grant.clone(),
        }],
        at(Duration::from_secs(30)),
    );
    assert_eq!(
        dispatched.delivered, 1,
        "the grant did not reach the cell's capital inbox: {dispatched:?}"
    );

    // Dispatching the same grant again is a no-op, not a second spool entry:
    // the plane holds its envelopes across cycles, and every cycle re-offers
    // them.
    let again = mesh.dispatch(
        vec![PendingGrant {
            cell: CELL.to_string(),
            envelope: grant.clone(),
        }],
        at(Duration::from_secs(31)),
    );
    assert_eq!(
        (again.delivered, again.held, again.deferred),
        (0, 0, 0),
        "a grant already dispatched was dispatched again: {again:?}"
    );

    // An envelope for a cell this process does not serve is a configuration
    // gap the summary must name, not a silent skip.
    let unserved = mesh.dispatch(
        vec![PendingGrant {
            cell: "tokyo-9".to_string(),
            envelope: signed_grant()?,
        }],
        at(Duration::from_secs(32)),
    );
    assert_eq!(unserved.unserved_cells, vec!["tokyo-9".to_string()]);
    drop(mesh);

    // The cell's half, unmodified from the deployable: poll the same address
    // a deployed cell's QIP_MESH_PEER names, and verify under the same key
    // the trust module installed at the centre.
    let mut downlink = CapitalDownlink::connect(
        DownlinkConfig::new(
            CELL,
            mesh_config("downlink", &format!("http://{}", rig.cell_peer)),
        ),
        ENVELOPE_KEY.as_bytes(),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
    )?;
    let batch = downlink.poll(at(Duration::from_secs(60)))?;
    assert_eq!(
        batch.verified.len(),
        1,
        "the grant the centre dispatched did not verify at the cell: {:?}",
        batch.refused
    );
    assert_eq!(batch.verified[0].strategy().as_str(), STRATEGY);
    assert_eq!(
        batch.verified[0].expires_at(),
        at(Duration::from_hours(8)),
        "the expiry the cell verified is not the one the centre granted"
    );

    let status = mesh_status(&rig)?;
    assert_eq!(status["counters"]["envelopes_dispatched"], 1, "{status}");
    assert_eq!(
        status["counters"]["envelopes_unserved"], 1,
        "the unserved envelope left no trace an operator could read: {status}"
    );
    Ok(())
}

#[test]
fn an_api_without_mesh_configuration_serves_no_mesh_and_says_so() -> Result<()> {
    // Assembled without `with_mesh`, exactly what `main` builds when
    // QIP_MESH_CELLS is unset.
    let config = PlatformConfig::default();
    let clock = Arc::new(ManualClock::new(start()));
    let context = Context::new(clock.clone(), config.seed);
    let platform = Platform::new(
        config,
        context,
        qip_observability::Telemetry::silent(),
        qip_financial::universe::Universe::new(),
        qip_risk::limits::LimitSet::conservative_default(),
    )?;
    let api = Api::new(
        Arc::new(Mutex::new(platform)),
        Arc::new(Authenticator::new(vec![Credential::from_token(
            "operator@example.com",
            Role::Operator,
            "operator-token".to_string(),
            start(),
            start().saturating_add(Duration::from_days(30)),
        )])),
        Arc::new(RateLimiter::new(Duration::from_secs(60), 1_000)),
        clock,
    );

    let mesh = api.handle(&request(Method::Get, "/api/v1/mesh"));
    assert_eq!(mesh.status, 200);
    let body = body_json(&mesh)?;
    assert_eq!(body["available"], false);
    assert!(
        body["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("QIP_MESH_CELLS"),
        "the refusal does not name the variable that would change it: {body}"
    );

    let status = api.handle(&request(Method::Get, "/api/v1/system/status"));
    let body = body_json(&status)?;
    assert_eq!(
        body["mesh"]["served"], false,
        "the status page does not state that no mesh is served: {body}"
    );

    // And the cycle report carries no mesh key at all: an absent mesh is not
    // a mesh that did nothing.
    let cycle = api.handle(&request(Method::Post, "/api/v1/cycle"));
    let body = body_json(&cycle)?;
    assert!(
        body.get("mesh").is_none(),
        "an unconfigured mesh appeared in the cycle report: {body}"
    );
    Ok(())
}

// --- policy and halt, end to end over real sockets ---------------------------

use qip_edge::mesh::PolicyDownlink;

fn policy_downlink(rig: &Rig, name: &str) -> Result<PolicyDownlink> {
    PolicyDownlink::connect(
        DownlinkConfig::new(
            CELL,
            mesh_config(name, &format!("http://{}", rig.cell_peer)),
        ),
        ENVELOPE_KEY.as_bytes(),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
    )
}

#[test]
fn a_cycle_ships_a_signed_payload_the_cell_verifies_and_a_trip_reaches_it() -> Result<()> {
    // The whole loop the integration pass reported broken: policy travelling
    // down, and an operator's one action stopping the regions. Real sockets,
    // real signatures, the same key on both ends.
    let rig = rig(64)?;
    let mut downlink = policy_downlink(&rig, "policy-e2e")?;

    run_cycle(&rig)?;
    let batch = downlink.poll(at(Duration::from_secs(5)))?;
    assert!(
        batch.refused.is_empty(),
        "the cycle shipped something this cell refused: {:?}",
        batch.refused
    );
    let payload = batch
        .verified
        .first()
        .expect("the cycle shipped a payload this cell verified");
    assert!(!payload.halted(), "nothing tripped, yet the payload halts");
    // The grant manifest slot is produced — the platform really fills it —
    // and the cognition slots are unproduced, because nothing produces them.
    // Both halves are the design: what exists ships, what does not narrows.
    assert!(
        payload.payload().capital_grants.value().is_some(),
        "the grant manifest slot shipped unproduced"
    );
    assert!(
        payload.payload().risk_envelope.value().is_some(),
        "the risk envelope slot shipped unproduced"
    );
    // Slot 3 has a producer since §11.3's lane, and it is unproduced *here*
    // because this rig reasons about nothing: `rig_full` builds on
    // `Universe::new()` and observes no bars, so no cycle forms a hypothesis,
    // so there is neither a belief instant nor an open draft to ship.
    //
    // **Say what this assertion does not prove, because mutation testing
    // caught it over-claiming.** The comment here first said the slot was
    // unproduced because `BeliefState::last_updated` is `None`, which is true
    // and is not what this line tests: deleting that gate from
    // `BeliefIssue::derive` entirely leaves this test green, because a rig
    // with no drafts produces nothing by the *other* refusal too. What this
    // line holds is narrower and still worth holding — that a payload a real
    // cell verified carries an unproduced slot 3, so the fail-closed shape
    // survives signing and the wire. Which refusal produced it is held by
    // `qip_kernel::central::belief`'s unit tests, one per refusal, and the
    // produced arm by
    // `a_cycle_ships_slot_three_stamped_with_the_oldest_open_belief_and_the_halving_returns_when_it_ages`.
    assert!(
        payload.payload().belief_priors.value().is_none(),
        "a belief slot shipped produced from a platform that has reasoned about nothing"
    );

    // The operator trips the switch; the same action must reach the region.
    let response = rig
        .api
        .handle(&request(Method::Post, "/api/v1/kill-switch"));
    assert_eq!(response.status, 200);
    let body: serde_json::Value = serde_json::from_slice(&response.body)?;
    assert_eq!(
        body["broadcast"]["sent"].as_u64(),
        Some(1),
        "the trip was not broadcast to the one configured cell: {body}"
    );

    let batch = downlink.poll(at(Duration::from_secs(10)))?;
    let halt = batch
        .halts
        .first()
        .expect("the broadcast halt arrived and verified");
    assert!(!halt.reason().is_empty());
    Ok(())
}

/// The sink used to build the report from the standing alone and drop the
/// interval, so the centre attributed no fill and settled no cross however
/// much the cell traded: every strategy book at the centre stayed flat while
/// the cell's own journal showed the orders. Then it carried the orders and
/// the centre billed *those*, resting or not. The delta now carries the fill
/// the venue confirmed, and it is the fill that reaches the book. The
/// premise is asserted first — no lot for the contributor before the drain
/// — so a plane that already knew the position could not make this pass.
#[test]
fn the_fills_a_cell_reports_reach_the_centres_strategy_books() -> Result<()> {
    let rig = rig(64)?;
    let sent = uplink(&rig, "uplink")?.publish(delta(1), start())?;
    assert!(
        sent.is_delivered(),
        "the delta did not reach the inbox: {sent:?}"
    );

    {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        assert!(
            platform
                .central()
                .strategy_lot(CELL, &StrategyId::new(STRATEGY), "ACME")
                .is_none(),
            "the centre held a lot for the strategy before anything crossed"
        );
    }

    let cycle = run_cycle(&rig)?;
    assert_eq!(cycle["mesh"]["drained"]["absorbed"], 1, "{cycle}");

    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    let lot = platform
        .central()
        .strategy_lot(CELL, &StrategyId::new(STRATEGY), "ACME")
        .expect("the fill the cell reported was not attributed to its contributor");
    assert_eq!(
        lot.quantity,
        Decimal::from_int(60),
        "the whole fill belongs to the one strategy the cell's share names"
    );
    Ok(())
}

/// The defect this slice closes, at the seam a deployment uses: a delta
/// carrying a sent order and no fill used to be billed as a fill of the
/// order's full size — a strategy book, a risk aggregate and a position for
/// an order still resting at the venue. Premise first: the delta genuinely
/// carries the order and no fill, and the centre holds nothing for the
/// strategy before the drain.
#[test]
fn an_order_a_cell_reports_sent_and_unfilled_reaches_no_book_and_charges_nothing() -> Result<()> {
    let rig = rig(64)?;
    let resting = unfilled_delta(1);
    assert_eq!(resting.orders.len(), 1, "the premise is a sent order");
    assert!(
        resting.fills.is_empty(),
        "the premise is that nothing filled"
    );
    let sent = uplink(&rig, "uplink")?.publish(resting, start())?;
    assert!(
        sent.is_delivered(),
        "the delta did not reach the inbox: {sent:?}"
    );
    {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        assert!(
            platform
                .central()
                .strategy_lot(CELL, &StrategyId::new(STRATEGY), "ACME")
                .is_none()
        );
        assert!(platform.risk_figures().strategy_gross(CELL).is_zero());
    }

    let cycle = run_cycle(&rig)?;
    assert_eq!(
        cycle["mesh"]["drained"]["absorbed"], 1,
        "the delta was not absorbed, so nothing below was tested: {cycle}"
    );

    {
        // Scoped: the status read below takes the same lock.
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        assert!(
            platform
                .central()
                .strategy_lot(CELL, &StrategyId::new(STRATEGY), "ACME")
                .is_none(),
            "a resting order was booked as a position"
        );
        assert!(
            platform.risk_figures().strategy_gross(CELL).is_zero(),
            "a resting order was charged to the risk aggregate as a fill"
        );
    }
    // And the cell was not halted for it: an open order is not a break.
    let status = mesh_status(&rig)?;
    assert_eq!(status["counters"]["orders_reported"], 1, "{status}");
    assert_eq!(status["counters"]["fills_reported"], 0, "{status}");
    assert_eq!(status["counters"]["cell_halts"], 0, "{status}");
    Ok(())
}

// --- the cycle whitelist, from a policy and a grant, over real sockets -------
//
// Slot 8 shipped unproduced from every deployed centre until `pending_policy`
// called the producer, so the desk the node can install installed never.
// These tests drive the seam a deployment uses — `POST /cycle` under the
// platform lock, the signed payload over the wire, the cell's own downlink
// verifying it — and read the slot the way the node's installer does.
//
// The grant is issued through the plane's own door, because it is the only
// door: `CentralPlane::issue` refuses a strategy the ladder does not say
// holds capital, so the fixture below compiles a strategy, attaches evidence
// that passes every gate, walks it to pilot under dual approval, and issues.
// Mirrored from the kernel's own suite rather than shared with it — a
// fixture crate would be a dependency, and there is nowhere below both to
// put one.

use qip_capital::allocation::StrategyProposal;
use qip_capital::capacity::CapacityModel;
use qip_compliance::approval::OperatorCredential;
use qip_contracts::feature::FeatureKey;
use qip_contracts::gate::GateStage;
use qip_contracts::governance::Approval;
use qip_contracts::policy::{CycleWhitelist, GrantManifest};
use qip_contracts::signal::SignalKind;
use qip_contracts::venue::VenueClass;
use qip_core::dec;
use qip_core::rng::{Rng, Xoshiro256};
use qip_events::{EventFilter, Topic};
use qip_financial::costs::{LiquidityProfile, TransactionCostModel};
use qip_kernel::central::{
    ArbitragePolicy, CentralConfig, CentralPlane, RegionMembership, StrategyCandidate,
    WhitelistIssue, WhitelistedMarket, WhitelistedVenue, capital_subject,
};
use qip_lifecycle::evidence::{
    CrossValidationRun, DatasetManifest, FeatureTiming, HoldoutEvidence, KillCondition,
    LeakageAudit, PaperEvidence, PilotEvidence, ScaledEvidence, ShadowDecision, ShadowEvidence,
    StrategyEvidence,
};
use qip_lifecycle::trials::StrategyFamily;
use qip_simulation_engine::validation::PurgedSplit;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use qip_strategy::program::Program;

/// The desk's strategy: the one the policy names and the one the grant funds.
const DESK: &str = "arb-desk";
/// The venue the grant permits. The policy trades here, or, in the refusal
/// test, somewhere the grant does not reach.
const DESK_VENUE: &str = "XNYS";
/// The most conversions the node walks per pass — `qip-edge-node`'s
/// `MAX_CONVERSIONS`, restated because an app cannot link another app; the
/// kernel's `MAX_MARKETS` is half of it for the same reason.
const NODE_MAX_CONVERSIONS: usize = 256;

fn desk() -> StrategyId {
    StrategyId::new(DESK)
}

fn desk_venue() -> VenueId {
    VenueId::new(DESK_VENUE)
}

/// Ninety days of pilot plus a month, so the scaled gate's duration bar is met.
fn scaled_at() -> Timestamp {
    start().saturating_add(Duration::from_days(120))
}

fn compile(id: &str) -> Result<(CompiledStrategy, Program)> {
    let subject = ObjectId::from_string(format!("obj-{id}"));
    let pressure = FeatureKey::new("book_pressure", subject.clone()).with("levels", 5);
    let mut catalogue = FeatureCatalogue::new();
    catalogue.declare(pressure.clone(), Type::Statistic)?;
    let spec = StrategySpec::new(StrategyId::new(id), subject, Duration::from_millis(250))
        .with_rule(Rule::new(
            "enter",
            SignalKind::Enter,
            Expr::feature(pressure).greater_than(Expr::Statistic(0.4)),
            Expr::Exact(Decimal::from_int(100)),
            Expr::Statistic(0.62),
            500,
        ));
    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn good_returns(seed: u64, n: usize, drift: f64) -> Vec<f64> {
    let mut rng = Xoshiro256::seeded(seed);
    (0..n)
        .map(|_| {
            let u = rng.next_f64() + rng.next_f64() - 1.0;
            drift + u * 0.01
        })
        .collect()
}

fn honest_cross_validation(observations: usize) -> Result<CrossValidationRun> {
    let (folds, label_horizon, embargo) = (5, 10, 5);
    let splits = PurgedSplit::new(folds, label_horizon, embargo)?.split(observations)?;
    Ok(CrossValidationRun {
        folds,
        label_horizon,
        embargo,
        observations,
        purged: splits.iter().map(|s| s.purged).sum(),
        embargoed: splits.iter().map(|s| s.embargoed).sum(),
    })
}

fn dual_approval(subject: &str, at: Timestamp, rationale: &str) -> Result<Approval> {
    Approval::new(subject, "alice.chen", at, rationale)?.countersigned_by("bram.oduya")
}

fn credentials(at: Timestamp) -> Result<Vec<OperatorCredential>> {
    Ok(vec![
        OperatorCredential::verified("alice.chen", "webauthn", at)?,
        OperatorCredential::verified("bram.oduya", "webauthn", at)?,
    ])
}

fn full_evidence(id: &StrategyId, cell: &str) -> Result<StrategyEvidence> {
    let observations = 400;
    let holdout = HoldoutEvidence {
        holdout_returns: good_returns(1, observations, 0.0018),
        in_sample_folds: (0..5).map(|f| good_returns(10 + f, 80, 0.0020)).collect(),
        out_of_sample_folds: (0..5).map(|f| good_returns(20 + f, 80, 0.0018)).collect(),
        trials: 12,
        periods_per_year: 252.0,
        cross_validation: honest_cross_validation(observations)?,
        leakage: LeakageAudit {
            timings: (0..8)
                .map(|i| FeatureTiming {
                    feature: format!("feature-{i}"),
                    known_at: start(),
                    used_at: at(Duration::from_hours(1)),
                })
                .collect(),
            restated_without_snapshots: Vec::new(),
        },
    };
    let paper = PaperEvidence {
        against_live_data: true,
        assumed_cost_bps: 8.0,
        realised_cost_bps: (0..400).map(|i| 7.0 + f64::from(i % 5) * 0.2).collect(),
        peak_participation: 0.04,
        modelled_participation_limit: 0.10,
        unfillable_orders: 4,
        filled_orders: 400,
    };
    let shadow = ShadowEvidence {
        decisions: (0..400)
            .map(|i| ShadowDecision {
                at: at(Duration::from_mins(i)),
                object_id: ObjectId::from_string(format!("obj-{}", i % 20)),
                live: SignalKind::Enter,
                predicted: SignalKind::Enter,
                live_quantity: dec!("100"),
                predicted_quantity: dec!("100"),
            })
            .collect(),
        orders_reached_a_venue: false,
        decision_latency_p99: Duration::from_millis(40),
    };
    let proposed = CapitalEnvelope::new(
        id.clone(),
        cell,
        dec!("250000"),
        dec!("250000"),
        dec!("250000"),
        vec![desk_venue()],
        start(),
        at(Duration::from_days(14)),
        "alice.chen",
        "proposed-not-issued",
    )?;
    let pilot = PilotEvidence {
        approval: Some(dual_approval(
            &format!("{id} pilot"),
            start(),
            "shadow agreement held at 100% over 400 decisions",
        )?),
        envelope: Some(proposed),
        kill_conditions: vec![
            KillCondition::RealisedLoss(dec!("25000")),
            KillCondition::Drawdown(0.08),
            KillCondition::ConsecutiveLosingDays(5),
        ],
    };
    let scaled = ScaledEvidence {
        pilot_returns: good_returns(99, 120, 0.0030),
        pilot_started_at: start(),
        pilot_utilisation: Utilisation {
            gross_committed: dec!("180000"),
            realised_loss: dec!("0"),
            orders_sent: 5_400,
        },
        proposed_notional: dec!("1000000"),
        modelled_capacity: dec!("4000000"),
        pilot_approval: Some(dual_approval(
            &format!("{id} pilot"),
            start(),
            "shadow agreement held at 100% over 400 decisions",
        )?),
        scaling_approval: Some(dual_approval(
            &format!("{id} scaling"),
            scaled_at(),
            "ninety days at pilot returned a 0.7 Sharpe inside a quarter of capacity",
        )?),
    };
    Ok(StrategyEvidence::new()
        .with_holdout(holdout)
        .with_simulation(DatasetManifest::new(
            "obj-AAA",
            "XNYS",
            2_000,
            start().saturating_sub(Duration::from_days(2_000)),
            start(),
            qip_core::sha256_hex(b"recorded bars"),
        )?)
        .with_paper(paper)
        .with_shadow(shadow)
        .with_pilot(pilot)
        .with_scaled(scaled))
}

fn proposal(id: &StrategyId, cell: &str) -> Result<StrategyProposal> {
    Ok(StrategyProposal {
        strategy: id.clone(),
        cell: cell.to_string(),
        venue: desk_venue(),
        expected_sharpe: 1.8,
        sharpe_standard_error: 0.05,
        capacity: CapacityModel::new(
            LiquidityProfile::listed(Decimal::from_int(5_000_000), 4.0),
            TransactionCostModel::listed(4.0),
            45.0,
            dec!("100"),
            0.5,
        )?,
        capacity_uncertainty: 0.2,
    })
}

/// Register the desk's strategy with evidence that passes every gate, walk it
/// to pilot, and issue its grant at `CELL`. Returns the envelope the plane
/// now holds — the one fact the whitelist is sized against.
fn grant_the_desk(plane: &mut CentralPlane) -> Result<CapitalEnvelope> {
    let id = desk();
    register_the_desk_at_pilot(plane)?;
    let approval = dual_approval(
        &capital_subject(&id, CELL),
        start(),
        "the pilot gate passed and the allocator sized it inside the budget",
    )?;
    plane.issue(
        &id,
        "research.desk",
        &approval,
        &credentials(start())?,
        0.0,
        start(),
    )?;
    plane
        .envelope(CELL, &id)
        .cloned()
        .ok_or_else(|| Error::not_found("the grant the plane just issued"))
}

/// The desk's strategy registered and walked to pilot, with no grant issued:
/// the state an operator's capital-grant signature starts from.
fn register_the_desk_at_pilot(plane: &mut CentralPlane) -> Result<()> {
    let id = desk();
    let (compiled, program) = compile(DESK)?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new("mesh-tests")?,
        CELL,
        desk_venue(),
        start(),
    )?
    .with_evidence(full_evidence(&id, CELL)?)
    .with_model("microprice-distilled@3")
    .with_evidence_artifacts(vec![
        format!("sha256:holdout-{id}"),
        format!("sha256:shadow-{id}"),
    ]);
    plane.factory_mut().register(candidate)?;
    plane.set_proposal(proposal(&id, CELL)?);
    for rung in [
        GateStage::Holdout,
        GateStage::Paper,
        GateStage::Shadow,
        GateStage::Pilot,
    ] {
        let approval = if rung.requires_human_approval() {
            Some(dual_approval(
                DESK,
                start(),
                "every gate check passed with the evidence attached",
            )?)
        } else {
            None
        };
        plane
            .factory_mut()
            .promote(&id, approval, "the gate passed", start())?;
    }
    Ok(())
}

/// A policy trading one book at each named venue, funded in USD.
fn arbitrage_policy(venues: &[&str]) -> ArbitragePolicy {
    ArbitragePolicy {
        strategy: desk(),
        funding_instrument: "USD".to_string(),
        venues: venues
            .iter()
            .map(|venue| {
                (
                    venue.to_string(),
                    WhitelistedVenue {
                        class: VenueClass::Exchange,
                        taker_cost: dec!("0.0005"),
                        simulated: true,
                    },
                )
            })
            .collect(),
        markets: venues
            .iter()
            .map(|venue| WhitelistedMarket {
                venue: venue.to_string(),
                market: format!("AAA-USD@{venue}"),
                base: "AAA".to_string(),
                quote: "USD".to_string(),
                costs: None,
                base_terms: None,
                quote_terms: None,
            })
            .collect(),
        start_sizes: BTreeMap::from([("AAA".to_string(), dec!("100"))]),
    }
}

fn config_with(policy: ArbitragePolicy) -> PlatformConfig {
    PlatformConfig::default().with_central(CentralConfig {
        arbitrage: Some(policy),
        ..CentralConfig::default()
    })
}

/// The whitelist lines the cycle response carries for the one cell.
fn whitelist_lines(cycle: &serde_json::Value) -> Vec<String> {
    cycle["mesh"]["policy"]["whitelist"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn share_lines(cycle: &serde_json::Value) -> Vec<String> {
    cycle["mesh"]["policy"]["shares"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|line| line.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The grant manifest the cell's own downlink verified, read the way the
/// node reads it before deriving its region share.
fn shipped_manifest(rig: &Rig, name: &str) -> Result<Option<GrantManifest>> {
    let mut downlink = policy_downlink(rig, name)?;
    let batch = downlink.poll(at(Duration::from_secs(5)))?;
    let payload = batch
        .verified
        .first()
        .ok_or_else(|| Error::not_found("a payload the cell verified"))?;
    Ok(payload.payload().capital_grants.value().cloned())
}

/// ADR 0039 at the seam a deployment runs: with a membership declared, the
/// `capital_grants` slot carries the centre's share of the region's grant
/// for this cell — the grant the ladder issued, named by signature — and the
/// cycle says so; a second cell under the same grant would be partitioned
/// against the same plan, which the kernel's own suite proves. Until the
/// seam called `grant_manifests`, no deployed centre withheld a manifest,
/// whatever the membership said.
#[test]
fn with_a_membership_declared_the_cycle_ships_the_cell_its_share_of_the_regions_grant() -> Result<()>
{
    let membership = RegionMembership::parse(&format!("europe-west2=5000000:{CELL}"))?;
    let rig = rig_full(
        64,
        config_with(arbitrage_policy(&[DESK_VENUE])),
        None,
        Some(membership),
    )?;
    let grant = {
        let mut platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        grant_the_desk(platform.central_mut())?
    };
    // Premise: the grant is live, so a manifest that does not name it is
    // the seam's omission and not the fixture's.
    assert!(grant.is_live(at(Duration::from_secs(5))));

    let cycle = run_cycle(&rig)?;
    let lines = share_lines(&cycle);
    assert_eq!(lines.len(), 1, "one cell, one share line: {cycle}");
    assert!(
        lines[0].contains(&format!("region share for {CELL}"))
            && lines[0].contains("europe-west2")
            && !lines[0].contains("not shipped"),
        "the cycle does not account for the share it shipped: {}",
        lines[0]
    );

    let manifest = shipped_manifest(&rig, "region-share")?
        .ok_or_else(|| Error::not_found("a produced grant manifest"))?;
    assert_eq!(
        manifest.live_grants,
        vec![grant.signature().to_string()],
        "the share's manifest does not name exactly the grant the ladder issued"
    );
    Ok(())
}

/// The undeclared case says what it is. Every live grant shipping to every
/// cell is the one-cell-per-region shape ADR 0039 grows out of; a deployment
/// still in it reads that in the cycle rather than discovering it when two
/// nodes under one grant each spend it.
#[test]
fn without_a_membership_the_cycle_says_every_live_grant_shipped_and_names_the_variable()
-> Result<()> {
    let rig = rig_with(64, config_with(arbitrage_policy(&[DESK_VENUE])))?;
    {
        let mut platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        grant_the_desk(platform.central_mut())?;
    }
    let cycle = run_cycle(&rig)?;
    let lines = share_lines(&cycle);
    assert_eq!(lines.len(), 1, "one cell, one share line: {cycle}");
    assert!(
        lines[0].contains("no QIP_MESH_REGIONS declared") && lines[0].contains("1 grant(s)"),
        "the undeclared membership is not said out loud: {}",
        lines[0]
    );
    Ok(())
}

/// Read the slot the way the node's installer does: the payload the cell's
/// own downlink verified, and slot 8 on it.
fn shipped_whitelist(rig: &Rig, name: &str) -> Result<Option<CycleWhitelist>> {
    let mut downlink = policy_downlink(rig, name)?;
    let batch = downlink.poll(at(Duration::from_secs(5)))?;
    assert!(
        batch.refused.is_empty(),
        "the cycle shipped something this cell refused: {:?}",
        batch.refused
    );
    let payload = batch
        .verified
        .first()
        .ok_or_else(|| Error::not_found("a payload the cell verified"))?;
    // The rest of the payload ships whatever slot 8 does: the grant manifest
    // is produced on every path below.
    assert!(
        payload.payload().capital_grants.value().is_some(),
        "the grant manifest slot shipped unproduced"
    );
    Ok(payload.payload().cycle_whitelist.value().cloned())
}

/// The whole path a deployment runs: a policy the operator stated, a grant
/// the ladder issued, one `POST /cycle`, and a whitelist at the cell's
/// downlink that the node's `graph_from_whitelist` would accept — every
/// venue permitted by the grant, no self-conversion, every cost in [0, 1),
/// one class per venue, within the node's walk bound — sized from the
/// grant's own order limit. Until the seam called the producer, the slot
/// this reads was unproduced in every payload any centre ever shipped.
#[test]
fn a_cycle_ships_the_desk_a_live_grant_funds_as_a_whitelist_the_cell_verifies() -> Result<()> {
    let rig = rig_with(64, config_with(arbitrage_policy(&[DESK_VENUE])))?;
    let grant = {
        let mut platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        // Premise: nothing has been distributed before the cycle, so the
        // record found afterwards was written by the shipping seam.
        let distributed = EventFilter::new().topic(Topic::PolicyDistributed);
        assert!(platform.replay_journal(&distributed)?.is_empty());
        grant_the_desk(platform.central_mut())?
    };
    // Premise: the grant is live and permits the policy's venue, so a
    // refusal below would be the seam's and not the fixture's.
    assert!(grant.is_live(at(Duration::from_secs(5))));
    assert!(grant.permits_venue(&desk_venue()));
    assert!(grant.order_limit().is_positive());

    let cycle = run_cycle(&rig)?;
    let lines = whitelist_lines(&cycle);
    assert_eq!(lines.len(), 1, "one cell, one line: {cycle}");
    assert!(
        lines[0].contains("2 trade edge(s)") && lines[0].contains(grant.signature()),
        "the cycle does not say what it shipped and against which grant: {}",
        lines[0]
    );

    let whitelist = shipped_whitelist(&rig, "policy-whitelist")?
        .ok_or_else(|| Error::not_found("a produced cycle whitelist on the verified payload"))?;
    // One book, two edges: buying the base out of the quote, selling it back.
    assert_eq!(whitelist.conversions.len(), 2, "{whitelist:?}");
    assert!(whitelist.conversions.len() <= NODE_MAX_CONVERSIONS);
    let mut classes = BTreeMap::new();
    for conversion in &whitelist.conversions {
        assert!(
            grant.permits_venue(&VenueId::new(conversion.venue.as_str())),
            "the whitelist names {}, which the grant does not permit; the node refuses it whole",
            conversion.venue
        );
        assert_ne!(conversion.from, conversion.to, "a self-conversion");
        assert!(
            !conversion.cost_fraction.is_negative() && conversion.cost_fraction < Decimal::ONE,
            "cost {} is outside [0, 1)",
            conversion.cost_fraction
        );
        if let Some(previous) = classes.insert(conversion.venue.clone(), conversion.venue_class) {
            assert_eq!(previous, conversion.venue_class, "one venue, two classes");
        }
    }
    assert!(
        whitelist
            .conversions
            .iter()
            .any(|c| c.from == "USD" && c.to == "AAA")
            && whitelist
                .conversions
                .iter()
                .any(|c| c.from == "AAA" && c.to == "USD"),
        "the book did not become an edge in each direction: {:?}",
        whitelist.conversions
    );
    // Sized from the one authority on how much may be committed.
    assert_eq!(
        whitelist.start_sizes.get("USD"),
        Some(&grant.order_limit()),
        "the funding instrument is not sized by the grant's order limit"
    );
    assert_eq!(whitelist.start_sizes.get("AAA"), Some(&dec!("100")));

    // And the record: the whitelist that reached the cell is the one the
    // journal holds, so the permission is reproducible from the log alone.
    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    // Read by producer rather than by topic: the episodic issue slot 4 ships
    // from is journaled on the same topic every cycle, and counting the topic
    // would make this read two records and call it a duplicated whitelist.
    let recorded = whitelist_records(&platform)?;
    assert_eq!(recorded.len(), 1, "one cycle, one issue for the one cell");
    let issue = &recorded[0];
    assert_eq!(issue.cell, CELL);
    assert_eq!(
        issue.whitelist, whitelist,
        "the wire and the journal disagree"
    );
    Ok(())
}

/// The record of what a cycle shipped is in the store before the cycle
/// answers.
///
/// Not hypothetical. `POST /cycle` archived the log first and issued the
/// whitelist second, so the `policy_distributed` record a cycle journals
/// reached the store only when the *next* cycle archived. Against a running
/// `qip-api` serving one cell, `/system` reported five events logged while
/// the store held four, and the missing one was the last cycle's whitelist —
/// a permission the cell had already been sent, with no durable record of it.
/// This process has no signal handler, so "the next cycle will archive it" is
/// a promise a `SIGTERM` between cycles breaks; the whitelist is journaled
/// precisely so it is never a permission reproducible from nothing.
#[test]
fn the_whitelist_a_cycle_ships_is_in_the_archive_before_the_cycle_answers() -> Result<()> {
    let archive = Arc::new(ChainArchive::open(Arc::new(MemoryKeyValueStore::new()))?);
    let rig = rig_full(64, PlatformConfig::default(), Some(archive.clone()), None)?;
    // Premise: nothing has been archived before the cycle, so every record
    // found afterwards was handed over by the route.
    assert_eq!(archive.len()?, 0);

    run_cycle(&rig)?;

    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    // Premise: the cycle journaled one whitelist for the one served cell. If
    // it had not, an archive with no such record would prove nothing. Counted
    // by producer, because the episodic issue shares the topic and one cycle
    // now writes both.
    let journaled = whitelist_records(&platform)?.len();
    assert_eq!(journaled, 1, "one cell, one whitelist issued");

    let archived_whitelists = archive
        .records()?
        .iter()
        .filter(|entry| entry.record.event.topic == Topic::PolicyDistributed)
        .filter(|entry| entry.record.event.lineage.producer == "kernel/whitelist")
        .count();
    assert_eq!(
        archived_whitelists, 1,
        "the whitelist this cycle shipped is not in the archive it answered from; it would \
         reach the store only when a later cycle archived, and never if the process stopped \
         first"
    );
    // And nothing the log holds is still waiting for a later cycle.
    assert_eq!(
        archive.len()?,
        platform.event_log().len(),
        "the archive lags the log after the cycle answered"
    );
    Ok(())
}

/// No policy is the deployed default, and it must read as what it is at both
/// ends: the slot ships produced and empty — what the producer returned and
/// what the journal says was distributed — so the installer declines with
/// `EmptyWhitelist` rather than `NoWhitelist`, and the cycle says the policy
/// is unset rather than leaving an operator to infer it from a desk that
/// never appears.
#[test]
fn without_a_policy_the_whitelist_ships_empty_and_the_cycle_says_the_policy_is_unset() -> Result<()>
{
    let rig = rig(64)?;
    {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        // Premise: the default configuration really carries no policy.
        assert!(platform.central().config().arbitrage.is_none());
    }

    let cycle = run_cycle(&rig)?;
    let lines = whitelist_lines(&cycle);
    assert_eq!(lines.len(), 1, "one cell, one line: {cycle}");
    assert!(
        lines[0].contains("CentralConfig::arbitrage is unset"),
        "the cycle does not say why the whitelist is empty: {}",
        lines[0]
    );

    let whitelist = shipped_whitelist(&rig, "policy-no-policy")?
        .ok_or_else(|| Error::not_found("a produced, empty cycle whitelist"))?;
    assert!(
        whitelist.conversions.is_empty() && whitelist.start_sizes.is_empty(),
        "an unset policy shipped a whitelist with something in it: {whitelist:?}"
    );
    Ok(())
}

/// The producer's refusal, at the seam. A policy trading somewhere the desk's
/// grant does not reach is a whitelist the cell would refuse whole; the
/// centre refuses it first, ships the slot unproduced — the cell narrows,
/// and never receives a guessed whitelist — and names the venue where the
/// policy was shipped from, not only in a cell's delta stream.
#[test]
fn a_policy_venue_the_grant_does_not_permit_ships_the_slot_unproduced_and_names_the_venue()
-> Result<()> {
    let rig = rig_with(64, config_with(arbitrage_policy(&[DESK_VENUE, "XOTHER"])))?;
    let grant = {
        let mut platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        grant_the_desk(platform.central_mut())?
    };
    // Premise: the grant is live and it is the second venue it does not
    // permit, so the refusal below is the venue check and nothing else.
    assert!(grant.is_live(at(Duration::from_secs(5))));
    assert!(grant.permits_venue(&desk_venue()));
    assert!(!grant.permits_venue(&VenueId::new("XOTHER")));

    let cycle = run_cycle(&rig)?;
    let lines = whitelist_lines(&cycle);
    assert_eq!(lines.len(), 1, "one cell, one line: {cycle}");
    assert!(
        lines[0].contains("not shipped")
            && lines[0].contains("XOTHER")
            && lines[0].contains("does not permit"),
        "the refusal does not name the venue or say nothing shipped: {}",
        lines[0]
    );

    assert!(
        shipped_whitelist(&rig, "policy-refused")?.is_none(),
        "a refused whitelist reached the cell as a produced slot"
    );
    // Nothing was distributed, so no *whitelist* is recorded as distributed.
    // The episodic issue beside it shares the topic and is journaled produced
    // or not, so the producer is what distinguishes them; counting the topic
    // alone would make this assertion fail for a reason that has nothing to
    // do with the venue refusal it exists to guard.
    let platform = rig
        .platform
        .lock()
        .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
    assert!(
        whitelist_records(&platform)?.is_empty(),
        "a refusal was journaled as a distribution"
    );
    Ok(())
}

// --- slot 4, the episodic digest, from the platform's own memory ------------
//
// `Platform::issue_episodic_digest` landed with the LEARN stage's episodic
// memory behind it and **no production caller**: `pending_policy` never
// asked for it, so every payload every centre shipped carried slot 4
// unproduced, and every cell read §6.2 row 3 as unavailable however much the
// centre remembered. A producer whose value nothing uses is the defect class
// this repository names by example, and it looks like a control from the
// outside.
//
// Wiring it is a **widening**, and it is asserted here rather than left to be
// discovered. `DegradationState::pauses` pauses `SituationalRecognition`
// exactly when `Capability::EpisodicMemory` is not fresh, so a cell whose
// payload carries a fresh slot 4 stops pausing those strategies. Two things
// bound it, both pinned below: the slot is stamped with the newest knowable
// episode's instant and never with the issue instant, and slot 4's time to
// live is 600 seconds — so the pause returns ten minutes after the last LEARN
// resolution whatever the centre keeps publishing. Theses resolve over days,
// so the common case is a produced slot that already reads stale; the
// widening is the ten minutes after a resolution, not a standing state.

use qip_contracts::degradation::{AllocationMode, Capability, Freshness, StrategyClass};
use qip_contracts::policy::{PolicyItem, PolicyPayload, Slot};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_kernel::cycle::Stage;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;

/// Every cycle whitelist the platform journalled, told apart from the
/// episodic issue that now shares its topic by the producer the kernel
/// stamped on the lineage — not by a decode that happened to succeed.
fn whitelist_records(platform: &Platform) -> Result<Vec<WhitelistIssue>> {
    platform
        .replay_journal(&EventFilter::new().topic(Topic::PolicyDistributed))?
        .iter()
        .filter(|envelope| envelope.lineage().producer == "kernel/whitelist")
        .map(|envelope| Ok(envelope.decode::<WhitelistIssue>()?.body))
        .collect()
}

fn memory_object() -> ObjectId {
    ObjectId::from_string("obj-AAA")
}

/// One instrument, because one resolved thesis is all the memory needs.
fn memory_universe() -> Result<qip_financial::universe::Universe> {
    let mut universe = qip_financial::universe::Universe::new();
    universe.insert(
        FinancialObject::builder(
            memory_object(),
            "AAA",
            InstrumentType::CommonStock,
            LiquidityProfile::listed(dec!("1000000"), 5.0),
        )
        .venue(DESK_VENUE)
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("test", start()))
        .build(start())?,
    )?;
    Ok(universe)
}

fn memory_bar(at: Timestamp, open: f64, close: f64) -> Result<SensedRecord> {
    Ok(SensedRecord::Bar(Box::new(Bar {
        object_id: memory_object(),
        venue: DESK_VENUE.to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).ok_or_else(|| Error::numeric("a representable open"))?,
        high: Decimal::from_f64(open.max(close) * 1.002)
            .ok_or_else(|| Error::numeric("a representable high"))?,
        low: Decimal::from_f64(open.min(close) * 0.998)
            .ok_or_else(|| Error::numeric("a representable low"))?,
        close: Decimal::from_f64(close).ok_or_else(|| Error::numeric("a representable close"))?,
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: DataQuality::default(),
    })))
}

/// A price series with a jump two thirds of the way in, so the detectors have
/// something real to find and REASON forms a claim.
fn memory_bars(count: usize) -> Result<Vec<SensedRecord>> {
    let mut price = 100.0_f64;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
        let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
        let open = price;
        price *= 1.0 + noise + jump;
        let at = start().saturating_sub(Duration::from_days((count - i) as i64));
        out.push(memory_bar(at, open, price)?);
    }
    Ok(out)
}

/// Twenty swinging bars up to `horizon`, which move every observable a claim
/// can name far enough that LEARN reaches a verdict.
fn memory_swings(horizon: Timestamp) -> Result<Vec<SensedRecord>> {
    (0..20)
        .map(|i| {
            let (open, close) = if i % 2 == 0 {
                (100.0, 150.0)
            } else {
                (150.0, 100.0)
            };
            memory_bar(
                horizon.saturating_sub(Duration::from_mins((20 - i) * 60)),
                open,
                close,
            )
        })
        .collect()
}

/// A platform whose episodic memory holds one resolved episode, filled the
/// only way one is filled in production: REASON forms a claim, the horizon
/// passes, and LEARN resolves it and remembers it. Returns the platform, the
/// instant the episode became knowable (LEARN's own), and an instant one
/// second later at which policy is issued.
///
/// Mirrored from `qip-kernel`'s `tests/episodic.rs` rather than shared with
/// it, for the reason the whitelist fixture above states: a fixture crate
/// would be a dependency and there is nowhere below both apps to put one.
fn remembering_platform() -> Result<(Platform, Timestamp, Timestamp)> {
    let build = || -> Result<Platform> {
        let config = PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start(), config.seed);
        Platform::new(
            config,
            context,
            qip_observability::Telemetry::silent(),
            memory_universe()?,
            qip_risk::limits::LimitSet::conservative_default(),
        )
    };

    // The horizon is the claim's own, read from a probe run so the resolving
    // cycle below is placed after it rather than at a guessed instant.
    let horizon = {
        let mut probe = build()?;
        probe.observe(memory_bars(120)?);
        probe.run_cycle(start());
        probe
            .predictions()
            .first()
            .ok_or_else(|| Error::invalid("the probe cycle formed no claim"))?
            .proposition
            .resolves_at
    };
    let resolved_at = horizon.saturating_add(Duration::from_mins(1));
    let asked_at = resolved_at.saturating_add(Duration::from_secs(1));

    let mut platform = build()?;
    platform.observe(memory_bars(120)?);
    let first = platform.run_cycle(start());
    assert!(
        !platform.predictions().is_empty(),
        "premise: the first cycle made a claim:\n{}",
        first.summarise()
    );
    platform.observe(memory_swings(horizon)?);
    let second = platform.run_cycle(resolved_at);
    let learn = second
        .stage(Stage::Learn)
        .ok_or_else(|| Error::invalid("learn ran"))?;
    assert!(
        learn.detail.contains("episode(s) remembered"),
        "premise: LEARN did not remember the resolved thesis as an episode, so the digest \
         below would be over an empty memory: {}",
        learn.detail
    );
    Ok((platform, resolved_at, asked_at))
}

#[test]
fn a_cycle_ships_slot_three_stamped_with_the_oldest_open_belief_and_the_halving_returns_when_it_ages()
-> Result<()> {
    // Slot 3 had no producer at all until this change: `pending_policy`
    // assigned nothing to `belief_priors`, so every deployed cell would have
    // read it `unproduced` for ever and halved its size for ever, however
    // hard the centre was reasoning. This test is the production seam — a
    // payload `pending_policy` really built, from a platform that really ran
    // cycles — and it asserts the two things a producer of a §6.2-mapped slot
    // has to get right: that the slot is stamped with the *belief's* instant
    // rather than the shipper's, and that the widening it grants expires on
    // the platform's silence without anyone republishing anything.
    let (mut platform, resolved_at, asked_at) = remembering_platform()?;

    // Premise, and the state every deployed centre shipped: a payload whose
    // slot 3 is unproduced halves the cell. Without this the assertions below
    // would pass on a payload that narrows nothing.
    let unwired = PolicyPayload::unproduced(1, CELL, asked_at);
    assert_eq!(unwired.belief_priors, Slot::unproduced());
    let halved = unwired.narrowing(asked_at).sizing_multiplier();
    assert_eq!(
        unwired
            .narrowing(asked_at)
            .freshness(Capability::BeliefState),
        Freshness::Unavailable,
        "an unproduced slot 3 must read unavailable, or this test proves nothing"
    );

    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 1, "one cell, one payload");
    let (cell, payload) = &pending.payloads[0];
    assert_eq!(cell, CELL);

    let priors = payload.belief_priors.value().ok_or_else(|| {
        Error::invalid("slot 3 shipped unproduced from a platform that has formed a belief")
    })?;
    assert!(
        !priors.priors.is_empty(),
        "slot 3 shipped an empty map, which is a freshness claim with nothing behind it"
    );
    for (subject, confidence) in &priors.priors {
        assert!(
            !subject.is_empty(),
            "a prior keyed by nothing names no subject"
        );
        assert!(
            (0.0..=1.0).contains(confidence),
            "{subject} carries {confidence}, which is not a probability"
        );
    }

    // The instant is the belief's and not the shipper's. This is the whole
    // safety argument: stamped `now`, a platform that stopped reasoning last
    // week would keep every cell at full size for as long as payloads kept
    // being issued.
    assert_eq!(
        payload.belief_priors.produced_at(),
        Some(resolved_at),
        "slot 3 is not stamped with the instant the oldest open belief was formed"
    );
    assert_ne!(
        payload.belief_priors.produced_at(),
        Some(asked_at),
        "slot 3 was stamped with the issue instant"
    );

    // One line per cycle, not one per cell: the beliefs are the platform's.
    assert_eq!(
        pending.beliefs.len(),
        1,
        "one belief state, one line: {:?}",
        pending.beliefs
    );
    assert!(
        pending.beliefs[0].contains("subject(s)")
            && pending.beliefs[0].contains("oldest current belief"),
        "the operator line does not say what shipped: {}",
        pending.beliefs[0]
    );

    // The widening, exactly: a second after the belief was formed the cell no
    // longer halves.
    let narrowing = payload.narrowing(asked_at);
    assert_eq!(
        narrowing.freshness(Capability::BeliefState),
        Freshness::Fresh
    );
    assert_eq!(
        narrowing.sizing_multiplier(),
        halved
            .checked_mul(Decimal::from_int(2))
            .ok_or_else(|| Error::numeric("doubling a multiplier no larger than one"))?,
        "a fresh slot 3 did not lift the halving, so wiring the producer changed nothing"
    );

    // And its bound, measured on the slot alone so the payload's own 300
    // second validity is not what is being read: fresh at 299 seconds past
    // the belief's instant, stale at 301.
    assert_eq!(
        payload.belief_priors.freshness(
            PolicyItem::BeliefPriors,
            resolved_at.saturating_add(Duration::from_secs(299))
        ),
        Freshness::Fresh
    );
    assert_eq!(
        payload.belief_priors.freshness(
            PolicyItem::BeliefPriors,
            resolved_at.saturating_add(Duration::from_secs(301))
        ),
        Freshness::Stale,
        "slot 3 outlived its five-minute time to live, so a platform that stopped reasoning \
         would keep excusing full size"
    );
    assert_eq!(
        payload
            .narrowing(resolved_at.saturating_add(Duration::from_secs(301)))
            .sizing_multiplier(),
        halved,
        "the halving did not return once the priors aged out"
    );

    // The boundary: issuing policy reached no venue and this platform could
    // never reach one.
    assert!(!platform.is_live_capable());
    Ok(())
}
// ---------------------------------------------------------------------------
// The causal digest — the payload's last cognition slot, produced from the
// graph the UNDERSTAND stage's own temporal-precedence writer filled.
// ---------------------------------------------------------------------------

fn lagged_object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

/// Two instruments, because a causal edge needs a cause and an effect.
fn lagged_universe() -> Result<qip_financial::universe::Universe> {
    let mut universe = qip_financial::universe::Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe.insert(
            FinancialObject::builder(
                lagged_object(symbol),
                symbol,
                InstrumentType::CommonStock,
                LiquidityProfile::listed(dec!("5000000"), 3.0),
            )
            .venue(DESK_VENUE)
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())?,
        )?;
    }
    Ok(universe)
}

fn lagged_bar(symbol: &str, at: Timestamp, open: f64, close: f64) -> Result<SensedRecord> {
    Ok(SensedRecord::Bar(Box::new(Bar {
        object_id: lagged_object(symbol),
        venue: DESK_VENUE.to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).ok_or_else(|| Error::numeric("a representable open"))?,
        high: Decimal::from_f64(open.max(close) * 1.002)
            .ok_or_else(|| Error::numeric("a representable high"))?,
        low: Decimal::from_f64(open.min(close) * 0.998)
            .ok_or_else(|| Error::numeric("a representable low"))?,
        close: Decimal::from_f64(close).ok_or_else(|| Error::numeric("a representable close"))?,
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: DataQuality::default(),
    })))
}

/// A deterministic, bounded pseudo-random sequence in roughly `[-scale,
/// scale]` — the same xorshift `qip-kernel/tests/causal_precedence.rs` uses,
/// so the pair that clears the writer's bar there clears it here.
fn lagged_noise(seed: u64, count: usize, scale: f64) -> Vec<f64> {
    let mut state = seed;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let unit = (state % 1_000_000) as f64 / 1_000_000.0;
            (unit - 0.5) * 2.0 * scale
        })
        .collect()
}

fn lagged_bars(symbol: &str, returns: &[f64]) -> Result<Vec<SensedRecord>> {
    let count = returns.len();
    let mut price = 100.0_f64;
    let mut out = Vec::with_capacity(count);
    for (i, log_return) in returns.iter().enumerate() {
        let open = price;
        price *= log_return.exp();
        let at = start().saturating_sub(Duration::from_days((count - i) as i64));
        out.push(lagged_bar(symbol, at, open, price)?);
    }
    Ok(out)
}

/// A platform whose UNDERSTAND stage has written one temporal-precedence
/// edge from its own bar history — the production writer, not a seed.
fn causal_platform() -> Result<(Platform, Timestamp)> {
    let count = 120;
    let cause = lagged_noise(11, count, 0.02);
    let effect_noise = lagged_noise(22, count, 0.004);
    let mut effect = vec![0.0; count];
    for t in 1..count {
        effect[t] = 0.8 * cause[t - 1] + effect_noise[t];
    }
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        qip_observability::Telemetry::silent(),
        lagged_universe()?,
        qip_risk::limits::LimitSet::conservative_default(),
    )?;
    platform.observe(lagged_bars("AAA", &cause)?);
    platform.observe(lagged_bars("BBB", &effect)?);
    platform.run_cycle(start());
    Ok((platform, start().saturating_add(Duration::from_secs(1))))
}

#[test]
fn the_causal_digest_ships_the_edges_the_understand_stage_wrote_stamped_with_the_graphs_own_instant()
-> Result<()> {
    // The end-to-end proof that the slot is produced from the graph the
    // cycle actually filled. Two things this has to get right: that the
    // stamp is the graph's newest absorption rather than the shipper's
    // instant, and that the widening it grants — the causal-stale factor
    // lifted, allocation moved to regime-conditional — expires on the
    // graph's silence without anyone republishing anything.
    let (mut platform, asked_at) = causal_platform()?;

    // Premise one: the production writer put an edge in the graph. Without
    // this the assertions below would pass on a graph that was never filled.
    let graph_updated_at = platform
        .world()
        .causal()
        .last_updated()
        .ok_or_else(|| Error::invalid("premise: the cycle wrote no causal edge"))?;
    let held = platform.world().causal().len();
    assert!(held > 0, "premise: the graph holds no edge");

    // Premise two, and the state every deployed centre shipped: a payload
    // whose causal slot is unproduced narrows the cell and allocates
    // unconditionally.
    let unwired = PolicyPayload::unproduced(1, CELL, asked_at);
    assert_eq!(unwired.causal_digest, Slot::unproduced());
    let narrowed = unwired.narrowing(asked_at);
    assert_eq!(
        narrowed.freshness(Capability::CausalGraph),
        Freshness::Unavailable,
        "an unproduced causal slot must read unavailable, or this test proves nothing"
    );
    assert_eq!(narrowed.allocation_mode(), AllocationMode::Unconditional);
    let floor = narrowed.sizing_multiplier();

    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 1, "one cell, one payload");
    let (cell, payload) = &pending.payloads[0];
    assert_eq!(cell, CELL);

    let digest = payload.causal_digest.value().ok_or_else(|| {
        Error::invalid("the causal slot shipped unproduced from a platform holding an edge")
    })?;
    assert_eq!(
        digest.active_edges.len(),
        held,
        "every non-decayed edge the graph holds is named: {:?}",
        digest.active_edges
    );
    assert!(
        digest
            .active_edges
            .iter()
            .any(|key| key == "obj-AAA->obj-BBB:temporal_precedence"),
        "the edge the writer established is not named as it was established: {:?}",
        digest.active_edges
    );

    // The instant is the graph's and not the shipper's.
    assert_eq!(
        payload.causal_digest.produced_at(),
        Some(graph_updated_at),
        "the causal slot is not stamped with the graph's newest absorption"
    );
    assert_ne!(
        payload.causal_digest.produced_at(),
        Some(asked_at),
        "the causal slot was stamped with the issue instant"
    );

    // One line per cycle, not one per cell: the graph is the platform's.
    assert_eq!(
        pending.causal.len(),
        1,
        "one graph, one line: {:?}",
        pending.causal
    );
    assert!(
        pending.causal[0].contains("active edge(s)")
            && pending.causal[0].contains("newest absorption"),
        "the operator line does not say what shipped: {}",
        pending.causal[0]
    );

    // The widening, exactly: a second after the edge was written the cell
    // no longer narrows on the graph and allocates regime-conditionally.
    let widened = payload.narrowing(asked_at);
    assert_eq!(widened.freshness(Capability::CausalGraph), Freshness::Fresh);
    assert_eq!(
        widened.allocation_mode(),
        AllocationMode::RegimeConditional,
        "a fresh causal slot did not move allocation, so wiring the producer changed nothing"
    );
    assert!(
        widened.sizing_multiplier() > floor,
        "a fresh causal slot did not lift the causal-stale factor: {} against {floor}",
        widened.sizing_multiplier()
    );

    // And past the slot's own time to live the same payload narrows again
    // without anything being republished: the widening expires on the
    // graph's silence, not the shipper's.
    let later = asked_at
        .saturating_add(PolicyItem::CausalDigest.time_to_live())
        .saturating_add(Duration::from_secs(60));
    assert_eq!(
        payload.narrowing(later).sizing_multiplier(),
        floor,
        "a digest older than its time to live must stop excusing the widening"
    );
    assert_eq!(
        payload.narrowing(later).allocation_mode(),
        AllocationMode::Unconditional
    );
    Ok(())
}

#[test]
fn a_platform_whose_graph_has_absorbed_nothing_ships_the_causal_slot_unproduced_and_says_why()
-> Result<()> {
    // The refusal half, and the state of every fresh deployment: no pair
    // has cleared the writer's bar, so the graph is empty and the slot must
    // not be produced — an empty produced list would read at a cell as a
    // fresh graph and lift the narrowing on nothing.
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        qip_observability::Telemetry::silent(),
        memory_universe()?,
        qip_risk::limits::LimitSet::conservative_default(),
    )?;
    assert_eq!(
        platform.world().causal().last_updated(),
        None,
        "premise: the graph has absorbed nothing"
    );
    let asked_at = start().saturating_add(Duration::from_secs(1));
    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    let (_, payload) = &pending.payloads[0];
    assert_eq!(payload.causal_digest, Slot::unproduced());
    assert_eq!(
        payload
            .narrowing(asked_at)
            .freshness(Capability::CausalGraph),
        Freshness::Unavailable
    );
    assert_eq!(pending.causal.len(), 1, "{:?}", pending.causal);
    assert!(
        pending.causal[0].contains("not shipped")
            && pending.causal[0].contains("absorbed no claim"),
        "the operator line does not say why nothing shipped: {}",
        pending.causal[0]
    );
    Ok(())
}

#[test]
fn a_cycle_ships_slot_four_stamped_with_the_memorys_instant_and_the_pause_returns_when_it_ages()
-> Result<()> {
    let (mut platform, resolved_at, asked_at) = remembering_platform()?;

    // Premise, and the state every deployed centre shipped: a payload whose
    // slot 4 is unproduced pauses situational recognition. Without this the
    // assertion further down would pass on a payload that pauses nothing.
    let unwired = PolicyPayload::unproduced(1, CELL, asked_at);
    assert_eq!(unwired.episodic_digest, Slot::unproduced());
    assert!(
        unwired
            .narrowing(asked_at)
            .pauses(StrategyClass::SituationalRecognition),
        "an unproduced slot 4 must pause situational recognition, or this test proves nothing"
    );

    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 1, "one cell, one payload");
    let (cell, payload) = &pending.payloads[0];
    assert_eq!(cell, CELL);

    let digest = payload.episodic_digest.value().ok_or_else(|| {
        Error::invalid("slot 4 shipped unproduced from a platform that remembers")
    })?;
    assert_eq!(
        digest.episodes, 1,
        "the digest did not name the one episode LEARN remembered"
    );
    // The instant is the memory's and not the shipper's. This is the whole
    // safety argument: stamped `now`, a memory that stopped absorbing last
    // week would read fresh at every cell for as long as payloads kept being
    // issued.
    assert_eq!(
        payload.episodic_digest.produced_at(),
        Some(resolved_at),
        "slot 4 is not stamped with the instant the episode became knowable"
    );
    assert_ne!(
        payload.episodic_digest.produced_at(),
        Some(asked_at),
        "slot 4 was stamped with the issue instant"
    );

    // One line per cycle, not one per cell: the memory is the platform's.
    assert_eq!(
        pending.episodic.len(),
        1,
        "one memory, one line: {:?}",
        pending.episodic
    );
    assert!(
        pending.episodic[0].contains("1 episode(s)")
            && pending.episodic[0].contains("newest knowable"),
        "the operator line does not say what shipped: {}",
        pending.episodic[0]
    );

    // The widening, exactly: one second after the resolution the cell no
    // longer pauses situational recognition.
    let narrowing = payload.narrowing(asked_at);
    assert_eq!(
        narrowing.freshness(Capability::EpisodicMemory),
        Freshness::Fresh
    );
    assert!(
        !narrowing.pauses(StrategyClass::SituationalRecognition),
        "a fresh slot 4 did not lift the pause, so wiring the producer changed nothing"
    );

    // And its bound, measured on the slot alone so the payload's own 300
    // second validity is not what is being read: fresh at 599 seconds past
    // the memory's instant, stale at 601.
    assert_eq!(
        payload.episodic_digest.freshness(
            PolicyItem::EpisodicDigest,
            resolved_at.saturating_add(Duration::from_secs(599))
        ),
        Freshness::Fresh
    );
    assert_eq!(
        payload.episodic_digest.freshness(
            PolicyItem::EpisodicDigest,
            resolved_at.saturating_add(Duration::from_secs(601))
        ),
        Freshness::Stale,
        "slot 4 outlived its ten-minute time to live, so a memory that stopped moving would \
         keep excusing the pause"
    );
    assert!(
        payload
            .narrowing(resolved_at.saturating_add(Duration::from_secs(601)))
            .pauses(StrategyClass::SituationalRecognition),
        "the pause did not return once the digest aged out"
    );

    // The boundary: issuing policy reached no venue and this platform could
    // never reach one.
    assert!(!platform.is_live_capable());
    Ok(())
}

// --- the register of unproduced slots, held to what the centre can source ---
//
// `qip-kernel/src/central/whitelist.rs` carries an audit of all twelve §41.5
// items and a stated reason each unproduced one cannot be filled — eight when
// the audit was written, six now. The audit is prose, and prose does not
// fail. This does.
//
// The failure it prevents is specific and has a shape: a slot filled from a
// default, a zero, a constant, or from the centre's own state re-keyed to
// look like an observation — an empty `CausalDigest`, a `RegimeState` read
// off the house's drawdown, a per-instrument tick filed under a venue. Every
// one of those ships as a *produced* slot, and a produced slot is not inert:
// `PolicyItem::capability` maps three of the twelve onto §6.2 rows, so
// producing the belief, causal or episodic slot **widens** what a receiving
// cell may do. The payload is signed and cells size against it, so a
// fabricated slot is a wrong position rather than a wrong log line.
//
// This test is meant to be edited — by whoever produces the next slot, in
// the same change that amends that slot's paragraph in the register. What it
// refuses is a slot appearing while the register still explains why it cannot
// exist. It has done that job twice: it named four and failed when slot 11
// gained a producer, and named five and failed when slot 3 did, which is how
// both amendments came to be written rather than skipped.
#[test]
fn a_shipped_payload_produces_exactly_the_six_slots_the_register_names() -> Result<()> {
    let (mut platform, _resolved_at, asked_at) = remembering_platform()?;
    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 1, "one cell, one payload");
    let (_, payload) = &pending.payloads[0];

    // The premise, asserted before the refusals: this payload came off a
    // producing path. Without it every assertion below would hold on a
    // `PolicyPayload::unproduced`, which is the shape a centre that ships
    // nothing at all emits — and the test would guard nothing.
    for item in [
        PolicyItem::CapitalGrants,
        PolicyItem::RiskEnvelope,
        PolicyItem::CycleWhitelist,
        PolicyItem::EpisodicDigest,
        PolicyItem::BeliefPriors,
    ] {
        assert_eq!(
            payload.freshness(item, asked_at),
            Freshness::Fresh,
            "premise: {} is one of the five the centre really produces fresh, and this payload \
             does not carry it — so the refusals below would hold on a payload carrying nothing",
            item.as_str()
        );
    }

    // Then slot by slot, each naming the reason `whitelist.rs` records, so a
    // fabricated slot fails under the argument it violated rather than under
    // a set comparison that only says a count moved.
    assert!(
        payload.trained_models.value().is_none(),
        "slot 1 shipped a model manifest; the shipping process holds no model state and \
         `register_fit` is reached only from qip-deepbrain"
    );
    assert!(
        payload.compiled_plan.value().is_none(),
        "slot 2 shipped a plan digest; it must equal a sha256 of bytes in a file on the node's \
         disk, and any other digest makes every node refuse every plan as tampering"
    );
    // Slot 3 is produced since this lane, and the paragraph it used to
    // refuse under is amended in `qip-kernel/src/central/whitelist.rs` in the
    // same change. The refusal that stood here was right about the danger — a
    // produced slot 3 doubles every receiving cell's sizing multiplier — and
    // wrong only about there being nothing to key a prior by: `BeliefState`
    // still holds no per-subject prior, and `Platform::pending_episodes`
    // does, keyed by instrument and retained past the cycle that formed it,
    // which is exactly what that paragraph said would have to exist. What
    // replaces the refusal is the narrower assertion: whatever ships is a
    // probability about a named subject, because a slot 3 carrying anything
    // else would still be a number nobody computed.
    let priors = payload
        .belief_priors
        .value()
        .expect("slot 3 shipped unproduced from a platform that has formed a belief");
    assert!(
        !priors.priors.is_empty()
            && priors.priors.iter().all(
                |(subject, confidence)| !subject.is_empty() && (0.0..=1.0).contains(confidence)
            ),
        "slot 3 shipped something that is not a probability about a named subject: {:?}",
        priors.priors
    );
    assert!(
        payload.causal_digest.value().is_none(),
        "slot 5 shipped a causal digest; `qip-api::mesh` has no producer for one — ADR 0054 gave \
         `claim_causal` a second, real caller (`Platform::discover_temporal_precedence`), so the \
         graph is no longer empty by construction, but that changes what a digest *could* say, \
         not whether anything ships one, and nothing does"
    );
    assert!(
        payload.regime_state.value().is_none(),
        "slot 6 shipped a regime; `market_regime` is per subject and answers Crisis from this \
         house's own drawdown, and `RegimeState::confidence` has no source"
    );
    assert!(
        payload.inventory_targets.value().is_none(),
        "slot 10 shipped inventory targets; the centre's targets are its own book (ADR 0008) \
         and `InventoryTargets` has no band field at all"
    );
    // Slot 11 is produced since ADR 0062's follow-on lane, and what it may
    // carry is narrower than the type. The grids stay empty for the reason
    // that used to keep the whole slot unproduced — the centre's grids are
    // keyed by instrument and the slot is keyed by venue, which
    // `feasibility::effective` prefers over the cell's own grid, so a
    // re-keyed grid would replace the right number rather than sit beside
    // it. What it does carry is the withdrawn set, which a cell may only
    // refuse against. This is the assertion that fails if a producer ever
    // starts filling a grid from a fact the centre does not hold.
    let constraints = payload
        .feasibility_constraints
        .value()
        .expect("slot 11 shipped unproduced; the withdrawn set reaches no installed desk");
    assert!(
        constraints.minimum_order.is_empty()
            && constraints.fee_floor.is_empty()
            && constraints.tick.is_empty(),
        "slot 11 shipped a per-venue grid the centre does not hold: {constraints:?}"
    );
    assert!(
        constraints.withdrawn_venues.is_empty(),
        "this fixture withdrew nothing, so an inhabited set is a venue nobody withdrew: {:?}",
        constraints.withdrawn_venues
    );
    assert!(
        payload.adversary_profiles.value().is_none(),
        "slot 12 shipped adversary profiles; no adversary monitor exists to measure one"
    );

    // And the catch-all, read through the accessor a *cell* uses rather than
    // through the values above: whatever the twelve become, the set a payload
    // carries is the six the register names and no other. This is the line
    // that fails if a thirteenth item is added and produced, or if a slot is
    // filled by some route the assertions above do not name. It was four
    // until ADR 0062's follow-on lane produced slot 11 and five until §11.3's
    // lane produced slot 3, and both edits landed in those same changes,
    // which is what this line exists to force.
    let produced: Vec<&'static str> = PolicyItem::all()
        .into_iter()
        .filter(|item| payload.freshness(*item, asked_at) != Freshness::Unavailable)
        .map(|item| item.as_str())
        .collect();
    assert_eq!(
        produced,
        vec![
            "belief_priors",
            "episodic_digest",
            "capital_grants",
            "cycle_whitelist",
            "risk_envelope",
            "feasibility_constraints",
        ],
        "the produced set is not the six the register names; if a producer was added, say so \
         in `qip-kernel/src/central/whitelist.rs` and edit this test in the same change"
    );

    assert!(!platform.is_live_capable());
    Ok(())
}

// --- ADR 0080: slot thirteen, produced for the cell holding the lot ----------

/// The strategy the centre retires below, and the cell that holds none of
/// its lots.
const RETIRING: &str = "retiring-1";
const OTHER_CELL: &str = "tokyo-1";

/// Register a strategy at `CELL` with evidence that passes every gate and
/// walk it to pilot — the rung a decaying strategy is demoted from and then
/// retired at, exactly as `qip-kernel`'s own retirement fixture does it.
fn register_at_pilot(plane: &mut CentralPlane, id: &StrategyId) -> Result<()> {
    let (compiled, program) = compile(id.as_str())?;
    let candidate = StrategyCandidate::new(
        compiled,
        program,
        StrategyFamily::new("mesh-tests")?,
        CELL,
        desk_venue(),
        start(),
    )?
    .with_evidence(full_evidence(id, CELL)?)
    .with_model("microprice-distilled@3")
    .with_evidence_artifacts(vec![
        format!("sha256:holdout-{id}"),
        format!("sha256:shadow-{id}"),
    ]);
    plane.factory_mut().register(candidate)?;
    plane.set_proposal(proposal(id, CELL)?);
    for rung in [
        GateStage::Holdout,
        GateStage::Paper,
        GateStage::Shadow,
        GateStage::Pilot,
    ] {
        let approval = if rung.requires_human_approval() {
            Some(dual_approval(
                id.as_str(),
                start(),
                "every gate check passed with the evidence attached",
            )?)
        } else {
            None
        };
        plane
            .factory_mut()
            .promote(id, approval, "the gate passed", start())?;
    }
    Ok(())
}

/// One order a cell reported sent and the fill the venue confirmed on it,
/// both attributed wholly to `id`.
fn retiring_order_and_fill(
    id: &StrategyId,
    order_id: &str,
    side: BookSide,
    quantity: Decimal,
    price: Decimal,
    at: Timestamp,
) -> (qip_mesh::delta::DeltaOrder, FillRecord) {
    let signed_size = if side == BookSide::Ask {
        quantity
    } else {
        -quantity
    };
    let order = qip_mesh::delta::DeltaOrder {
        order_id: order_id.to_string(),
        strategy: id.clone(),
        object_id: memory_object(),
        venue: desk_venue(),
        side,
        quantity,
        price,
        simulated: true,
        contributors: vec![Contributor {
            strategy: id.clone(),
            signed_size,
            inputs: vec![("book_pressure".to_string(), 1)],
        }],
    };
    let fill = FillRecord {
        order_id: order_id.to_string(),
        object_id: memory_object(),
        venue: desk_venue(),
        side,
        quantity,
        price,
        simulated: true,
        at,
        shares: vec![FillShare {
            strategy: id.clone(),
            quantity,
        }],
    };
    (order, fill)
}

/// A platform whose centre holds one lot — a hundred bought at fifty, at
/// `CELL` — for a strategy it has since retired by decay. Returns the
/// strategy and the instant of its retirement.
/// Slot 1 (ADR 0083 §5): unproduced until a distillate is promoted, then
/// produced from the platform's own promoted set and stamped with the
/// promotion's instant, naming the distillate by the digest a cell checks.
#[test]
fn the_trained_models_slot_ships_unproduced_until_a_distillate_is_promoted_and_then_names_it_by_the_cells_digest()
-> Result<()> {
    use qip_ai::registry::ModelRegistry;
    use qip_kernel::central::models::register_fit;
    use qip_strategy::model::DistilledModel;
    use qip_training::dataset::TrainingDataset;
    use qip_training::job::TrainingSpec;
    use qip_training::local::{LocalTrainer, ModelFamily, SkillPolicy};
    use qip_training::serve::InTreeProvider;

    let config = PlatformConfig::default();
    let context = Context::new(Arc::new(ManualClock::new(start())), config.seed);
    let mut platform = Platform::new_serving(
        config,
        context,
        qip_observability::Telemetry::silent(),
        qip_financial::universe::Universe::new(),
        qip_risk::limits::LimitSet::conservative_default(),
        Box::new(InTreeProvider),
    )?;
    let asked_at = start().saturating_add(Duration::from_hours(2));

    // Before any promotion: the slot ships unproduced and the line says why.
    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 1, "one cell, one payload");
    assert_eq!(pending.payloads[0].1.trained_models, Slot::unproduced());
    assert_eq!(pending.models.len(), 1, "one line per cycle");
    assert!(
        pending.models[0].starts_with("trained models: not shipped"),
        "{}",
        pending.models[0]
    );

    // A real fit, registered through the same seam the deep brain uses, so
    // the card's evaluation is the fit's own and not asserted here.
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    let mut times = Vec::new();
    for i in 0..200usize {
        let a = (i as f64 * 0.37).sin();
        let b = (i as f64 * 0.11).cos();
        let residual = ((i * 7919) % 13) as f64 / 13.0 * 0.02 - 0.01;
        rows.push(vec![a, b]);
        targets.push(0.5 * a - 0.25 * b + 0.1 + residual);
        times.push(start().saturating_add(Duration::from_mins(i as i64)));
    }
    let data = TrainingDataset::new(
        "mesh-serving-data",
        vec!["a".to_string(), "b".to_string()],
        rows,
        targets,
        times,
    )?;
    let spec = TrainingSpec::new(
        "bar-linear-mesh",
        "0.1.0",
        "mesh-tests",
        data.name(),
        ModelFamily::Linear { ridge: 1e-6 },
    )
    .with_holdout(0.25);
    let teacher = LocalTrainer::new().fit(&spec, &data, start())?;
    let mut registry = ModelRegistry::new();
    let registration = register_fit(
        &mut registry,
        &teacher,
        &SkillPolicy::default(),
        "mesh-tests",
        start(),
    )?;
    tested(&mut registry, &teacher)?;
    // ADR 0436: a training-pipeline candidate is promoted only out of a
    // completed simulation or paper trial.
    for round in 1..=i64::from(qip_ai::registry::MIN_TRIAL_ROUNDS) {
        registry.record_trial_round(
            &registration.reference,
            qip_ai::registry::TrialVenue::Paper,
            "staged by the test",
            start().saturating_add(Duration::from_secs(round)),
        )?;
    }
    assert!(
        registration.passed,
        "premise: the fit cleared the skill bar"
    );
    let student = DistilledModel::linear("bar-linear-mesh", 0.1, vec![0.5, -0.25])?;
    let promoted_at = start().saturating_add(Duration::from_hours(1));
    let artifact = InTreeProvider::pack(&teacher)?;
    // A promotion names the desk that made it (MODEL-057); an unnamed one
    // is refused before anything is journalled.
    platform.name_model_desk("mesh-tests/model-desk")?;
    clear_student(&mut registry, &artifact, &student, promoted_at)?;
    platform.promote_model(&mut registry, &artifact, Some(&student), &[], promoted_at)?;
    assert_ne!(
        student.digest(),
        artifact.digest,
        "premise: the cell's digest is not the artifact's"
    );

    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    let (_, payload) = &pending.payloads[0];
    let manifest = payload
        .trained_models
        .value()
        .ok_or_else(|| Error::invalid("slot 1 shipped unproduced from a platform that promoted"))?;
    assert_eq!(
        manifest.models.get(student.name()),
        Some(&qip_contracts::policy::ModelManifest::digest_of(
            &student.digest()
        )),
        "the manifest does not name the distillate by the digest `Cell::check_models_promoted` compares"
    );
    // Stamped with the promotion's instant and not the shipper's: a
    // manifest that stopped changing last week must read that old at every
    // cell.
    assert_eq!(payload.trained_models.produced_at(), Some(promoted_at));
    assert_ne!(payload.trained_models.produced_at(), Some(asked_at));
    assert!(
        pending.models[0].starts_with("trained models: shipped 1 distillate(s)"),
        "{}",
        pending.models[0]
    );
    // MODEL-037: the line the shipper journals names the Model Pack the
    // manifest was produced from and what it superseded, so "which version
    // of the promoted set was this cell told about" is answered on the
    // shipping path itself rather than by replaying promotion records.
    let pack = platform
        .model_pack()
        .ok_or_else(|| Error::invalid("a platform that promoted holds no model pack"))?;
    assert!(
        pending.models[0].contains(&format!(
            "model pack {} supersedes nothing (+1 added, 0 kept, -0 removed)",
            &pack.id[..12]
        )),
        "{}",
        pending.models[0]
    );
    Ok(())
}

fn platform_with_a_retired_lot() -> Result<(Platform, StrategyId, Timestamp)> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        qip_observability::Telemetry::silent(),
        memory_universe()?,
        qip_risk::limits::LimitSet::conservative_default(),
    )?;
    let id = StrategyId::new(RETIRING);
    register_at_pilot(platform.central_mut(), &id)?;
    let (order, fill) = retiring_order_and_fill(
        &id,
        "ord-retiring-1",
        BookSide::Ask,
        dec!("100"),
        dec!("50"),
        start(),
    );
    let ingestion = platform.ingest_cell_report(
        qip_kernel::central::CellReport::new(CELL, start())
            .with_orders(vec![order])
            .with_fills(vec![fill]),
        start(),
    )?;
    assert!(
        ingestion.settlement.refused.is_empty(),
        "premise: the fill did not settle: {:?}",
        ingestion.settlement.refused
    );
    // Decay demotes it off capital; ninety days of the same retires it.
    let decayed = || good_returns(11, 60, -0.0002);
    let demoted_at = start().saturating_add(Duration::from_days(60));
    platform.learn_from_cells(
        &[qip_kernel::central::CellOutcome::new(
            id.clone(),
            CELL,
            demoted_at,
            decayed(),
        )],
        demoted_at,
    )?;
    let retired_at = demoted_at.saturating_add(Duration::from_days(90));
    platform.learn_from_cells(
        &[qip_kernel::central::CellOutcome::new(
            id.clone(),
            CELL,
            retired_at,
            decayed(),
        )],
        retired_at,
    )?;
    assert_eq!(
        platform.central().factory().stage_of(&id),
        GateStage::Retired,
        "premise: sustained decay did not retire the strategy"
    );
    Ok((platform, id, retired_at))
}

#[test]
fn a_cycle_ships_the_cell_holding_a_retired_lot_its_disposition_and_no_other_cell_one() -> Result<()>
{
    // Before this, `scheduled_unwinds` listed the orphan and no payload
    // carried it: §35.2's "never orphaned silently" was met at the record
    // and unmet at the book. This is the production seam — a payload
    // `pending_policy` really built from a platform that really retired a
    // strategy holding a lot — and it asserts the three things a producer of
    // this slot has to get right: it reaches the cell holding the lot, it
    // reaches no other cell, and it is under the signature the cell verifies.
    use qip_contracts::policy::Dispositions;
    use qip_edge::VerifiedPolicy;

    let (mut platform, id, retired_at) = platform_with_a_retired_lot()?;
    let asked_at = retired_at.saturating_add(Duration::from_mins(1));
    let instrument = memory_object().as_str().to_string();
    // Premise: the centre lists the orphan, at `CELL` and nowhere else.
    let listed = platform.central().scheduled_unwinds();
    assert_eq!(
        listed
            .get(&id)
            .and_then(|lots| lots.get(&format!("{CELL}/{instrument}"))),
        Some(&dec!("-100")),
        "premise: the retirement did not schedule the lot: {listed:?}"
    );

    let pending = qip_api::mesh::pending_policy(
        &mut platform,
        [CELL.to_string(), OTHER_CELL.to_string()].into_iter(),
        None,
        asked_at,
    );
    assert_eq!(pending.payloads.len(), 2, "two cells, two payloads");
    let payload_for = |cell: &str| -> Result<&PolicyPayload> {
        pending
            .payloads
            .iter()
            .find(|(named, _)| named == cell)
            .map(|(_, payload)| payload)
            .ok_or_else(|| Error::not_found(format!("the payload for {cell}")))
    };

    let here = payload_for(CELL)?;
    let dispositions = here.dispositions.value().ok_or_else(|| {
        Error::invalid("slot thirteen shipped unproduced to the cell holding the retired lot")
    })?;
    assert_eq!(dispositions.len(), 1, "{dispositions:?}");
    assert_eq!(
        dispositions
            .unwinds
            .get(&id)
            .and_then(|lots| lots.get(&instrument)),
        Some(&dec!("-100")),
        "the slot does not name the lot by strategy and instrument: {dispositions:?}"
    );
    assert_eq!(
        here.freshness(PolicyItem::Dispositions, asked_at),
        Freshness::Fresh,
        "the slot is not stamped with the instant the books were read"
    );

    let there = payload_for(OTHER_CELL)?;
    assert!(
        there.dispositions.is_unproduced(),
        "a cell holding none of the strategy's lots was shipped a disposition: {:?}",
        there.dispositions
    );
    assert_eq!(
        there.freshness(PolicyItem::Dispositions, asked_at),
        Freshness::Unavailable
    );

    // One line, for the one cell that received the slot.
    assert_eq!(pending.dispositions.len(), 1, "{:?}", pending.dispositions);
    assert!(
        pending.dispositions[0].starts_with(&format!("dispositions for {CELL}: 1 lot(s)")),
        "the line does not say which cell and how many: {}",
        pending.dispositions[0]
    );

    // Signed, sent as bytes, verified at a cell: the slot survives the wire
    // and the signature covers it, so a disposition altered in flight fails
    // verification rather than being applied.
    let key = ENVELOPE_KEY.as_bytes();
    let signed = here.clone().signed(key)?;
    let wire = serde_json::to_string(&signed)
        .map_err(|error| Error::invalid(format!("serialising the payload: {error}")))?;
    assert!(
        wire.contains("\"dispositions\":"),
        "the produced slot is not on the wire: {wire}"
    );
    let decoded: PolicyPayload = serde_json::from_str(&wire)
        .map_err(|error| Error::invalid(format!("decoding the payload: {error}")))?;
    let verified = VerifiedPolicy::verify(decoded, key, CELL, asked_at)?;
    assert_eq!(verified.payload().dispositions.value(), Some(dispositions));

    let mut tampered = signed.clone();
    let mut lots = BTreeMap::new();
    lots.insert(instrument.clone(), dec!("-1000"));
    let mut unwinds = BTreeMap::new();
    unwinds.insert(id.clone(), lots);
    tampered.dispositions = Slot::produced(Dispositions { unwinds }, asked_at);
    assert!(
        VerifiedPolicy::verify(tampered, key, CELL, asked_at).is_err(),
        "a disposition altered after signing still verifies at the cell"
    );
    Ok(())
}

// --- ADR 0110: the class keys, end to end over real sockets -------------------

/// With the API signing under ADR 0110's class keys, a cell holding only the
/// trust bundle verifies the cycle's payload and the operator's halt, and a
/// cell still on the shared key refuses both. Real sockets, real P-256
/// signatures, and the kill switch the console trips.
///
/// Mutation: make `MeshBackbone::dispatch_policy` ignore `signers` (sign
/// with `policy_key` whenever one is present) and the bundle cell refuses
/// the payload; make `broadcast_halt` sign under the policy signer and the
/// bundle cell refuses the halt. Either fails this.
#[test]
fn a_backbone_signing_under_the_class_keys_is_verified_by_a_bundle_cell_and_refused_by_a_shared_key_cell()
-> Result<()> {
    use qip_contracts::trust::{ArtefactClass, ArtefactSigner, TrustBundle, TrustedKey};
    use qip_transport::trust::{BundleVerifier, LocalSigner};

    let rig = rig(64)?;
    let policy = Arc::new(LocalSigner::generate(
        ArtefactClass::Policy,
        "test/policy/1",
    )?);
    let halt = Arc::new(LocalSigner::generate(ArtefactClass::Halt, "test/halt/1")?);
    let envelope = LocalSigner::generate(ArtefactClass::Envelope, "test/envelope/1")?;
    let bundle = TrustBundle::new(
        [policy.as_ref(), halt.as_ref(), &envelope]
            .into_iter()
            .map(|signer| TrustedKey {
                class: signer.class(),
                key_version: signer.key_version().to_string(),
                public_key: signer.public_key_hex(),
                not_after: Timestamp::from_secs(4_000_000_000),
            })
            .collect(),
        std::collections::BTreeSet::new(),
    )?;
    rig.mesh
        .lock()
        .map_err(|_| Error::unavailable("the mesh lock is poisoned"))?
        .sign_with(qip_api::mesh::PolicySigners {
            policy: policy.clone(),
            halt: halt.clone(),
        });

    let mut bundle_cell = PolicyDownlink::connect_trusted(
        DownlinkConfig::new(
            CELL,
            mesh_config("policy-bundle", &format!("http://{}", rig.cell_peer)),
        ),
        qip_edge::TrustRoot::bundle(BundleVerifier::new(bundle)),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
    )?;
    let mut shared_cell = policy_downlink(&rig, "policy-shared")?;

    run_cycle(&rig)?;
    let response = rig
        .api
        .handle(&request(Method::Post, "/api/v1/kill-switch"));
    assert_eq!(response.status, 200);

    let bundle_batch = bundle_cell.poll(at(Duration::from_secs(5)))?;
    // Premise: the bundle cell received frames at all, so an empty refusal
    // list below is not an empty inbox.
    assert_eq!(bundle_batch.verified.len(), 1, "{bundle_batch:?}");
    assert_eq!(bundle_batch.halts.len(), 1, "{bundle_batch:?}");
    assert!(
        bundle_batch.refused.is_empty(),
        "{:?}",
        bundle_batch.refused
    );

    let shared_batch = shared_cell.poll(at(Duration::from_secs(5)))?;
    assert!(shared_batch.verified.is_empty() && shared_batch.halts.is_empty());
    assert!(
        !shared_batch.refused.is_empty()
            && shared_batch
                .refused
                .iter()
                .all(|refusal| refusal.reason.contains("trust bundle")),
        "a shared-key cell did not refuse the asymmetric frames by name: {:?}",
        shared_batch.refused
    );
    Ok(())
}

/// R12-CAPITAL-4088 on the binary path: the grant the centre's plane issues
/// carries the liquidity and leverage bounds, `pending_capital` and the
/// mesh dispatch carry them to the cell's capital inbox, and the cell's own
/// downlink verifies them under the trust root — so the bounds the cell
/// enforces are the ones the two approvers' grant was signed over. A copy
/// whose participation bound was widened in transit does not verify.
///
/// Mutation: drop the `with_exposure` call from `EnvelopeIssuer::issue` —
/// the verified envelope carries no bounds and the first assertion fails.
#[test]
fn the_plane_issued_grant_reaches_the_cells_downlink_with_its_exposure_bounds_signed() -> Result<()>
{
    let centre = rig(64)?;
    let grant = {
        let mut platform = centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        grant_the_desk(platform.central_mut())?
    };
    let issued = grant
        .exposure()
        .cloned()
        .ok_or_else(|| Error::not_found("exposure bounds on the issued grant"))?;
    assert_eq!(
        issued.max_participation_bp,
        qip_capital::DEFAULT_MAX_PARTICIPATION_BP
    );
    assert_eq!(issued.max_leverage, qip_capital::DEFAULT_MAX_LEVERAGE);
    assert_eq!(
        issued.capital,
        grant.gross_limit(),
        "the leverage is measured on the capital the grant was sized at"
    );

    // The pending set the cycle route builds, dispatched through the mesh.
    let pending = {
        let platform = centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        qip_api::mesh::pending_capital(&platform, at(Duration::from_secs(30)))
    };
    assert_eq!(pending.len(), 1, "premise: the plane offers the one grant");
    let dispatched = centre
        .mesh
        .lock()
        .map_err(|_| Error::invalid("the mesh lock is poisoned"))?
        .dispatch(pending, at(Duration::from_secs(30)));
    assert_eq!(dispatched.delivered, 1, "{dispatched:?}");

    let mut downlink = CapitalDownlink::connect(
        DownlinkConfig::new(
            CELL,
            mesh_config("downlink", &format!("http://{}", centre.cell_peer)),
        ),
        ENVELOPE_KEY.as_bytes(),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
    )?;
    let batch = downlink.poll(at(Duration::from_secs(60)))?;
    assert_eq!(batch.verified.len(), 1, "{:?}", batch.refused);
    let verified = &batch.verified[0];
    assert_eq!(verified.exposure(), Some(&issued));
    // The cell's check reads those bounds: a quarter of the visible side is
    // the most one order may ask for.
    let used = Utilisation::default();
    assert!(
        verified
            .check_exposure(dec!("25"), dec!("100"), dec!("2500"), &used)
            .is_ok()
    );
    assert!(
        verified
            .check_exposure(dec!("26"), dec!("100"), dec!("2600"), &used)
            .is_err()
    );

    // Widened in transit, on a second rig so the dispatch is not deduplicated
    // against the honest copy: same signature, different payload, refused.
    let tampered: CapitalEnvelope = serde_json::from_str(
        &serde_json::to_string(&grant)
            .map_err(|e| Error::invalid(e.to_string()))?
            .replace(
                "\"max_participation_bp\":2500",
                "\"max_participation_bp\":10000",
            ),
    )
    .map_err(|e| Error::invalid(e.to_string()))?;
    assert_eq!(
        tampered
            .exposure()
            .map(|bounds| bounds.max_participation_bp),
        Some(10_000),
        "premise: the edit took"
    );
    let other = rig(64)?;
    let dispatched = other
        .mesh
        .lock()
        .map_err(|_| Error::invalid("the mesh lock is poisoned"))?
        .dispatch(
            vec![PendingGrant {
                cell: CELL.to_string(),
                envelope: tampered,
            }],
            at(Duration::from_secs(30)),
        );
    assert_eq!(dispatched.delivered, 1, "{dispatched:?}");
    let mut downlink = CapitalDownlink::connect(
        DownlinkConfig::new(
            CELL,
            mesh_config("downlink-tampered", &format!("http://{}", other.cell_peer)),
        ),
        ENVELOPE_KEY.as_bytes(),
        Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
        sleeper(),
    )?;
    let batch = downlink.poll(at(Duration::from_secs(60)))?;
    assert!(
        batch.verified.is_empty() && batch.refused.len() == 1,
        "a widened bound verified at the cell: {:?}",
        batch.refused
    );
    Ok(())
}

/// The failure this prevents: `signing::configure` refused the shared key
/// after its removal date only at start-up, so an API started on the last
/// permitted day kept signing payloads and halts under it for as long as it
/// stayed up. Mutation: make `MeshBackbone::shared_key_at` return the key
/// without consulting `refuse_shared_key_after_removal` and both dispatches
/// after the date are signed and sent; this fails.
#[test]
fn a_running_backbone_stops_signing_with_the_shared_key_at_its_removal_date() -> Result<()> {
    let before = Timestamp::from_civil(2027, 1, 31);
    let after = Timestamp::from_civil(2027, 2, 1);
    let pending = |at: Timestamp| qip_api::mesh::PendingPolicy {
        payloads: vec![(CELL.to_string(), PolicyPayload::unproduced(1, CELL, at))],
        ..qip_api::mesh::PendingPolicy::default()
    };

    // A backbone nobody told its deployment is held to the date.
    let rig = rig(64)?;
    let mut mesh = rig
        .mesh
        .lock()
        .map_err(|_| Error::unavailable("the mesh lock is poisoned"))?;
    // Premise: the day before, the same backbone signs and sends both.
    let sent = mesh.dispatch_policy(pending(before), before);
    assert_eq!(sent.sent, 1, "{sent:?}");
    assert_eq!(mesh.broadcast_halt("drill", before).sent, 1);

    let refused = mesh.dispatch_policy(pending(after), after);
    assert_eq!(refused.sent, 0, "a payload went out under the retired key");
    assert!(
        refused
            .errors
            .iter()
            .any(|error| error.contains(qip_transport::trust::SHARED_KEY_REMOVED_AFTER)),
        "the refusal does not name the date: {refused:?}"
    );
    let halt = mesh.broadcast_halt("drill", after);
    assert_eq!(halt.sent, 0, "a halt went out under the retired key");
    assert!(
        halt.errors
            .iter()
            .any(|error| error.contains("QIP_ARTEFACT_SIGNER=kms")),
        "the refusal does not say what to set instead: {halt:?}"
    );

    // A deployed backbone, as `main` binds it outside `local`: the same.
    mesh.bind_shared_key_to(qip_core::deployment::Deployment::Dev);
    assert_eq!(mesh.broadcast_halt("drill", after).sent, 0);

    // `local` keeps the key, mirroring the start-up rule exactly.
    mesh.bind_shared_key_to(qip_core::deployment::Deployment::Local);
    assert_eq!(mesh.dispatch_policy(pending(after), after).sent, 1);
    assert_eq!(mesh.broadcast_halt("drill", after).sent, 1);
    Ok(())
}

/// R12-CAPITAL-10098 (ADR 0407): the centre's hedge narrowing reaches the
/// cell over the real socket, signed under the envelope key the cell checks,
/// with the target the plane derived from the cell's own stated book, and is
/// sent once.
///
/// Until this producer existed `PolicyCourier::send_hedge` had no caller, so
/// a hedge plan could not leave the centre however it was decided. Premise
/// first: the cell's statement and the settled book agree on the instrument
/// and its venue is granted, so the target below is the rule's and not an
/// accident of a disputed book.
#[test]
fn a_hedge_narrowing_the_plane_derives_from_a_cells_book_reaches_the_cell_signed_and_is_sent_once()
-> Result<()> {
    use qip_api::mesh::PendingPolicy;
    use qip_contracts::HedgePlan;
    use qip_contracts::control::{
        Exposure, HedgeInstrument, HedgeLiquidity, HedgePlanFields, HedgeRollback, HedgeSide,
    };
    use qip_contracts::wire::AdvisoryPosition;

    let rig = rig(64)?;
    {
        let mut platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        grant_the_desk(platform.central_mut())?;
    }
    let mut stated = delta(1);
    for order in &mut stated.orders {
        order.venue = desk_venue();
    }
    for fill in &mut stated.fills {
        fill.venue = desk_venue();
    }
    stated.positions = vec![AdvisoryPosition {
        object_id: ObjectId::from_string("ACME"),
        venue: desk_venue(),
        quantity: Decimal::from_int(60),
    }];
    stated.positions_as_of = 1;
    assert!(
        uplink(&rig, "uplink-hedge")?
            .publish(stated, start())?
            .is_delivered()
    );
    let cycle = run_cycle(&rig)?;
    assert_eq!(cycle["mesh"]["drained"]["absorbed"], 1, "{cycle}");

    let plan = HedgePlan::new(HedgePlanFields {
        schema_version: 1,
        plan_id: "hedge-plan-1".to_string(),
        exposures: vec![Exposure {
            risk_factor: "equity-beta".to_string(),
            amount: Decimal::from_int(6_000),
        }],
        scenarios_protected: vec!["credit-crisis-2008".to_string()],
        instruments: vec![HedgeInstrument {
            instrument: "ACME".to_string(),
            venue: desk_venue(),
            side: HedgeSide::Sell,
            quantity: Decimal::from_int(30),
        }],
        cost: Decimal::from_int(10),
        liquidity: HedgeLiquidity {
            max_adv_share_bp: 5,
            time_to_exit: Duration::from_hours(1),
        },
        rollback: HedgeRollback {
            trigger: "equity beta below 0.2".to_string(),
            steps: vec!["buy back ACME".to_string()],
        },
    })?;
    let now = at(Duration::from_secs(5));
    let distribution = {
        let platform = rig
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        let book = platform
            .central()
            .advisory_book(CELL)
            .ok_or_else(|| Error::not_found("the cell's stated book"))?;
        assert!(
            book.disagreements.is_empty(),
            "premise: the statement agrees with the settled book: {:?}",
            book.disagreements
        );
        platform
            .central()
            .hedge_narrowings(&plan, start(), [CELL], now)
    };
    assert_eq!(distribution.narrowings.len(), 1, "{:?}", distribution.lines);
    let pending = || PendingPolicy {
        hedges: distribution
            .narrowings
            .iter()
            .map(|narrowing| (narrowing.cell.clone(), narrowing.clone()))
            .collect(),
        ..PendingPolicy::default()
    };

    let mut downlink = policy_downlink(&rig, "policy-hedge")?;
    let first = rig
        .mesh
        .lock()
        .map_err(|_| Error::invalid("the mesh lock is poisoned"))?
        .dispatch_policy(pending(), now);
    assert_eq!(first.hedges_sent, 1, "{:?}", first.errors);
    let again = rig
        .mesh
        .lock()
        .map_err(|_| Error::invalid("the mesh lock is poisoned"))?
        .dispatch_policy(pending(), now);
    assert_eq!(
        again.hedges_sent, 0,
        "a narrowing the cell already holds was sent again, to be refused as at-or-behind"
    );

    let batch = downlink.poll(at(Duration::from_secs(6)))?;
    assert!(batch.refused.is_empty(), "{:?}", batch.refused);
    assert_eq!(batch.hedges.len(), 1, "one narrowing, delivered once");
    let hedge = &batch.hedges[0];
    assert_eq!(hedge.plan_id(), "hedge-plan-1");
    let target = hedge
        .targets()
        .first()
        .ok_or_else(|| Error::not_found("a target"))?;
    assert_eq!(target.venue, desk_venue());
    assert_eq!(target.object_id.as_str(), "ACME");
    assert_eq!(
        target.target_net,
        Decimal::from_int(30),
        "the cell holds 60 and the plan sells 30 of it"
    );
    Ok(())
}

// --- attested operator presence (ADR 0120) ----------------------------------
//
// R12-GOV-6125 and R12-CAPITAL-4088 at the composition root's own route.
// These play the authenticator: a P-256 key generated here, a WebAuthn
// assertion signed with `ring` over the challenge `POST /operator-challenges`
// issued. Nothing in them reaches past the route — the verifier, the authority
// check, the kernel's dual approval and the plane's issue all run as served.

// A test fixture may panic: the panic is the failure report.
#[allow(clippy::expect_used, clippy::panic)]
mod attested {
    use super::*;
    use qip_api::presence::{
        ASSERTION_HEADER, CHALLENGE_HEADER, OperatorPresence, PresenceSettings,
    };
    use qip_core::hash::{sha256, to_hex};
    use qip_tls::ring::rand::SystemRandom;
    use qip_tls::ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    const RP_ID: &str = "console.example.test";
    const ORIGIN: &str = "https://console.example.test";
    /// Thirty-two bytes, hex: the floor `OperatorPresence::new` accepts.
    const CHALLENGE_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    const GRANT_BODY: &str =
        r#"{"rationale":"the pilot gate passed and the allocator sized it inside the budget"}"#;
    const COUNTER_BODY: &str =
        r#"{"rationale":"reviewed the allocation and the pilot evidence independently"}"#;

    pub(super) struct Authenticator {
        pub subject: &'static str,
        key: EcdsaKeyPair,
        rng: SystemRandom,
    }

    impl Authenticator {
        pub(super) fn new(subject: &'static str) -> Self {
            let rng = SystemRandom::new();
            let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
                .expect("a P-256 key generates");
            let key =
                EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, document.as_ref(), &rng)
                    .expect("the generated key parses");
            Self { subject, key, rng }
        }

        pub(super) fn public_hex(&self) -> String {
            to_hex(self.key.public_key().as_ref())
        }

        /// The assertion header for `sign` (the challenge's 32 bytes, hex),
        /// with `flags` in authenticatorData — `0x05` is present and verified.
        pub(super) fn assert(&self, sign_hex: &str, flags: u8) -> String {
            let sign = qip_core::hash::from_hex(sign_hex).expect("the challenge is hex");
            let client = format!(
                r#"{{"type":"webauthn.get","challenge":"{}","origin":"{ORIGIN}"}}"#,
                base64url(&sign)
            );
            let mut data = sha256(RP_ID.as_bytes()).to_vec();
            data.push(flags);
            data.extend_from_slice(&[0, 0, 0, 1]);
            let mut signed = data.clone();
            signed.extend_from_slice(&sha256(client.as_bytes()));
            let signature = self
                .key
                .sign(&self.rng, &signed)
                .expect("the authenticator signs");
            format!(
                "{}.{}.{}.{}",
                to_hex(&data),
                to_hex(client.as_bytes()),
                to_hex(signature.as_ref()),
                self.subject
            )
        }
    }

    fn base64url(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |a, (i, b)| a | (u32::from(*b) << (16 - 8 * i)));
            for i in 0..=chunk.len() {
                out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
        }
        out
    }

    /// An enrolment directory: each `(level, authenticator)` written as
    /// `<dir>/<level>/<subject>` holding the public point, as ADR 0120
    /// decision 1 lays it out.
    pub(super) fn enrol(label: &str, people: &[(&str, &Authenticator)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qip-api-operator-keys-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (level, person) in people {
            let level_dir = dir.join(level);
            std::fs::create_dir_all(&level_dir).expect("the enrolment directory is writable");
            std::fs::write(level_dir.join(person.subject), person.public_hex())
                .expect("the enrolment file is writable");
        }
        dir
    }

    pub(super) fn presence(dir: &std::path::Path) -> Arc<OperatorPresence> {
        let settings = PresenceSettings {
            keys_dir: Some(dir.display().to_string()),
            challenge_key_hex: Some(CHALLENGE_KEY.to_string()),
            rp_id: Some(RP_ID.to_string()),
            origin: Some(ORIGIN.to_string()),
        };
        Arc::new(
            settings
                .assemble()
                .expect("a complete configuration assembles")
                .expect("a complete configuration enrols someone"),
        )
    }

    fn grant_path() -> String {
        format!("/api/v1/strategies/{DESK}/capital-grants")
    }

    /// Ask the route for a challenge for `body` at the grant path.
    pub(super) fn challenge(api: &Api, body: &str) -> Result<serde_json::Value> {
        let mut asked = request(Method::Post, "/api/v1/operator-challenges");
        asked.body = format!(
            r#"{{"path":"{}","body_sha256":"{}"}}"#,
            grant_path(),
            to_hex(&sha256(body.as_bytes()))
        )
        .into_bytes();
        let response = api.handle(&asked);
        let json = body_json(&response)?;
        assert_eq!(response.status, 200, "{json}");
        Ok(json)
    }

    /// The signature request, carrying `challenge` and `assertion`.
    pub(super) fn signed(body: &str, challenge: &str, assertion: &str) -> Request {
        let mut sent = request(Method::Post, &grant_path());
        sent.body = body.as_bytes().to_vec();
        sent.headers
            .insert(CHALLENGE_HEADER.to_string(), challenge.to_string());
        sent.headers
            .insert(ASSERTION_HEADER.to_string(), assertion.to_string());
        sent
    }

    fn text(json: &serde_json::Value, key: &str) -> String {
        json.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// One attested signature by `person` on `body`, through both routes.
    pub(super) fn sign_grant(api: &Api, person: &Authenticator, body: &str) -> Result<Response> {
        let issued = challenge(api, body)?;
        let assertion = person.assert(&text(&issued, "sign"), 0x05);
        Ok(api.handle(&signed(body, &text(&issued, "header"), &assertion)))
    }

    /// R12-GOV-6125: a capital-class intent attested by a key enrolled at
    /// `operational` is refused at the shipped route — it verifies, and its
    /// enrolled ceiling does not permit the class — while the same act by a
    /// key enrolled at `capital` is admitted and takes the first signature.
    ///
    /// Mutations this was run against (record in the lane file): the route's
    /// `check_attested` call removed from `OperatorPresence::attest`; the
    /// enrolment level mapping `operational` to `Capital`.
    #[test]
    fn a_capital_grant_attested_by_an_operational_key_is_refused_and_by_a_capital_key_admitted()
    -> Result<()> {
        let operational = Authenticator::new("omar.ops");
        let alice = Authenticator::new("alice.chen");
        let dir = enrol(
            "authority",
            &[("operational", &operational), ("capital", &alice)],
        );
        let centre = rig(64)?;
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            register_the_desk_at_pilot(platform.central_mut())?;
        }
        let api = centre.api.with_operator_presence(presence(&dir));

        // Premise: the challenge states the capital-class terms the
        // authenticator signs, at the cell the allocator sizes.
        let issued = challenge(&api, GRANT_BODY)?;
        let terms = issued
            .get("terms")
            .ok_or_else(|| Error::not_found("terms"))?;
        assert_eq!(text(terms, "action_class"), "capital", "{issued}");
        assert_eq!(
            text(terms, "opportunity"),
            format!("capital:{DESK}@{CELL}"),
            "{issued}"
        );

        // The operational key: a valid assertion over a fresh challenge,
        // refused on authority alone.
        let response = sign_grant(&api, &operational, GRANT_BODY)?;
        let json = body_json(&response)?;
        assert_eq!(response.status, 403, "{json}");
        let refusal = json.to_string();
        assert!(
            refusal.contains("requires authority level capital")
                && refusal.contains("only operational is available"),
            "the refusal must name the authority, not some earlier check: {refusal}"
        );

        // The capital key: admitted, and the signer recorded is the enrolled
        // person, not the bearer token's role subject.
        let response = sign_grant(&api, &alice, GRANT_BODY)?;
        let json = body_json(&response)?;
        assert_eq!(response.status, 200, "{json}");
        assert_eq!(
            text(&json, "outcome"),
            "awaiting_countersignature",
            "{json}"
        );
        assert_eq!(text(&json, "approver"), "alice.chen", "{json}");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    /// R12-CAPITAL-4088 from the composition root's route: two people with
    /// capital keys sign, the plane issues, and the grant it holds and
    /// dispatches carries all five bounds — gross and order limits, the loss
    /// budget, liquidity and leverage (exposure), and the drawdown stop — and
    /// the cell's downlink verifies that same envelope.
    #[test]
    fn two_attested_capital_signatures_issue_a_grant_with_all_five_bounds_the_cell_verifies()
    -> Result<()> {
        let alice = Authenticator::new("alice.chen");
        let bram = Authenticator::new("bram.oduya");
        let dir = enrol("five-bounds", &[("capital", &alice), ("capital", &bram)]);
        let centre = rig(64)?;
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            register_the_desk_at_pilot(platform.central_mut())?;
            assert!(
                platform.central().envelope(CELL, &desk()).is_none(),
                "premise: no grant before the two signatures"
            );
        }
        let api = centre.api.with_operator_presence(presence(&dir));

        let first = sign_grant(&api, &alice, GRANT_BODY)?;
        assert_eq!(first.status, 200, "{}", body_json(&first)?);
        let second = sign_grant(&api, &bram, COUNTER_BODY)?;
        let json = body_json(&second)?;
        assert_eq!(second.status, 200, "{json}");
        assert_eq!(text(&json, "outcome"), "issued", "{json}");

        let grant = centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .central()
            .envelope(CELL, &desk())
            .cloned()
            .ok_or_else(|| Error::not_found("the grant the route issued"))?;
        let zero = Decimal::from_int(0);
        assert!(grant.gross_limit() > zero, "gross limit");
        assert!(grant.order_limit() > zero, "order limit");
        assert!(grant.loss_limit() > zero, "loss budget");
        let exposure = grant
            .exposure()
            .ok_or_else(|| Error::not_found("liquidity and leverage bounds"))?;
        assert_eq!(
            exposure.max_participation_bp,
            qip_capital::DEFAULT_MAX_PARTICIPATION_BP
        );
        assert_eq!(exposure.max_leverage, qip_capital::DEFAULT_MAX_LEVERAGE);
        assert!(
            grant.drawdown().is_some(),
            "the drawdown stop is in the issued grant"
        );

        let pending = {
            let platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            qip_api::mesh::pending_capital(&platform, at(Duration::from_secs(30)))
        };
        assert_eq!(pending.len(), 1, "premise: the plane offers the one grant");
        let dispatched = centre
            .mesh
            .lock()
            .map_err(|_| Error::invalid("the mesh lock is poisoned"))?
            .dispatch(pending, at(Duration::from_secs(30)));
        assert_eq!(dispatched.delivered, 1, "{dispatched:?}");
        let mut downlink = CapitalDownlink::connect(
            DownlinkConfig::new(
                CELL,
                mesh_config("attested-downlink", &format!("http://{}", centre.cell_peer)),
            ),
            ENVELOPE_KEY.as_bytes(),
            Arc::new(ManualClock::new(start())) as Arc<dyn Clock>,
            sleeper(),
        )?;
        let batch = downlink.poll(at(Duration::from_secs(60)))?;
        assert_eq!(batch.verified.len(), 1, "{:?}", batch.refused);
        let verified = &batch.verified[0];
        assert_eq!(
            verified.signature(),
            grant.signature(),
            "the cell verifies the grant the two attested signatures issued"
        );
        assert_eq!(verified.gross_limit(), grant.gross_limit());
        assert_eq!(verified.exposure(), grant.exposure());
        assert_eq!(verified.drawdown(), grant.drawdown());
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    /// Two capital keys sign the desk's grant on a rig, after `trigger` has
    /// run on its platform. Returns the issued grant's gross limit and the
    /// second signature's record.
    fn attested_grant_after(
        label: &str,
        trigger: impl FnOnce(&mut Platform),
    ) -> Result<(Decimal, serde_json::Value)> {
        attested_grant_on(label, rig(64)?, trigger)
    }

    /// The same, on a rig the test built: one whose platform has already run
    /// cycles through `POST /cycle`.
    fn attested_grant_on(
        label: &str,
        centre: Rig,
        trigger: impl FnOnce(&mut Platform),
    ) -> Result<(Decimal, serde_json::Value)> {
        let alice = Authenticator::new("alice.chen");
        let bram = Authenticator::new("bram.oduya");
        let dir = enrol(label, &[("capital", &alice), ("capital", &bram)]);
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            register_the_desk_at_pilot(platform.central_mut())?;
            trigger(&mut platform);
        }
        let api = centre.api.with_operator_presence(presence(&dir));
        let first = sign_grant(&api, &alice, GRANT_BODY)?;
        assert_eq!(first.status, 200, "{}", body_json(&first)?);
        let second = sign_grant(&api, &bram, COUNTER_BODY)?;
        let record = body_json(&second)?;
        assert_eq!(second.status, 200, "{record}");
        assert_eq!(text(&record, "outcome"), "issued", "{record}");
        let gross = centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .central()
            .envelope(CELL, &desk())
            .map(CapitalEnvelope::gross_limit)
            .ok_or_else(|| Error::not_found("the grant the route issued"))?;
        let _ = std::fs::remove_dir_all(&dir);
        Ok((gross, record))
    }

    /// R12-RISK-4114 at the shipped route: an out-of-distribution spike
    /// narrows the grant two attested capital signatures issue, by the OOD
    /// schedule's floor, and the issued record names the shift. Until this
    /// the narrowing was proven against `Platform::issue_capital` called
    /// directly, and no test showed a grant issued by the route
    /// `qip-api` serves (ADR 0120's attested path) carrying it.
    ///
    /// The shift is fed exactly as the cycle's feature statistics feed it,
    /// through `observe_distribution`, on an instrument whose statistics are
    /// quantised (unreadable), which the governor scores at its worst.
    ///
    /// Mutation: remove the OOD arm of `ConfidenceSignals::decide_for_grant`
    /// (`contractions.extend(worst_ood)` in qip-survival's
    /// `confidence.rs`); the shifted grant is issued at the calm figure.
    #[test]
    fn an_out_of_distribution_spike_narrows_the_grant_the_attested_route_issues() -> Result<()> {
        use qip_kernel::confidence::OOD_FLOOR;
        // A measured, calm distribution (decision 33.385): a platform that
        // holds no reading narrows at the floor and says so, which would be
        // the contraction the shifted grant is compared against.
        let (calm, calm_record) = attested_grant_after("ood-calm", |platform| {
            platform
                .confidence_signals_mut()
                .observe_distribution(&qip_kernel::confidence::DistributionReading::measured_calm());
        })?;
        let calm_detail = text(&calm_record, "detail");
        assert!(
            calm > Decimal::from_int(0) && !calm_detail.contains("recent returns"),
            "premise: the calm grant is issued with no OOD contraction: {calm_record}"
        );

        let (shifted, record) = attested_grant_after("ood-shifted", |platform| {
            platform.confidence_signals_mut().observe_distribution(
                &qip_kernel::feature_statistics::FeatureStatisticsReview {
                    instruments: Vec::new(),
                    unmeasured: Vec::new(),
                    shifted: Vec::new(),
                    quantised: vec!["obj-ANY".to_string()],
                    bytes: 0,
                    cycle: 1,
                    at: start(),
                }
                .distribution_reading(),
            );
        })?;
        assert_eq!(
            shifted,
            calm * OOD_FLOOR,
            "the attested route issued a grant the OOD spike did not narrow by its floor"
        );
        let detail = text(&record, "detail");
        assert!(
            detail.contains("obj-ANY") && detail.contains("recent returns"),
            "the issued record does not name the shift that narrowed it: {record}"
        );
        Ok(())
    }

    /// One thesis as DECIDE shows the governor, constructed through the
    /// platform's own survival sizing so the next grant reads it as `last`.
    fn construct(platform: &mut Platform, regime: qip_kernel::MarketRegime) {
        let view = qip_kernel::confidence::ThesisView {
            hypothesis_id: "HYP-AAPL".to_string(),
            object_id: "AAPL".to_string(),
            regime,
            reliability: None,
        };
        platform
            .construct_survival_for_grant(&[view], start())
            .expect("the survival sizing constructs");
    }

    /// R12-RISK-4112 at the shipped route: a split panel on a thesis the
    /// desk sized narrows the grant two attested capital signatures issue, by
    /// the disagreement schedule's floor, and the issued record names the
    /// thesis. The kernel proves the narrowing against `issue_capital` called
    /// directly; this drives the route `qip-api` serves, behind ADR 0120's
    /// attested presence.
    ///
    /// Mutation: skip the `Trigger::Disagreement` arm in
    /// `ConfidenceSignals::decide_for_grant`; the split grant is issued at
    /// the calm figure.
    #[test]
    fn a_split_panel_narrows_the_grant_the_attested_route_issues() -> Result<()> {
        use qip_kernel::MarketRegime;
        use qip_kernel::confidence::DISAGREEMENT_FLOOR;
        let (calm, calm_record) = attested_grant_after("split-calm", |platform| {
            construct(platform, MarketRegime::Quiet);
        })?;
        let calm_detail = text(&calm_record, "detail");
        assert!(
            calm > Decimal::from_int(0) && !calm_detail.contains("dissenting"),
            "premise: the undisputed grant is issued with no disagreement contraction: \
             {calm_record}"
        );

        let (split, record) = attested_grant_after("split-panel", |platform| {
            platform
                .confidence_signals_mut()
                .observe_dissent("HYP-AAPL", 3, 4);
            construct(platform, MarketRegime::Quiet);
        })?;
        assert_eq!(
            split,
            calm * DISAGREEMENT_FLOOR,
            "the attested route issued a grant the split panel did not narrow by its floor"
        );
        assert!(
            split <= calm,
            "a contraction widened the grant the route issued"
        );
        let detail = text(&record, "detail");
        assert!(
            detail.contains("HYP-AAPL") && detail.contains("dissenting"),
            "the issued record does not name the dissent that narrowed it: {record}"
        );
        Ok(())
    }

    /// R12-RISK-4115 at the shipped route: a thesis in a regime no resolved
    /// claim was graded in narrows the grant by the regime-mismatch factor,
    /// and a platform graded in that very regime is issued the calm figure.
    ///
    /// Mutation: skip the `Trigger::RegimeMismatch` arm in
    /// `ConfidenceSignals::decide_for_grant`; the mismatched grant is issued
    /// at the calm figure.
    #[test]
    fn a_regime_no_claim_was_graded_in_narrows_the_grant_the_attested_route_issues() -> Result<()> {
        use qip_kernel::MarketRegime;
        use qip_kernel::confidence::REGIME_MISMATCH;
        let (calm, _) = attested_grant_after("regime-calm", |platform| {
            construct(platform, MarketRegime::Trending);
        })?;
        assert!(
            calm > Decimal::from_int(0),
            "premise: the ungraded platform is issued a grant"
        );

        let (away, record) = attested_grant_after("regime-away", |platform| {
            platform
                .confidence_signals_mut()
                .observe_calibration(0.0, 60, [MarketRegime::Crisis]);
            construct(platform, MarketRegime::Trending);
        })?;
        assert_eq!(
            away,
            calm * REGIME_MISMATCH,
            "the attested route issued a grant the regime mismatch did not narrow"
        );
        let detail = text(&record, "detail");
        assert!(
            detail.contains("AAPL") && detail.contains("regime"),
            "the issued record does not name the regime that narrowed it: {record}"
        );

        let (home, _) = attested_grant_after("regime-home", |platform| {
            platform.confidence_signals_mut().observe_calibration(
                0.0,
                60,
                [MarketRegime::Trending],
            );
            construct(platform, MarketRegime::Trending);
        })?;
        assert_eq!(home, calm, "a graded regime narrowed the grant");
        Ok(())
    }

    /// A universe of two listed instruments, as the kernel's stress suite
    /// builds one: enough for a cycle to measure and size.
    fn two_instruments() -> qip_financial::universe::Universe {
        use qip_financial::asset_class::{InstrumentType, Sector};
        use qip_financial::object::FinancialObject;
        use qip_financial::quality::Provenance;
        let mut universe = qip_financial::universe::Universe::new();
        for symbol in ["AAA", "BBB"] {
            universe
                .insert(
                    FinancialObject::builder(
                        ObjectId::from_string(format!("obj-{symbol}")),
                        symbol,
                        InstrumentType::CommonStock,
                        qip_financial::costs::LiquidityProfile::listed(
                            Decimal::from_int(5_000_000),
                            3.0,
                        ),
                    )
                    .venue("XNYS")
                    .sector(Sector::InformationTechnology)
                    .price(Decimal::from_int(100))
                    .provenance(Provenance::synthetic("test", start()))
                    .build(start())
                    .expect("valid object"),
                )
                .expect("insertable");
        }
        universe
    }

    /// Daily bars for `symbol` from log returns, ending the day before
    /// `start()`: what the feed hands `Platform::observe`.
    fn bars_from_returns(
        symbol: &str,
        returns: &[f64],
    ) -> Vec<qip_market_ingestion::adapter::SensedRecord> {
        use qip_market::bar::{Bar, Interval};
        use qip_market_ingestion::adapter::SensedRecord;
        let count = returns.len();
        let mut price = 100.0_f64;
        (0..count)
            .map(|i| {
                let open = price;
                price *= returns[i].exp();
                SensedRecord::Bar(Box::new(Bar {
                    object_id: ObjectId::from_string(format!("obj-{symbol}")),
                    venue: "XNYS".to_string(),
                    interval: Interval::Day,
                    open_time: start().saturating_sub(Duration::from_days((count - i) as i64)),
                    open: Decimal::from_f64(open).expect("a price"),
                    high: Decimal::from_f64(open.max(price) * 1.002).expect("a price"),
                    low: Decimal::from_f64(open.min(price) * 0.998).expect("a price"),
                    close: Decimal::from_f64(price).expect("a price"),
                    volume: Decimal::from_int(1_000_000),
                    trade_count: 5_000,
                    vwap: Decimal::from_f64((open + price) / 2.0),
                    quality: qip_financial::quality::DataQuality::default(),
                }))
            })
            .collect()
    }

    /// A deterministic pseudo-random sequence in `[-scale, scale]`.
    fn noise(seed: u64, count: usize, scale: f64) -> Vec<f64> {
        let mut state = seed;
        (0..count)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                ((state % 1_000_000) as f64 / 1_000_000.0 - 0.5) * 2.0 * scale
            })
            .collect()
    }

    /// A rig whose platform sensed 300 daily bars of `aaa` and a calm `BBB`
    /// and then ran one cycle through the route `qip-api` serves,
    /// `POST /cycle`. The statistics pass inside that cycle is what measures
    /// a shift; nothing writes the governor's signals by hand.
    fn rig_after_a_cycle_over(aaa: &[f64], isolate_the_forecast_spread: bool) -> Result<Rig> {
        let centre = rig_over(64, PlatformConfig::default(), None, None, two_instruments())?;
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            platform.observe(bars_from_returns("AAA", aaa));
            platform.observe(bars_from_returns("BBB", &noise(13, aaa.len(), 0.01)));
        }
        run_cycle(&centre)?;
        if isolate_the_forecast_spread {
            // The cycle's federation stage measured the forecasting members'
            // spread (1.0 on this feed) and the capital society narrows every
            // allocation by it, to nothing. That is the model-disagreement
            // trigger, proven on its own below; here it would hide the
            // shift's narrowing under a refusal, so the one input that is not
            // under test is set to what the cycle sets when no member
            // arbitrates.
            centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?
                .central_mut()
                .set_forecast_spread(None)?;
        }
        Ok(centre)
    }

    /// The vertical slice's instrument, listed with a geography so the macro
    /// analyst has an economy to read (`vertical_slice_decide.rs`).
    fn acme_universe() -> qip_financial::universe::Universe {
        use qip_financial::asset_class::{InstrumentType, Sector};
        use qip_financial::object::FinancialObject;
        use qip_financial::quality::Provenance;
        let mut universe = qip_financial::universe::Universe::new();
        universe
            .insert(
                FinancialObject::builder(
                    ObjectId::from_string("obj-ACME"),
                    "ACME",
                    InstrumentType::CommonStock,
                    qip_financial::costs::LiquidityProfile::listed(
                        Decimal::from_int(5_000_000),
                        3.0,
                    ),
                )
                .venue("XNYS")
                .geography("US")
                .sector(Sector::InformationTechnology)
                .price(Decimal::from_int(100))
                .provenance(Provenance::synthetic("split-panel", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
        universe
    }

    /// The records `vertical_slice_decide.rs` shows reach an approved thesis
    /// with a dissenter: a quiet tape ending on a twelve percent drop, four
    /// supportive macro series for the instrument's economy, and a dividend
    /// declaration the catalyst detector links to the drop. The equity analyst
    /// and the macro analyst support the buy and the simulation analyst
    /// dissents, so the panel the cycle convenes is split.
    fn split_panel_records() -> Vec<qip_market_ingestion::adapter::SensedRecord> {
        use qip_financial::intelligence::MacroObservation;
        use qip_financial::quality::{DataQuality, LicensingClass, Provenance};
        use qip_market::corporate_action::{CorporateAction, CorporateActionKind};
        use qip_market_ingestion::adapter::SensedRecord;
        const BARS: usize = 400;
        const PRINTS: usize = 40;
        let returns: Vec<f64> = (0..BARS)
            .map(|i| {
                let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.003;
                let drop = if i == BARS - 1 { -0.12 } else { 0.0 };
                (1.0 + noise + drop).ln()
            })
            .collect();
        let mut records = bars_from_returns("ACME", &returns);
        for (code, level, amplitude, supportive) in [
            ("POLICY_RATE", 4.0, 0.05, -1.0),
            ("INFLATION_YOY", 3.0, 0.1, -1.0),
            ("GROWTH_YOY", 2.0, 0.2, 1.0),
            ("CREDIT_SPREAD_BPS", 120.0, 4.0, -1.0),
        ] {
            for i in 0..PRINTS {
                let noise = ((i as f64 * 0.7548776662 + 0.3) % 1.0 - 0.5) * 2.0 * amplitude;
                let step = if i == PRINTS - 1 {
                    supportive * 6.0 * amplitude
                } else {
                    0.0
                };
                let at = start().saturating_sub(Duration::from_days((PRINTS - i) as i64 + 1));
                records.push(SensedRecord::Macro(Box::new(MacroObservation {
                    series_id: format!("US.{code}"),
                    region: "US".to_string(),
                    value: level + noise + step,
                    unit: "pct".to_string(),
                    reference_date: at,
                    consensus: None,
                    previous: None,
                    is_revision: false,
                    provenance: Provenance::synthetic("macro-fixture", at)
                        .with_licensing(LicensingClass::Synthetic),
                    quality: DataQuality::default(),
                    evidence_unretrievable: false,
                })));
            }
        }
        records.push(SensedRecord::CorporateAction(Box::new(CorporateAction {
            object_id: ObjectId::from_string("obj-ACME"),
            ex_date: start().saturating_add(Duration::from_days(30)),
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::CashDividend {
                amount: Decimal::from_f64(0.10).expect("a dividend"),
            },
            announced_at: start().saturating_sub(Duration::from_days(3)),
        })));
        records
    }

    /// R12-RISK-4112, driven the way the platform runs, decision 33.444. A
    /// cycle through `POST /cycle` over the vertical slice's records convenes
    /// the shipped panel, the review approves the thesis over its one
    /// dissenter (the simulation analyst), DECIDE sizes it, and the cycle
    /// records how split the panel was (`observe_dissent`, called from REASON
    /// with the real counts) before DECIDE forgets it. The grant two attested
    /// signatures then issue carries **no** disagreement contraction: one
    /// dissenter in thirty runs is below the schedule's one-third threshold,
    /// so the shipped panel cannot split enough, on a thesis it approves, to
    /// narrow a grant. That is the finding, held here as behaviour.
    ///
    /// What narrows a grant is proven by hand-fed dissent in
    /// `a_split_panel_narrows_the_grant_the_attested_route_issues`; what this
    /// test adds is that the cycle's own dissent reaches the governor. The day
    /// the shipped panel splits past a third on an approved thesis this test
    /// fails and names what to do: assert the narrowed figure here.
    ///
    /// Mutation: record full dissent from the cycle (`reasoned.dissenters.len()`
    /// for `report.runs.len()` in the `observe_dissent` call in REASON); the
    /// grant is then narrowed and the last assertion fails.
    #[test]
    fn a_cycle_that_approves_a_thesis_over_a_lone_dissenter_issues_the_grant_with_no_disagreement_contraction()
    -> Result<()> {
        let centre = rig_over(64, PlatformConfig::default(), None, None, acme_universe())?;
        centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .observe(split_panel_records());
        let report = run_cycle(&centre)?;
        let stage = |name: &str| -> String {
            report["stages"]
                .as_array()
                .and_then(|stages| stages.iter().find(|s| s["stage"] == name))
                .map(|s| s["detail"].to_string())
                .unwrap_or_default()
        };
        assert!(
            stage("reason").contains("hypothesis approved at confidence")
                && stage("decide").contains("1 leg(s) proposed"),
            "premise: the cycle approved a thesis over a dissenter and sized it: {report}"
        );
        {
            let platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            assert!(
                platform.sizing_budget().is_some(),
                "premise: DECIDE constructed a sizing budget the grant reads"
            );
        }
        let (_, record) = attested_grant_on("split-cycle", centre, |_| {})?;
        assert!(
            !text(&record, "detail").contains("dissenting"),
            "the cycle's panel split past the schedule's threshold: the shipped panel now \
             narrows a grant. Replace this test with one that asserts the narrowed figure \
             (decision 33.444): {record}"
        );
        Ok(())
    }

    /// A rig whose platform graded a claim the way it runs: a cycle through
    /// `POST /cycle` over the vertical slice's records approves a thesis and
    /// opens its claim, a later bar arrives, and a second cycle at the claim's
    /// horizon has LEARN resolve and grade it. The regime the claim was graded
    /// in is what `market_regime` read off the tape; nothing states it.
    fn rig_graded_by_its_own_cycles() -> Result<Rig> {
        use qip_market::bar::{Bar, Interval};
        use qip_market_ingestion::adapter::SensedRecord;
        let centre = rig_over(64, PlatformConfig::default(), None, None, acme_universe())?;
        centre
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .observe(split_panel_records());
        run_cycle(&centre)?;
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            let resolves = platform
                .predictions()
                .first()
                .map(|prediction| prediction.proposition.resolves_at)
                .ok_or_else(|| Error::not_found("the claim the first cycle opened"))?;
            let price = Decimal::from_int(95);
            platform.observe(vec![SensedRecord::Bar(Box::new(Bar {
                object_id: ObjectId::from_string("obj-ACME"),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: resolves.saturating_sub(Duration::from_days(1)),
                open: price,
                high: price,
                low: price,
                close: price,
                volume: Decimal::from_int(1_000_000),
                trade_count: 5_000,
                vwap: Some(price),
                quality: qip_financial::quality::DataQuality::default(),
            }))]);
            let report = platform.run_cycle(resolves);
            assert!(
                report
                    .stage(qip_kernel::cycle::Stage::Learn)
                    .is_some_and(|learn| learn.detail.contains("1 thesis(es) resolved, 1 graded")),
                "premise: the second cycle's LEARN graded the claim: {}",
                report.summarise()
            );
            platform.central_mut().set_forecast_spread(None)?;
        }
        Ok(centre)
    }

    /// R12-RISK-4115, the cycle-driven half: the regime a claim was graded in
    /// is read by the cycle's LEARN off the tape (`market_regime`), not stated,
    /// and a thesis in a regime that grading never saw narrows the attested
    /// grant by the regime-mismatch factor while a thesis in the graded regime
    /// is issued the calm figure. The thesis's own regime is stated at the
    /// construction, as `construct` does; what the cycle supplies is the
    /// graded set.
    ///
    /// Mutations: `market_regime` fixed to `Trending` or to `MeanReverting`
    /// grades the claim in the wrong regime and the first assertion fails;
    /// skip the `Trigger::RegimeMismatch` arm in `decide_for_grant` and the
    /// narrowed grant equals the calm one. Run again for reader r116 and
    /// restored byte for byte: the LEARN graded-regimes map in `platform.rs`
    /// (`self.market_regime(&evaluation.subject)`) replaced by a constant
    /// `Trending` fails the first assertion; `survival.rs`'s
    /// `decide_for_grant(self.last...)` given `None` for the last budget fails
    /// the narrowing assertion.
    ///
    /// What this does not do, said so: the thesis's regime is stated at the
    /// construction, not read off a later cycle. A cycle that reads a second
    /// regime needs either a tape whose sign persistence flips or a drawdown
    /// past `CRISIS_DRAWDOWN`, and neither is built here; the narrowing's two
    /// inputs (graded set, thesis regime) are each driven, one by the cycle
    /// and one by `construct`.
    #[test]
    fn a_regime_the_cycles_own_grading_never_saw_narrows_the_attested_grant() -> Result<()> {
        use qip_kernel::MarketRegime;
        use qip_kernel::confidence::REGIME_MISMATCH;
        let graded = rig_graded_by_its_own_cycles()?
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .confidence_signals()
            .graded_regimes()
            .clone();
        assert_eq!(
            graded,
            std::collections::BTreeSet::from([MarketRegime::Quiet]),
            "the cycle graded the quiet tape's claim in another regime"
        );
        let (home, _) =
            attested_grant_on("graded-home", rig_graded_by_its_own_cycles()?, |platform| {
                construct(platform, MarketRegime::Quiet);
            })?;
        assert!(
            home > Decimal::from_int(0),
            "premise: a thesis in the graded regime is issued a grant"
        );
        let (away, record) =
            attested_grant_on("graded-away", rig_graded_by_its_own_cycles()?, |platform| {
                construct(platform, MarketRegime::Trending);
            })?;
        assert_eq!(
            away,
            home * REGIME_MISMATCH,
            "the grant for a thesis in a regime the cycle never graded was not narrowed: {record}"
        );
        assert!(
            text(&record, "detail").contains("regime"),
            "the issued record does not name the regime that narrowed it: {record}"
        );
        Ok(())
    }

    /// R12-RISK-4114, driven the way the platform runs: an instrument whose
    /// recent returns left the distribution its own history set is measured
    /// by the cycle `POST /cycle` runs (`feature_statistics` into
    /// `observe_distribution`), and the grant two attested capital
    /// signatures then issue is narrower than the grant after a cycle over a
    /// calm instrument, and names the shifted instrument. No `observe_*` is
    /// called by the test.
    ///
    /// Mutations: delete `contractions.extend(worst_ood)` in `decide_for_grant`
    /// (the grants are equal); stop the cycle feeding `observe_distribution`
    /// (the grants are equal and the record names no shift).
    #[test]
    fn a_cycle_observed_shift_narrows_the_attested_grant() -> Result<()> {
        let mut shifted = noise(7, 150, 0.002);
        shifted.extend(noise(11, 150, 0.05));
        let calm = noise(5, 300, 0.01);
        let (calm_gross, calm_record) =
            attested_grant_on("cycle-calm", rig_after_a_cycle_over(&calm, true)?, |_| {})?;
        let calm_detail = text(&calm_record, "detail");
        assert!(
            calm_gross > Decimal::from_int(0) && !calm_detail.contains("recent returns"),
            "premise: a cycle over calm instruments narrows no grant on a shift: {calm_record}"
        );
        let (shifted_gross, record) = attested_grant_on(
            "cycle-shifted",
            rig_after_a_cycle_over(&shifted, true)?,
            |_| {},
        )?;
        assert!(
            shifted_gross < calm_gross,
            "the cycle measured a shift and the attested grant was not narrowed: \
             {shifted_gross} against {calm_gross}: {record}"
        );
        assert!(
            text(&record, "detail").contains("obj-AAA")
                && text(&record, "detail").contains("recent returns"),
            "the issued record does not name the shift the cycle measured: {record}"
        );
        Ok(())
    }

    /// Decision 33.385 (R12-RISK-4114): a grant never takes an unmeasured
    /// distribution as calm. A platform that has run a cycle over no price
    /// history, as qip-api's committed configuration does today (it names no
    /// tape or connector for its own cycle), holds no distribution reading,
    /// and the grant two attested signatures issue is the grant of a platform
    /// that measured a calm book times `OOD_FLOOR`, and the record says the
    /// shift is unmeasured. Without it the empty history read as calm and the
    /// grant went out at the full figure on a book nobody had looked at.
    ///
    /// Mutation: delete the `!self.distribution_measured` contraction in
    /// `ConfidenceSignals::decide_for_grant`; the two grants are equal.
    #[test]
    fn a_grant_issued_with_no_price_history_is_narrowed_and_says_the_shift_is_unmeasured()
    -> Result<()> {
        use qip_kernel::confidence::OOD_FLOOR;
        let calm = noise(5, 300, 0.01);
        let (measured, measured_record) = attested_grant_on(
            "unmeasured-calm",
            rig_after_a_cycle_over(&calm, true)?,
            |_| {},
        )?;
        assert!(
            !text(&measured_record, "detail").contains("unmeasured"),
            "premise: a cycle over price history measured the distribution: {measured_record}"
        );
        // A cycle over no history at all.
        let empty = rig_over(64, PlatformConfig::default(), None, None, two_instruments())?;
        run_cycle(&empty)?;
        empty
            .platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?
            .central_mut()
            .set_forecast_spread(None)?;
        let (unmeasured, record) = attested_grant_on("unmeasured-empty", empty, |_| {})?;
        assert_eq!(
            unmeasured,
            measured * OOD_FLOOR,
            "a grant from an empty price history was issued at the calm figure: {record}"
        );
        assert!(
            text(&record, "detail").contains("unmeasured"),
            "the issued record does not say the shift is unmeasured: {record}"
        );
        Ok(())
    }

    /// R12-RISK-4112 (decision 33.424), driven the way the platform runs: the
    /// cycle's federation stage measures the forecasting members' spread per
    /// instrument, the platform states which instruments the desk's cell may
    /// trade, and the grant two attested signatures issue is narrowed by the
    /// widest spread over **those** instruments, withheld when it is total.
    /// The baseline is the same rig with every spread stated as zero, so the
    /// only difference is the disagreement. No `observe_*` is called.
    ///
    /// Mutation: in the federation stage, record `None` for the per-instrument
    /// spreads (`set_instrument_spreads(Some(spreads))` for `None`); the
    /// platform-wide figure answers and the first premise fails.
    #[test]
    fn a_cycle_measured_disagreement_narrows_the_attested_grant_by_its_own_cells_instruments()
    -> Result<()> {
        let alice = Authenticator::new("alice.chen");
        let bram = Authenticator::new("bram.oduya");
        let dir = enrol("cycle-spread", &[("capital", &alice), ("capital", &bram)]);
        let calm = noise(5, 300, 0.01);
        // The desk is registered before the cycle, as a deployed one is, so
        // the cycle can say which instruments its cell trades.
        let run = |zero: bool| -> Result<(Decimal, serde_json::Value, Decimal, usize)> {
            let centre = rig_over(64, PlatformConfig::default(), None, None, two_instruments())?;
            {
                let mut platform = centre
                    .platform
                    .lock()
                    .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
                register_the_desk_at_pilot(platform.central_mut())?;
                platform.observe(bars_from_returns("AAA", &calm));
                platform.observe(bars_from_returns("BBB", &noise(13, calm.len(), 0.01)));
            }
            run_cycle(&centre)?;
            let (widest, tradable) = {
                let mut platform = centre
                    .platform
                    .lock()
                    .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
                let instruments = platform
                    .central()
                    .cell_instruments()
                    .get(CELL)
                    .cloned()
                    .unwrap_or_default();
                let held = platform
                    .central()
                    .instrument_spreads()
                    .cloned()
                    .ok_or_else(|| Error::not_found("the per-instrument spreads"))?;
                let widest = instruments
                    .iter()
                    .map(|instrument| held.get(instrument).copied().unwrap_or(Decimal::ONE))
                    .fold(Decimal::ZERO, Decimal::max);
                if zero {
                    let zeros = instruments
                        .iter()
                        .map(|instrument| (instrument.clone(), Decimal::ZERO))
                        .collect();
                    platform.central_mut().set_instrument_spreads(Some(zeros))?;
                }
                (widest, instruments.len())
            };
            let api = centre.api.with_operator_presence(presence(&dir));
            assert_eq!(sign_grant(&api, &alice, GRANT_BODY)?.status, 200);
            let second = sign_grant(&api, &bram, COUNTER_BODY)?;
            let record = body_json(&second)?;
            let gross = if second.status == 200 {
                centre
                    .platform
                    .lock()
                    .map_err(|_| Error::invalid("the platform lock is poisoned"))?
                    .central()
                    .envelope(CELL, &desk())
                    .map(CapitalEnvelope::gross_limit)
                    .unwrap_or(Decimal::ZERO)
            } else {
                Decimal::ZERO
            };
            Ok((gross, record, widest, tradable))
        };
        let (baseline, baseline_record, _, tradable) = run(true)?;
        assert!(
            tradable > 0 && baseline > Decimal::ZERO,
            "premise: the desk's cell trades priced instruments and an agreed book is granted: \
             {baseline_record}"
        );
        let (gross, record, widest, _) = run(false)?;
        if widest >= Decimal::ONE {
            assert!(
                gross == Decimal::ZERO && text(&record, "outcome") != "issued",
                "a total disagreement on the cell's instruments did not withhold the grant: \
                 {record}"
            );
        } else {
            assert_eq!(
                gross,
                baseline * (Decimal::ONE - widest),
                "the grant is not narrowed by the complement of the widest spread \
                 {widest}: {record}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    /// The checks in front of the authority check, each refusing on its own:
    /// a replayed assertion, a challenge sent with a different body than it
    /// was issued for, an authenticator that did not verify the user, and a
    /// deployment that enrols nobody. A partial configuration is refused at
    /// assembly.
    #[test]
    fn an_attested_signature_is_refused_on_replay_a_moved_body_no_user_verification_or_no_enrolment()
    -> Result<()> {
        let alice = Authenticator::new("alice.chen");
        let dir = enrol("refusals", &[("capital", &alice)]);
        let centre = rig(64)?;
        {
            let mut platform = centre
                .platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
            register_the_desk_at_pilot(platform.central_mut())?;
        }
        let api = centre.api.with_operator_presence(presence(&dir));

        // No user verification: present only.
        let issued = challenge(&api, GRANT_BODY)?;
        let unverified = alice.assert(&text(&issued, "sign"), 0x01);
        let response = api.handle(&signed(GRANT_BODY, &text(&issued, "header"), &unverified));
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?
                .to_string()
                .contains("did not assert user presence and verification")
        );

        // A challenge issued for one body, sent with another.
        let issued = challenge(&api, GRANT_BODY)?;
        let assertion = alice.assert(&text(&issued, "sign"), 0x05);
        let response = api.handle(&signed(COUNTER_BODY, &text(&issued, "header"), &assertion));
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?
                .to_string()
                .contains("not issued by this API for this session, method, path and body")
        );

        // The honest send succeeds once; the same headers again are a replay.
        let request = signed(GRANT_BODY, &text(&issued, "header"), &assertion);
        let response = api.handle(&request);
        assert_eq!(response.status, 200, "{}", body_json(&response)?);
        let response = api.handle(&request);
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?.to_string().contains("already used"),
            "a replayed assertion must be refused as used"
        );

        // A deployment that enrols nobody refuses the challenge and the act.
        let bare = rig(64)?;
        let mut asked = request_to(&bare.api, "/api/v1/operator-challenges");
        asked.body =
            br#"{"path":"/api/v1/strategies/arb-desk/capital-grants","body_sha256":"00"}"#.to_vec();
        let response = bare.api.handle(&asked);
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?
                .to_string()
                .contains("enrols no operator key")
        );
        let response = bare
            .api
            .handle(&signed(GRANT_BODY, "00.0.00", "00.00.00.alice.chen"));
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?
                .to_string()
                .contains("enrols no operator key")
        );

        // Partial configuration stops assembly, naming what is missing.
        let partial = PresenceSettings {
            keys_dir: Some(dir.display().to_string()),
            ..PresenceSettings::default()
        };
        let refusal = partial
            .assemble()
            .expect_err("a partial configuration is refused");
        assert!(refusal.message().contains("partly configured"), "{refusal}");
        assert!(
            PresenceSettings::default().assemble()?.is_none(),
            "none set is an unenrolled deployment, not an error"
        );
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    /// One attested act by `person` at `path` with `body`, through the
    /// challenge route and the act's own route.
    fn attested_act(api: &Api, person: &Authenticator, path: &str, body: &str) -> Result<Response> {
        let mut asked = request(Method::Post, "/api/v1/operator-challenges");
        asked.body = format!(
            r#"{{"path":"{path}","body_sha256":"{}"}}"#,
            to_hex(&sha256(body.as_bytes()))
        )
        .into_bytes();
        let response = api.handle(&asked);
        let issued = body_json(&response)?;
        assert_eq!(response.status, 200, "{issued}");
        let mut sent = request(Method::Post, path);
        sent.body = body.as_bytes().to_vec();
        sent.headers
            .insert(CHALLENGE_HEADER.to_string(), text(&issued, "header"));
        sent.headers.insert(
            ASSERTION_HEADER.to_string(),
            person.assert(&text(&issued, "sign"), 0x05),
        );
        Ok(api.handle(&sent))
    }

    /// R12-CAPITAL-4079's missing caller: a redemption notice declared at
    /// the shipped route by a person whose capital key attested it, held by
    /// the platform under that person's name, while the same act from a key
    /// enrolled at `operational`, or from a bearer token with no assertion,
    /// is refused and holds nothing. What a held notice does to the ladder
    /// and the idle-cash router is the kernel's, proven in
    /// `qip-kernel/tests/capital.rs`.
    #[test]
    fn a_redemption_notice_is_declared_only_on_an_attested_capital_key() -> Result<()> {
        let operational = Authenticator::new("omar.ops");
        let alice = Authenticator::new("alice.chen");
        let dir = enrol(
            "redemption",
            &[("operational", &operational), ("capital", &alice)],
        );
        let centre = rig(64)?;
        let platform = centre.platform.clone();
        let api = centre.api.with_operator_presence(presence(&dir));
        let path = "/api/v1/capital/redemption-notices/q4-redemption";
        let body = r#"{"amount":"250000.00","effective":"2025-12-31T00:00:00Z"}"#;
        let held = || -> Result<usize> {
            Ok(platform
                .lock()
                .map_err(|_| Error::invalid("the platform lock is poisoned"))?
                .redemption_notices()
                .len())
        };
        assert_eq!(held()?, 0, "premise: no notice is held");

        // A bearer token alone: the presence sentence, nothing held.
        let mut bare = request(Method::Post, path);
        bare.body = body.as_bytes().to_vec();
        let response = api.handle(&bare);
        assert_eq!(response.status, 403);
        assert!(
            body_json(&response)?
                .to_string()
                .contains("a standing bearer token cannot carry it")
        );

        // An operational key: verifies, refused on authority, nothing held.
        let response = attested_act(&api, &operational, path, body)?;
        let refusal = body_json(&response)?.to_string();
        assert_eq!(response.status, 403, "{refusal}");
        assert!(
            refusal.contains("requires authority level capital"),
            "{refusal}"
        );
        assert_eq!(held()?, 0, "a refused declaration holds nothing");

        // A capital key: held, in the attested person's name.
        let response = attested_act(&api, &alice, path, body)?;
        let json = body_json(&response)?;
        assert_eq!(response.status, 200, "{json}");
        let guard = platform
            .lock()
            .map_err(|_| Error::invalid("the platform lock is poisoned"))?;
        let notice = guard
            .redemption_notices()
            .get("q4-redemption")
            .ok_or_else(|| Error::not_found("the declared notice"))?;
        assert_eq!(notice.declarer, "alice.chen");
        assert_eq!(notice.amount, dec!("250000.00"));
        assert_eq!(notice.effective.to_rfc3339(), "2025-12-31T00:00:00.000Z");
        drop(guard);
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    fn request_to(_api: &Api, path: &str) -> Request {
        request(Method::Post, path)
    }
}

/// A ledger on loopback serving a fixed custody-halt outbox (or a failing
/// one) and recording every acknowledgement it is sent.
struct FakeLedger {
    outbox: Option<String>,
    acks: Mutex<Vec<serde_json::Value>>,
}

impl qip_transport::server::Handler for FakeLedger {
    fn handle(&self, request: &qip_transport::server::Request) -> qip_transport::server::Response {
        use qip_api::ledger_obligations::{CUSTODY_HALT_ACK_PATH, CUSTODY_HALTS_PATH};
        if request.path == CUSTODY_HALTS_PATH {
            return match &self.outbox {
                Some(body) => qip_transport::server::Response::json(200, body.clone()),
                None => qip_transport::server::Response::json(500, r#"{"error":"down"}"#),
            };
        }
        if request.path == CUSTODY_HALT_ACK_PATH {
            if let Ok(mut acks) = self.acks.lock()
                && let Ok(ack) = serde_json::from_slice(&request.body)
            {
                acks.push(ack);
            }
            return qip_transport::server::Response::json(200, r#"{"acknowledged":"recorded"}"#);
        }
        qip_transport::server::Response::json(404, "{}")
    }
}

/// A fake ledger served on loopback until [`LedgerUnderTest::stop`], so
/// every request the reader makes is answered: a test that stopped after a
/// fixed number would read an unanswered acknowledgement as a refused one.
struct LedgerUnderTest {
    address: String,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
    serving: std::thread::JoinHandle<()>,
}

impl LedgerUnderTest {
    fn serve(ledger: Arc<FakeLedger>) -> Result<Self> {
        let server = qip_transport::server::Server::bind(
            "127.0.0.1:0",
            ledger,
            qip_transport::server::ServerLimits::default(),
        )?;
        let address = server.local_address()?;
        let shutdown = server.shutdown_handle();
        let serving = std::thread::spawn(move || {
            let _ = server.serve();
        });
        Ok(Self {
            address,
            shutdown,
            serving,
        })
    }

    fn reader(&self) -> qip_api::ledger_obligations::LedgerObligationsReader {
        qip_api::ledger_obligations::LedgerObligationsReader::new(Some(format!(
            "http://{}",
            self.address
        )))
    }

    /// Stop the accept loop: set the flag, then wake it with one connection.
    fn stop(self) -> Result<()> {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(&self.address);
        self.serving
            .join()
            .map_err(|_| Error::unavailable("the fake ledger thread panicked"))
    }
}

/// R12-LEDGER-10185, decision 33.341: qip-api pulls qip-ledgerd's custody
/// halts over the 33.339 link, signs each and sends it to the one cell it
/// names over the real socket, carrying the ledger's own instant and reason,
/// and acknowledges only what the mesh carried, by key and `issued_at`. A
/// halt that is not a custody break, and one for a cell this centre does not
/// serve, are reported and not acknowledged, so the ledger keeps offering
/// them; an outbox that cannot be read acknowledges nothing and is reported.
///
/// Mutations: make `MeshBackbone::halt_cell` restate the halt at `now`
/// rather than sign the ledger's command (the instant assertion fails);
/// acknowledge whatever the mesh answered (the unknown cell's halt is
/// acknowledged and the ack count fails); drop `accept` from `carry` (the
/// drill halt reaches the cell and is acknowledged).
#[test]
fn custody_halts_pulled_from_the_ledger_reach_their_one_cell_and_only_the_carried_are_acknowledged()
-> Result<()> {
    use qip_contracts::policy::HaltCommand;

    let rig = rig(64)?;
    let mut downlink = policy_downlink(&rig, "policy-custody-pull")?;
    let issued = at(Duration::from_secs(1));
    let reason = "custody reconciliation break at XSIM for session s-1 sequence 7: cash:USD \
                  venue over cell";
    let entry = |key: &str, halt: HaltCommand| serde_json::json!({ "key": key, "halt": halt });
    let outbox = serde_json::json!({ "halts": [
        entry("custody_halt/london-1/XSIM", HaltCommand::new(CELL, issued, reason)),
        entry("custody_halt/london-1/DRILL", HaltCommand::new(CELL, issued, "operator drill")),
        entry("custody_halt/tokyo-9/XSIM", HaltCommand::new("tokyo-9", issued, reason)),
    ]})
    .to_string();
    let ledger = Arc::new(FakeLedger {
        outbox: Some(outbox),
        acks: Mutex::new(Vec::new()),
    });
    let served = LedgerUnderTest::serve(ledger.clone())?;
    let summary = {
        let mut mesh = rig
            .mesh
            .lock()
            .map_err(|_| Error::unavailable("the mesh lock is poisoned"))?;
        qip_api::halt_intake::carry(&served.reader(), &mut mesh, at(Duration::from_secs(3)))
    };
    served.stop()?;
    assert_eq!(summary.offered, 3, "{summary:?}");
    assert_eq!(summary.acknowledged, 1, "{summary:?}");
    assert_eq!(summary.problems.len(), 2, "{summary:?}");
    let acks = ledger
        .acks
        .lock()
        .map_err(|_| Error::unavailable("the ack lock is poisoned"))?
        .clone();
    assert_eq!(
        acks,
        vec![serde_json::json!({ "key": "custody_halt/london-1/XSIM", "issued_at": issued })],
        "the ledger was acknowledged something other than the one halt carried"
    );

    let batch = downlink.poll(at(Duration::from_secs(5)))?;
    assert_eq!(batch.halts.len(), 1, "{batch:?}");
    assert!(batch.refused.is_empty(), "{:?}", batch.refused);
    assert_eq!(
        batch.halts[0].issued_at(),
        issued,
        "the centre restated the ledger's halt instead of signing it"
    );
    assert_eq!(batch.halts[0].reason(), reason);

    // An outbox that cannot be read: reported, nothing acknowledged.
    let down = Arc::new(FakeLedger {
        outbox: None,
        acks: Mutex::new(Vec::new()),
    });
    let served = LedgerUnderTest::serve(down.clone())?;
    let failed = {
        let mut mesh = rig
            .mesh
            .lock()
            .map_err(|_| Error::unavailable("the mesh lock is poisoned"))?;
        qip_api::halt_intake::carry(&served.reader(), &mut mesh, at(Duration::from_secs(4)))
    };
    served.stop()?;
    assert_eq!(failed.acknowledged, 0);
    assert!(
        failed.problems.len() == 1 && failed.problems[0].contains("500"),
        "{failed:?}"
    );
    assert!(
        down.acks
            .lock()
            .map(|acks| acks.is_empty())
            .unwrap_or(false)
    );
    Ok(())
}
