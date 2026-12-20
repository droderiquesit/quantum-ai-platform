//! R12-LEDGER-5018 (decisions 33.467, 33.523): the operation a desk emits for a
//! commerce receipt is booked by the ledger as a debit into the plan's warehouse
//! account. **Not proven here, and a known gap: the postings route the receipt
//! check reads does not serve operation postings** (second test below).
//!
//! Until this test the two halves were proven on their own: the kernel's
//! `breadth.rs` shows a commerce receipt queues one `PhysicalInventory` operation,
//! and `qip-ledgerd`'s `physical_inventory.rs` shows the ledger books one it is
//! handed. Nothing proved that what the first emits is what the second books, or
//! that the account is the one `data/breadth/dev-commerce-paper.json` names, which
//! is the account the post-deploy check asks the ledger for. This runs the
//! committed plan through the platform, hands every queued operation to a real
//! ledger store, and reads the balance back.
//!
//! In process: no broker, no shipper and no network. The shipper's carriage of an
//! operation over the fabric is the vertical slice's (`vertical_slice_operations_stream`
//! in the held consumer patch); this is the producer and the booking either side of it.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::sync::Arc;

use qip_contracts::ledger::Account;
use qip_contracts::ledger_operation::{InventoryEnd, OperationKind};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Clock, Context, ManualClock};
use qip_financial::universe::Universe;
use qip_kernel::breadth::BreadthPlan;
use qip_kernel::{Platform, PlatformConfig};
use qip_ledgerd::read_api::{ReadApi, Readiness};
use qip_ledgerd::store::LedgerStore;
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_risk::limits::LimitSet;
use qip_storage::EngineConfig;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn plan_text() -> String {
    std::fs::read_to_string(
        qip_acceptance::repository_root().join("data/breadth/dev-commerce-paper.json"),
    )
    .expect("the committed plan is readable")
}

/// Run the committed plan for six cycles and hand back every operation the desk
/// queued, with the warehouse the plan names.
fn desk_operations() -> (
    Vec<qip_contracts::ledger_operation::LedgerOperation>,
    String,
) {
    let text = plan_text();
    let plan = BreadthPlan::from_json(&text).expect("the plan parses");
    let warehouse = plan
        .commerce
        .as_ref()
        .expect("a commerce section")
        .logistics
        .warehouse
        .clone();
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .expect("a platform");
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    platform.install_breadth(&plan, start()).expect("installs");
    let mut at = start();
    for _ in 0..6 {
        platform.run_cycle(at);
        at = at.saturating_add(Duration::from_hours(1));
    }
    (platform.pending_desk_operations().to_vec(), warehouse)
}

/// Mutation: queue the receipt into another location (`record_move`'s `to`), or
/// build the posting against the source on both legs in `OperationKind::postings`,
/// and the warehouse balance reads zero; make the ledger skip `PhysicalInventory`
/// and the booking assertion fails.
#[test]
fn a_commerce_receipt_the_desk_queues_is_booked_into_the_plans_warehouse_and_the_books_close() {
    let (operations, warehouse) = desk_operations();
    assert_eq!(
        warehouse, "paper-warehouse",
        "premise: the committed plan names this warehouse"
    );
    let receipts: Vec<_> = operations
        .iter()
        .filter(|operation| {
            matches!(
                &operation.kind,
                OperationKind::PhysicalInventory { to: InventoryEnd::Location { location }, .. }
                    if *location == warehouse
            ) && operation.operation_id.contains(":commerce-received:")
        })
        .collect();
    assert!(
        !receipts.is_empty(),
        "premise: the plan received a unit and the desk queued its receipt ({} operations)",
        operations.len()
    );
    let (store, _api, dir) = ledger();
    let mut posted = 0usize;
    let mut inventory_operations = 0usize;
    for operation in &operations {
        if matches!(operation.kind, OperationKind::PhysicalInventory { .. }) {
            inventory_operations += 1;
            let disposition = store
                .record_operation(operation)
                .expect("the ledger books what the desk queued");
            if matches!(
                disposition,
                qip_ledgerd::store::OperationDisposition::Posted { postings: 2 }
            ) {
                posted += 1;
            }
        }
    }
    assert_eq!(
        posted, inventory_operations,
        "the ledger did not post every inventory operation the desk queued as two postings"
    );
    // The desk's own postings for the warehouse: a debit per receipt (and per
    // return), a credit per sale. The ledger's balance for each unit must be what
    // those postings sum to, so a receipt that was queued and booked elsewhere, or
    // booked with the wrong sign, is a difference here. A unit received and sold
    // nets to zero, which is why the balance alone cannot show a receipt: the
    // debits are counted from the operations, the booking from the balance.
    let account = Account::Inventory {
        location: warehouse.clone(),
    };
    let mut debits = 0usize;
    let mut expected: std::collections::BTreeMap<String, qip_core::Decimal> =
        std::collections::BTreeMap::new();
    for operation in &operations {
        for posting in operation.postings() {
            if posting.account == account {
                let signed = match posting.direction {
                    qip_contracts::ledger::Direction::Debit => {
                        debits += 1;
                        posting.amount
                    }
                    qip_contracts::ledger::Direction::Credit => -posting.amount,
                };
                *expected.entry(posting.unit.clone()).or_default() += signed;
            }
        }
    }
    assert!(
        debits >= receipts.len(),
        "{} receipts queued and {debits} debits into inventory:{warehouse}",
        receipts.len()
    );
    for (unit, held) in &expected {
        assert_eq!(
            store.balance(&account, unit).expect("a balance"),
            *held,
            "the ledger's {unit} balance in inventory:{warehouse} is not what the desk's postings sum to"
        );
    }
    assert!(!expected.is_empty());
    let trial = store.trial_balance().expect("trial balance");
    assert!(
        trial.values().all(|total| total.to_string() == "0"),
        "the books do not close: {trial:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A known gap, pinned so that closing it forces this test out** (the pattern
/// `fabric_broker_environment.rs`'s `KNOWN_GAPS` uses). The postings route reads
/// the cells' chain records and nothing else, and an operation is on no cell's
/// chain (`LedgerStore::apply_operation`'s own doc), so `GET /api/v1/ledger/postings
/// ?account=inventory:<warehouse>` answers `no postings found` for a warehouse the
/// ledger has just booked a receipt into. The commerce-receipt check
/// (`ledger-receipt-check.mjs`) reads exactly that route and reads that answer as
/// UNMEASURED, so on every configuration the check stays UNMEASURED however many
/// receipts the desk ships. R12-LEDGER-5018 is not deployable as a claim that the
/// check can pass until the route (or a route of its own for operations) serves
/// operation postings and the node's `ledger-read` is allowed to ask for it.
///
/// When the route serves them this fails: flip it to assert a `debit` line, delete
/// this paragraph, and remove the gap from the lane record.
#[test]
fn known_gap_the_postings_route_serves_no_operation_postings() {
    let (operations, warehouse) = desk_operations();
    let (store, api, dir) = ledger();
    let mut booked = 0;
    for operation in &operations {
        if matches!(operation.kind, OperationKind::PhysicalInventory { .. }) {
            store.record_operation(operation).expect("books");
            booked += 1;
        }
    }
    assert!(booked > 0, "premise: operations were booked");
    let text = api
        .handle_postings(&format!("inventory:{warehouse}"), 0, u64::MAX)
        .expect("the route answers");
    assert_eq!(
        text, "no postings found",
        "the postings route now serves operation postings: close the gap in this file and in the lane record"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A real ledger store and the read API over it, in a directory of its own.
fn ledger() -> (Arc<LedgerStore>, ReadApi, std::path::PathBuf) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "qip-receipt-ledger-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
    let metrics = Arc::new(Metrics::new("qip-ledgerd"));
    let store = Arc::new(
        LedgerStore::open(
            &dir,
            EngineConfig::new(clock),
            LedgerTelemetry::new(metrics.clone()),
        )
        .expect("opens"),
    );
    let api = ReadApi::new(
        store.clone(),
        Arc::new(Readiness::default()),
        metrics,
        Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::new())),
    );
    (store, api, dir)
}
