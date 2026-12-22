//! The quote gate (R12-RISK-4096, owner ruling 2026-10-31, decision 33.360):
//! an order on an instrument whose market snapshot holds no price is refused
//! before an order exists, and an order admitted on nothing but the close of a
//! bar says so where the cycle's problems are read.
//!
//! The failure this prevents: a book sized and limited against a number
//! nobody observed. The gate asks only for presence. A freshness bound would
//! be a new threshold needing its own argued record, so none is added here.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::Timestamp;
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::Topic;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::{OrderPricedOnBarEntry, Platform};
use qip_market::quote::{Quote, Trade, TradeCondition};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_streaming::envelope::StreamEnvelope;

const SYMBOLS: [&str; 7] = ["NONE", "BAR", "QUO", "TRD", "ONE", "ZERO", "ZTRD"];

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn platform() -> Result<Platform> {
    let mut universe = Universe::new();
    for symbol in SYMBOLS {
        universe.insert(
            FinancialObject::builder(
                object(symbol),
                symbol,
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("quote-gate", start()))
            .build(start())?,
        )?;
    }
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    // The shipped tail limits refuse a book with fewer than two returns as
    // unmeasured (R12-RISK-4095), so the cycles that record them run first.
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    Ok(platform)
}

fn buy(platform: &mut Platform, symbol: &str) -> Result<()> {
    let order = platform.order_from(
        object(symbol),
        Side::Buy,
        dec!("10"),
        dec!("100"),
        &format!("prop-{symbol}"),
        vec![format!("hyp-{symbol}")],
        start(),
    );
    platform.submit_order(order, start())
}

fn quote(symbol: &str) -> SensedRecord {
    SensedRecord::Quote(Quote {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at: start(),
        capture_time: start(),
        sequence: None,
        bid: dec!("99"),
        ask: dec!("101"),
        bid_size: dec!("500"),
        ask_size: dec!("500"),
        quality: DataQuality::default(),
    })
}

fn trade(symbol: &str) -> SensedRecord {
    SensedRecord::Trade(Trade {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at: start(),
        capture_time: start(),
        sequence: None,
        price: dec!("100"),
        size: dec!("10"),
        aggressor: None,
        condition: TradeCondition::Regular,
        trade_id: None,
        quality: DataQuality::default(),
    })
}

/// A quote with a bid and no ask: the shape a one-sided book takes, which has
/// no mid, so `reference_price()` has nothing to return.
fn one_sided_quote(symbol: &str) -> SensedRecord {
    SensedRecord::Quote(Quote {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        at: start(),
        capture_time: start(),
        sequence: None,
        bid: dec!("99"),
        ask: dec!("0"),
        bid_size: dec!("500"),
        ask_size: dec!("0"),
        quality: DataQuality::default(),
    })
}

/// Whether the market snapshot's own `reference_price()` names a price for
/// `symbol`: the premise the one-sided and zero-close tests stand on.
fn reference_price(platform: &Platform, symbol: &str) -> Option<Decimal> {
    platform
        .market_view()
        .snapshot
        .get(&object(symbol))
        .and_then(|state| state.reference_price())
}

fn an_order(platform: &mut Platform, symbol: &str) -> qip_execution_engine::order::Order {
    platform.order_from(
        object(symbol),
        Side::Buy,
        dec!("10"),
        dec!("100"),
        &format!("prop-{symbol}"),
        vec![format!("hyp-{symbol}")],
        start(),
    )
}

/// The findings the log holds for orders admitted on a bar close alone.
fn bar_findings(platform: &Platform) -> Result<Vec<OrderPricedOnBarEntry>> {
    let mut found = Vec::new();
    for event in platform.event_log().by_topic(Topic::ComplianceEvaluated) {
        if event.lineage.producer != "kernel/quote-finding" {
            continue;
        }
        found.push(
            StreamEnvelope::from_frame(event)?
                .decode::<OrderPricedOnBarEntry>()?
                .body,
        );
    }
    Ok(found)
}

/// An order priced on a bar close alone is admitted and the log holds a
/// finding naming the order and the close; one priced on a quote is admitted
/// with no finding. Decision 33.360: a bar close admits, it is not a quote.
///
/// Mutations: drop the `journal_record` of the finding in `submit_released`
/// and the bar assertion fails; drop the `reference_price().is_some()` early
/// return from `order_priced_on_a_bar_only` and the quote assertion fails.
#[test]
fn an_order_priced_on_a_bar_close_alone_is_admitted_and_journaled_as_a_finding_where_a_quoted_one_is_not()
-> Result<()> {
    let mut platform = platform()?;
    platform.observe_close("obj-BAR", dec!("100"), start());
    // QUO has a bar *and* a quote: the quote prices it, so it is no finding.
    platform.observe_close("obj-QUO", dec!("100"), start());
    platform.observe(vec![quote("QUO")]);
    assert!(
        bar_findings(&platform)?.is_empty(),
        "premise: no finding yet"
    );
    buy(&mut platform, "BAR")?;
    buy(&mut platform, "QUO")?;
    let findings = bar_findings(&platform)?;
    assert_eq!(
        findings.len(),
        1,
        "exactly the bar-priced order is a finding: {findings:?}"
    );
    assert_eq!(findings[0].object_id, "obj-BAR");
    assert_eq!(findings[0].close, dec!("100"));
    assert!(
        findings[0].order_id.starts_with("ord"),
        "the finding names the order it concerns: {findings:?}"
    );
    Ok(())
}

/// A trade alone prices an instrument: the gate admits it and no bar finding
/// is written, because nothing was priced on a bar. Decision 33.360 names the
/// trade beside the quote and the bar close as an admissible price.
///
/// Mutations: make `order_without_quote` ignore the last trade (read the quote
/// mid only) and the admission assertion fails; drop the
/// `reference_price().is_some()` early return from `order_priced_on_a_bar_only`
/// and, with a bar also held, the finding assertion fails.
#[test]
fn a_trade_alone_prices_an_instrument_and_is_no_bar_finding() -> Result<()> {
    let mut platform = platform()?;
    let before = an_order(&mut platform, "TRD");
    assert!(
        platform.order_without_quote(&before).is_some(),
        "premise: nothing has priced TRD yet"
    );
    platform.observe(vec![trade("TRD")]);
    assert_eq!(
        reference_price(&platform, "TRD"),
        Some(dec!("100")),
        "premise: the trade is the only price the snapshot holds"
    );
    let order = an_order(&mut platform, "TRD");
    assert_eq!(platform.order_without_quote(&order), None);
    buy(&mut platform, "TRD")?;
    assert!(
        bar_findings(&platform)?.is_empty(),
        "a trade priced the order, so it is no bar finding"
    );
    Ok(())
}

/// A one-sided quote has no mid, so with no trade and no bar nothing prices
/// the instrument and the predicate says so.
///
/// Mutations: replace the `reference_price()` test in `order_without_quote`
/// with `state.quote.is_some()` and the assertion fails.
#[test]
fn a_one_sided_quote_with_no_mid_and_no_bar_is_refused() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(vec![one_sided_quote("ONE")]);
    assert_eq!(
        reference_price(&platform, "ONE"),
        None,
        "premise: a quote with no ask has no mid and nothing else priced ONE"
    );
    assert!(
        platform
            .market_view()
            .snapshot
            .get(&object("ONE"))
            .is_some_and(|state| state.bars.is_empty()),
        "premise: no bar prices it either"
    );
    let order = an_order(&mut platform, "ONE");
    let reason = platform
        .order_without_quote(&order)
        .expect("an instrument with no mid and no bar is unpriced");
    assert!(
        reason.contains("no quote, trade or bar for obj-ONE"),
        "{reason}"
    );
    Ok(())
}

/// A bar closing at zero is not a price: it is refused rather than clamped to
/// something that admits the order. Before this the gate asked only that a bar
/// exist, so a zero close admitted a book sized against nothing.
///
/// Mutations: restore `!state.bars.is_empty()` in `order_without_quote` and
/// the refusal assertion fails.
#[test]
fn a_bar_with_a_zero_close_does_not_price_an_instrument() -> Result<()> {
    let mut platform = platform()?;
    platform.observe_close("obj-ZERO", dec!("0"), start());
    assert!(
        platform
            .market_view()
            .snapshot
            .get(&object("ZERO"))
            .is_some_and(|state| state.bars.last().is_some_and(|bar| bar.close.is_zero())),
        "premise: a bar closing at zero is in the snapshot"
    );
    let order = an_order(&mut platform, "ZERO");
    assert!(
        platform.order_without_quote(&order).is_some(),
        "a zero close priced an instrument"
    );
    // The same instrument, once a real close is observed, is priced.
    platform.observe_close("obj-ZERO", dec!("100"), start());
    let priced = an_order(&mut platform, "ZERO");
    assert_eq!(platform.order_without_quote(&priced), None);
    Ok(())
}

/// A trade printed at zero is not a price: the snapshot's `reference_price()`
/// returns it (a transacted price outranks a mid), and the gate used to read
/// that as priced. It is refused rather than clamped, and a bar with a real
/// close beside it prices the instrument as a bar-only one.
///
/// Mutation: restore `reference_price().is_some()` in `order_without_quote`
/// and the refusal assertion fails.
#[test]
fn a_trade_at_price_zero_does_not_price_an_instrument() -> Result<()> {
    let mut platform = platform()?;
    let SensedRecord::Trade(mut zero) = trade("ZTRD") else {
        unreachable!("trade() builds a trade")
    };
    zero.price = dec!("0");
    platform.observe(vec![SensedRecord::Trade(zero)]);
    assert_eq!(
        reference_price(&platform, "ZTRD"),
        Some(dec!("0")),
        "premise: the snapshot reports the zero print as its reference price"
    );
    let order = an_order(&mut platform, "ZTRD");
    assert!(
        platform.order_without_quote(&order).is_some(),
        "a trade at zero priced an instrument"
    );
    platform.observe_close("obj-ZTRD", dec!("100"), start());
    let priced = an_order(&mut platform, "ZTRD");
    assert_eq!(
        platform.order_without_quote(&priced),
        None,
        "a positive bar close beside the zero print prices it"
    );
    Ok(())
}
