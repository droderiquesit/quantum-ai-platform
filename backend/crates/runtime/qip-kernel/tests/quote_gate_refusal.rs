//! The quote gate's call site (R12-RISK-4096, decision 33.489): an order on an
//! instrument whose market snapshot holds no price is refused in
//! `submit_released`, under the `quote-availability` control, before an order
//! exists.
//!
//! This file ships with the kernel patch that adds the call site, not with
//! the tree: the call site refuses every order on an unfed instrument, and
//! qip-api builds its platform with no feed, so a tree that held the call site
//! failed that binary's own test until its fixture was patched in beside it
//! (integration gate g93). The predicates and their tests are in
//! `quote_gate.rs`.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::Timestamp;
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_market::quote::Quote;
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::LimitSet;
use qip_twin::capture::Action;

const SYMBOLS: [&str; 6] = ["NONE", "BAR", "QUO", "TRD", "ONE", "ZERO"];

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

fn refused_under_quote_availability(platform: &Platform) -> u64 {
    platform.telemetry().metrics.snapshot().counter(
        names::ORDERS_REFUSED,
        &labels([("control", "quote-availability")]),
    )
}

/// An order on an instrument nothing has priced is refused, the refusal is on
/// the capture chain under its own gate and is counted under it, and the same
/// order is admitted once a close has been observed.
///
/// Mutations: remove the `order_without_quote` call from `submit_released`
/// and the refusal assertion fails; give `refuse_for_quote` another gate name
/// and the gate assertion fails; drop its `count(ORDERS_REFUSED)` and the
/// counter assertion fails.
#[test]
fn an_order_on_an_instrument_nothing_has_priced_is_refused_and_is_admitted_once_it_is() -> Result<()>
{
    let mut platform = platform()?;
    assert_eq!(
        refused_under_quote_availability(&platform),
        0,
        "premise: nothing refused yet"
    );
    let refused = buy(&mut platform, "NONE").expect_err("an unpriced instrument was admitted");
    assert!(
        refused
            .message()
            .contains("no quote, trade or bar for obj-NONE"),
        "{}",
        refused.message()
    );
    assert_eq!(refused_under_quote_availability(&platform), 1);
    assert!(
        platform.orders().fills().is_empty(),
        "an order existed for an instrument nobody had priced"
    );
    let gate = platform
        .outcomes()
        .refusals()
        .into_iter()
        .find_map(|entry| match &entry.decision.action {
            Action::Rejected { gate, .. } => Some(gate.clone()),
            _ => None,
        })
        .expect("the refusal is on the capture chain");
    assert_eq!(gate, "quote-availability");

    platform.observe_close("obj-NONE", dec!("100"), start());
    buy(&mut platform, "NONE")?;
    assert!(
        !platform.orders().fills().is_empty(),
        "premise: the same order, once priced, reached the venue"
    );
    assert_eq!(
        refused_under_quote_availability(&platform),
        1,
        "the admitted order was not counted as a refusal"
    );
    Ok(())
}

/// An instrument the platform was not assembled over is the universe gate's
/// refusal and says so, in its own words: nobody could have priced what was
/// never listed, so the quote gate does not claim it.
///
/// Mutations: drop the `market.universe.get(&object_id)?` line from
/// `order_without_quote` and the message assertion fails (the quote gate
/// claims the unlisted instrument) and the counter assertion fails.
#[test]
fn an_unlisted_instrument_is_refused_by_the_universe_gate_not_the_quote_gate() -> Result<()> {
    let mut platform = platform()?;
    let refused = buy(&mut platform, "GHOST").expect_err("an unlisted instrument was admitted");
    assert!(
        !refused.message().contains("no quote, trade or bar"),
        "the quote gate claimed an instrument it never listed: {}",
        refused.message()
    );
    assert_eq!(
        refused_under_quote_availability(&platform),
        0,
        "the refusal was counted under the quote gate"
    );
    Ok(())
}

/// A quote with a bid and no ask has no mid; with no trade and no bar the
/// instrument is unpriced and the order is refused.
///
/// Mutations: replace the `reference_price()` test in `order_without_quote`
/// with `state.quote.is_some()` and the refusal assertion fails.
#[test]
fn a_one_sided_quote_with_no_mid_and_no_bar_is_refused() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(vec![one_sided_quote("ONE")]);
    assert_eq!(
        reference_price(&platform, "ONE"),
        None,
        "premise: a quote with no ask has no mid and nothing else priced ONE"
    );
    let refused = buy(&mut platform, "ONE").expect_err("a one-sided quote priced the instrument");
    assert!(
        refused
            .message()
            .contains("no quote, trade or bar for obj-ONE"),
        "{}",
        refused.message()
    );
    assert_eq!(refused_under_quote_availability(&platform), 1);
    Ok(())
}

/// A bar closing at zero is not a price: the order is refused, not clamped.
///
/// Mutations: restore `!state.bars.is_empty()` in `order_without_quote` and
/// the refusal assertion fails.
#[test]
fn a_bar_with_a_zero_close_is_refused_where_a_positive_one_admits() -> Result<()> {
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
    buy(&mut platform, "ZERO").expect_err("a zero close priced the instrument");
    assert_eq!(refused_under_quote_availability(&platform), 1);
    platform.observe_close("obj-ZERO", dec!("100"), start());
    buy(&mut platform, "ZERO")?;
    Ok(())
}
