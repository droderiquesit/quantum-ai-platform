//! The vertical slice, cell half: a simulated venue fill to a double-entry
//! ledger event.
//!
//! ```text
//! SimulatedFeed -> Cell::work (signal, netting, grant + region share, order gates)
//!   -> SimulatedGateway (paper venue) -> confirmed fill -> Cell journal (hash chain)
//!   -> Cell::flush -> FabricMirror -> SpoolWriter -> SegmentLog (the regional
//!      fabric's local durable spool) -> P1 OutcomeRecord
//!   -> PaperFill::try_from (paper fence) -> ledger::post -> LedgerEvent
//! ```
//!
//! Every hop is the production type. The spool is the fabric seam in process:
//! the same `SpoolWriter` the `qip-edge-node` binary runs, over the same
//! `SegmentLog`. The earlier tests stop at the spool and book its P1 records
//! directly; `a_fill_journaled_at_the_node_is_booked_by_the_real_ledger_over_the_fabric_broker`
//! runs the whole chain in one process: the node's `FabricSink` drain ships the
//! spooled P1 record through a real `qip-fabricd` broker and the started
//! `qip-ledgerd` consumes it into its real store (R12-REFLEX-5047).
//!
//! Correlation: a record that names an order is stamped with the chain id
//! derived from the cell, session and order id (`chain_correlation`); every
//! other record keeps the writer's session id. The join key across this half is
//! the order id plus the journal digest, and the id above them is asserted in
//! `vertical_slice_correlation.rs`, which also covers the signal origin.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::ledger::{Account, Direction, LedgerEvent, Settlement, SettlementState};
use qip_contracts::message::BookSide;
use qip_contracts::policy::{GrantManifest, PolicyPayload, Slot};
use qip_contracts::reflex::{Decision as Recorded, OutcomeRecord};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Decimal, ManualClock, SystemClock, dec, sha256_hex};
use qip_edge::cell::{CellConfig, PricingPolicy, WorkReport};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::{Journal, Mirror, MirrorBatch, ship};
use qip_edge::policy::VerifiedPolicy;
use qip_edge::settlement::{SettlementConvention, SettlementTerms};
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::event_fabric::drain::{
    Drain, DrainConfig, FabricSink, JOURNAL_STREAM, OUTCOMES_STREAM, Sink,
};
use qip_edge_node::event_fabric::mirror::FabricMirror;
use qip_edge_node::event_fabric::pressure::{DrainPublisher, PressureGauge, Thresholds};
use qip_edge_node::event_fabric::telemetry::OutboxTelemetry;
use qip_edge_node::event_fabric::writer::{
    self, RecordKind, SpoolWriter, SpooledRecord, Step, WriterConfig,
};
use qip_edge_node::feed::SimulatedFeed;
use qip_edge_node::gateway::SimulatedGateway;
use qip_edge_node::outbox::{
    FABRIC_PARTITION_VARIABLE, FABRIC_TOKEN_VARIABLE, FABRIC_URL_VARIABLE, read_fabric,
};
use qip_edge_node::pass::{PassOutcome, PassStats, run_pass};
use qip_edge_node::{NodeAssembly, assemble};
use qip_events::event_fabric::codec::{Batch, DecodeOutcome};
use qip_execution_engine::creation::{
    CreationAction, CreationAuthority, CreationPermissions, CreationRequest,
};
use qip_execution_engine::order::Side;
use qip_fabricd::config::{self as fabricd, Config as FabricdConfig};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_ledgerd::config::LedgerConfig;
use qip_ledgerd::consumer::Connect;
use qip_ledgerd::store::{Delivery, Disposition, LedgerStore, P1Record};
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_ledgerd::{Running as RunningLedger, start as start_ledger};
use qip_observability::metrics::Metrics;
use qip_portfolio::ledger::{PaperFill, post};
use qip_storage::MemoryBlobStore;
use qip_storage::segment::log::{SegmentLog, SegmentLogConfig};
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use qip_transport::event_fabric::auth::BearerToken;
use qip_transport::event_fabric::transport::{FabricTransport, HttpTransport};
use qip_transport::retry::ThreadSleeper;
use qip_transport::tls::LinkSecurity;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration as StdDuration, Instant};

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const STRATEGY: &str = "always-enter";
const ENVELOPE_KEY: &[u8] = b"vertical-slice-envelope-key";
const RESERVATION_GATE: &str = "region_reservation";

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

fn grant_with(gross: Decimal, order: Decimal, loss: Decimal) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(STRATEGY),
            CELL,
            gross,
            order,
            loss,
            vec![venue()],
            t(0),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("")?;
    let capital = unsigned.gross_limit();
    let unsigned = unsigned.with_exposure(qip_contracts::capital::ExposureBounds::bounded(
        2_500,
        qip_core::Decimal::ONE,
        capital,
    )?)?;
    // ADR 0126 decision 2: the assembled cell requires a drawdown stop, as
    // the centre's issuer signs one at the loss limit into every grant.
    let loss_limit = unsigned.loss_limit();
    let unsigned = unsigned.with_drawdown(qip_contracts::DrawdownBounds::bounded(
        loss_limit, None, None,
    )?)?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(unsigned.signed(signature), ENVELOPE_KEY, CELL, t(1))
}

fn share_policy(grants: Vec<String>) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(1, CELL, t(5));
    payload.capital_grants = Slot::produced(
        GrantManifest {
            live_grants: grants,
        },
        t(5),
    );
    VerifiedPolicy::verify(payload.signed(ENVELOPE_KEY)?, ENVELOPE_KEY, CELL, t(5))
}

/// A node holding one firing strategy under `grant`, with or without the
/// centre's region share, and a venue whose touch is seeded on both sides.
/// The venue may list `object()` on demand and seed it, the one instrument
/// seeded and traded here, and nothing else.
fn node(
    grant: VerifiedEnvelope,
    funded: bool,
) -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    node_settling(grant, funded, SettlementTerms::instant())
}

/// [`node`], with the venue settling on `terms` (ADR 0530): installed on
/// the gateway before anything is seeded, and stated to the cell from the
/// gateway, the way `qip-edge-node`'s `main` does it.
fn node_settling(
    grant: VerifiedEnvelope,
    funded: bool,
    terms: SettlementTerms,
) -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    let mut node = assemble(config, features, Arc::new(SystemClock), allocation, None)?;
    let mut gateway = permitting_to_seed(SimulatedGateway::new(venue(), 7, t(0))?, &[&object()])?;
    gateway.install_settlement_terms(terms)?;
    gateway.seed_touch(&object(), Side::Buy, dec!("99"), dec!("500"), t(1))?;
    gateway.seed_touch(&object(), Side::Sell, dec!("101"), dec!("400"), t(1))?;
    let feed = SimulatedFeed::new(venue());
    feed.attach_settling(&mut node.cell, gateway.settlement_terms())?;
    let (compiled, program) = firing_strategy()?;
    let named = grant.signature().to_string();
    node.cell
        .deploy_with_pricing(compiled, program, grant, PricingPolicy::Marketable)?;
    if funded {
        node.cell.apply_policy(share_policy(vec![named])?, t(5))?;
    }
    Ok((node, gateway, feed))
}

fn funded_node() -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    node(
        grant_with(dec!("1000000"), dec!("100000"), dec!("50000"))?,
        true,
    )
}

fn one_pass(
    node: &mut NodeAssembly,
    gateway: &mut SimulatedGateway,
    feed: &mut SimulatedFeed,
    now: Timestamp,
) -> Result<WorkReport> {
    match run_pass(
        &mut node.cell,
        gateway,
        feed,
        None,
        &mut PassStats::default(),
        now,
    )? {
        PassOutcome::Ran { report, .. } => Ok(*report),
        other => panic!("the node did not run its pass: {other:?}"),
    }
}

// --- the spool: the regional fabric's durable seam ---------------------------

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn scratch(label: &str) -> PathBuf {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-vertical-slice-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// The writer the binary runs, over a real `SegmentLog`, plus a mirror that
/// also remembers every batch it was handed so a test can replay one.
struct Fabric {
    writer: SpoolWriter<Arc<SegmentLog>>,
    mirror: Recording,
    // Held so the writer's heartbeat has a gauge to beat.
    _gauge: PressureGauge,
    // The same log the writer appends to, handed to the drain the way the
    // binary hands it over.
    spool: Arc<SegmentLog>,
    telemetry: Arc<OutboxTelemetry>,
    // The drain's handle, passed once into Drain::open.
    drain_publisher: Option<DrainPublisher>,
}

#[derive(Debug)]
struct Recording {
    inner: FabricMirror,
    seen: Vec<MirrorBatch>,
}

impl Mirror for Recording {
    fn ship(&mut self, batch: MirrorBatch) -> Result<()> {
        self.seen.push(batch.clone());
        self.inner.ship(batch)
    }
}

fn fabric(label: &str) -> Fabric {
    let dir = scratch(label);
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));
    let spool =
        Arc::new(SegmentLog::open(&dir, SegmentLogConfig::new(Arc::clone(&clock))).expect("spool"));
    let thresholds = Thresholds::new(
        1 << 40,
        Decimal::parse("0.5").expect("literal"),
        Decimal::parse("0.9").expect("literal"),
    )
    .expect("thresholds");
    let (gauge, publisher, drain_publisher) =
        PressureGauge::new(thresholds, clock, Duration::from_secs(5)).expect("gauge");
    let telemetry = Arc::new(OutboxTelemetry::new(Arc::new(Metrics::new(
        "qip-edge-node",
    ))));
    let (sender, receiver) = writer::channel(16).expect("channel");
    let config = WriterConfig::new(CELL, t(0), std::time::Duration::from_millis(5), 64)
        .expect("writer config");
    let writer = SpoolWriter::open(
        Arc::clone(&spool),
        receiver,
        publisher,
        Arc::clone(&telemetry),
        config,
    )
    .expect("writer");
    Fabric {
        writer,
        mirror: Recording {
            inner: FabricMirror::new(CELL, sender).expect("mirror"),
            seen: Vec::new(),
        },
        _gauge: gauge,
        spool,
        telemetry,
        drain_publisher: Some(drain_publisher),
    }
}

impl Fabric {
    fn drain(&mut self) {
        for _ in 0..64 {
            if self.writer.step().expect("the writer beats") == Step::Idle {
                return;
            }
        }
        panic!("the writer never went idle");
    }

    fn records(&self) -> Vec<SpooledRecord> {
        writer::records(&self.spool).expect("the spool reads back")
    }

    /// Deliver everything the spool currently holds through `sink`, as the
    /// node's drain thread does. The sink's `deliver` blocks on the broker's
    /// archived acknowledgement for P1, so this waits for the broker's own
    /// housekeeping thread to seal and archive each batch.
    fn deliver_to(&mut self, sink: FabricSink) -> Result<()> {
        let publisher = self
            .drain_publisher
            .take()
            .expect("the drain publisher is handed once");
        let mut drain = Drain::open(
            Arc::clone(&self.spool),
            vec![Box::new(sink) as Box<dyn Sink>],
            publisher,
            Arc::clone(&self.telemetry),
            DrainConfig::new(StdDuration::from_millis(5), StdDuration::from_millis(1), 64)?,
        )?;
        let target = self.spool.high_water();
        let deadline = Instant::now() + StdDuration::from_secs(60);
        loop {
            let step = drain.step()?;
            if drain.cursors().values().next().copied().unwrap_or(0) >= target {
                return Ok(());
            }
            assert!(
                Instant::now() < deadline,
                "the spool never drained to the fabric: {step:?}"
            );
            std::thread::sleep(StdDuration::from_millis(20));
        }
    }

    /// Every P1 outcome in the spool, decoded.
    fn outcomes(&self) -> Vec<(SpooledRecord, OutcomeRecord)> {
        let topic = RecordKind::OutcomeRecorded.binding().topic;
        self.records()
            .into_iter()
            .filter(|record| record.event.topic == topic)
            .map(|record| {
                let outcome: OutcomeRecord =
                    serde_json::from_value(record.event.payload.clone()).expect("an outcome");
                (record, outcome)
            })
            .collect()
    }
}

// --- the broker and the started ledger ---------------------------------------

/// The real `qip-fabricd` composition on loopback, serving the committed local
/// catalogue with the one grant this cell's identity needs. The committed
/// catalogue grants `reflex:cell-local`; the slice's cell is `london-1`, so a
/// copy of the two reflex produce grants is added for `reflex:london-1`.
struct Broker {
    root: PathBuf,
    address: String,
    running: Option<qip_fabricd::Running>,
    cell_token: String,
    ledger_token: String,
}

impl Broker {
    fn start() -> Self {
        let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
        let root = scratch("broker");
        let catalogue_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../infrastructure/event-fabric/streams.local.json");
        let mut catalogue: serde_json::Value = serde_json::from_slice(
            &std::fs::read(&catalogue_path).expect("the committed local catalogue"),
        )
        .expect("the committed local catalogue is JSON");
        let cell_identity = format!("reflex:{CELL}");
        let grants = catalogue["grants"].as_array_mut().expect("grants");
        let templates: Vec<serde_json::Value> = grants
            .iter()
            .filter(|grant| {
                grant["identity"] == "reflex:cell-local"
                    && matches!(grant["stream"].as_str(), Some(stream) if stream == OUTCOMES_STREAM || stream == JOURNAL_STREAM)
            })
            .cloned()
            .collect();
        assert_eq!(
            templates.len(),
            2,
            "the committed catalogue grants the local cell produce on both reflex streams"
        );
        for mut grant in templates {
            grant["identity"] = serde_json::Value::String(cell_identity.clone());
            grants.push(grant);
        }
        std::fs::write(
            root.join("streams.json"),
            serde_json::to_vec(&catalogue).expect("the catalogue serialises"),
        )
        .expect("the catalogue writes");
        let cell_token = format!("fixture-token-cell-{unique}-00000000000000000000000000000");
        let ledger_token = format!("fixture-token-ledger-{unique}-000000000000000000000000000");
        let identities = format!(
            "{cell_identity} {}\nledger {}\n",
            sha256_hex(cell_token.as_bytes()),
            sha256_hex(ledger_token.as_bytes())
        );
        std::fs::write(root.join("identities"), identities).expect("the identities write");
        let variables: BTreeMap<String, String> = [
            (fabricd::DATA_DIR, root.join("data").display().to_string()),
            (
                fabricd::CATALOGUE,
                root.join("streams.json").display().to_string(),
            ),
            (
                fabricd::IDENTITIES_FILE,
                root.join("identities").display().to_string(),
            ),
            (
                fabricd::ARCHIVE_DIR,
                root.join("archive").display().to_string(),
            ),
            (fabricd::LISTEN, "127.0.0.1:0".to_string()),
            (fabricd::HEALTH_LISTEN, "127.0.0.1:0".to_string()),
            (fabricd::PARTITIONS, "1".to_string()),
            (fabricd::REGION, REGION.to_string()),
            (fabricd::SEGMENT_BYTES, "1".to_string()),
            (fabricd::HOUSEKEEPING_MS, "20".to_string()),
            (fabricd::DEPLOYMENT, "local".to_string()),
            (
                qip_transport::tls::TLS_MODE_VARIABLE,
                "plaintext".to_string(),
            ),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
        let config = FabricdConfig::parse(&variables).expect("the broker's configuration parses");
        let running = qip_fabricd::start_with_archive(
            &config,
            Arc::new(SystemClock),
            Some(Arc::new(MemoryBlobStore::new())),
        )
        .expect("fabricd starts");
        let address = running.address().to_string();
        Self {
            root,
            address,
            running: Some(running),
            cell_token,
            ledger_token,
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The sink the binary builds: `FabricSettings::sink` over the node's cell.
    fn sink(&self) -> FabricSink {
        let url = self.url();
        let token = self.cell_token.clone();
        let lookup = move |name: &str| match name {
            FABRIC_URL_VARIABLE => Some(url.clone()),
            FABRIC_TOKEN_VARIABLE => Some(token.clone()),
            FABRIC_PARTITION_VARIABLE => Some("0".to_string()),
            _ => None,
        };
        read_fabric(&lookup)
            .expect("valid fabric settings")
            .expect("configured")
            .sink(
                CELL,
                REGION,
                Arc::new(SystemClock),
                &LinkSecurity::plaintext_for_tests(),
            )
            .expect("a fabric sink")
    }

    fn connect(&self) -> Connect {
        let url = self.url();
        let token = self.ledger_token.clone();
        Arc::new(move || {
            let transport: Box<dyn FabricTransport + Send> = Box::new(HttpTransport::new(
                url.clone(),
                BearerToken::new(token.clone())?,
            ));
            Ok(transport)
        })
    }

    fn start_ledger(&self, ledger_dir: &std::path::Path) -> RunningLedger {
        let variables: BTreeMap<String, String> = [
            (qip_ledgerd::config::ENVIRONMENT, "workstation".to_string()),
            (
                qip_ledgerd::config::DATA_DIR,
                ledger_dir.display().to_string(),
            ),
            (qip_ledgerd::config::LISTEN, "127.0.0.1:0".to_string()),
            (qip_ledgerd::config::CONSUMER_GROUP, "ledger".to_string()),
            (qip_ledgerd::config::FABRIC_URL, self.url()),
            (
                qip_ledgerd::config::FABRIC_STREAM,
                OUTCOMES_STREAM.to_string(),
            ),
            (qip_ledgerd::config::FABRIC_PARTITIONS, "1".to_string()),
            (qip_ledgerd::config::POLL_MS, "20".to_string()),
            (qip_ledgerd::config::DEPLOYMENT, "local".to_string()),
            (
                qip_transport::tls::TLS_MODE_VARIABLE,
                "plaintext".to_string(),
            ),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
        let config = LedgerConfig::parse(&variables).expect("the ledger's configuration parses");
        start_ledger(
            &config,
            Arc::new(SystemClock),
            Arc::new(ThreadSleeper),
            self.connect(),
        )
        .expect("the ledger starts against the broker")
    }

    fn outcome_batches(&self) -> Vec<Batch> {
        let broker = self
            .running
            .as_ref()
            .expect("the broker is running")
            .service()
            .broker();
        let response = broker
            .fetch(OUTCOMES_STREAM, 0, 0, 64 * 1024 * 1024)
            .expect("the broker answers a fetch");
        let mut bytes =
            qip_core::hash::from_hex(response.batches()).expect("the fetched batches are hex");
        let mut batches = Vec::new();
        while !bytes.is_empty() {
            let DecodeOutcome::Complete(batch) =
                Batch::decode(&bytes).expect("a stored batch decodes")
            else {
                panic!("a fetch never returns a torn batch");
            };
            let consumed = batch.encode().expect("the decoded batch re-encodes").len();
            batches.push(batch);
            bytes.drain(..consumed);
        }
        batches
    }

    /// P1 `Filled` outcome records the broker holds from this cell's producer.
    fn cell_filled_outcomes(&self) -> u64 {
        let topic = RecordKind::OutcomeRecorded.binding().topic;
        let mut count = 0u64;
        for batch in self.outcome_batches() {
            if batch.producer_id != CELL {
                continue;
            }
            for record in &batch.records {
                let event = record
                    .decode_payload(batch.encoding)
                    .expect("a stored record decodes");
                if event.topic != topic {
                    continue;
                }
                let outcome: OutcomeRecord = serde_json::from_value(event.payload)
                    .expect("an outcome record's payload decodes");
                if matches!(outcome.entry.decision, Recorded::Filled { .. }) {
                    count += 1;
                }
            }
        }
        count
    }
}

impl Drop for Broker {
    fn drop(&mut self) {
        if let Some(running) = self.running.take() {
            running.stop();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn filled_outcomes(fabric: &Fabric) -> Vec<OutcomeRecord> {
    fabric
        .outcomes()
        .into_iter()
        .map(|(_, outcome)| outcome)
        .filter(|outcome| matches!(outcome.entry.decision, Recorded::Filled { .. }))
        .collect()
}

/// Per unit, debits minus credits across every posting: zero for a balanced
/// event.
fn imbalance(event: &LedgerEvent) -> BTreeMap<String, Decimal> {
    let mut by_unit: BTreeMap<String, Decimal> = BTreeMap::new();
    for posting in event.postings() {
        let entry = by_unit.entry(posting.unit.clone()).or_insert(Decimal::ZERO);
        match posting.direction {
            Direction::Debit => *entry += posting.amount,
            Direction::Credit => *entry -= posting.amount,
        }
    }
    by_unit
}

// --- the happy path ----------------------------------------------------------

#[test]
fn a_simulated_fill_reaches_the_fabric_spool_and_is_booked_as_one_balanced_ledger_event()
-> Result<()> {
    let (mut node, mut gateway, mut feed) = funded_node()?;
    let mut fabric = fabric("happy");

    // HOP: signal, capital gates, order, paper venue, confirmed fill.
    assert_eq!(gateway.class(), "simulated", "the venue is the simulator");
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(report.signals.len(), 1, "the strategy fired");
    assert_eq!(
        report.orders.len(),
        1,
        "one order was sent: {:?}",
        report.refusals
    );
    assert_eq!(
        report.fills.len(),
        1,
        "the paper venue filled it on the pass"
    );
    let order = &report.orders[0];
    assert_eq!(gateway.submitted_count(), 1);
    assert_eq!(order.venue, venue());
    assert_eq!(report.fills[0].quantity, order.quantity);

    // HOP: cell position equals the venue's own record.
    let position = node.cell.position(&venue(), &object());
    assert_eq!(position, order.quantity);
    let venue_side: Decimal = gateway
        .positions()
        .iter()
        .map(|snapshot| snapshot.quantity)
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(position, venue_side, "the cell and the venue disagree");

    // HOP: journal -> fabric mirror -> spool. A second flush ships nothing.
    let shipped = node.cell.flush(&mut fabric.mirror, t(11))?;
    assert!(shipped > 0, "premise: the journal had entries to ship");
    fabric.drain();
    assert_eq!(
        node.cell.flush(&mut fabric.mirror, t(12))?,
        0,
        "nothing is shipped twice"
    );
    fabric.drain();

    // HOP: the outcome is on P1 with the journal's own digest.
    let outcomes = filled_outcomes(&fabric);
    assert_eq!(outcomes.len(), 1, "exactly one Filled outcome on P1");
    let outcome = &outcomes[0];
    let Recorded::Filled {
        order_id,
        simulated,
        side,
        quote_unit,
        ..
    } = &outcome.entry.decision
    else {
        panic!("filtered to Filled");
    };
    assert_eq!(order_id, &order.order_id, "the order id is the join key");
    assert!(*simulated);
    assert_eq!(
        *side,
        Some(BookSide::Ask),
        "a buy is booked on the venue's ask"
    );
    assert!(
        quote_unit.is_some(),
        "the cell stated the quote unit the ledger needs"
    );
    let journaled = node
        .cell
        .journal()
        .entries()
        .iter()
        .find(|entry| entry.sequence == outcome.journal_sequence)
        .expect("the journal entry the outcome points at");
    assert_eq!(journaled.digest, outcome.journal_digest);
    assert_eq!(journaled, &outcome.entry);

    // Two ids now, not one per session (finding C2 closed): the fill's records
    // carry its chain, derived from the cell, session and order id, and the
    // records that name no order keep the session id. This cell was never told
    // its session, so it opens no ChainOpened link; the full chain join is in
    // `vertical_slice_correlation.rs`.
    let correlations: BTreeSet<String> = fabric
        .records()
        .iter()
        .map(|record| record.event.lineage.correlation_id.as_str().to_string())
        .collect();
    assert_eq!(correlations.len(), 2, "{correlations:?}");
    let (spooled, _) = fabric
        .outcomes()
        .into_iter()
        .find(|(_, candidate)| candidate.journal_sequence == outcome.journal_sequence)
        .expect("the fill's own P1 record");
    assert_eq!(
        outcome.correlation(),
        Some(spooled.event.lineage.correlation_id.clone()),
        "the outcome's lineage is not the chain its body derives"
    );

    // HOP: the paper fence, then the double-entry posting.
    let fill = PaperFill::try_from(outcome)?;
    let event = post(&fill)?;
    assert_eq!(event.settlement(), Settlement::Simulated);
    assert_eq!(event.source().order_id, order.order_id);
    assert_eq!(event.source().cell, CELL);
    assert_eq!(event.source().journal_digest, outcome.journal_digest);
    assert!(
        imbalance(&event).values().all(|net| net.is_zero()),
        "the ledger event does not balance per unit: {:?}",
        imbalance(&event)
    );
    let object_unit = object().as_str().to_string();
    let trading = Account::Trading {
        cell: CELL.to_string(),
        strategy: STRATEGY.to_string(),
    };
    let held: Decimal = event
        .postings()
        .iter()
        .filter(|posting| posting.account == trading && posting.unit == object_unit)
        .map(|posting| match posting.direction {
            Direction::Debit => posting.amount,
            Direction::Credit => -posting.amount,
        })
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(
        held, position,
        "the ledger holds what the cell and the venue hold"
    );
    let cash: Decimal = event
        .postings()
        .iter()
        .filter(|posting| posting.account == trading && posting.unit != object_unit)
        .map(|posting| match posting.direction {
            Direction::Debit => -posting.amount,
            Direction::Credit => posting.amount,
        })
        .fold(Decimal::ZERO, |a, b| a + b);
    assert_eq!(
        cash,
        report.fills[0].quantity * report.fills[0].price,
        "the cash leg is quantity times the venue's fill price"
    );
    Ok(())
}

// --- negatives ---------------------------------------------------------------

/// What a refused pass must leave: no order at the venue, no position, and a
/// journal that says the pass happened. (That nothing outcome-shaped reached P1
/// is asserted by each caller, from the spool.)
fn assert_nothing_reached_the_venue(node: &NodeAssembly, gateway: &SimulatedGateway) {
    assert_eq!(gateway.submitted_count(), 0, "the venue saw an order");
    assert_eq!(node.cell.position(&venue(), &object()), Decimal::ZERO);
    assert!(
        !node.cell.journal().entries().is_empty(),
        "premise: the refused pass was journaled"
    );
}

#[test]
fn an_unfunded_cell_is_refused_at_capital_authorisation_and_books_nothing() -> Result<()> {
    let (mut node, mut gateway, mut feed) = node(
        grant_with(dec!("1000000"), dec!("100000"), dec!("50000"))?,
        false,
    )?;
    let mut fabric = fabric("unfunded");
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(report.signals.len(), 1, "premise: the strategy fired");
    assert!(report.orders.is_empty());
    assert_eq!(
        report
            .refusals
            .iter()
            .filter(|(gate, _)| gate == RESERVATION_GATE)
            .count(),
        1,
        "{:?}",
        report.refusals
    );
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();
    assert!(
        filled_outcomes(&fabric).is_empty(),
        "a refused pass produced a fill outcome"
    );
    assert!(
        fabric.outcomes().is_empty(),
        "a refused pass produced any P1 outcome"
    );
    assert_nothing_reached_the_venue(&node, &gateway);
    Ok(())
}

#[test]
fn an_order_past_the_grants_per_order_limit_is_refused_at_the_capital_gate_before_the_venue()
-> Result<()> {
    // Premise: a grant whose per-order limit clears the strategy's order sends
    // it, so the refusal below is the limit and not a cell that cannot trade.
    let (mut roomy, mut roomy_gateway, mut roomy_feed) = node(
        grant_with(dec!("1000000"), dec!("500"), dec!("50000"))?,
        true,
    )?;
    let sent = one_pass(&mut roomy, &mut roomy_gateway, &mut roomy_feed, t(10))?;
    assert_eq!(sent.orders.len(), 1, "{:?}", sent.refusals);
    let notional = sent.orders[0].quantity * sent.orders[0].price;
    assert!(
        notional > dec!("200") && notional <= dec!("500"),
        "{notional}"
    );

    let (mut node, mut gateway, mut feed) = node(
        grant_with(dec!("1000000"), dec!("200"), dec!("50000"))?,
        true,
    )?;
    let mut fabric = fabric("order-limit");
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(report.signals.len(), 1, "premise: the strategy fired");
    assert!(report.orders.is_empty(), "{:?}", report.orders);
    assert_eq!(report.refusals.len(), 1, "{:?}", report.refusals);
    let (gate, reason) = &report.refusals[0];
    assert_eq!(gate, "capital");
    assert!(reason.contains("200 order limit"), "{reason}");
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();
    assert!(
        fabric.outcomes().is_empty(),
        "a refused order produced a P1 outcome"
    );
    assert_nothing_reached_the_venue(&node, &gateway);
    Ok(())
}

#[test]
fn a_halted_cell_sends_nothing_and_the_ledger_has_nothing_to_book() -> Result<()> {
    let (mut node, mut gateway, mut feed) = funded_node()?;
    let mut fabric = fabric("halted");
    node.cell.apply_polled_halt(
        qip_edge::cell::PolledHalt::Engaged("drill".to_string()),
        t(5),
    );
    assert!(node.cell.is_halted(), "premise: the cell is halted");
    let outcome = run_pass(
        &mut node.cell,
        &mut gateway,
        &mut feed,
        None,
        &mut PassStats::default(),
        t(10),
    )?;
    assert!(matches!(outcome, PassOutcome::Halted { .. }), "{outcome:?}");
    assert_eq!(gateway.submitted_count(), 0);
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();
    assert!(filled_outcomes(&fabric).is_empty());
    Ok(())
}

/// Ship a hand-built journal of one decision through the real mirror, writer
/// and spool, and hand back the outcome records that reached P1.
fn spool_of(decision: Recorded) -> Vec<OutcomeRecord> {
    let mut fabric = fabric("hand-built");
    let mut journal = Journal::new();
    journal.record(decision, t(1));
    ship(&mut journal, &mut fabric.mirror, CELL, Vec::new(), t(2)).expect("room in the channel");
    fabric.drain();
    fabric
        .outcomes()
        .into_iter()
        .map(|(_, outcome)| outcome)
        .collect()
}

fn filled(simulated: bool, shares: Vec<(String, String)>, side: Option<BookSide>) -> Recorded {
    Recorded::Filled {
        order_id: "ord-hand-built".to_string(),
        venue: VENUE.to_string(),
        object: "obj-ACME".to_string(),
        quantity: "5".to_string(),
        price: "101".to_string(),
        simulated,
        shares,
        side,
        quote_unit: Some("GBP".to_string()),
        fee: None,
        decision_sequence: None,
    }
}

#[test]
fn the_ledger_refuses_a_live_fill_and_a_fill_it_cannot_book_exactly() -> Result<()> {
    let share = vec![("alpha".to_string(), "5".to_string())];

    // Premise: the same fill, simulated and complete, books. Without it the
    // refusals below could be a ledger that books nothing.
    let good = spool_of(filled(true, share.clone(), Some(BookSide::Ask)));
    assert_eq!(good.len(), 1);
    post(&PaperFill::try_from(&good[0])?)?;

    // ADR 0100 section 9's fourth paper fence: a fill not flagged simulated
    // has no type to be booked with.
    let live = spool_of(filled(false, share.clone(), Some(BookSide::Ask)));
    assert_eq!(live.len(), 1, "the writer still records the fact");
    let refusal = PaperFill::try_from(&live[0]).unwrap_err();
    assert!(
        refusal.message().contains("simulated"),
        "{}",
        refusal.message()
    );

    // A fill with no side cannot say debit from credit.
    let sideless = spool_of(filled(true, share, None));
    assert!(PaperFill::try_from(&sideless[0]).is_err());

    // Shares that do not sum to the fill are refused, not re-split.
    let uneven = spool_of(filled(
        true,
        vec![("alpha".to_string(), "4".to_string())],
        Some(BookSide::Ask),
    ));
    let refusal = PaperFill::try_from(&uneven[0]).unwrap_err();
    assert!(refusal.message().contains("sum"), "{}", refusal.message());
    Ok(())
}

#[test]
fn a_replayed_journal_batch_cannot_become_a_second_outcome_and_a_replayed_posting_is_identical()
-> Result<()> {
    let (mut node, mut gateway, mut feed) = funded_node()?;
    let mut fabric = fabric("replay");
    one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();
    assert_eq!(
        filled_outcomes(&fabric).len(),
        1,
        "premise: one fill is booked"
    );
    let before = fabric.records().len();
    let batch = fabric
        .mirror
        .seen
        .first()
        .cloned()
        .expect("a batch was shipped");

    // The same batch delivered again does not chain onto the session's tail, so
    // the writer declares a gap rather than writing the fill a second time.
    fabric.mirror.ship(batch)?;
    fabric.drain();
    assert_eq!(
        filled_outcomes(&fabric).len(),
        1,
        "a replayed batch produced a second Filled outcome"
    );
    assert!(fabric.records().len() >= before, "the spool only grows");

    // And posting the one outcome twice yields byte-identical events carrying
    // the same source key, which is what lets the ledger store deduplicate.
    let outcome = &filled_outcomes(&fabric)[0];
    let first = post(&PaperFill::try_from(outcome)?)?;
    let second = post(&PaperFill::try_from(outcome)?)?;
    assert_eq!(first, second);
    assert_eq!(first.source(), second.source());
    Ok(())
}

// --- the last hop: the real ledger store -----------------------------------------

/// FINDING G5, cell half: the spool's own P1 records, in spool order, applied
/// to the production `LedgerStore`. Until `qip-ledgerd` was a dev-dependency
/// this stopped at `post`; here the chain check, the paper fence, the atomic
/// batch and the idempotent re-apply are the store's own.
#[test]
fn the_cells_spooled_p1_records_are_booked_by_the_real_ledger_store_once() -> Result<()> {
    let (mut node, mut gateway, mut feed) = funded_node()?;
    let mut fabric = fabric("store");
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(report.orders.len(), 1, "premise: the cell sent an order");
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();

    let p1_topics = [
        RecordKind::OutcomeRecorded.binding().topic,
        RecordKind::ChainSpan.binding().topic,
    ];
    let records: Vec<P1Record> = fabric
        .records()
        .into_iter()
        .filter(|record| p1_topics.contains(&record.event.topic))
        .map(|record| {
            if record.event.topic == RecordKind::OutcomeRecorded.binding().topic {
                P1Record::Outcome(Box::new(
                    serde_json::from_value(record.event.payload.clone()).expect("an outcome"),
                ))
            } else {
                P1Record::Span(writer::chain_span(&record.event).expect("a span"))
            }
        })
        .collect();
    assert!(
        records
            .iter()
            .any(|r| matches!(r, P1Record::Outcome(o) if matches!(o.entry.decision, Recorded::Filled { .. }))),
        "premise: the fill is on P1"
    );

    let dir = scratch("store-ledger");
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));
    let store = LedgerStore::open(
        &dir,
        qip_storage::EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )?;
    let deliveries: Vec<Delivery> = records
        .iter()
        .enumerate()
        .map(|(offset, record)| Delivery {
            partition: "p0".to_string(),
            offset: offset as u64,
            record_hash: qip_core::sha256_hex(&serde_json::to_vec(record).expect("serialises")),
            record: record.clone(),
        })
        .collect();
    let mut posted = 0;
    for delivery in &deliveries {
        if matches!(store.apply(delivery)?, Disposition::Posted { .. }) {
            posted += 1;
        }
    }
    assert_eq!(posted, 1, "exactly the fill posted");

    let trading = Account::Trading {
        cell: CELL.to_string(),
        strategy: STRATEGY.to_string(),
    };
    let order = &report.orders[0];
    let fill = &report.fills[0];
    assert_eq!(
        store.balance(&trading, object().as_str())?,
        node.cell.position(&venue(), &object()),
        "the ledger holds the cell's position"
    );
    assert_eq!(
        store.balance(&trading, "USD")?,
        -(fill.quantity * fill.price),
        "cash is minus quantity times the venue's price"
    );
    assert_eq!(order.order_id, fill.order_id);
    assert!(store.trial_balance()?.values().all(|t| t.is_zero()));

    // The whole partition again: nothing moves.
    let balances = store.balances()?;
    for delivery in &deliveries {
        assert_eq!(store.apply(delivery)?, Disposition::Duplicate);
    }
    assert_eq!(store.balances()?, balances);
    assert_eq!(store.refold()?, balances);
    Ok(())
}

// --- settlement on a cycle: T+2 to cash (R12-LEDGER-1197, ADR 0530) --------------

/// Any outcome of a pass: after the grant expires a pass may refuse or halt,
/// and the venue's reports are confirmed on every arm (`run_pass`).
fn any_pass(
    node: &mut NodeAssembly,
    gateway: &mut SimulatedGateway,
    feed: &mut SimulatedFeed,
    now: Timestamp,
) -> Result<()> {
    run_pass(
        &mut node.cell,
        gateway,
        feed,
        None,
        &mut PassStats::default(),
        now,
    )?;
    Ok(())
}

fn settled_entries(node: &NodeAssembly) -> Vec<Recorded> {
    node.cell
        .journal()
        .entries()
        .iter()
        .map(|entry| entry.decision.clone())
        .filter(|decision| matches!(decision, Recorded::Settled { .. }))
        .collect()
}

/// The end-to-end bar of R12-LEDGER-1197: a simulated fill at a T+2 venue,
/// from the cell's pass through the spool to the production `LedgerStore`,
/// holds its cash in settlement on the trade date and through the next
/// settlement day, and reaches the book's cash on the second settlement day
/// and not a pass before.
///
/// The failure this prevents is the one ADR 0130 was written for: the
/// ledger calling a T+2 venue's cash spendable at the fill while the cell's
/// settlement gate says it is not — or, once the ledger held it (ADR 0440),
/// holding it for ever because nothing in a running node ever reported the
/// settlement. Trade date Thursday 2025-10-09 08:53 UTC, inside the 16:00
/// cut-off, so T+2 on the weekday calendar is Monday 09:00 UTC: the weekend
/// in between is the other thing this proves, since a clock counting
/// calendar days would settle on Saturday.
///
/// Mutation verified (ADR 0530): `settle_due`'s `settlement_date <= now`
/// made `true` settles on the Friday pass and fails "settled before its
/// second settlement day"; `Cell::confirm_execution_reports` with its
/// `settlements()` loop removed journals nothing and fails "the venue's
/// settlement never reached the journal"; recording fills in the
/// gateway's `execution_reports` removed leaves nothing unsettled and fails
/// the `unsettled_count` premise.
#[test]
fn a_t_plus_two_simulated_fill_reaches_the_books_cash_on_the_second_settlement_day_and_not_before()
-> Result<()> {
    let terms = SettlementTerms::weekday(SettlementConvention::T2)?;
    let (mut node, mut gateway, mut feed) = node_settling(
        grant_with(dec!("1000000"), dec!("100000"), dec!("50000"))?,
        true,
        terms.clone(),
    )?;
    assert_eq!(
        t(0).weekday(),
        3,
        "premise: the trade date is a Thursday (Monday is 0)"
    );
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(
        report.fills.len(),
        1,
        "premise: the paper venue filled: {:?}",
        report.refusals
    );
    let fill = report.fills[0].clone();
    assert_eq!(
        gateway.unsettled_count(),
        1,
        "premise: the venue holds the fill in settlement"
    );
    let monday_nine = t(0)
        .start_of_day()
        .saturating_add(Duration::from_secs(4 * 86_400 + 9 * 3_600));
    assert_eq!(terms.available_at(t(10))?, monday_nine);

    // Friday, the first settlement day, and Monday a second before 09:00:
    // nothing settles.
    for before in [
        t(0).start_of_day()
            .saturating_add(Duration::from_secs(86_400 + 12 * 3_600)),
        monday_nine.saturating_add(Duration::from_secs(-1)),
    ] {
        any_pass(&mut node, &mut gateway, &mut feed, before)?;
        assert!(
            settled_entries(&node).is_empty(),
            "settled before its second settlement day, at {}",
            before.to_rfc3339()
        );
    }
    any_pass(&mut node, &mut gateway, &mut feed, monday_nine)?;
    let settled = settled_entries(&node);
    assert_eq!(
        settled,
        vec![Recorded::Settled {
            order_id: fill.order_id.clone(),
            venue: VENUE.to_string(),
            settlement_date: monday_nine,
            simulated: true,
        }],
        "the venue's settlement never reached the journal"
    );
    assert_eq!(
        gateway.unsettled_count(),
        0,
        "a settled order is still held"
    );
    any_pass(
        &mut node,
        &mut gateway,
        &mut feed,
        monday_nine.saturating_add(Duration::from_secs(60)),
    )?;
    assert_eq!(settled_entries(&node).len(), 1, "an order settled twice");

    // The spool, in order, into the real store told that this venue settles
    // on a cycle.
    let mut fabric = fabric("settle-t2");
    node.cell.flush(&mut fabric.mirror, monday_nine)?;
    fabric.drain();
    let p1_topics = [
        RecordKind::OutcomeRecorded.binding().topic,
        RecordKind::ChainSpan.binding().topic,
    ];
    let records: Vec<P1Record> = fabric
        .records()
        .into_iter()
        .filter(|record| p1_topics.contains(&record.event.topic))
        .map(|record| {
            if record.event.topic == RecordKind::OutcomeRecorded.binding().topic {
                P1Record::Outcome(Box::new(
                    serde_json::from_value(record.event.payload.clone()).expect("an outcome"),
                ))
            } else {
                P1Record::Span(writer::chain_span(&record.event).expect("a span"))
            }
        })
        .collect();
    let dir = scratch("settle-t2-ledger");
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));
    let store = LedgerStore::open(
        &dir,
        qip_storage::EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )?
    .with_settlement_cycle_venues([VENUE.to_string()])?;
    let trading = Account::Trading {
        cell: CELL.to_string(),
        strategy: STRATEGY.to_string(),
    };
    let in_settlement = Account::InSettlement {
        cell: CELL.to_string(),
        strategy: STRATEGY.to_string(),
    };
    let cost = fill.quantity * fill.price;
    let mut reached_settlement = false;
    for (offset, record) in records.iter().enumerate() {
        let is_settlement = matches!(
            record,
            P1Record::Outcome(o) if matches!(o.entry.decision, Recorded::Settled { .. })
        );
        if is_settlement {
            // Everything before the venue's settlement is booked: the
            // position moved at the trade date and the cash did not.
            reached_settlement = true;
            assert_eq!(
                store.balance(&trading, object().as_str())?,
                fill.quantity,
                "premise: the fill was booked at the trade date"
            );
            assert_eq!(
                store.balance(&trading, "USD")?,
                Decimal::ZERO,
                "a T+2 purchase's cash left the book at the trade date"
            );
            assert_eq!(store.balance(&in_settlement, "USD")?, -cost);
        }
        store.apply(&Delivery {
            partition: "p0".to_string(),
            offset: offset as u64,
            record_hash: qip_core::sha256_hex(&serde_json::to_vec(record).expect("serialises")),
            record: record.clone(),
        })?;
    }
    assert!(reached_settlement, "the Settled record is not on P1");
    assert_eq!(
        store.balance(&trading, "USD")?,
        -cost,
        "the settlement did not move the cash to the book"
    );
    assert_eq!(store.balance(&in_settlement, "USD")?, Decimal::ZERO);
    let last = store
        .fill_events()?
        .pop()
        .expect("the settlement was booked");
    assert!(
        matches!(
            last.settlement_state(),
            SettlementState::Settled { settlement_date, .. } if settlement_date == monday_nine
        ),
        "{:?}",
        last.settlement_state()
    );
    assert!(store.trial_balance()?.values().all(|t| t.is_zero()));
    Ok(())
}

/// `gateway`, permitted to list each of `objects` on demand and to seed
/// liquidity into it: a recorded venue, product and jurisdiction permission
/// for each action on each instrument (R12-COVERAGE-5107). `Seed` as well as
/// `List`, because the tests here seed the touch they trade against and
/// permission to list is not permission to seed. A fixture; the refusals
/// without either are proven in qip-edge-node's tests/gateway.rs.
fn permitting_to_seed(
    gateway: SimulatedGateway,
    objects: &[&ObjectId],
) -> Result<SimulatedGateway> {
    let venue = gateway.venue().to_string();
    let mut permissions = CreationPermissions::new();
    for object in objects {
        for action in [
            CreationAction::Create,
            CreationAction::List,
            CreationAction::Seed,
        ] {
            let request = CreationRequest::new(action, venue.as_str(), object.as_str(), "paper");
            for authority in CreationAuthority::ALL {
                permissions.record(authority, &request, "test fixture")?;
            }
        }
    }
    gateway.with_listing_permissions(permissions, "paper")
}

/// R12-LEDGER-5014 (v11.6 section 15): a balance change recovers the order,
/// the journal entry and the originating intent, and the intent reaches the
/// balance change again, through the settlement hop.
///
/// Every hop is the production type: the cell journals the signal, the chain
/// and the order; the paper venue fills and later settles; the spool carries
/// the outcomes; the real `LedgerStore` books the fill (cash in settlement)
/// and the settlement (cash to the book). The walk then runs over the cell's
/// own journal with `ledger_lineage::walk_back` and `walk_forward`, so what a
/// reader recovers after the fact is what this proves, not a replica.
///
/// Mutations: `PaperFill::try_from` stating an empty `order_id` in its
/// `SourceEvent` fails the walk at its first hop ("names no order");
/// `walk_back` joining `ChainOpened` on a different order fails "chain_opened";
/// dropping the `Settled` lookup leaves `settlement` empty and fails the
/// settlement hop; and `walk_forward` ignoring the chain's signals returns no
/// event for the intent.
#[test]
fn a_balance_change_walks_back_to_its_intent_and_the_intent_forward_through_settlement()
-> Result<()> {
    use qip_contracts::ledger_lineage::{walk_back, walk_forward};
    let terms = SettlementTerms::weekday(SettlementConvention::T2)?;
    let (mut node, mut gateway, mut feed) = node_settling(
        grant_with(dec!("1000000"), dec!("100000"), dec!("50000"))?,
        true,
        terms,
    )?;
    let mut fabric = fabric("lineage");
    node.cell.set_chain_epoch(fabric.writer.session())?;
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(
        report.fills.len(),
        1,
        "premise: filled: {:?}",
        report.refusals
    );
    let fill = report.fills[0].clone();
    let monday_nine = t(0)
        .start_of_day()
        .saturating_add(Duration::from_secs(4 * 86_400 + 9 * 3_600));
    any_pass(&mut node, &mut gateway, &mut feed, monday_nine)?;
    assert_eq!(
        settled_entries(&node).len(),
        1,
        "premise: the venue settled"
    );
    node.cell.flush(&mut fabric.mirror, monday_nine)?;
    fabric.drain();

    // The real store books the fill and the settlement from the spool.
    let p1_topics = [
        RecordKind::OutcomeRecorded.binding().topic,
        RecordKind::ChainSpan.binding().topic,
    ];
    let records: Vec<P1Record> = fabric
        .records()
        .into_iter()
        .filter(|record| p1_topics.contains(&record.event.topic))
        .map(|record| {
            if record.event.topic == RecordKind::OutcomeRecorded.binding().topic {
                P1Record::Outcome(Box::new(
                    serde_json::from_value(record.event.payload.clone()).expect("an outcome"),
                ))
            } else {
                P1Record::Span(writer::chain_span(&record.event).expect("a span"))
            }
        })
        .collect();
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(t(0)));
    let store = LedgerStore::open(
        scratch("lineage-ledger"),
        qip_storage::EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )?
    .with_settlement_cycle_venues([VENUE.to_string()])?;
    for (offset, record) in records.iter().enumerate() {
        store.apply(&Delivery {
            partition: "p0".to_string(),
            offset: offset as u64,
            record_hash: qip_core::sha256_hex(&serde_json::to_vec(record).expect("serialises")),
            record: record.clone(),
        })?;
    }
    let events = store.fill_events()?;
    assert_eq!(
        events.len(),
        2,
        "premise: the fill and its settlement are booked"
    );
    assert!(matches!(
        events[0].settlement_state(),
        SettlementState::InSettlement
    ));
    assert!(matches!(
        events[1].settlement_state(),
        SettlementState::Settled { .. }
    ));

    let journal = node.cell.journal().entries().to_vec();
    let signal = journal
        .iter()
        .find(|entry| matches!(&entry.decision, Recorded::SignalRaised { strategy, .. } if strategy == STRATEGY))
        .expect("premise: the strategy's signal is journaled");

    // BACK: from each balance change to the order, the journal entry it was
    // booked from, and the signal that began the chain.
    for event in &events {
        let lineage = walk_back(event, &journal)?;
        assert_eq!(
            lineage.booked_from.sequence,
            event.source().journal_sequence
        );
        assert_eq!(
            lineage.order.decision.order_id(),
            Some(fill.order_id.as_str())
        );
        assert_eq!(lineage.intents.len(), 1, "one strategy raised the signal");
        assert_eq!(lineage.intents[0].sequence, signal.sequence);
        assert!(!lineage.fills.is_empty());
        assert!(
            lineage
                .fills
                .iter()
                .all(|entry| matches!(entry.decision, Recorded::Filled { .. })),
            "a hop named as a fill is not one"
        );
        // The settlement hop: both events, the fill's and the settlement's,
        // reach the venue's `Settled` record for the order.
        let settled = lineage.settlement.expect("the settlement hop is missing");
        assert!(matches!(settled.decision, Recorded::Settled { .. }));
    }
    assert!(matches!(
        walk_back(&events[1], &journal)?.booked_from.decision,
        Recorded::Settled { .. }
    ));

    // FORWARD: the signal reaches both balance changes.
    let reached = walk_forward(signal.sequence, &journal, &events);
    assert_eq!(
        reached.len(),
        2,
        "the intent did not reach both balance changes"
    );

    // Refusals, not shorter lineages: a journal without the chain's opening,
    // and one whose fill digest differs from what the ledger booked.
    let without_chain: Vec<_> = journal
        .iter()
        .filter(|entry| !matches!(entry.decision, Recorded::ChainOpened { .. }))
        .cloned()
        .collect();
    let refused = walk_back(&events[0], &without_chain).expect_err("a chainless walk");
    assert!(
        refused.message().contains("chain_opened"),
        "{}",
        refused.message()
    );
    let mut tampered = journal.clone();
    for entry in &mut tampered {
        if entry.sequence == events[0].source().journal_sequence {
            entry.digest = "0".repeat(64);
        }
    }
    let refused = walk_back(&events[0], &tampered).expect_err("a disagreeing digest");
    assert!(
        refused.message().contains("disagree"),
        "{}",
        refused.message()
    );
    assert!(
        walk_forward(signal.sequence, &without_chain, &events).is_empty(),
        "an unattributable booking was counted as reached"
    );
    Ok(())
}

/// R12-REFLEX-5047: one process runs the node, the broker and the ledger. A
/// fill journaled at the cell is spooled, drained through the node's own
/// `FabricSink` into a real `qip-fabricd` broker, consumed by a started
/// `qip-ledgerd`, and booked by its real store. The broker assertion is the
/// guard against a test that books the spool directly: dropping the drain
/// leaves the broker holding no outcome from the cell.
///
/// Mutations: drop `fabric.deliver_to(broker.sink())` (the broker assertion
/// fails with 0 outcomes); make the fill `post` in `LedgerStore::apply`
/// return an error (the ledger parks the cell and the parked assertion
/// fails). Both restored.
#[test]
fn a_fill_journaled_at_the_node_is_booked_by_the_real_ledger_over_the_fabric_broker() -> Result<()>
{
    let broker = Broker::start();
    let ledger_dir = scratch("broker-ledger");
    let ledger = broker.start_ledger(&ledger_dir);
    assert!(
        ledger.is_ready(),
        "the ledger is ready once storage is proven and its port is bound"
    );

    let (mut node, mut gateway, mut feed) = funded_node()?;
    let mut fabric = fabric("broker-chain");
    let report = one_pass(&mut node, &mut gateway, &mut feed, t(10))?;
    assert_eq!(report.orders.len(), 1, "premise: the cell sent an order");
    assert_eq!(report.fills.len(), 1, "premise: the paper venue filled it");
    let position = node.cell.position(&venue(), &object());
    assert_eq!(position, report.fills[0].quantity);

    // HOP: cell journal -> mirror -> spool -> drain -> fabricd.
    node.cell.flush(&mut fabric.mirror, t(11))?;
    fabric.drain();
    assert!(
        fabric.spool.high_water() > 0,
        "premise: the spool holds batches"
    );
    fabric.deliver_to(broker.sink())?;
    assert_eq!(
        broker.cell_filled_outcomes(),
        1,
        "the broker must hold the cell's one P1 Filled outcome; a direct booking would leave it empty"
    );

    // HOP: broker P1 stream -> qip-ledgerd consumer -> LedgerStore.
    let trading = Account::Trading {
        cell: CELL.to_string(),
        strategy: STRATEGY.to_string(),
    };
    let deadline = Instant::now() + StdDuration::from_secs(30);
    loop {
        let parked = ledger.store().parked()?;
        assert!(parked.is_empty(), "the ledger parked the cell: {parked:?}");
        if ledger.store().balance(&trading, object().as_str())? == position {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the ledger never booked the cell's fill: events {}, statuses {:?}",
            ledger.store().events()?.len(),
            ledger.statuses()
        );
        std::thread::sleep(StdDuration::from_millis(20));
    }
    assert!(
        ledger.store().parked()?.is_empty(),
        "the ledger parked the cell"
    );
    let events = ledger.store().events()?;
    assert_eq!(events.len(), 1, "exactly one fill was booked");
    assert_eq!(events[0].source().order_id, report.orders[0].order_id);
    assert_eq!(events[0].settlement(), Settlement::Simulated);
    assert_eq!(
        ledger.store().balance(&trading, object().as_str())?,
        node.cell.position(&venue(), &object()),
        "the ledger holds the cell's position"
    );
    ledger.stop();
    let _ = std::fs::remove_dir_all(&ledger_dir);
    Ok(())
}
