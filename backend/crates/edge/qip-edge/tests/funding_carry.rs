//! R12-REFLEX-5038: local last-trade and funding state read by the pass.
//!
//! The failure these prevent: a cell held a venue's last trade and a stated
//! funding rate on its own state, and no pass ever read them into its report.
//! A caller could not see the mark its books last printed, and an open short
//! showed no carry from the rate the venue had stated.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody, TradeCondition};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::cell::{Cell, CellConfig, ExecutionReport, Placer, PricingPolicy};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::funding::FundingRate;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_orderbook::venue::VenueState;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const SYMBOL: &str = "ACME";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-funding-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn object() -> ObjectId {
    ObjectId::from_string(format!("obj-{SYMBOL}"))
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

fn level(sequence: u64, side: BookSide, price: &str, size: &str, when: Timestamp) -> MarketMessage {
    MarketMessage::new(
        object(),
        Origin::new(venue(), "feed-a", 0, sequence),
        MessageBody::LevelSet {
            side,
            price: d(price),
            quantity: d(size),
            order_count: None,
        },
        when,
        when,
    )
}

/// A two-sided book at 99 / 101 with one regular trade printed at 100.25.
fn book_with_trade() -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "500"), (BookSide::Ask, "101", "400")]
            .iter()
            .enumerate()
    {
        state.apply(&level(index as u64, *side, price, size, t(index as i64)))?;
    }
    state.apply(&MarketMessage::new(
        object(),
        Origin::new(venue(), "feed-a", 0, 2),
        MessageBody::Trade {
            price: d("100.25"),
            quantity: d("7"),
            condition: TradeCondition::Regular,
            aggressor: Some(BookSide::Ask),
        },
        t(2),
        t(2),
    ))?;
    Ok(state)
}

fn firing_strategy(id: &str, kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(id), object(), Duration::from_secs(30)).with_rule(
        Rule::new(
            "always",
            kind,
            Expr::Flag(true),
            Expr::Exact(d(size)),
            Expr::Statistic(0.5),
            10,
        ),
    );
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn signed_envelope(strategy: &str) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(strategy),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            vec![venue()],
            t(0),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))
}

#[derive(Debug, Default)]
struct ReportingGateway {
    placed: Vec<String>,
    reports: Vec<ExecutionReport>,
}

impl ReportingGateway {
    fn report(&mut self, order_id: &str, quantity: Decimal, price: Decimal, at: Timestamp) {
        self.reports.push(ExecutionReport {
            order_id: order_id.to_string(),
            venue: venue(),
            quantity,
            price,
            at,
        });
    }
}

impl Placer for ReportingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.placed.push(order_id.to_string());
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.reports)
    }
}

fn cell_with_book() -> Result<Cell> {
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    cell.track(book_with_trade()?);
    Ok(cell)
}

/// Mutation: drop the `state.last_trade()` read from `read_local_state`, or
/// leave `report.last_trades` empty, and the assertion fails.
#[test]
fn the_pass_reports_each_tracked_venues_last_trade() -> Result<()> {
    let mut cell = cell_with_book()?;
    // Premise: the tracked venue state really holds a last trade, and the
    // report's entry below has to come from the pass reading it.
    let held = cell
        .liquidity()
        .iter()
        .find_map(|state| state.last_trade())
        .copied()
        .expect("premise: the tracked book holds a last trade");
    assert_eq!(held.price, d("100.25"), "premise: the trade price");
    let mut gateway = ReportingGateway::default();
    let report = cell.work(t(3), &mut gateway)?;
    assert_eq!(
        report.last_trades.len(),
        1,
        "the pass did not read the tracked book's last trade: {:?}",
        report.last_trades
    );
    let read = &report.last_trades[0];
    assert_eq!(read.venue, venue());
    assert_eq!(read.object_id, object());
    assert_eq!(read.price, d("100.25"));
    assert_eq!(read.quantity, d("7"));
    assert_eq!(read.condition, TradeCondition::Regular);
    assert_eq!(read.aggressor, Some(BookSide::Ask));
    assert_eq!(read.at, t(2));
    Ok(())
}

/// Mutation: stop multiplying the carry by the stated funding rate (or use a
/// zero/constant carry), or drop the shorts loop, and the assertion fails.
#[test]
fn a_pass_reads_the_stated_funding_rate_into_an_open_shorts_carry() -> Result<()> {
    let mut cell = cell_with_book()?;
    let (compiled, program) = firing_strategy("alpha", SignalKind::Exit, "10")?;
    cell.deploy_with_pricing(
        compiled,
        program,
        signed_envelope("alpha")?,
        PricingPolicy::Marketable,
    )?;
    let mut gateway = ReportingGateway::default();

    // The Exit signal sells ten at the bid; the venue's later report is what
    // makes the short a booked position. Premise first: the order is a sale.
    let report = cell.work(t(50), &mut gateway)?;
    assert!(
        report.refusals.is_empty(),
        "premise: the pass refuses nothing: {:?}",
        report.refusals
    );
    let order = report
        .orders
        .first()
        .cloned()
        .expect("premise: the Exit signal sent an order");
    assert_eq!(order.side, BookSide::Bid, "premise: an Exit sells");
    gateway.report(&order.order_id, order.quantity, order.price, t(55));
    let confirmed = cell.confirm_execution_reports(&mut gateway, t(56));
    assert_eq!(confirmed.len(), 1, "premise: one fill confirmed");
    let position = cell.position(&venue(), &object());
    assert!(
        position.is_negative(),
        "premise: the confirmed sale opened a short ({position})"
    );
    let short = -position;
    assert_eq!(short, order.quantity, "premise: the short's magnitude");

    // With no funding rate stated, the pass must not invent a zero carry.
    let unstated = cell.work(t(60), &mut gateway)?;
    assert!(
        unstated.short_carry.is_empty(),
        "a short with no stated funding rate carried a value: {:?}",
        unstated.short_carry
    );

    let rate = dec!("0.05");
    cell.set_funding_rate(object().as_str().to_string(), FundingRate::new(rate));
    let report = cell.work(t(70), &mut gateway)?;
    assert_eq!(
        report.short_carry.len(),
        1,
        "the pass did not report the open short's carry: {:?}",
        report.short_carry
    );
    let carry = &report.short_carry[0];
    assert_eq!(carry.venue, venue());
    assert_eq!(carry.object_id, object());
    assert_eq!(carry.quantity, short);
    assert_eq!(carry.funding_rate.rate(), rate);
    // The mark is the venue's last trade, not a price the pass invented.
    assert_eq!(carry.mark, Some(d("100.25")));
    let expected = short * d("100.25") * rate;
    assert_eq!(
        carry.carry,
        Some(expected),
        "the carry is not quantity * mark * rate"
    );

    // A negative rate is a credit to the short holder, not a clamped cost.
    let credit = dec!("-0.02");
    cell.set_funding_rate(object().as_str().to_string(), FundingRate::new(credit));
    let report = cell.work(t(80), &mut gateway)?;
    let carry = &report.short_carry[0];
    assert_eq!(carry.funding_rate.rate(), credit);
    assert_eq!(carry.carry, Some(short * d("100.25") * credit));
    assert!(
        carry.carry.is_some_and(|value| value.is_negative()),
        "a negative funding rate did not produce a credit: {carry:?}"
    );
    Ok(())
}
