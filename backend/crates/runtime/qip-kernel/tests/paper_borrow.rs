//! The paper borrow is declared on the platform by a composition root and
//! re-observed every cycle (R12-RISK-4096, decision 33.514; reader r112:
//! `observe_borrow` had no production caller, so every deployed short was
//! refused for want of an input).
//!
//! Driven through `run_cycle` and the real borrow gate, because the module's
//! unit tests prove the figure and nothing about whether a short is admitted on
//! it. The refusal before a declaration is the premise of every test here: a
//! platform nothing declared on must still refuse every short.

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
use qip_kernel::paper_borrow::{PaperBorrowRefreshed, committed};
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

fn later(days: i64) -> Timestamp {
    start().saturating_add(Duration::from_days(days))
}

fn refreshes(platform: &Platform) -> Vec<PaperBorrowRefreshed> {
    platform
        .event_log()
        .by_topic(Topic::RiskEvaluated)
        .into_iter()
        .filter(|frame| {
            frame
                .idempotency_key
                .as_deref()
                .is_some_and(|key| key.starts_with("paper-borrow:"))
        })
        .map(|frame| {
            StreamEnvelope::from_frame(frame)
                .and_then(|envelope| envelope.decode::<PaperBorrowRefreshed>())
                .expect("a paper-borrow refresh decodes")
                .body
        })
        .collect()
}

fn short_of(platform: &mut Platform, quantity: Decimal, at: Timestamp) -> Result<()> {
    sell(platform, "AAA", quantity, at)
}

/// A platform nothing declared on refuses a short however many cycles run: the
/// refusal the borrow gate has always given, and the posture every test build
/// and local tool keeps. A declaration that was on by default would be a
/// relaxation nobody reviewed.
///
/// Mutation: make `refresh_paper_borrow` observe without a declared record and
/// this short is admitted.
#[test]
fn a_platform_nothing_declared_on_refuses_every_short() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.run_cycle(later(1));
    let refused = short_of(&mut platform, dec!("1000"), later(1))
        .expect_err("a short was admitted with no borrow ever observed");
    assert!(
        refused.message().contains("no borrow availability"),
        "{}",
        refused.message()
    );
    assert!(refreshes(&platform).is_empty());
    Ok(())
}

/// Declared, the next cycle's SENSE observes a reading and a short inside it
/// is admitted by the same gate that refused it; one beyond it is refused on
/// the reading, naming what can be borrowed. 100,000 a day at the house 10% is
/// 10,000 lendable.
///
/// Mutations: lend the whole `average_daily_volume` and the 40,000 short is
/// admitted; drop the `observe_borrow` call in `refresh_paper_borrow` and the
/// 5,000 short is refused for want of a reading.
#[test]
fn a_declared_platform_admits_a_short_inside_one_sessions_participation_and_refuses_beyond_it()
-> Result<()> {
    let mut platform = platform(100_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.declare_paper_borrow(committed()?);
    short_of(&mut platform, dec!("5000"), later(1))
        .expect_err("premise: no cycle has run, so no reading has been observed");
    platform.run_cycle(later(1));
    let beyond = short_of(&mut platform, dec!("40000"), later(1))
        .expect_err("a short beyond one session's participation was admitted");
    assert!(
        beyond.message().contains("only 10000"),
        "the refusal should name the 10,000 lent: {}",
        beyond.message()
    );
    short_of(&mut platform, dec!("5000"), later(1))
        .expect("a short inside the lent quantity is admitted on the reading");
    assert!(
        platform
            .orders()
            .fills()
            .iter()
            .any(|fill| fill.quantity.is_positive()),
        "premise: the short filled"
    );
    Ok(())
}

/// The reading is dated the cycle that observed it and ages like any other: a
/// platform that stops cycling refuses the short again once the freshness bound
/// passes.
///
/// Mutation: observe with a fixed date instead of `now` and the second cycle's
/// short is admitted on a reading from day one.
#[test]
fn the_paper_borrow_ages_out_when_the_platform_stops_cycling() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.declare_paper_borrow(committed()?);
    platform.run_cycle(later(1));
    let stale = short_of(&mut platform, dec!("1000"), later(4))
        .expect_err("a short was admitted on a reading three days old");
    assert!(
        stale.message().contains("older than"),
        "{}",
        stale.message()
    );
    platform.run_cycle(later(4));
    short_of(&mut platform, dec!("1000"), later(4)).expect("a fresh cycle re-observes the borrow");
    Ok(())
}

/// Each cycle leaves one journal entry naming the record and what it lent, so a
/// short admitted on this input can be traced to the declaration that made it
/// admissible.
///
/// Mutation: delete the `journal_record` call in `refresh_paper_borrow` and the
/// journal is empty.
#[test]
fn every_cycle_journals_the_refresh_under_the_records_source_id() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    platform.declare_paper_borrow(committed()?);
    platform.run_cycle(later(1));
    platform.run_cycle(later(2));
    let held = refreshes(&platform);
    assert_eq!(held.len(), 2, "{held:?}");
    assert!(
        held.iter()
            .all(|refresh| refresh.source_id == qip_kernel::paper_borrow::SOURCE_ID)
    );
    assert_eq!(held[0].instruments_lent, 2, "AAA and BBB are both listed");
    assert_eq!(held[0].instruments_not_lent, 0);
    assert!(held[1].cycle > held[0].cycle);
    Ok(())
}

/// The committed catalogue is what a deployed root lends over: every listed name
/// with a daily volume is lent to and every one without is not. Read through the
/// loader the central roots use, over `data/datasets/universe.json`, so the
/// test is about the artefact and not a fixture. The premise is asserted first:
/// at least one name is lent, or "to every name with volume" holds vacuously.
///
/// Mutation: make `lendable` return `None` for every profile and the premise
/// fails; lend a zero-volume name and the second loop fails.
#[test]
fn a_committed_catalogue_lends_to_every_listed_name_with_volume_and_to_none_without() {
    const COMMITTED: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/universe.json"
    );
    let text = std::fs::read_to_string(COMMITTED).expect("the committed catalogue is readable");
    let universe = qip_financial::catalogue::load(&text, Timestamp::from_civil(2026, 10, 1))
        .expect("the committed catalogue loads")
        .universe;
    let mut lent = 0;
    for object in universe.iter() {
        let lendable = qip_kernel::paper_borrow::lendable(&object.liquidity);
        if object.liquidity.average_daily_volume.is_positive() && !object.liquidity.is_negotiated {
            assert!(
                lendable.is_some(),
                "{} has volume and was not lent to",
                object.symbol
            );
            lent += 1;
        } else {
            assert!(
                lendable.is_none(),
                "{} has no volume to size a borrow against and was lent to",
                object.symbol
            );
        }
    }
    assert!(
        lent > 0,
        "premise: the committed catalogue lends to something"
    );
}

/// A name with no daily volume is counted as not lent and its short is refused
/// for want of a reading, while a name beside it with volume is lent to.
///
/// Mutation: lend a zero-volume name (return `Some` for it in `lendable`) and
/// the not-lent count is zero and the short is admitted.
#[test]
fn a_declared_platform_counts_a_zero_volume_name_as_not_lent_and_refuses_its_short() -> Result<()> {
    let mut universe = Universe::new();
    for (symbol, volume) in [("AAA", 5_000_000), ("BBB", 0)] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    fixture_liquidity(volume),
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
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits())?;
    platform.observe_listed_closes(start());
    platform.observe(observations("AAA", 120, 0.0));
    platform.observe(observations("BBB", 120, 0.31));
    platform.declare_paper_borrow(committed()?);
    platform.run_cycle(later(1));
    let held = refreshes(&platform);
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].instruments_lent, 1, "{:?}", held[0]);
    assert_eq!(held[0].instruments_not_lent, 1, "{:?}", held[0]);
    let refused = sell(&mut platform, "BBB", dec!("100"), later(1))
        .expect_err("a short on a name with no volume was admitted");
    assert!(
        refused.message().contains("no borrow availability"),
        "{}",
        refused.message()
    );
    sell(&mut platform, "AAA", dec!("1000"), later(1))
        .expect("the name with volume is lent to and its short admitted");
    Ok(())
}

/// A second declaration replaces the first and shows: the refresh the next
/// cycle journals carries the second record's date, so provenance cannot swap
/// under an unchanged source id (reader r117).
///
/// Mutation: stop journaling `declared_on` (write a constant) and the second
/// entry carries the first date.
#[test]
fn declaring_twice_keeps_the_latest_record_and_the_journal_says_which() -> Result<()> {
    let mut platform = platform(5_000_000)?;
    platform.observe(observations("AAA", 120, 0.0));
    let first = committed()?;
    let second = qip_kernel::paper_borrow::PaperBorrowRecord::new(
        first.declared_on().saturating_add(Duration::from_days(1)),
        "a later declaration",
        first.rule(),
        first.statement(),
        "33.514",
        first.declared_on().saturating_add(Duration::from_days(2)),
    )?;
    platform.declare_paper_borrow(first.clone());
    platform.run_cycle(later(1));
    platform.declare_paper_borrow(second.clone());
    platform.run_cycle(later(2));
    let held = refreshes(&platform);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0].declared_on, first.declared_on());
    assert_eq!(
        held[1].declared_on,
        second.declared_on(),
        "the second declaration's provenance is not the one journaled"
    );
    assert_ne!(held[0].declared_on, held[1].declared_on);
    Ok(())
}
