//! The production custody-halt carrier, end to end (R12-LEDGER-8139,
//! R12-LEDGER-10185, decision 33.341).
//!
//! ```text
//! SimulatedGateway -> Cell pass -> P1 fill -> LedgerStore::apply
//!   -> CustodyStatement (one unit short at the venue)
//!   -> LedgerStore::reconcile_custody -> custody_break + outbox HaltCommand
//!   -> qip-ledgerd ReadApi over mutual TLS (GET custody-halts, POST ack)
//!   -> qip-api halt_intake::carry -> MeshBackbone::halt_cell (signs the ledger's bytes)
//!   -> real PolicyDownlink -> Cell::apply_halt -> next pass is Halted
//!   -> acknowledgement recorded in the ledger store
//! ```
//!
//! This closes the one hop the older `custody_reconciliation` acceptance
//! test named as missing: it used to sign and frame the halt by hand. Here
//! the ledger serves its outbox through its real read API over mutual TLS,
//! `qip-api::halt_intake::carry` pulls it over the same authenticated link,
//! `MeshBackbone::halt_cell` signs the ledger's instant and reason, and the
//! cell's own `PolicyDownlink` verifies the halt. The ledger acknowledges
//! only after the mesh carried it.
//!
//! Mutations: make `MeshBackbone::halt_cell` restate the halt at `now`
//! instead of signing the ledger's command (the issued-at assertion fails);
//! skip the ledger acknowledgement in `halt_intake::carry` (the ledger's
//! outbox still reports the halt as unacknowledged).
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../../libs/qip-transport/tests/support/certs.rs"]
mod certs;
#[path = "../../../apps/qip-ledgerd/tests/support/pki.rs"]
mod pki;

use pki::Pki;
use qip_api::halt_intake;
use qip_api::ledger_obligations::{LedgerObligationsReader, URL_VARIABLE};
use qip_api::mesh::{CellAddress, MeshBackbone, MeshSettings};
use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::ledger::custody::{CustodyDirection, CustodyStatement};
use qip_contracts::policy::{GrantManifest, PolicyPayload, Slot};
use qip_contracts::reflex::Decision as Recorded;
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::VenueId;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Decimal, ManualClock, SystemClock, dec, sha256_hex};
use qip_edge::cell::{CellConfig, PricingPolicy};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::mesh::{DownlinkConfig, PolicyDownlink};
use qip_edge::policy::VerifiedPolicy;
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::event_fabric::mirror::FabricMirror;
use qip_edge_node::event_fabric::pressure::{PressureGauge, Thresholds};
use qip_edge_node::event_fabric::telemetry::OutboxTelemetry;
use qip_edge_node::event_fabric::writer::{self, RecordKind, SpoolWriter, Step, WriterConfig};
use qip_edge_node::feed::SimulatedFeed;
use qip_edge_node::gateway::SimulatedGateway;
use qip_edge_node::pass::{PassOutcome, PassStats, run_pass};
use qip_edge_node::{NodeAssembly, assemble};
use qip_execution_engine::creation::{
    CreationAction, CreationAuthority, CreationPermissions, CreationRequest,
};
use qip_execution_engine::order::Side;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_ledgerd::config::{
    ADMITTED_PEERS, CONSUMER_GROUP, DATA_DIR, DEPLOYMENT, ENVIRONMENT, FABRIC_PARTITIONS,
    FABRIC_STREAM, FABRIC_URL, LISTEN, LedgerConfig, POLL_MS,
};
use qip_ledgerd::consumer::Connect;
use qip_ledgerd::store::{CustodyReconciliation, Delivery, P1Record};
use qip_observability::metrics::Metrics;
use qip_storage::kv::MemoryKeyValueStore;
use qip_storage::segment::log::{SegmentLog, SegmentLogConfig};
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use qip_transport::event_fabric::protocol::{Request as FabricRequest, Response as FabricResponse};
use qip_transport::event_fabric::transport::{FabricTransport, Timeouts};
use qip_transport::retry::{Sleeper, ThreadSleeper};
use qip_transport::{ClientLimits, MeshConfig, RetryPolicy};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration as StdDuration;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const STRATEGY: &str = "always-enter";
const KEY: &[u8] = b"custody-halt-carrier-envelope-key";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn object() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

// --- the node, assembled the way the binary assembles it ---------------------

fn firing_strategy() -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(STRATEGY), object(), Duration::from_secs(30))
        .with_rule(Rule::new(
            "always",
            SignalKind::Enter,
            Expr::Flag(true),
            Expr::Exact(dec!("10")),
            Expr::Statistic(0.5),
            10,
        ));
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn grant() -> Result<VerifiedEnvelope> {
    let unsigned = CapitalEnvelope::new(
        StrategyId::new(STRATEGY),
        CELL,
        dec!("1000000"),
        dec!("100000"),
        dec!("50000"),
        vec![venue()],
        t(0),
        t(3600),
        "alice@example.com",
        "",
    )?;
    let capital = unsigned.gross_limit();
    let unsigned = unsigned.with_exposure(qip_contracts::capital::ExposureBounds::bounded(
        2_500,
        Decimal::ONE,
        capital,
    )?)?;
    let loss_limit = unsigned.loss_limit();
    let unsigned = unsigned.with_drawdown(qip_contracts::DrawdownBounds::bounded(
        loss_limit, None, None,
    )?)?;
    let signature = sign_payload(KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(unsigned.signed(signature), KEY, CELL, t(1))
}

fn share_policy(grants: Vec<String>) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(1, CELL, t(5));
    payload.capital_grants = Slot::produced(
        GrantManifest {
            live_grants: grants,
        },
        t(5),
    );
    VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, t(5))
}

fn permitting_to_seed(gateway: SimulatedGateway) -> Result<SimulatedGateway> {
    let venue = gateway.venue().to_string();
    let mut permissions = CreationPermissions::new();
    for action in [
        CreationAction::Create,
        CreationAction::List,
        CreationAction::Seed,
    ] {
        let request = CreationRequest::new(action, venue.as_str(), object().as_str(), "paper");
        for authority in CreationAuthority::ALL {
            permissions.record(authority, &request, "test fixture")?;
        }
    }
    gateway.with_listing_permissions(permissions, "paper")
}

fn funded_node() -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    let mut node = assemble(config, features, Arc::new(SystemClock), allocation, None)?;
    let mut gateway = permitting_to_seed(SimulatedGateway::new(venue(), 7, t(0))?)?;
    gateway.seed_touch(&object(), Side::Buy, dec!("99"), dec!("500"), t(1))?;
    gateway.seed_touch(&object(), Side::Sell, dec!("101"), dec!("400"), t(1))?;
    let feed = SimulatedFeed::new(venue());
    feed.attach(&mut node.cell)?;
    let (compiled, program) = firing_strategy()?;
    let grant = grant()?;
    let named = grant.signature().to_string();
    node.cell
        .deploy_with_pricing(compiled, program, grant, PricingPolicy::Marketable)?;
    node.cell.apply_policy(share_policy(vec![named])?, t(5))?;
    Ok((node, gateway, feed))
}

fn pass(
    node: &mut NodeAssembly,
    gateway: &mut SimulatedGateway,
    feed: &mut SimulatedFeed,
    now: Timestamp,
) -> Result<PassOutcome> {
    run_pass(
        &mut node.cell,
        gateway,
        feed,
        None,
        &mut PassStats::default(),
        now,
    )
}

// --- the spool and the statement ---------------------------------------------

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn scratch(label: &str) -> PathBuf {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-custody-carrier-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn p1_after_a_fill(node: &mut NodeAssembly, label: &str) -> Result<Vec<P1Record>> {
    let dir = scratch(label);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));
    let spool = SegmentLog::open(&dir, SegmentLogConfig::new(Arc::clone(&clock)))?;
    let thresholds = Thresholds::new(1 << 40, dec!("0.5"), dec!("0.9"))?;
    let (_gauge, publisher, _drain) =
        PressureGauge::new(thresholds, clock, Duration::from_secs(5))?;
    let telemetry = Arc::new(OutboxTelemetry::new(Arc::new(Metrics::new(
        "qip-edge-node",
    ))));
    let (sender, receiver) = writer::channel(16)?;
    let config = WriterConfig::new(CELL, t(0), StdDuration::from_millis(5), 64)?;
    let mut spool = SpoolWriter::open(spool, receiver, publisher, telemetry, config)?;
    let mut mirror = FabricMirror::new(CELL, sender)?;
    node.cell.flush(&mut mirror, t(11))?;
    for _ in 0..64 {
        if spool.step()? == Step::Idle {
            break;
        }
    }
    let outcome = RecordKind::OutcomeRecorded.binding().topic;
    let span = RecordKind::ChainSpan.binding().topic;
    Ok(writer::records(spool.spool())?
        .into_iter()
        .filter(|record| record.event.topic == outcome || record.event.topic == span)
        .map(|record| {
            if record.event.topic == outcome {
                P1Record::Outcome(Box::new(
                    serde_json::from_value(record.event.payload.clone()).expect("an outcome"),
                ))
            } else {
                P1Record::Span(writer::chain_span(&record.event).expect("a span"))
            }
        })
        .collect())
}

fn before_the_journaled_statement(records: &[P1Record]) -> Vec<P1Record> {
    let at = records
        .iter()
        .position(|r| {
            matches!(r, P1Record::Outcome(o) if matches!(o.entry.decision, Recorded::CustodyStatement { .. }))
        })
        .expect("premise: the pass journaled the venue's custody statement");
    assert_eq!(
        at + 1,
        records.len(),
        "premise: the statement is the last record the pass shipped"
    );
    records[..at].to_vec()
}

fn shipped_position(records: &[P1Record]) -> (u64, u64) {
    records
        .iter()
        .map(|record| match record {
            P1Record::Outcome(o) => (o.session, o.journal_sequence),
            P1Record::Span(s) => (s.session, s.last_seq),
        })
        .max()
        .expect("premise: the node shipped something")
}

fn statement(
    gateway: &SimulatedGateway,
    (session, sequence): (u64, u64),
    skew: Decimal,
) -> Result<CustodyStatement> {
    let mut statement =
        CustodyStatement::new(CELL, VENUE, session, sequence, t(12), true)?.cash("USD")?;
    for position in gateway.positions() {
        let quantity = if position.object_id == object() {
            position.quantity + skew
        } else {
            position.quantity
        };
        statement = statement.holding(position.object_id.as_str(), quantity)?;
    }
    Ok(statement)
}

// --- the ledger binary, over mutual TLS --------------------------------------

#[derive(Debug)]
struct NoBroker;

impl FabricTransport for NoBroker {
    fn call(&mut self, _request: FabricRequest, _timeouts: Timeouts) -> Result<FabricResponse> {
        Err(Error::unavailable(
            "no broker in a custody-halt carrier test",
        ))
    }
}

#[derive(Debug)]
struct BriefSleeper;

impl Sleeper for BriefSleeper {
    fn sleep(&self, _duration: Duration) {
        std::thread::sleep(StdDuration::from_millis(1));
    }
}

fn start_ledger(dir: &Path, pki: &Pki) -> Result<qip_ledgerd::Running> {
    let mut variables: BTreeMap<String, String> = [
        (ENVIRONMENT, "workstation".to_string()),
        (DATA_DIR, dir.join("store").display().to_string()),
        (LISTEN, "127.0.0.1:0".to_string()),
        (CONSUMER_GROUP, "ledger".to_string()),
        (FABRIC_URL, "https://127.0.0.1:9".to_string()),
        (FABRIC_STREAM, "outcomes.test".to_string()),
        (FABRIC_PARTITIONS, "1".to_string()),
        (POLL_MS, "20".to_string()),
        (DEPLOYMENT, "local".to_string()),
        (ADMITTED_PEERS, pki::READER_NAME.to_string()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect();
    variables.extend(pki.variables());
    let config = LedgerConfig::parse(&variables)?;
    let connect: Connect = Arc::new(|| {
        let transport: Box<dyn FabricTransport + Send> = Box::new(NoBroker);
        Ok(transport)
    });
    qip_ledgerd::start(
        &config,
        Arc::new(SystemClock),
        Arc::new(BriefSleeper),
        connect,
    )
}

fn write_file(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("write TLS material");
    path.display().to_string()
}

fn reader_for(
    dir: &Path,
    pki: &Pki,
    port: &str,
    clock: Arc<dyn Clock>,
) -> Result<LedgerObligationsReader> {
    let tls = dir.join("api-tls");
    std::fs::create_dir_all(&tls).expect("api tls dir");
    let vars: BTreeMap<String, String> = [
        (
            URL_VARIABLE.to_string(),
            format!("https://localhost:{port}"),
        ),
        ("QIP_TLS_MODE".to_string(), "mtls".to_string()),
        (
            "QIP_TLS_CERTIFICATE_CHAIN_PATH".to_string(),
            write_file(&tls, "reader-chain.pem", &pki.reader.certificate_pem()),
        ),
        (
            "QIP_TLS_PRIVATE_KEY_PATH".to_string(),
            write_file(&tls, "reader-key.pem", &pki.reader.key_pem()),
        ),
        (
            "QIP_TLS_TRUST_ROOTS_PATH".to_string(),
            write_file(&tls, "roots.pem", &pki.ca.certificate_pem()),
        ),
    ]
    .into_iter()
    .collect();
    LedgerObligationsReader::from_lookup(&|name| vars.get(name).cloned(), Deployment::Local, clock)
}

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

// --- the property -------------------------------------------------------------

/// R12-LEDGER-8139: the ledger's own custody break reaches the cell through
/// the production carrier — real ledger store, real mutual-TLS read API,
/// qip-api's pull intake, signed by the centre, verified by the cell's
/// PolicyDownlink, and acknowledged only after the mesh carried it.
///
/// Mutation 1: in `MeshBackbone::halt_cell`, restate the halt at `now`
/// instead of signing the ledger's command — the issued-at assertion fails.
/// Mutation 2: in `halt_intake::carry`, skip the ledger acknowledgement —
/// the ledger reports the halt as still unacknowledged and the acknowledgement
/// assertion fails.
#[test]
fn a_ledger_custody_break_reaches_the_cells_downlink_through_the_production_carrier() -> Result<()>
{
    let dir = scratch("carrier");
    let pki = Pki::mint(&dir.join("tls"));
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));

    // A pass that fills, and the P1 prefix the ledger books before the venue's
    // statement. The venue then states one unit fewer at the shipped position.
    let (mut node, mut gateway, mut feed) = funded_node()?;
    let PassOutcome::Ran { report, .. } = pass(&mut node, &mut gateway, &mut feed, t(10))? else {
        panic!("premise: the node ran its pass");
    };
    assert_eq!(report.fills.len(), 1, "premise: the cell filled");
    let records = before_the_journaled_statement(&p1_after_a_fill(&mut node, "carrier")?);
    let at = shipped_position(&records);

    // The real ledger binary, over mutual TLS, admitting qip-api's identity.
    let running = start_ledger(&dir, &pki)?;
    for (offset, record) in records.iter().enumerate() {
        running.store().apply(&Delivery {
            partition: "p0".to_string(),
            offset: offset as u64,
            record_hash: sha256_hex(&serde_json::to_vec(record).expect("serialises")),
            record: record.clone(),
        })?;
    }
    let broken = statement(&gateway, at, -Decimal::ONE)?;
    let CustodyReconciliation::Broken { breaks, halt } =
        running.store().reconcile_custody(&broken)?
    else {
        panic!("a one-unit custody difference was not a break");
    };
    assert_eq!(breaks.len(), 1, "{breaks:?}");
    assert_eq!(breaks[0].direction, CustodyDirection::LedgerOverVenue);
    assert_eq!(halt.cell, CELL);
    assert_eq!(halt.issued_at, t(12));
    assert_eq!(
        running.store().unacknowledged_custody_halts()?.len(),
        1,
        "the break did not enter the ledger's custody-halt outbox"
    );

    // The centre: a real mesh backbone and a real cell downlink.
    let settings = MeshSettings {
        cells: vec![CellAddress {
            cell: CELL.to_string(),
            address: "127.0.0.1:0".to_string(),
        }],
        inbox_capacity: 64,
        spool_capacity: 64,
        regions: None,
    };
    let mut mesh = MeshBackbone::open(
        &settings,
        Arc::new(MemoryKeyValueStore::new()),
        clock.clone(),
        Some(KEY.to_vec()),
    )?;
    let cell_peer = mesh
        .cell_address(CELL)
        .ok_or_else(|| Error::not_found("the bound cell address"))?
        .to_string();
    let mut downlink = PolicyDownlink::connect(
        DownlinkConfig::new(
            CELL,
            mesh_config("policy-custody-halt", &format!("http://{cell_peer}")),
        ),
        KEY,
        clock.clone(),
        Arc::new(ThreadSleeper),
    )?;

    // qip-api pulls the ledger's outbox over mutual TLS, signs each halt for
    // its one cell, and acknowledges only what the mesh carried.
    let port = running
        .address()
        .rsplit_once(':')
        .expect("bound host:port")
        .1
        .to_string();
    let reader = reader_for(&dir, &pki, &port, clock.clone())?;
    let summary = halt_intake::carry(&reader, &mut mesh, t(13));
    assert_eq!(summary.offered, 1, "{summary:?}");
    assert_eq!(summary.acknowledged, 1, "{summary:?}");
    assert!(summary.problems.is_empty(), "{summary:?}");

    let batch = downlink.poll(t(14))?;
    assert_eq!(
        batch.halts.len(),
        1,
        "the cell did not receive the halt: {batch:?}"
    );
    assert!(batch.refused.is_empty(), "{:?}", batch.refused);
    assert_eq!(
        batch.halts[0].issued_at(),
        halt.issued_at,
        "the centre restated the ledger's halt instead of signing it"
    );
    assert!(
        batch.halts[0]
            .reason()
            .contains("custody reconciliation break at"),
        "{}",
        batch.halts[0].reason()
    );
    for verified in batch.halts {
        node.cell.apply_halt(verified, t(14));
    }
    assert!(
        node.cell.is_halted(),
        "the custody break did not halt the cell"
    );
    assert!(
        matches!(
            pass(&mut node, &mut gateway, &mut feed, t(20))?,
            PassOutcome::Halted { .. }
        ),
        "a halted cell ran its pass"
    );

    // The centre acknowledged the halt to the ledger only after the mesh
    // carried it: the row stays in the outbox, and no longer waits.
    let pending = running.store().pending_custody_halts()?;
    assert_eq!(
        pending.len(),
        1,
        "the ledger deleted the halt instead of acknowledging it"
    );
    assert!(
        running.store().unacknowledged_custody_halts()?.is_empty(),
        "the halt the mesh carried was not acknowledged to the ledger"
    );

    running.stop();
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
