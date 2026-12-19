//! A ledger reading is taken only at or past the last acknowledged ship, and
//! is tagged with its source (R12-LEDGER-8138, decision 33.33's lag rule).
//! Fixtures follow `survival_gate.rs`: one instrument with a priced tape, so
//! the orders below meet the controls an ordinary desk order meets.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object() -> ObjectId {
    ObjectId::from_string("obj-AAA")
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                object(),
                "AAA",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(50_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid object"),
        )
        .expect("insertable");
    universe
}

/// A set with one wide order cap and no survival limit, so the only control
/// that can refuse the orders below is the one the kernel installs.
fn wide() -> LimitSet {
    LimitSet::new("wide").with(
        Limit::new(
            "order-notional",
            LimitKind::MaxOrderNotional {
                limit: Decimal::from_int(100_000_000),
            },
        )
        .with_rationale("wide enough that only the survival ceiling binds"),
    )
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), wide())?;
    let bars: Vec<SensedRecord> = (0..30)
        .map(|i| {
            let at = start().saturating_sub(Duration::from_days(30 - i));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: dec!("100"),
                high: dec!("100.5"),
                low: dec!("99.5"),
                close: dec!("100"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Some(dec!("100")),
                quality: DataQuality::default(),
            }))
        })
        .collect();
    platform.observe(bars);
    Ok(platform)
}

fn buy(platform: &mut Platform, quantity: Decimal) -> Result<()> {
    let order = platform.order_from(
        object(),
        Side::Buy,
        quantity,
        dec!("100"),
        "prop-survival",
        vec!["hyp-survival".to_string()],
        start(),
    );
    platform.submit_order(order, start())
}

fn reading(at: Timestamp) -> Result<qip_capital::LedgerObligations> {
    qip_capital::LedgerObligations::from_balances(&std::collections::BTreeMap::new(), "USD", at)
}

fn two_acknowledged_ships() -> Result<Platform> {
    let mut platform = platform()?;
    buy(&mut platform, dec!("10"))?;
    buy(&mut platform, dec!("10"))?;
    // Two fills are two desk-chain records, at positions 0 and 1; the second
    // acknowledgement drops both from the queue, so it is the premise that
    // both were queued.
    assert_eq!(platform.acknowledge_desk_outcomes(1)?, 2);
    Ok(platform)
}

/// R12-LEDGER-8138, decision 33.33's lag rule. A ledger reading is accepted
/// only once the ledger has applied the desk chain through the last ship the
/// fabric acknowledged, and is tagged with where it came from. A reading that
/// is behind, or that states no position while a ship is acknowledged, is
/// refused and the reading already held stays.
///
/// Mutation: change `applied >= acknowledged` to `applied + 1 >= acknowledged`
/// in `Platform::observe_ledger_reading` — a reading one position behind is
/// accepted and the lag assertion fails; replace the `None` arm's `return
/// Err` with nothing — the unstated position is accepted and the last
/// refusal assertion fails.
#[test]
fn a_ledger_reading_behind_the_last_acknowledged_ship_is_refused_and_one_at_or_past_it_is_taken_and_tagged()
-> Result<()> {
    let mut platform = two_acknowledged_ships()?;
    assert!(
        platform.ledger_obligations_source().is_none(),
        "premise: no reading is held before one is offered"
    );
    let behind = platform
        .observe_ledger_reading(reading(start())?, Some(0))
        .expect_err("a ledger that applied only position 0 of an acknowledged 1 was read");
    assert!(behind.message().contains("behind"), "{}", behind.message());
    let silent = platform
        .observe_ledger_reading(reading(start())?, None)
        .expect_err("a reading naming no position was read beside an acknowledged ship");
    assert!(
        silent
            .message()
            .contains("names no applied desk-chain position"),
        "{}",
        silent.message()
    );
    assert!(
        platform.ledger_obligations().is_none() && platform.ledger_obligations_source().is_none(),
        "a refused reading was held"
    );

    platform.observe_ledger_reading(reading(start())?, Some(1))?;
    assert!(platform.ledger_obligations().is_some());
    assert_eq!(
        platform.ledger_obligations_source(),
        Some(qip_kernel::platform::LedgerReadingSource::QipLedgerd)
    );
    // Past the acknowledged position is as good.
    platform.observe_ledger_reading(
        reading(start().saturating_add(Duration::from_secs(1)))?,
        Some(5),
    )?;

    // The unchecked seam says so in its tag.
    let mut direct = two_acknowledged_ships()?;
    direct.observe_ledger_obligations(reading(start())?)?;
    assert_eq!(
        direct.ledger_obligations_source(),
        Some(qip_kernel::platform::LedgerReadingSource::Untagged)
    );
    Ok(())
}

/// With no ship acknowledged there is nothing for the ledger to be behind,
/// so a reading naming no position is taken. Without this the rule would
/// refuse every reading on a cold desk and the refusals above would prove
/// nothing about lag.
#[test]
fn with_no_ship_acknowledged_a_ledger_reading_is_taken_whatever_position_it_names() -> Result<()> {
    let mut platform = platform()?;
    platform.observe_ledger_reading(reading(start())?, None)?;
    assert_eq!(
        platform.ledger_obligations_source(),
        Some(qip_kernel::platform::LedgerReadingSource::QipLedgerd)
    );
    Ok(())
}

/// R12-CAPITAL-1098: the central treasury balance is a ledger reading and
/// meets the same lag rule as the obligations — one helper, so one rule. A
/// balance from a ledger behind the last acknowledged ship, or stating no
/// position beside an acknowledged ship, is not held; a negative or older
/// balance is refused; one at or past the ship is held.
///
/// Mutation: in `Platform::observe_central_treasury_balance` delete the
/// `require_ledger_caught_up` call — the `behind` and `silent` refusals fail.
#[test]
fn a_central_treasury_balance_meets_the_same_lag_rule_as_the_obligations() -> Result<()> {
    let mut platform = two_acknowledged_ships()?;
    let amount = Decimal::from_int(1_000);
    let behind = platform
        .observe_central_treasury_balance(amount, start(), Some(0))
        .expect_err("a balance from a ledger behind the acknowledged ship was read");
    assert!(behind.message().contains("behind"), "{}", behind.message());
    let silent = platform
        .observe_central_treasury_balance(amount, start(), None)
        .expect_err("a balance naming no position was read beside an acknowledged ship");
    assert!(
        silent
            .message()
            .contains("names no applied desk-chain position"),
        "{}",
        silent.message()
    );
    assert!(
        platform.central_treasury_balance().is_none(),
        "a refused balance was held"
    );
    let negative = platform
        .observe_central_treasury_balance(Decimal::from_int(-1), start(), Some(1))
        .expect_err("a negative balance was read");
    assert!(
        negative.message().contains("negative"),
        "{}",
        negative.message()
    );
    let later = start().saturating_add(Duration::from_secs(10));
    platform.observe_central_treasury_balance(amount, later, Some(1))?;
    assert_eq!(
        platform.central_treasury_balance().map(|r| r.available),
        Some(amount)
    );
    let older = platform
        .observe_central_treasury_balance(amount, start(), Some(1))
        .expect_err("an older balance replaced a newer one");
    assert!(older.message().contains("older"), "{}", older.message());
    Ok(())
}
