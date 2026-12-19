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
use qip_market::quote::Quote;
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_streaming::envelope::StreamEnvelope;
use qip_twin::capture::Action;

const SYMBOLS: [&str; 3] = ["NONE", "BAR", "QUO"];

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

/// An order on an instrument nothing has priced is refused, the refusal is on
/// the capture chain under its own gate, and the same order is admitted once a
/// close has been observed.
///
/// Mutations: make `order_without_quote` return `None` and the refusal
/// assertion fails; give `refuse_for_quote` another gate name and the gate
/// assertion fails.
#[test]
fn an_order_on_an_instrument_nothing_has_priced_is_refused_and_is_admitted_once_it_is() -> Result<()>
{
    let mut platform = platform()?;
    let refused = buy(&mut platform, "NONE").expect_err("an unpriced instrument was admitted");
    assert!(
        refused
            .message()
            .contains("no quote, trade or bar for obj-NONE"),
        "{}",
        refused.message()
    );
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
    Ok(())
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
