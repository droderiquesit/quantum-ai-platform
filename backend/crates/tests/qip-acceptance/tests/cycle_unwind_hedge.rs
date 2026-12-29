//! A broken two-leg cycle, from the cell that unwinds it to the centre that
//! learns what it left behind (R12-MESH-7143, ADR 0208).
//!
//! ```text
//! Cell::work (desk sends leg 1, the venue refuses leg 2)
//!   -> Cell::break_cycle: one offsetting order per filled leg, journaled as a
//!      hedge, and the cell halts
//!   -> the venue fills leg 1 and never the offset: a position is left over
//!   -> Cell::state_delta (the cell's statement of its book, ADR 0208)
//!   -> CellStateDelta::to_frame -> qip_mesh::delta::decode_cell_delta
//!   -> CellReport -> Platform::ingest_cell_report
//!   -> CentralPlane::ingest: the fill cannot settle (its order never reached
//!      the wire), so the settled book holds nothing, and the cell's
//!      statement disagrees with it by exactly the leftover leg
//! ```
//!
//! What this proves, and what it finds. The unwind half is the cell's:
//! the offset goes out and the cell stops. The centre's half is where the
//! finding is: on the node's own pass a refused leg fails `Cell::work`, and
//! `qip-edge-node`'s scheduler keeps no report for a failed pass and none
//! for a halted one, so the orders sent before the refusal never ride the
//! delta, the fill that follows arrives on an order the centre never saw
//! sent, and nothing is charged into the risk aggregate the Hedge Brain
//! plans against. ADR 0208's statement is what makes that visible: the cell
//! says it holds the leg, the centre's settled book says it holds nothing,
//! and the disagreement is on the record. Until the failed pass's orders
//! ride the wire, "hedged end to end" cannot be asserted, and this suite
//! says so rather than asserting it.
//!
//! Every hop is the production type; the socket and the API's sink are
//! covered over a real listener in `qip-api/tests/mesh.rs`.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_arbitrage::{
    ArbitrageGraph, EdgeAssumptions, Node, OpportunityScanner, PlanSettings, SearchSettings,
    SizePolicy, VenueFacts,
};
use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{BeliefPriors, CausalDigest, EpisodicDigest, PolicyPayload, Slot};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::{Origin, VenueClass, VenueId, VenueStatus};
use qip_core::error::{Error, Result};
use qip_core::{Context, Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::arbitrage::ArbitrageDesk;
use qip_edge::cell::{Cell, CellConfig, ExecutionReport, Placer, WorkReport};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::Decision;
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_financial::universe::Universe;
use qip_kernel::central::BreakOrigin;
use qip_kernel::config::{PlatformConfig, paper_hedge_candidates};
use qip_kernel::platform::Platform;
use qip_kernel::{CellReport, CentralPlane};
use qip_observability::Telemetry;
use qip_observability::metrics::Metrics;
use qip_orderbook::venue::VenueState;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_risk_engine::autonomy::KillSwitch;
use std::collections::BTreeMap;
use std::sync::Arc;

const CELL: &str = "newyork-1";
const REGION: &str = "us-east4";
const VENUE_A: &str = "CXA";
const VENUE_B: &str = "CXB";
const DESK: &str = "arb-desk";
/// A name in the committed catalogue, so the centre knows the instrument.
const EXPOSED: &str = "OBJ00000000000000000NWSC";
const CASH: &str = "USD";
const ENVELOPE_KEY: &[u8] = b"a-cycle-unwind-envelope-key-for-tests";
const POLICY_KEY: &[u8] = b"a-cycle-unwind-policy-key-for-tests";
const TRANSFER_OBSERVATIONS: u32 = 512;
const COMMITTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../data/datasets/universe.json"
);

/// After the committed catalogue's own instants, which a record refuses to
/// be read before.
fn t(secs: i64) -> Timestamp {
    Timestamp::from_civil(2026, 10, 1).saturating_add(Duration::from_secs(secs))
}

fn object(name: &str) -> ObjectId {
    ObjectId::from_string(name)
}

fn venue_a() -> VenueId {
    VenueId::new(VENUE_A)
}

fn venue_b() -> VenueId {
    VenueId::new(VENUE_B)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

fn book_at(at: &VenueId, bid: (&str, &str), ask: (&str, &str)) -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(EXPOSED), at.clone(), VenueStatus::Open);
    for (index, (side, (price, size))) in [(BookSide::Bid, bid), (BookSide::Ask, ask)]
        .into_iter()
        .enumerate()
    {
        let when = t(index as i64);
        state.apply(&MarketMessage::new(
            object(EXPOSED),
            Origin::new(at.clone(), "feed-a", 0, index as u64),
            MessageBody::LevelSet {
                side,
                price: d(price),
                quantity: d(size),
                order_count: None,
            },
            when,
            when,
        ))?;
    }
    Ok(state)
}

/// Ten per cent dearer at the second venue, deep enough on both sides for
/// the whole cycle.
fn books() -> Result<Vec<VenueState>> {
    Ok(vec![
        book_at(&venue_a(), ("99", "100000"), ("100", "100000"))?,
        book_at(&venue_b(), ("110", "100000"), ("111", "100000"))?,
    ])
}

fn graph() -> Result<ArbitrageGraph> {
    let mut graph = ArbitrageGraph::new();
    for at in [venue_a(), venue_b()] {
        graph.register_venue(at, VenueFacts::new(VenueClass::Exchange, VenueStatus::Open));
    }
    graph.add_trade(
        Node::new(object(CASH), venue_a()),
        Node::new(object(EXPOSED), venue_a()),
        Decimal::ONE,
        Decimal::ZERO,
        object(EXPOSED),
        BookSide::Ask,
        t(0),
        0,
    )?;
    graph.add_transfer(
        object(EXPOSED),
        venue_a(),
        venue_b(),
        Decimal::ZERO,
        t(1),
        TRANSFER_OBSERVATIONS,
    )?;
    graph.add_trade(
        Node::new(object(EXPOSED), venue_b()),
        Node::new(object(CASH), venue_b()),
        Decimal::ONE,
        Decimal::ZERO,
        object(EXPOSED),
        BookSide::Bid,
        t(0),
        0,
    )?;
    graph.add_transfer(
        object(CASH),
        venue_b(),
        venue_a(),
        Decimal::ZERO,
        t(1),
        TRANSFER_OBSERVATIONS,
    )?;
    Ok(graph)
}

fn signed_envelope() -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(DESK),
            CELL,
            dec!("5000000"),
            dec!("1000000"),
            dec!("200000"),
            vec![venue_a(), venue_b()],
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

fn desk() -> Result<ArbitrageDesk> {
    ArbitrageDesk::new(
        StrategyId::new(DESK),
        OpportunityScanner::new(
            SearchSettings {
                max_cycle_edges: 4,
                ..SearchSettings::default()
            },
            EdgeAssumptions::default(),
            PlanSettings::with_budget(d("2000000")),
        ),
        graph()?,
        // Seven hundred and twenty thousand dollars of the start instrument:
        // 7,200 shares at the touch, the size the catalogue test needs a book
        // to fail a library world at.
        SizePolicy::uniform(d("720000")).with(object(EXPOSED), d("7200")),
        signed_envelope()?,
        8,
        Duration::from_secs(30),
    )
}

fn fresh_policy(issued_at: Timestamp) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(1, CELL, issued_at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        issued_at,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        issued_at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        issued_at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

fn cell() -> Result<Cell> {
    let config = CellConfig::new(CELL, REGION)
        .with_venue(venue_a())
        .with_venue(venue_b());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?
        .with_metrics(Arc::new(Metrics::new("qip-edge-node")))
        .with_arbitrage(desk()?)?;
    cell.apply_policy(fresh_policy(t(5))?, t(5))?;
    for state in books()? {
        cell.track(state);
    }
    Ok(cell)
}

/// A venue that refuses the placement attempt with this ordinal, fills the
/// first `fills_through` accepted orders in full at their placed price, and
/// leaves the rest resting — which is how an offset is sent and not filled.
#[derive(Debug, Default)]
struct BreakingGateway {
    attempts: usize,
    refuse_attempt: usize,
    fills_through: usize,
    placed: Vec<(String, VenueId, BookSide, Decimal, Decimal)>,
    pending: Vec<ExecutionReport>,
}

impl Placer for BreakingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.attempts += 1;
        if self.attempts == self.refuse_attempt {
            return Err(Error::io("the venue refused the order"));
        }
        self.placed
            .push((order_id.to_string(), venue.clone(), side, quantity, price));
        if self.placed.len() <= self.fills_through {
            self.pending.push(ExecutionReport {
                order_id: order_id.to_string(),
                venue: venue.clone(),
                quantity,
                price,
                at,
            });
        }
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.pending)
    }
}

fn catalogue() -> Universe {
    let text = std::fs::read_to_string(COMMITTED).expect("the committed catalogue is readable");
    qip_financial::catalogue::load(&text, t(0))
        .expect("the committed catalogue loads")
        .universe
}

fn platform() -> Result<Platform> {
    let universe = catalogue();
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        ..PlatformConfig::default()
    }
    .with_hedge_candidates(paper_hedge_candidates(&universe));
    let (context, _clock) = Context::deterministic(t(0), config.seed);
    let limits = LimitSet::new("cycle-unwind-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 3.0 })
            .with_rationale("gross exposure is capped at 3x equity"),
    );
    Platform::new(config, context, Telemetry::silent(), universe, limits)
}

/// Mutations (each run, each failed here, each restored byte for byte):
/// * `Cell::state_delta` shipping `positions: Vec::new()` — the statement
///   carries nothing, the centre raises no disagreement, and "the centre
///   learns the leg the cell holds" fails;
/// * `CentralPlane::advisory_disagreements_of` comparing the stated side
///   against itself — the same assertion fails with no disagreement raised.
#[test]
fn a_broken_cycle_is_unwound_and_hedged_end_to_end() -> Result<()> {
    // --- the cell unwinds -------------------------------------------------
    let mut cell = cell()?;
    let mut gateway = BreakingGateway {
        refuse_attempt: 2,
        fills_through: 1,
        ..BreakingGateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "premise: the refused second leg did not fail the pass"
    );
    // Premise: the buy went out at the cheap venue, the sell was refused, and
    // exactly one offset — the same book, the other side, the same size —
    // followed, journaled as a hedge, and the cell stopped.
    assert_eq!(gateway.placed.len(), 2, "{:?}", gateway.placed);
    let (leg, offset) = (gateway.placed[0].clone(), gateway.placed[1].clone());
    assert_eq!((&leg.1, leg.2), (&venue_a(), BookSide::Ask), "{leg:?}");
    assert_eq!(
        (&offset.1, offset.2),
        (&venue_a(), BookSide::Bid),
        "{offset:?}"
    );
    assert_eq!(leg.3, offset.3, "the offset is not the filled leg's size");
    assert!(
        cell.journal()
            .entries()
            .iter()
            .any(|entry| matches!(&entry.decision, Decision::Hedged { order_id, .. } if *order_id == offset.0)),
        "the offset was not journaled as a hedge"
    );
    assert!(
        cell.is_halted(),
        "the cell kept trading after a broken cycle"
    );

    // The venue filled the leg and never the offset: the cell confirmed the
    // fill inside the break (the offset is sized by what filled), confirms
    // nothing more now, and is left long.
    assert!(
        cell.confirm_execution_reports(&mut gateway, t(11))
            .is_empty(),
        "premise: nothing was left to confirm after the break"
    );
    let confirmed = cell.fills().to_vec();
    assert_eq!(confirmed.len(), 1, "{confirmed:?}");
    let leftover = cell.position(&venue_a(), &object(EXPOSED));
    assert_eq!(
        leftover, leg.3,
        "premise: the leg is held, the offset is not filled"
    );
    assert!(leftover.is_positive());

    // --- the statement rides the wire -------------------------------------
    // What the node's scheduler keeps for a failed pass is nothing, and for
    // a halted one nothing, so this is the report the next delta is built
    // from: the fills the cell confirmed, and no orders. The finding this
    // suite records starts here.
    let report = WorkReport {
        fills: confirmed.clone(),
        ..WorkReport::default()
    };
    let delta = cell.state_delta(&report, t(11));
    assert_eq!(delta.positions.len(), 1, "{:?}", delta.positions);
    assert_eq!(delta.positions[0].object_id, object(EXPOSED));
    assert_eq!(delta.positions[0].quantity, leftover);
    assert!(
        delta.positions_as_of > 0,
        "the statement carries no sequence"
    );
    assert!(
        delta.orders.is_empty(),
        "premise: the failed pass's orders are not on the report"
    );
    let frame = delta.to_frame()?;
    let decoded = qip_mesh::delta::decode_cell_delta(&frame)?;
    assert_eq!(decoded.standing.positions, delta.positions);
    assert_eq!(decoded.standing.positions_as_of, delta.positions_as_of);

    // --- the centre learns what the cell holds -----------------------------
    let mut platform = platform()?;
    assert!(
        platform.central().advisory_book(CELL).is_none(),
        "premise: the centre holds no statement yet"
    );
    let cell_report = CellReport::new(decoded.standing.cell.clone(), decoded.standing.at)
        .with_region(decoded.standing.region.clone())
        .with_orders(decoded.interval.orders.clone())
        .with_fills(decoded.interval.fills.clone())
        .with_advisory_positions(
            decoded.standing.positions.clone(),
            decoded.standing.positions_as_of,
        );
    let ingestion = platform.ingest_cell_report(cell_report, t(12))?;

    // The fill arrived on an order the centre never saw sent — the node kept
    // no report for the failed pass — so it could not settle, nothing was
    // charged into the aggregate, and the settled book for the cell is
    // empty. That is the finding, recorded as the break it is.
    assert!(
        ingestion
            .settlement
            .breaks
            .iter()
            .any(|found| found.origin == BreakOrigin::UnsentFill),
        "premise: the fill on an unreported order was not found unsent: {:?}",
        ingestion.settlement.breaks
    );
    assert_eq!(ingestion.settlement.fills_settled, 0);

    // ADR 0208: the cell's statement disagrees with the settled book by
    // exactly the leftover leg, and the centre says so.
    assert_eq!(
        ingestion.advisory_disagreements.len(),
        1,
        "the centre did not learn the leg the cell holds: {:?}",
        ingestion.advisory_disagreements
    );
    let disagreement = &ingestion.advisory_disagreements[0];
    assert!(
        disagreement.contains(&format!("states {leftover} of {EXPOSED}"))
            && disagreement.contains("holds 0"),
        "{disagreement}"
    );
    let held = platform
        .central()
        .advisory_book(CELL)
        .expect("the statement is held");
    assert_eq!(held.as_of, delta.positions_as_of);
    assert_eq!(held.positions, delta.positions);
    assert_eq!(held.disagreements.len(), 1);

    // And the same statement on a plane with no platform around it: the
    // refusal of a statement that went backwards is the plane's own.
    let mut plane = CentralPlane::new(&[7u8; 32], qip_kernel::central::CentralConfig::default())?;
    let mut kill_switch = KillSwitch::new();
    plane.ingest(
        &halt_gate(),
        CellReport::new(CELL, t(12))
            .with_advisory_positions(delta.positions.clone(), delta.positions_as_of),
        &mut kill_switch,
        t(12),
    )?;
    let older =
        CellReport::new(CELL, t(13)).with_advisory_positions(Vec::new(), delta.positions_as_of - 1);
    assert!(
        plane
            .ingest(&halt_gate(), older, &mut kill_switch, t(13))
            .is_err(),
        "a statement that went backwards was absorbed"
    );
    Ok(())
}

/// ADR 0209 closes the finding the first test records: the failed pass's
/// report is kept by the cell, so the orders sent before the refusal ride the
/// delta and the centre settles the leftover leg instead of finding its fill
/// unsent. Without this the centre would keep disagreeing with a cell that
/// had told it everything.
///
/// Mutation: drop the `failed_report` store in `Cell::work`'s error arm and
/// the premise that a report is waiting fails; ship the delta from a default
/// report and the unsent-fill assertion fails.
#[test]
fn the_failed_passs_kept_report_lets_the_centre_settle_the_leftover_leg() -> Result<()> {
    let mut cell = cell()?;
    let mut gateway = BreakingGateway {
        refuse_attempt: 2,
        fills_through: 1,
        ..BreakingGateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "premise: the refused second leg did not fail the pass"
    );
    assert!(
        cell.confirm_execution_reports(&mut gateway, t(11))
            .is_empty(),
        "premise: nothing was left to confirm after the break"
    );
    let confirmed = cell.fills().to_vec();
    assert_eq!(confirmed.len(), 1, "{confirmed:?}");
    let leg = gateway.placed[0].clone();

    let failed = cell
        .take_failed_report()
        .ok_or_else(|| Error::not_found("the failed pass's report was not kept"))?;
    assert!(
        failed.orders.iter().any(|order| order.order_id == leg.0),
        "the sent leg is not on the kept report: {:?}",
        failed.orders
    );
    let report = WorkReport {
        fills: confirmed,
        ..failed
    };
    let delta = cell.state_delta(&report, t(11));
    assert!(
        delta.orders.iter().any(|order| order.order_id == leg.0),
        "the delta does not carry the sent leg: {:?}",
        delta.orders
    );
    let decoded = qip_mesh::delta::decode_cell_delta(&delta.to_frame()?)?;

    let mut platform = platform()?;
    let cell_report = CellReport::new(decoded.standing.cell.clone(), decoded.standing.at)
        .with_region(decoded.standing.region.clone())
        .with_orders(decoded.interval.orders.clone())
        .with_fills(decoded.interval.fills.clone())
        .with_advisory_positions(
            decoded.standing.positions.clone(),
            decoded.standing.positions_as_of,
        );
    let ingestion = platform.ingest_cell_report(cell_report, t(12))?;
    assert!(
        !ingestion
            .settlement
            .breaks
            .iter()
            .any(|found| found.origin == BreakOrigin::UnsentFill),
        "the fill was still found unsent: {:?}",
        ingestion.settlement.breaks
    );
    assert_eq!(ingestion.settlement.fills_settled, 1);
    assert!(
        ingestion.advisory_disagreements.is_empty(),
        "the settled book still disagrees with the cell: {:?}",
        ingestion.advisory_disagreements
    );
    // R12-MESH-7143: the settled leftover leg is charged into the risk
    // aggregate the pre-trade gate and the Hedge Brain read
    // (`Platform::charge_cell_fills`), by exactly the leg's signed notional;
    // a fill settled and not charged would leave the book reading low.
    let figures = platform.risk_figures();
    assert_eq!(figures.fills(), 1, "the settled fill was not charged once");
    // The leg as it was sent: an order taking the ask is a buy and charges
    // plus quantity times price; one hitting the bid is a sale.
    let expected = match leg.2 {
        BookSide::Ask => leg.3 * leg.4,
        BookSide::Bid => -(leg.3 * leg.4),
    };
    assert!(
        expected != Decimal::ZERO,
        "premise: the leftover leg has a notional"
    );
    let charged = qip_risk::aggregate::AggregateFigures::position_notionals(figures)
        .get(EXPOSED)
        .copied();
    assert_eq!(
        charged,
        Some(expected),
        "the leftover leg is not in the aggregate at its notional"
    );
    assert_eq!(
        qip_risk::limits::RiskState::from_figures(figures).gross_exposure,
        expected.abs(),
        "the gross the Hedge Brain reads is not the leftover leg"
    );
    Ok(())
}

/// A gate minted by hand for a test that drives the central plane directly.
/// Production obtains it from `Platform::determine_book_decision`; a test of
/// the plane is not a path an order takes (R12-RISK-3022).
fn halt_gate() -> qip_risk::gate::DeterministicGate {
    qip_risk::gate::DeterministicGate::minted_by_router_determination("test: reconciliation halt")
}

// --- R12-MESH-7143: the Hedge Brain plans against the settled leftover leg ---

/// The instrument the desk holds to make the book fail a stress world: an FX
/// spot in a class the hedge map does not let an equity candidate offset. Its
/// class is deliberately not the leftover leg's, so the only change the
/// leftover leg makes to the Hedge Brain's admission is opening the equity
/// class the declared candidates belong to.
const HEDGE_BOOK: &str = "OBJ00000000000000000FXP1";
/// A second listed equity on the same tape as the exposed one, so the factor
/// estimate sees two names and the final drop gives the cycle a thesis.
const SUBJECT: &str = "OBJ00000000000000000VNTG";

fn hedge_bar(
    object_id: &str,
    at: Timestamp,
    open: f64,
    close: f64,
) -> qip_market_ingestion::adapter::SensedRecord {
    use qip_market::bar::{Bar, Interval};
    qip_market_ingestion::adapter::SensedRecord::Bar(Box::new(Bar {
        object_id: object(object_id),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).expect("a price"),
        high: Decimal::from_f64(open.max(close) * 1.002).expect("a price"),
        low: Decimal::from_f64(open.min(close) * 0.998).expect("a price"),
        close: Decimal::from_f64(close).expect("a price"),
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: Default::default(),
    }))
}

/// A quiet series ending in `drop` on its last bar.
fn hedge_tape(
    object_id: &str,
    phase: f64,
    drop: f64,
) -> Vec<qip_market_ingestion::adapter::SensedRecord> {
    let mut price = 100.0_f64;
    (0..120)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662 + phase) % 1.0 - 0.5) * 0.008;
            let last = if i == 119 { drop } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + last;
            let at = t(0).saturating_sub(Duration::from_days(120 - i));
            hedge_bar(object_id, at, open, price)
        })
        .collect()
}

/// The committed catalogue plus the one FX spot the desk holds.
fn hedge_universe() -> Result<Universe> {
    use qip_financial::asset_class::InstrumentType;
    use qip_financial::costs::LiquidityProfile;
    use qip_financial::quality::Provenance;
    let mut universe = catalogue();
    let held = qip_financial::object::FinancialObject::builder(
        object(HEDGE_BOOK),
        "FXP1",
        InstrumentType::FxSpot,
        LiquidityProfile::listed(dec!("1000000"), 1.0),
    )
    .venue("XNYS")
    .geography("US")
    .price(dec!("100"))
    .provenance(Provenance::synthetic("cycle-unwind-hedge", t(0)))
    .build(t(0))?;
    universe.insert(held)?;
    Ok(universe)
}

/// One platform cycle over the committed catalogue and the FX book, with the
/// leftover leg settled from the cell's report when `with_leftover` is set.
/// Returns the Hedge Brain's journalled records for the cycle.
fn hedge_plan_after_cycle(with_leftover: bool) -> Result<Vec<qip_kernel::hedge::HedgePlanned>> {
    use qip_contracts::intent::Contributor;
    use qip_contracts::wire::{FillRecord, FillShare};
    use qip_execution_engine::order::Side;
    use qip_kernel::hedge::HedgePlanned;
    use qip_kernel::survival::SurvivalPolicy;
    use qip_market::quote::{Trade, TradeCondition};
    use qip_market_ingestion::adapter::SensedRecord;
    use qip_mesh::delta::DeltaOrder;
    use qip_reasoning_engine::redteam::ReviewPolicy;
    use qip_streaming::envelope::StreamEnvelope;
    let universe = hedge_universe()?;
    let names: Vec<(ObjectId, String)> = universe
        .iter()
        .map(|record| (record.object_id.clone(), record.venue.clone()))
        .collect();
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    }
    .with_hedge_candidates(paper_hedge_candidates(&universe));
    let (context, _clock) = Context::deterministic(t(0), config.seed);
    let limits = LimitSet::new("cycle-unwind-hedge").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 3.0 })
            .with_rationale("gross exposure is capped at 3x equity"),
    );
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits)?;
    platform.set_survival_policy(SurvivalPolicy::shipped());
    platform.observe(hedge_tape(EXPOSED, 0.0, -0.09));
    platform.observe(hedge_tape(SUBJECT, 0.0, -0.09));
    platform.observe(hedge_tape(HEDGE_BOOK, 0.0, -0.09));
    let prints: Vec<SensedRecord> = names
        .iter()
        .map(|(object_id, venue)| {
            SensedRecord::Trade(Trade {
                object_id: object_id.clone(),
                venue: venue.clone(),
                at: t(0),
                capture_time: t(0),
                sequence: None,
                price: dec!("100"),
                size: Decimal::from_int(100),
                aggressor: None,
                condition: TradeCondition::Regular,
                trade_id: None,
                quality: Default::default(),
            })
        })
        .collect();
    let prints_count = prints.len();
    assert_eq!(
        platform.observe(prints),
        prints_count,
        "every print must reach the snapshot"
    );
    let order = platform.order_from(
        object(HEDGE_BOOK),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-hedge-book",
        vec!["hyp-hedge-book".to_string()],
        t(0),
    );
    platform.submit_order(order, t(0))?;
    assert!(
        qip_risk::aggregate::AggregateFigures::position_notionals(platform.risk_figures())
            .contains_key(HEDGE_BOOK),
        "premise: the desk's FX book was not filled into the aggregate: {:?}",
        qip_risk::aggregate::AggregateFigures::position_notionals(platform.risk_figures())
    );

    let quantity = dec!("100");
    let price = dec!("100");
    let strategy = StrategyId::new(DESK);
    let mut report = CellReport::new(CELL, t(12)).with_orders(vec![DeltaOrder {
        order_id: "leftover-leg-1".to_string(),
        strategy: strategy.clone(),
        object_id: object(EXPOSED),
        venue: venue_a(),
        side: BookSide::Ask,
        quantity,
        price,
        simulated: true,
        contributors: vec![Contributor {
            strategy: strategy.clone(),
            signed_size: quantity,
            inputs: Vec::new(),
        }],
    }]);
    if with_leftover {
        report = report.with_fills(vec![FillRecord {
            order_id: "leftover-leg-1".to_string(),
            object_id: object(EXPOSED),
            venue: venue_a(),
            side: BookSide::Ask,
            quantity,
            price,
            simulated: true,
            at: t(12),
            shares: vec![FillShare { strategy, quantity }],
        }]);
    }
    let ingestion = platform.ingest_cell_report(report, t(12))?;
    if with_leftover {
        assert_eq!(ingestion.settlement.fills_settled, 1);
        assert!(ingestion.advisory_disagreements.is_empty());
    } else {
        assert_eq!(ingestion.settlement.fills_settled, 0);
    }
    let _ = platform.run_cycle(t(0).saturating_add(Duration::from_days(1)));
    let plans: Vec<HedgePlanned> = platform
        .event_log()
        .by_topic(qip_events::Topic::RiskEvaluated)
        .into_iter()
        .filter_map(|record| StreamEnvelope::from_frame(record).ok())
        .filter_map(|envelope| envelope.decode::<HedgePlanned>().ok())
        .map(|decoded| decoded.body)
        .collect();
    Ok(plans)
}

/// R12-MESH-7143: the settled leftover leg reaches the Hedge Brain and changes
/// its plan. The report's orders alone (no fill) leave the aggregate holding
/// only the FX book, whose class the hedge map will not offset with an equity
/// candidate, so the Hedge Brain plans nothing; the same report with the
/// leftover fill settled adds the equity exposure and its class, and the
/// cycle then plans a hedge from the declared catalogue candidates, with the
/// survey's delta larger by exactly the leftover leg's notional.
///
/// Mutation: drop `self.charge_cell_fills(...)` from
/// `Platform::ingest_cell_report` and the with-leftover run plans nothing too;
/// the delta difference assertion also fails.
#[test]
fn the_hedge_brain_plans_against_the_settled_leftover_leg() -> Result<()> {
    let without = hedge_plan_after_cycle(false)?;
    let with = hedge_plan_after_cycle(true)?;
    assert_eq!(
        without.len(),
        1,
        "one cycle journals one hedge-brain record"
    );
    assert_eq!(with.len(), 1, "one cycle journals one hedge-brain record");
    let without_record = &without[0];
    assert!(
        without_record.plan.is_none(),
        "premise: the FX-only book should not admit an equity candidate: {}",
        without_record.summary
    );
    assert!(
        without_record
            .unresolved
            .iter()
            .any(|line| line.contains("hedge map")),
        "premise: the FX-only book did not refuse the candidates through the hedge map: {:?}",
        without_record.unresolved
    );
    let with_record = &with[0];
    let plan = with_record.plan.as_ref().ok_or_else(|| {
        Error::not_found(format!(
            "the Hedge Brain planned nothing after the leftover leg settled: {}; refusals: {:?}; unresolved: {:?}",
            with_record.summary, with_record.refusals, with_record.unresolved
        ))
    })?;
    assert!(
        !plan.instruments.is_empty(),
        "the Hedge Brain planned an empty hedge: {:?}",
        plan.instruments
    );
    assert!(
        plan.instruments
            .iter()
            .all(|leg| leg.instrument != HEDGE_BOOK),
        "the hedge used the book's own FX instrument: {:?}",
        plan.instruments
    );
    assert!(
        !with_record.protected.is_empty(),
        "the Hedge Brain protected no world, so the plan came from nothing: {}",
        with_record.summary
    );
    let leftover = dec!("100") * dec!("100");
    let baseline = without_record.survey.greeks.delta;
    assert!(
        baseline.is_positive(),
        "premise: the FX book's aggregate delta is positive: {baseline}"
    );
    assert_eq!(
        with_record.survey.greeks.delta - baseline,
        leftover,
        "the Hedge Brain's survey delta did not move by the leftover leg's notional"
    );
    assert_eq!(
        with_record.survey.greeks.delta,
        baseline + leftover,
        "the settled leftover leg is not in the delta the Hedge Brain reads"
    );
    Ok(())
}
