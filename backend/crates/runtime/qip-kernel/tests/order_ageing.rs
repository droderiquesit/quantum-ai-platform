//! The desk's open orders are aged by a tick of their own (R12-GOV-6126 item 4,
//! decision 33.433): an order unfilled past its time to live is cancelled when
//! the platform is ticked, with no submission and no ACT pass to carry the
//! clock. The simulated venue fills a fraction of a purchase on submission and
//! leaves the rest open, which is the resting order these tests age.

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

fn open_orders(platform: &Platform) -> usize {
    platform
        .orders()
        .orders()
        .filter(|order| order.state.is_open())
        .count()
}

/// Nothing ages before the time to live, and the open remainder is cancelled at
/// it, by the tick alone.
///
/// Mutations: make `age_open_orders` return without calling `expire_unfilled`
/// and the order is still open after the interval; ask it for a tick before the
/// time to live (59 s) and it must cancel nothing, so replacing the manager's
/// inclusive boundary with `>` fails the 60 s assertion.
#[test]
fn a_tick_alone_cancels_an_order_left_open_past_its_time_to_live() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    buy(&mut platform, "AAA", dec!("40000"), start())?;
    assert_eq!(
        open_orders(&platform),
        1,
        "premise: the simulated venue left a remainder open"
    );
    assert_eq!(
        platform.age_open_orders(start().saturating_add(Duration::from_secs(59))),
        0,
        "an order was cancelled before its time to live"
    );
    assert_eq!(open_orders(&platform), 1);
    assert_eq!(
        platform.age_open_orders(start().saturating_add(Duration::from_secs(60))),
        1,
        "the open remainder was not cancelled at its time to live"
    );
    assert_eq!(open_orders(&platform), 0);
    assert_eq!(
        platform.age_open_orders(start().saturating_add(Duration::from_secs(120))),
        0,
        "a cancelled order was cancelled twice"
    );
    Ok(())
}

/// The tick callers use is half the desk's time to live, so no order outlives it
/// by more than one tick. Mutation: make it the whole time to live and this fails.
#[test]
fn the_ageing_tick_is_half_the_desks_time_to_live() {
    assert_eq!(
        qip_kernel::platform::OPEN_ORDER_AGEING_TICK,
        Duration::from_secs(30)
    );
    assert_eq!(
        qip_kernel::platform::OPEN_ORDER_AGEING_TICK.as_nanos() * 2,
        qip_execution_engine::conduct::DESK_ORDER_TTL.as_nanos()
    );
}
