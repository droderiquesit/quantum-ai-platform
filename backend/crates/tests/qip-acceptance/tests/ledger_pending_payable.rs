//! R12-LEDGER-5006, r69 callers reader: the pending payable on the committed
//! configuration, end to end in one process.
//!
//! ```text
//! modules/ledgerd default (settlement_cycle_venues)
//!     -> QIP_LEDGER_SETTLEMENT_CYCLE_VENUES -> LedgerConfig::parse
//!     -> LedgerStore::with_settlement_cycle_venues (as qip_ledgerd::start does)
//!     -> a desk fill at a committed venue (Platform::take_desk_outcomes)
//!     -> GET /api/v1/ledger/obligations?unit=&as_of=  -> pending_payables
//! ```
//!
//! The value is read from the committed module, not restated here, so a
//! default that stops naming the venue the desk fills at fails this suite
//! before it ships a ledger that owes nothing until settlement.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use qip_acceptance::repository_root;
use qip_contracts::ledger::{Account, LedgerObligations};
use qip_contracts::reflex::Decision;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Context, Decimal, ManualClock, ObjectId, dec, sha256_hex};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_ledgerd::config::{
    CONSUMER_GROUP, DATA_DIR, DEPLOYMENT, ENVIRONMENT, FABRIC_PARTITIONS, FABRIC_STREAM,
    FABRIC_URL, LISTEN, LedgerConfig, SETTLEMENT_CYCLE_VENUES,
};
use qip_ledgerd::read_api::ReadApi;
use qip_ledgerd::store::{Delivery, Disposition, LedgerStore, P1Record};
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_storage::EngineConfig;
use qip_transport::server::{Handler, Method, Request};

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn acme() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

/// The module's committed default, as `terraform` renders it into the
/// environment file: the list joined with commas.
fn committed_settlement_venues() -> String {
    let variables = std::fs::read_to_string(
        repository_root().join("infrastructure/terraform/modules/ledgerd/variables.tf"),
    )
    .expect("the ledger module's variables");
    let block = variables
        .split("variable \"settlement_cycle_venues\"")
        .nth(1)
        .expect("the module declares settlement_cycle_venues");
    block
        .lines()
        .find_map(|line| line.trim().strip_prefix("default"))
        .expect("a default")
        .split('"')
        .skip(1)
        .step_by(2)
        .collect::<Vec<_>>()
        .join(",")
}

fn ledger_config(dir: &std::path::Path) -> LedgerConfig {
    let variables: BTreeMap<String, String> = [
        (ENVIRONMENT, "workstation".to_string()),
        (DATA_DIR, dir.display().to_string()),
        (LISTEN, "127.0.0.1:7200".to_string()),
        (CONSUMER_GROUP, "ledger".to_string()),
        (FABRIC_URL, "http://fabricd.internal:7100".to_string()),
        (FABRIC_STREAM, "reflex-outcomes".to_string()),
        (FABRIC_PARTITIONS, "1".to_string()),
        (DEPLOYMENT, "local".to_string()),
        ("QIP_TLS_MODE", "plaintext".to_string()),
        (SETTLEMENT_CYCLE_VENUES, committed_settlement_venues()),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect();
    LedgerConfig::parse(&variables).expect("the committed configuration parses")
}

/// A desk with sixty days of ACME, an equity, that buys once. The desk fills
/// on its SimulatedBroker, stamped `simulated-venue`.
fn desk_buy() -> Vec<qip_kernel::desk_ledger::DeskOutcome> {
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                acme(),
                "ACME",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("pending-payable", start()))
            .build(start())
            .expect("valid instrument"),
        )
        .expect("insertable");
    let limits = LimitSet::new("pending-payable")
        .with(Limit::new(
            "max-position-weight",
            LimitKind::MaxPositionWeight { limit: 0.10 },
        ))
        .with(Limit::new(
            "max-leverage",
            LimitKind::MaxLeverage { limit: 2.0 },
        ));
    let config = PlatformConfig::default();
    let context = Context::new(Arc::new(ManualClock::new(start())), config.seed);
    let mut platform =
        Platform::new(config, context, Telemetry::silent(), universe, limits).unwrap();
    let tape: Vec<SensedRecord> = (1..=60)
        .rev()
        .map(|back| {
            SensedRecord::Bar(Box::new(Bar {
                object_id: acme(),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days(back)),
                open: dec!("100"),
                high: dec!("100.2"),
                low: dec!("99.8"),
                close: dec!("100"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Some(dec!("100")),
                quality: DataQuality::default(),
            }))
        })
        .collect();
    platform.observe(tape);
    platform.run_cycle(start().saturating_add(Duration::from_mins(2)));
    let at = start().saturating_add(Duration::from_mins(3));
    let order = platform.order_from(
        acme(),
        Side::Buy,
        dec!("100"),
        dec!("100"),
        "prop-payable",
        vec!["hyp-payable".to_string()],
        at,
    );
    platform.submit_order(order, at).unwrap();
    platform.take_desk_outcomes()
}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-pending-payable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Mutations, each restored byte-for-byte: `simulated-venue` taken out of
/// the module's default — the premise that the committed ledger settles the
/// desk's venue on a cycle fails; the `InSettlement` arm of
/// `LedgerObligations::from_balances` guarded off — the read route reports
/// no payable and the last assertion fails.
#[test]
fn a_committed_config_ledger_reads_a_desk_purchase_as_a_pending_payable_over_its_read_route() {
    let dir = temp_dir();
    let config = ledger_config(&dir);
    let outcomes = desk_buy();
    assert_eq!(outcomes.len(), 1, "premise: one desk fill");
    let record = &outcomes[0].record;
    let Decision::Filled { venue, .. } = &record.entry.decision else {
        panic!(
            "premise: the desk emitted a fill: {:?}",
            record.entry.decision
        );
    };
    assert!(
        config.settlement_cycle_venues.contains(&venue.to_string()),
        "premise: the desk fills at {venue}, a venue the committed ledger settles on a cycle: {:?}",
        config.settlement_cycle_venues
    );

    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
    let metrics = Arc::new(Metrics::new("qip-ledgerd"));
    let store = Arc::new(
        LedgerStore::open(
            dir.join("store"),
            EngineConfig::new(clock),
            LedgerTelemetry::new(metrics.clone()),
        )
        .unwrap()
        .with_settlement_cycle_venues(config.settlement_cycle_venues.clone())
        .unwrap(),
    );
    let p1 = P1Record::Outcome(Box::new(record.clone()));
    let disposition = store
        .apply(&Delivery {
            partition: "p0".to_string(),
            offset: 0,
            record_hash: sha256_hex(&serde_json::to_vec(&p1).unwrap()),
            record: p1,
        })
        .unwrap();
    assert!(
        matches!(disposition, Disposition::Posted { .. }),
        "{disposition:?}"
    );
    let unit = qip_kernel::desk_ledger::DESK_QUOTE_UNIT;
    let waiting: Decimal = store
        .balances()
        .unwrap()
        .iter()
        .filter(|((account, held), _)| {
            matches!(account, Account::InSettlement { .. }) && held == unit
        })
        .map(|(_, balance)| *balance)
        .sum();
    assert!(
        waiting.is_negative(),
        "the purchase's cash is not waiting in settlement: {waiting}"
    );

    let api = ReadApi::new(
        store,
        Arc::new(qip_ledgerd::read_api::Readiness::default()),
        metrics,
        Arc::new(Mutex::new(BTreeMap::new())),
    );
    let answered = api.handle(&Request {
        method: Method::Get,
        path: "/api/v1/ledger/obligations".to_string(),
        query: [
            ("unit".to_string(), unit.to_string()),
            ("as_of".to_string(), "1790000100".to_string()),
        ]
        .into_iter()
        .collect(),
        headers: BTreeMap::new(),
        body: Vec::new(),
        peer: "127.0.0.1:1".to_string(),
    });
    assert_eq!(
        answered.status,
        200,
        "{}",
        String::from_utf8_lossy(&answered.body)
    );
    let obligations: LedgerObligations = serde_json::from_slice(&answered.body).unwrap();
    assert_eq!(
        obligations.pending_payables(),
        -waiting,
        "the read route does not report the purchase's cash as owed"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
