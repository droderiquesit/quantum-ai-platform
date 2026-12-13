//! A private commitment carried from the kernel that makes it to the ledger
//! that books it, and read back from the ledger (decision 33.346,
//! R12-LEDGER-5006).
//!
//! ```text
//! Universe (a PrivateAsset fund) -> Platform::new
//!     -> queue_private_commitments -> pending_desk_operations
//!     -> LedgerStore::apply_operation -> balances and events read back
//! ```
//!
//! `qip-ledgerd`'s own `operations_on_the_stream.rs` books a commitment it
//! built by hand, and `qip-kernel`'s tests stop at the queue. Neither side
//! can see the other, so a kernel that stopped queueing the commitment, or a
//! contract that posted nothing for it, would leave both suites green while
//! the desk's promise to the fund was absent from the books: the capital the
//! fund may still call would read as free. This suite is the seam between
//! them, with every component the real one and nothing reaching a venue.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::sync::Arc;

use qip_contracts::ledger::{Account, Direction};
use qip_contracts::ledger_operation::{CommitmentStage, OperationKind};
use qip_core::time::Timestamp;
use qip_core::{Clock, Context, Decimal, ManualClock, ObjectId, dec};
use qip_financial::asset_class::InstrumentType;
use qip_financial::costs::LiquidityProfile;
use qip_financial::extensions::{Extension, PrivateAssetDetails};
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_ledgerd::store::{LedgerStore, OperationApplied, OperationDelivery};
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_storage::EngineConfig;

const PARTITION: &str = "reflex-outcomes.local/0";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// A fund the desk promised 400,000, 150,000 of it already called.
fn private_fund() -> FinancialObject {
    FinancialObject::builder(
        ObjectId::from_string("obj-FUND".to_string()),
        "FUND",
        InstrumentType::PrivateEquityFund,
        LiquidityProfile::illiquid(90.0, 250.0),
    )
    .venue("OTC")
    .geography("US")
    .price(dec!("100"))
    .extension(Extension::PrivateAsset(PrivateAssetDetails {
        vintage_year: 2024,
        committed_capital: dec!("400000"),
        called_capital: dec!("150000"),
        distributed_capital: Decimal::ZERO,
        residual_value: dec!("160000"),
        stage: "buyout".to_string(),
        lockup_years: 7.0,
        capital_call_notice_days: 10,
        call_schedule: None,
    }))
    .provenance(Provenance::synthetic("administrator", start()))
    .build(start())
    .unwrap()
}

fn platform() -> Platform {
    let mut universe = Universe::new();
    universe.insert(private_fund()).unwrap();
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let limits = LimitSet::new("private-commitment-ledger").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    );
    Platform::new(config, context, Telemetry::silent(), universe, limits).unwrap()
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-acceptance-commitment-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(dir: &Path) -> LedgerStore {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
    LedgerStore::open(
        dir,
        EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )
    .unwrap()
}

/// The fund's commitment, made by the kernel from the universe's private
/// record, booked by the ledger, and read back from both the ledger's
/// balances and the events it folded them from.
///
/// Mutation: drop the kernel's `self.desk_operations.push(operation)` for a
/// newly journalled commitment in `queue_private_commitments` — the queue
/// holds no commitment and the premise fails. Mutation: in
/// `LedgerStore::apply_operation`, commit the cursor row without the posting
/// batch — the ledger still answers `Posted`, and the read-back of the
/// undrawn commitment is zero. (Making the contract's `Commit` arm post no
/// pair is caught earlier: `Validated::new` refuses the empty operation, the
/// kernel reports and skips it, and the premise fails.)
#[test]
fn a_private_fund_commitment_the_kernel_makes_is_read_back_from_the_ledger() {
    let platform = platform();
    let commitments: Vec<_> = platform
        .pending_desk_operations()
        .iter()
        .filter(|operation| {
            matches!(
                &operation.kind,
                OperationKind::Commitment {
                    stage: CommitmentStage::Commit,
                    ..
                }
            )
        })
        .cloned()
        .collect();
    assert_eq!(
        commitments.len(),
        1,
        "premise: the kernel queued the fund's commitment for the ledger"
    );
    let OperationKind::Commitment {
        commitment,
        counterparty,
        unit,
        amount,
        ..
    } = commitments[0].kind.clone()
    else {
        unreachable!("filtered on the commitment kind");
    };
    assert_eq!(amount, dec!("400000"), "the universe's committed capital");

    let dir = temp_dir("read-back");
    let store = open(&dir);
    let applied = store
        .apply_operation(&OperationDelivery {
            partition: PARTITION.to_string(),
            offset: 0,
            record_hash: "commitment-0".to_string(),
            operation: commitments[0].clone(),
        })
        .unwrap();
    assert!(
        matches!(applied, OperationApplied::Posted { .. }),
        "the ledger booked the kernel's commitment: {applied:?}"
    );

    let undrawn = Account::Commitment { commitment };
    let owed = Account::Obligation { counterparty };
    let from_events = |account: &Account| {
        store
            .events()
            .unwrap()
            .iter()
            .flat_map(|event| event.postings().to_vec())
            .filter(|posting| &posting.account == account && posting.unit == unit)
            .fold(Decimal::ZERO, |sum, posting| match posting.direction {
                Direction::Debit => sum + posting.amount,
                Direction::Credit => sum - posting.amount,
            })
    };
    assert_eq!(from_events(&undrawn), dec!("400000"));
    assert_eq!(from_events(&owed), dec!("-400000"));
    assert_eq!(store.balance(&undrawn, &unit).unwrap(), dec!("400000"));
    assert_eq!(store.balance(&owed, &unit).unwrap(), dec!("-400000"));
    let _ = std::fs::remove_dir_all(&dir);
}
