//! What leaving the held book would cost is read every cycle and journaled when
//! it is a finding (R12-RISK-4096, reader r112: `margin::estimate_exit` had no
//! caller outside a test).
//!
//! Driven through `run_cycle` on a platform that has really traded, because a
//! unit test of the module proves the arithmetic and nothing about whether the
//! cycle ever asks. Three books: one that exits inside its own declared day
//! and so says nothing; a short whose borrow reading has aged out; and a long
//! larger than the instrument's own daily capacity.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::Topic;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::exit_cost::ExitCostFinding;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_streaming::envelope::StreamEnvelope;

/// A liquid listed name, stated rather than inherited: `LiquidityProfile` has
/// no `Default`, because the controls that read it are the ones whose job is
/// to veto trading.
fn fixture_liquidity(average_daily_volume: i64) -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(average_daily_volume), 3.0)
}

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe(average_daily_volume: i64) -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    fixture_liquidity(average_daily_volume),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(dec!("100"))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    universe
}

fn limits() -> LimitSet {
    LimitSet::new("stress-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

fn platform(average_daily_volume: i64) -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe(average_daily_volume),
        limits(),
    )?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// Daily bars whose returns are not all the same.
///
/// The `phase` shifts the pseudo-random walk so two instruments do not share
/// one return series: a factor estimated from identical series has zero
/// variance, every beta is refused, and a test built on that would assert the
/// refusal path while claiming to assert the model.
fn bars(symbol: &str, count: i64, phase: f64) -> Vec<Bar> {
    bars_with_noise(symbol, count, phase, 0.02)
}

/// [`bars`] with the noise's full width given: `0.02` is `bars`' own tape,
/// and a wider one is a more volatile name with the same shape.
fn bars_with_noise(symbol: &str, count: i64, phase: f64, width: f64) -> Vec<Bar> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662 + phase) % 1.0 - 0.5) * width;
            let open = price;
            price *= 1.0 + noise;
            let at = start().saturating_sub(Duration::from_days(count - i));
            Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).expect("finite"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("finite"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("finite"),
                close: Decimal::from_f64(price).expect("finite"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }
        })
        .collect()
}

fn observations(symbol: &str, count: i64, phase: f64) -> Vec<SensedRecord> {
    bars(symbol, count, phase)
        .into_iter()
        .map(|bar| SensedRecord::Bar(Box::new(bar)))
        .collect()
}

/// Take a position in `symbol` through the control path, so the book holds it.
///
/// The quantity is a parameter because the loss a scenario produces is a
/// fraction of *equity*, so how much of the book is at risk is the premise of
/// any assertion about a tolerance being breached.
fn buy(platform: &mut Platform, symbol: &str, quantity: Decimal, at: Timestamp) -> Result<()> {
    let order = platform.order_from(
        object(symbol),
        Side::Buy,
        quantity,
        dec!("100"),
        "prop-stress",
        vec!["hyp-stress".to_string()],
        at,
    );
    platform.submit_order(order, at)
}

fn sell(platform: &mut Platform, symbol: &str, quantity: Decimal, at: Timestamp) -> Result<()> {
    let order = platform.order_from(
        object(symbol),
        Side::Sell,
        quantity,
        dec!("100"),
        "prop-stress",
        vec!["hyp-stress".to_string()],
        at,
    );
    platform.submit_order(order, at)
}

/// The findings the journal holds, decoded.
fn findings(platform: &Platform) -> Vec<ExitCostFinding> {
    platform
        .event_log()
        .by_topic(Topic::RiskEvaluated)
        .into_iter()
        .filter(|frame| {
            frame
                .idempotency_key
                .as_deref()
                .is_some_and(|key| key.starts_with("exit-cost:"))
        })
        .map(|frame| {
            StreamEnvelope::from_frame(frame)
                .and_then(|envelope| envelope.decode::<ExitCostFinding>())
                .expect("an exit-cost finding decodes")
                .body
        })
        .collect()
}

fn learn_detail(report: &qip_kernel::cycle::CycleReport) -> String {
    report
        .stage(Stage::Learn)
        .expect("the cycle ran its LEARN stage")
        .detail
        .clone()
}

fn later(days: i64) -> Timestamp {
    start().saturating_add(Duration::from_days(days))
}

/// A position that exits inside the day its record declares says nothing: no
/// sentence on LEARN and no entry on the log. A control that reports "all
/// well" every cycle is a record nobody reads.
///
/// Mutation: make `ExitRow::is_finding` always true and the journal holds an
/// entry for a book that exits in a fraction of a day.
#[test]
fn a_book_that_exits_inside_its_declared_day_is_not_a_finding() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    assert!(
        !platform.orders().fills().is_empty(),
        "premise: the book holds AAA"
    );
    let report = platform.run_cycle(later(1));
    assert!(
        !learn_detail(&report).contains("exit cost"),
        "{}",
        learn_detail(&report)
    );
    assert!(findings(&platform).is_empty());
    Ok(())
}

/// A short opened against a fresh borrow, then left past the freshness bound,
/// can no longer be exited at a known cost, and the cycle says so on LEARN and
/// on the log. This is the case the borrow gate cannot see: it refuses a
/// *sale*, and a short already on the book is not a sale.
///
/// Mutations: pass `true` for `borrow_available` in `review_exit_costs` and
/// the finding disappears (both assertions fail); delete the `journal_record`
/// call and the journal assertion fails; delete the call in LEARN and both
/// fail.
#[test]
fn a_short_whose_borrow_reading_has_aged_out_is_reported_and_journaled() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe_borrow("obj-AAA", dec!("1000000"), start(), start())?;
    sell(&mut platform, "AAA", dec!("40000"), start())?;
    assert!(
        !platform.orders().fills().is_empty(),
        "premise: the short is on the book"
    );
    // A day on: the reading is fresh and the exit is costable.
    let fresh = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(
        !learn_detail(&fresh).contains("exit cost"),
        "premise: a fresh reading covers the short: {}",
        learn_detail(&fresh)
    );
    assert!(
        findings(&platform).is_empty(),
        "premise: nothing journaled yet"
    );
    // Three days on, with no new reading.
    let stale = platform.run_cycle(later(3));
    let detail = learn_detail(&stale);
    assert!(
        detail.contains("exit cost") && detail.contains("obj-AAA") && detail.contains("borrow"),
        "{detail}"
    );
    let held = findings(&platform);
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].rows.len(), 1);
    assert_eq!(held[0].rows[0].instrument, "obj-AAA");
    assert!(
        matches!(
            held[0].rows[0].cost,
            qip_capital::margin::ExitCost::Unavailable(
                qip_capital::margin::ExitUnavailable::NoBorrow
            )
        ),
        "{:?}",
        held[0].rows[0].cost
    );
    assert!(held[0].rows[0].net_quantity.is_negative());
    Ok(())
}

/// A position larger than the instrument's own daily capacity takes longer to
/// leave than its record says an average position does, and the estimate is
/// reported against that stated figure.
///
/// Mutation: compare `days` against zero instead of `declared_days` in
/// `ExitRow::is_finding` and the clean book above becomes a finding; compare
/// against `f64::MAX` and this one stops being one.
#[test]
fn a_long_larger_than_the_days_capacity_is_reported_against_its_declared_days() -> Result<()> {
    // 100,000 a day at the house 10% is 10,000 a day; 40,000 is four days
    // against the one day a listed record declares.
    let mut platform = platform(100_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    // What the book actually holds, not what was asked for: the order is sized
    // against the book's limits and may fill short of the request.
    let quantity_held = platform
        .orders()
        .fills()
        .iter()
        .map(|fill| fill.quantity)
        .fold(Decimal::ZERO, |sum, quantity| sum + quantity);
    assert!(quantity_held.is_positive(), "premise: the book holds AAA");
    let expected_days = quantity_held.to_f64() / 10_000.0;
    assert!(
        expected_days > 1.0,
        "premise: the position outruns a day's capacity ({quantity_held} held)"
    );
    let report = platform.run_cycle(later(1));
    let detail = learn_detail(&report);
    assert!(
        detail.contains("exit cost") && detail.contains("sessions to exit"),
        "{detail}"
    );
    let held = findings(&platform);
    assert_eq!(held.len(), 1, "{held:?}");
    match held[0].rows[0].cost {
        qip_capital::margin::ExitCost::Estimated { days, .. } => {
            assert!(
                (days - expected_days).abs() < 0.01,
                "{quantity_held} against 10,000 a day is {expected_days} sessions, not {days}"
            );
            assert!((held[0].rows[0].declared_days - 1.0).abs() < 1e-9);
        }
        other => panic!("expected an estimate, got {other:?}"),
    }
    Ok(())
}
