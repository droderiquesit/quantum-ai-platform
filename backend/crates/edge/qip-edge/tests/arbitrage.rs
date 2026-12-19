//! The arbitrage desk as the cell runs it: a cycle on the cell's own books
//! becomes its legs as orders in one pass, never through `net`; an
//! infeasible leg vetoes the whole cycle; the cap refuses and counts the
//! excess; a cycle that breaks between legs stops the cell.
//!
//! Every fixture seeds books through the feed path — there is no setter
//! that bypasses it — and the graph the desk is handed carries no rates
//! worth anything: the desk re-quotes it from the books on every pass, so
//! what the cell finds is a fact about the books and not about the
//! template.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_arbitrage::{
    ArbitrageGraph, EdgeAssumptions, Node, OpportunityScanner, PlanSettings, SearchSettings,
    SizePolicy, VenueFacts,
};
use qip_contracts::capital::{AuthorityBounds, CapitalEnvelope, ExposureBounds};
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{
    BeliefPriors, CausalDigest, EpisodicDigest, FeasibilityConstraints, PolicyPayload, Slot,
};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::{Origin, VenueClass, VenueId, VenueStatus};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::arbitrage::{ArbitrageDesk, MAX_CYCLES_PER_PASS};
use qip_edge::cell::{
    Cell, CellConfig, ExecutionReport, GATE_CLOCK_SKEW, GATE_ENVELOPE_PRODUCT,
    GATE_ENVELOPE_UNBOUNDED, Placer, WorkReport,
};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::feasibility::{Granularity, VenueModel};
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::{Metrics, labels, names};
use qip_orderbook::venue::VenueState;
use qip_protocols::FeedKey;
use qip_protocols::decoder::{Decoder, Diagnostics};
use std::collections::BTreeMap;
use std::sync::Arc;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "CX";
const DESK: &str = "arb-desk";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-tests";
const POLICY_KEY: &[u8] = b"a-cell-policy-key-for-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn object(name: &str) -> ObjectId {
    ObjectId::from_string(name)
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

fn node(object_name: &str) -> Node {
    Node::new(object(object_name), venue())
}

/// A two-sided book for one market, built from feed messages.
fn book(market: &str, bid: (&str, &str), ask: (&str, &str)) -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(market), venue(), VenueStatus::Open);
    for (index, (side, (price, size))) in [(BookSide::Bid, bid), (BookSide::Ask, ask)]
        .into_iter()
        .enumerate()
    {
        let when = t(index as i64);
        state.apply(&MarketMessage::new(
            object(market),
            Origin::new(venue(), "feed-a", 0, index as u64),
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

/// The books of a real triangular dislocation: ETH/BTC is a percent away
/// from what the two dollar legs imply, and the spreads are real.
fn ethereum_books() -> Result<Vec<VenueState>> {
    Ok(vec![
        book("ETHUSDT", ("3000", "200"), ("3000.1", "200"))?,
        book("ETHBTC", ("0.0505", "200"), ("0.05051", "200"))?,
        book("BTCUSDT", ("60000", "10"), ("60001", "10"))?,
    ])
}

/// A second, edge-disjoint dislocation on the same venue.
fn solana_books() -> Result<Vec<VenueState>> {
    Ok(vec![
        book("SOLUSDC", ("150", "200"), ("150.01", "200"))?,
        book("SOLBTC", ("0.002525", "200"), ("0.00253", "200"))?,
        book("BTCUSDC", ("60000", "10"), ("60001", "10"))?,
    ])
}

/// One triangle's three conversions, quoted at a placeholder of one. The
/// graph refuses a template rate of zero, and the desk re-quotes every trade
/// edge from the books before every scan, so the placeholder is a value the
/// scan never reads — the premise assertions below hold that.
fn triangle(
    graph: &mut ArbitrageGraph,
    quote: &str,
    base: &str,
    via: &str,
    base_market: &str,
    cross_market: &str,
    via_market: &str,
) -> Result<()> {
    let unquoted = Decimal::ONE;
    let fee = d("0.0004");
    graph.add_trade(
        node(quote),
        node(base),
        unquoted,
        fee,
        object(base_market),
        BookSide::Ask,
        t(0),
        0,
    )?;
    graph.add_trade(
        node(base),
        node(via),
        unquoted,
        fee,
        object(cross_market),
        BookSide::Bid,
        t(0),
        0,
    )?;
    graph.add_trade(
        node(via),
        node(quote),
        unquoted,
        fee,
        object(via_market),
        BookSide::Bid,
        t(0),
        0,
    )?;
    Ok(())
}

fn ethereum_graph() -> Result<ArbitrageGraph> {
    let mut graph = ArbitrageGraph::new();
    graph.register_venue(
        venue(),
        VenueFacts::new(VenueClass::CryptoExchange, VenueStatus::Open),
    );
    triangle(
        &mut graph, "USDT", "ETH", "BTC", "ETHUSDT", "ETHBTC", "BTCUSDT",
    )?;
    Ok(graph)
}

fn two_triangle_graph() -> Result<ArbitrageGraph> {
    let mut graph = ethereum_graph()?;
    triangle(
        &mut graph, "USDC", "SOL", "BTC", "SOLUSDC", "SOLBTC", "BTCUSDC",
    )?;
    Ok(graph)
}

/// About ten thousand dollars' worth of whichever instrument a cycle
/// happens to start from.
fn sizes() -> SizePolicy {
    SizePolicy::uniform(d("10000"))
        .with(object("ETH"), d("3.3"))
        .with(object("BTC"), d("0.16"))
        .with(object("SOL"), d("66"))
}

fn scanner() -> OpportunityScanner {
    OpportunityScanner::new(
        SearchSettings::default(),
        EdgeAssumptions::default(),
        PlanSettings::with_budget(d("50000")),
    )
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

fn desk(graph: ArbitrageGraph, cap: usize) -> Result<ArbitrageDesk> {
    ArbitrageDesk::new(
        StrategyId::new(DESK),
        scanner(),
        graph,
        sizes(),
        signed_envelope(DESK)?,
        cap,
        Duration::from_secs(30),
    )
}

/// A payload whose capability slots are fresh, so the sizing multiplier is
/// one and the desk scans rather than refusing to.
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

/// A fresh policy whose slot 11 withdraws `withdrawn` and states no grid.
///
/// Empty grids on purpose: the centre ships none, for the reason
/// `central::whitelist`'s register gives, so a fixture that shipped one would
/// prove the gate against a payload the platform cannot produce.
fn policy_withdrawing(
    sequence: u64,
    issued_at: Timestamp,
    withdrawn: &[&str],
) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, issued_at);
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
    payload.feasibility_constraints = Slot::produced(
        FeasibilityConstraints {
            minimum_order: BTreeMap::new(),
            fee_floor: BTreeMap::new(),
            tick: BTreeMap::new(),
            withdrawn_venues: withdrawn.iter().map(|v| (*v).to_string()).collect(),
            dark_regions: std::collections::BTreeSet::new(),
        },
        issued_at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

/// A wired cell holding the given books, a fresh policy, and the desk.
fn cell_with(
    books: Vec<VenueState>,
    desk: ArbitrageDesk,
    model: Option<VenueModel>,
) -> Result<(Cell, Arc<Metrics>)> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut config = CellConfig::new(CELL, REGION).with_venue(venue());
    if let Some(model) = model {
        config = config.with_feasibility(&venue(), model);
    }
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?
        .with_metrics(Arc::clone(&metrics))
        .with_arbitrage(desk)?;
    cell.apply_policy(fresh_policy(t(5))?, t(5))?;
    for state in books {
        cell.track(state);
    }
    Ok((cell, metrics))
}

/// A gateway that records what it was asked to place.
#[derive(Debug, Default)]
struct RecordingGateway {
    placed: Vec<(String, ObjectId, BookSide, Decimal, Decimal)>,
    /// Refuse the placement with this ordinal (1-based), if any.
    refuse_at: Option<usize>,
}

impl Placer for RecordingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        _venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        if self.refuse_at == Some(self.placed.len() + 1) {
            return Err(Error::io("the venue refused the order"));
        }
        self.placed.push((
            order_id.to_string(),
            object_id.clone(),
            side,
            quantity,
            price,
        ));
        Ok(())
    }
}

fn kinds(cell: &Cell) -> Vec<&'static str> {
    cell.journal()
        .entries()
        .iter()
        .map(|entry| entry.decision.kind())
        .collect()
}

fn refusals_under<'a>(report: &'a WorkReport, gate: &str) -> Vec<&'a str> {
    report
        .refusals
        .iter()
        .filter(|(g, _)| g == gate)
        .map(|(_, reason)| reason.as_str())
        .collect()
}

#[test]
fn a_committed_cycle_journals_an_opportunity_token_whose_legs_equal_the_legs_sent() -> Result<()> {
    // R12-CONTRACT-7068, ADR 0154 decision 7: the token is the origin desk's
    // own record of the opportunity it acted on. No code constructed one, so
    // the contract described a record nothing wrote. It is built from what
    // went out, not from the plan: a leg is the venue, instrument, side and
    // quantity the venue was asked for.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway::default();
    cell.work(t(10), &mut gateway)?;
    assert_eq!(
        gateway.placed.len(),
        3,
        "premise: the triangle's three legs went out"
    );
    let token = cell
        .journal()
        .entries()
        .iter()
        .find_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::CycleCommitted { token, .. } => token.clone(),
            _ => None,
        })
        .expect("the committed cycle journaled no opportunity token");
    let validated: &qip_contracts::opportunity_token::OpportunityToken = &token;
    let token: &qip_contracts::opportunity_token::OpportunityTokenFields = validated;
    let sent: Vec<(String, BookSide, Decimal)> = gateway
        .placed
        .iter()
        .map(|(_, object, side, quantity, _)| (object.as_str().to_string(), *side, *quantity))
        .collect();
    let described: Vec<(String, BookSide, Decimal)> = token
        .legs
        .iter()
        .map(|leg| {
            // The book a leg takes from: a buy lifts the ask.
            let side = match leg.side {
                qip_contracts::opportunity_token::LegSide::Buy => BookSide::Ask,
                qip_contracts::opportunity_token::LegSide::Sell => BookSide::Bid,
            };
            (leg.instrument.clone(), side, leg.quantity)
        })
        .collect();
    assert_eq!(
        described, sent,
        "the token's legs are not the legs the venue was sent"
    );
    assert!(token.edge_bp > 0, "the token states no edge: {token:?}");
    assert!(token.expires_at > token.issued_at, "{token:?}");
    // The cell offsets a broken cycle at the touch and enforces no loss
    // bound, so the token states none rather than one nothing keeps.
    assert_eq!(
        token.unwind,
        qip_contracts::opportunity_token::UnwindPolicy::FlattenAtMarket
    );
    // The round trip the contract's unit clause names, on the token the cell
    // actually wrote.
    let back: qip_contracts::opportunity_token::OpportunityToken =
        serde_json::from_str(&serde_json::to_string(validated)?)?;
    assert_eq!(&back, validated);
    Ok(())
}

#[test]
fn a_cycle_on_the_cells_own_books_becomes_its_legs_as_orders_in_one_pass() -> Result<()> {
    // The failure this closes: a scanner constructed by no composition root
    // and a cell that consulted no graph, so every cycle in the tree was
    // found by a test and taken by nobody.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway::default();
    let report = cell.work(t(10), &mut gateway)?;

    // Premise: the desk, scanning the same books after the pass re-quoted
    // its graph, finds exactly the one cycle — so what follows is about the
    // wiring and not about the scanner.
    let desk = cell.arbitrage().expect("the desk was installed");
    let scanned = desk.scan(cell.liquidity(), t(10));
    assert_eq!(
        scanned.opportunities.len(),
        1,
        "the premise failed: the seeded books hold {} cycles: {scanned:?}",
        scanned.opportunities.len()
    );
    let expected = &scanned.opportunities[0];
    let steps = expected.planned.plan.steps();
    assert_eq!(steps.len(), 3, "a triangle has three legs");

    assert_eq!(
        report.orders.len(),
        3,
        "the cycle's legs did not all go out: {report:?}"
    );
    assert_eq!(gateway.placed.len(), 3);
    for (step, (placed, order)) in steps.iter().zip(gateway.placed.iter().zip(&report.orders)) {
        assert_eq!(
            placed.1, step.object_id,
            "a leg went out on the wrong market"
        );
        assert_eq!(placed.2, step.side, "a leg went out on the wrong side");
        assert_eq!(placed.3, step.quantity, "a leg went out at the wrong size");
        assert_eq!(
            placed.4, step.reference_price,
            "a leg went out at the wrong price"
        );
        assert_eq!(order.strategy.as_str(), DESK);
        assert_eq!(
            order.contributors.len(),
            1,
            "a leg carried more than one contributor, which is what netting produces"
        );
        assert_eq!(order.contributors[0].strategy.as_str(), DESK);
    }
    // Nothing directional was in the pass, so nothing was netted: the ratio
    // is unstated rather than 1.0, and nothing cancelled. A leg that had
    // gone through `net` would have produced a ratio.
    assert_eq!(report.netting_ratio, None);
    assert!(report.cancelled.is_empty());

    // The chain: the cycle priced, three orders, and the set committed by
    // name — with the order ids that make it up.
    let recorded = kinds(&cell);
    assert!(recorded.contains(&"edge_priced"), "{recorded:?}");
    assert_eq!(
        recorded.iter().filter(|k| **k == "order_sent").count(),
        3,
        "{recorded:?}"
    );
    let committed = cell
        .journal()
        .entries()
        .iter()
        .find_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::CycleCommitted {
                cycle_id,
                orders,
                net,
                ..
            } => Some((cycle_id.clone(), orders.clone(), net.clone())),
            _ => None,
        })
        .expect("the cycle was not committed in the chain");
    assert_eq!(committed.0, expected.cycle_id(t(10)));
    assert_eq!(
        committed.1,
        report
            .orders
            .iter()
            .map(|o| o.order_id.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(committed.2, expected.net().to_string());

    // And the desk spent its own envelope, three orders' worth.
    assert_eq!(
        cell.arbitrage()
            .expect("installed")
            .utilisation()
            .orders_sent,
        3
    );
    Ok(())
}

#[test]
fn an_infeasible_leg_vetoes_the_whole_cycle_and_no_leg_goes_out() -> Result<()> {
    // A cycle short one leg is a position, not a smaller cycle. The ETH/BTC
    // leg is worth about a sixth of a bitcoin; a venue minimum of one unit
    // of the quote refuses it, and the two dollar legs — each well above the
    // minimum — must not go out on their own.
    let minimum = VenueModel::new(
        VenueClass::CryptoExchange,
        Granularity::new(d("0.000000001"), d("0.000000001"), Decimal::ZERO)?,
        Decimal::ZERO,
        None,
    )?
    .with_minimum_notional(d("1"))?;

    // Premise: without the model the same books yield the three legs.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let unmodelled = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(
        unmodelled.orders.len(),
        3,
        "the premise failed: {unmodelled:?}"
    );

    let (mut cell, metrics) = cell_with(
        ethereum_books()?,
        desk(ethereum_graph()?, 4)?,
        Some(minimum),
    )?;
    let mut gateway = RecordingGateway::default();
    let report = cell.work(t(10), &mut gateway)?;

    assert!(
        gateway.placed.is_empty(),
        "legs of a vetoed cycle reached the venue: {:?}",
        gateway.placed
    );
    assert!(report.orders.is_empty());
    let leg = refusals_under(&report, "feasibility_minimum_notional");
    assert_eq!(
        leg.len(),
        1,
        "the leg was not refused by the notional rule: {report:?}"
    );
    assert!(leg[0].contains("ETHBTC"), "{}", leg[0]);
    let cycle = refusals_under(&report, "arbitrage_cycle");
    assert_eq!(cycle.len(), 1, "the cycle was not vetoed whole: {report:?}");
    assert!(
        cycle[0].contains("refused whole") && cycle[0].contains("ETHBTC"),
        "{}",
        cycle[0]
    );
    assert!(
        !kinds(&cell).contains(&"cycle_committed"),
        "a vetoed cycle was recorded as committed"
    );
    assert_eq!(
        metrics.snapshot().counter(
            names::EDGE_REFUSALS,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("gate", "arbitrage_cycle")
            ])
        ),
        1
    );
    Ok(())
}

/// R12-MESH-5068: a cycle refused whole tells the centre what it refused.
/// Until the delta carried the legs, the centre could count a declined cycle
/// and never price it, so nothing could say whether the coordination rule
/// was too conservative. Mutation: drop the `refused_legs` push in
/// `admit_cycle`, or attach the legs to the wrong refusal.
#[test]
fn a_cycle_refused_whole_carries_its_legs_to_the_centre_and_a_leg_refusal_carries_none()
-> Result<()> {
    let minimum = VenueModel::new(
        VenueClass::CryptoExchange,
        Granularity::new(d("0.000000001"), d("0.000000001"), Decimal::ZERO)?,
        Decimal::ZERO,
        None,
    )?
    .with_minimum_notional(d("1"))?;
    // What the cycle would have sent, from the same books without the model.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let sent = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(sent.orders.len(), 3, "the premise failed: {sent:?}");
    let mut expected: Vec<(String, String, Decimal)> = sent
        .orders
        .iter()
        .map(|order| {
            (
                order.object_id.as_str().to_string(),
                format!("{:?}", order.side),
                order.quantity,
            )
        })
        .collect();
    expected.sort();

    let (mut cell, _) = cell_with(
        ethereum_books()?,
        desk(ethereum_graph()?, 4)?,
        Some(minimum),
    )?;
    let report = cell.work(t(10), &mut RecordingGateway::default())?;
    let delta = cell.state_delta(&report, t(10));
    let whole: Vec<_> = delta
        .refusals
        .iter()
        .filter(|refusal| refusal.gate == "arbitrage_cycle")
        .collect();
    assert_eq!(whole.len(), 1, "the premise failed: {:?}", delta.refusals);
    let mut carried: Vec<(String, String, Decimal)> = whole[0]
        .legs
        .iter()
        .map(|leg| {
            (
                leg.object_id.as_str().to_string(),
                format!("{:?}", leg.side),
                leg.quantity,
            )
        })
        .collect();
    carried.sort();
    assert_eq!(
        carried, expected,
        "the refusal does not carry the legs the cycle would have sent"
    );
    let leg_refusal = delta
        .refusals
        .iter()
        .find(|refusal| refusal.gate == "feasibility_minimum_notional")
        .ok_or_else(|| Error::not_found("the leg's own refusal"))?;
    assert!(
        leg_refusal.legs.is_empty(),
        "the leg-level refusal carries legs: {leg_refusal:?}"
    );
    Ok(())
}

#[test]
fn the_cap_refuses_the_excess_and_counts_it() -> Result<()> {
    let books = || -> Result<Vec<VenueState>> {
        let mut books = ethereum_books()?;
        books.extend(solana_books()?);
        Ok(books)
    };
    // Premise: with room for both, both cycles go out — six legs.
    let (mut cell, _) = cell_with(books()?, desk(two_triangle_graph()?, 2)?, None)?;
    let roomy = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(
        roomy.orders.len(),
        6,
        "the premise failed: the two dislocations did not both execute: {roomy:?}"
    );
    assert!(refusals_under(&roomy, "arbitrage_cap").is_empty());

    let (mut cell, metrics) = cell_with(books()?, desk(two_triangle_graph()?, 1)?, None)?;
    let report = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(
        report.orders.len(),
        3,
        "the cap did not hold at one cycle: {report:?}"
    );
    let capped = refusals_under(&report, "arbitrage_cap");
    assert_eq!(
        capped.len(),
        1,
        "the excess was dropped rather than refused: {report:?}"
    );
    assert!(capped[0].contains("cap is 1"), "{}", capped[0]);
    // Both were priced and journaled; only one was committed.
    let recorded = kinds(&cell);
    assert_eq!(
        recorded.iter().filter(|k| **k == "edge_priced").count(),
        2,
        "{recorded:?}"
    );
    assert_eq!(
        recorded.iter().filter(|k| **k == "cycle_committed").count(),
        1,
        "{recorded:?}"
    );
    assert_eq!(
        metrics.snapshot().counter(
            names::EDGE_REFUSALS,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("gate", "arbitrage_cap")
            ])
        ),
        1,
        "the cap refusal did not reach the series"
    );
    Ok(())
}

/// R12-MESH-5068: a cycle refused at the cap is declined as surely as one
/// refused whole, and the centre can price what declining it cost only if the
/// refusal says what it was. Until this carried legs, the cap's refusal reached
/// the centre as a gate and a reason and nothing to price. The legs it carries
/// are the cycle the cap kept out: the three orders the roomy pass sent that
/// the capped pass did not. Mutation: drop the `refused_legs` push in the
/// `arbitrage_cap` arm, and the refusal carries none.
#[test]
fn a_cycle_refused_at_the_cap_carries_its_legs_to_the_centre() -> Result<()> {
    let books = || -> Result<Vec<VenueState>> {
        let mut books = ethereum_books()?;
        books.extend(solana_books()?);
        Ok(books)
    };
    let leg_of =
        |object: &str, side: String, quantity: Decimal| (object.to_string(), side, quantity);
    let (mut cell, _) = cell_with(books()?, desk(two_triangle_graph()?, 2)?, None)?;
    let roomy = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(roomy.orders.len(), 6, "the premise failed: {roomy:?}");

    let (mut cell, _) = cell_with(books()?, desk(two_triangle_graph()?, 1)?, None)?;
    let capped = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(capped.orders.len(), 3, "the premise failed: {capped:?}");
    let sent: Vec<_> = capped
        .orders
        .iter()
        .map(|order| {
            leg_of(
                order.object_id.as_str(),
                format!("{:?}", order.side),
                order.quantity,
            )
        })
        .collect();
    let mut kept_out: Vec<_> = roomy
        .orders
        .iter()
        .map(|order| {
            leg_of(
                order.object_id.as_str(),
                format!("{:?}", order.side),
                order.quantity,
            )
        })
        .filter(|leg| !sent.contains(leg))
        .collect();
    kept_out.sort();
    assert_eq!(
        kept_out.len(),
        3,
        "premise: one triangle was kept out: {kept_out:?}"
    );

    let delta = cell.state_delta(&capped, t(10));
    let at_cap: Vec<_> = delta
        .refusals
        .iter()
        .filter(|refusal| refusal.gate == "arbitrage_cap")
        .collect();
    assert_eq!(at_cap.len(), 1, "the premise failed: {:?}", delta.refusals);
    let mut carried: Vec<_> = at_cap[0]
        .legs
        .iter()
        .map(|leg| {
            leg_of(
                leg.object_id.as_str(),
                format!("{:?}", leg.side),
                leg.quantity,
            )
        })
        .collect();
    carried.sort();
    assert_eq!(
        carried, kept_out,
        "the cap's refusal does not carry the cycle it kept out"
    );
    Ok(())
}

#[test]
fn the_orders_series_moves_by_the_venue_the_legs_went_to() -> Result<()> {
    // The series a scraper reads. Asserted from a snapshot of the registry
    // the composition root would hand over, not from the report.
    let (mut cell, metrics) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let before = metrics.snapshot().counter(
        names::EDGE_ORDERS_PLACED,
        &labels([("cell", CELL), ("region", REGION), ("venue", VENUE)]),
    );
    assert_eq!(
        before, 0,
        "the premise failed: orders were counted before any pass"
    );
    let report = cell.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(report.orders.len(), 3, "the premise failed: {report:?}");
    let after = metrics.snapshot().counter(
        names::EDGE_ORDERS_PLACED,
        &labels([("cell", CELL), ("region", REGION), ("venue", VENUE)]),
    );
    assert_eq!(
        after, 3,
        "three legs went out and the series did not move by three"
    );
    Ok(())
}

#[test]
fn a_cycle_that_breaks_between_legs_halts_the_cell_and_records_the_break() -> Result<()> {
    // The cell cannot cancel, so it cannot unwind. What it can do is refuse
    // to keep trading while it holds a position it did not decide to take.
    let (mut cell, metrics) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway {
        refuse_at: Some(2),
        ..RecordingGateway::default()
    };
    let outcome = cell.work(t(10), &mut gateway);
    assert!(
        outcome.is_err(),
        "the premise failed: the refusing venue did not fail the pass"
    );
    assert_eq!(
        gateway.placed.len(),
        1,
        "the premise failed: the first leg did not go out before the second was refused"
    );
    assert!(
        cell.is_halted(),
        "the cell kept trading with a cycle half on"
    );
    let recorded = kinds(&cell);
    assert!(recorded.contains(&"halt_changed"), "{recorded:?}");
    assert!(
        !recorded.contains(&"cycle_committed"),
        "a broken cycle was recorded as committed: {recorded:?}"
    );
    let broken = cell
        .journal()
        .entries()
        .iter()
        .find_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::Refused { gate, reason }
                if gate == "arbitrage_cycle_broken" =>
            {
                Some(reason.clone())
            }
            _ => None,
        })
        .expect("the break was not journaled");
    assert!(
        broken.contains("after 1 of 3 legs"),
        "the break does not say how far the cycle got: {broken}"
    );
    assert_eq!(
        metrics.snapshot().gauge(
            names::EDGE_HALTED,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("source", "kill_switch")
            ])
        ),
        Some(1.0),
        "the halt did not reach the gauge"
    );

    // Halted is halted: the next pass sends nothing, whatever the books say.
    let mut quiet = RecordingGateway::default();
    let next = cell.work(t(11), &mut quiet)?;
    assert!(next.halted);
    assert!(quiet.placed.is_empty());
    Ok(())
}

/// ADR 0209, R12-MESH-7143. A cycle that breaks after its first leg fails
/// the pass, and the pass's `Err` carried no report, so the leg the venue
/// had accepted never reached the centre: it was later met as a fill on an
/// order the centre never saw sent. The cell now keeps that report, marked
/// with the break's gate and the pass number, and hands it over once; the
/// delta built from it carries the sent order and the break.
///
/// Mutation: drop the `failed_report` store in `Cell::work`'s error arm, and
/// nothing is taken; or leave the mark unset, and the gate assertion fails.
#[test]
fn a_pass_that_breaks_after_sending_a_leg_keeps_its_report_marked_and_hands_it_over_once()
-> Result<()> {
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    // Premise: a pass that finishes leaves nothing to take.
    let (mut clean, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let finished = clean.work(t(10), &mut RecordingGateway::default())?;
    assert_eq!(finished.orders.len(), 3, "the premise failed: {finished:?}");
    assert!(clean.take_failed_report().is_none());

    let mut gateway = RecordingGateway {
        refuse_at: Some(2),
        ..RecordingGateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "premise: the cycle broke"
    );
    assert_eq!(
        gateway.placed.len(),
        1,
        "premise: one leg reached the venue"
    );

    let report = cell
        .take_failed_report()
        .ok_or_else(|| Error::not_found("the failed pass's report was not kept"))?;
    assert_eq!(
        report.orders.len(),
        1,
        "the sent leg is not on the report: {report:?}"
    );
    let mark = report
        .failed_pass
        .clone()
        .ok_or_else(|| Error::not_found("the kept report is unmarked"))?;
    assert_eq!(mark.gate, "arbitrage_cycle_broken");
    assert_eq!(mark.pass, 1, "the mark names the wrong pass");
    assert!(
        cell.take_failed_report().is_none(),
        "the failed report was handed over twice"
    );

    let delta = cell.state_delta(&report, t(10));
    assert!(
        delta
            .refusals
            .iter()
            .any(|refusal| refusal.gate == "arbitrage_cycle_broken"),
        "the delta does not carry the break: {:?}",
        delta.refusals
    );
    Ok(())
}

#[test]
fn an_arbitrage_cycle_break_saga_is_replayable_from_the_journal() -> Result<()> {
    // The saga coordinator documents multi-leg compensation: the cell detects
    // a cycle that breaks between legs and compensates by halting. This test
    // verifies the saga is properly journaled so it can be replayed.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway {
        refuse_at: Some(2),
        ..RecordingGateway::default()
    };
    let outcome = cell.work(t(10), &mut gateway);
    assert!(outcome.is_err(), "premise failed: cycle did not break");

    // Verify the saga is documented in the journal.
    let journal_entries = cell.journal().entries();
    let refusal_entries: Vec<_> = journal_entries
        .iter()
        .filter(|entry| {
            matches!(
                &entry.decision,
                qip_edge::journal::Decision::Refused {
                    gate,
                    reason
                } if gate == "arbitrage_cycle_broken" && reason.contains("after 1 of 3 legs")
            )
        })
        .collect();
    assert_eq!(
        refusal_entries.len(),
        1,
        "saga should be recorded as exactly one arbitrage_cycle_broken refusal"
    );

    // Verify the halt is recorded: compensation is the kill switch.
    let halt_entries: Vec<_> = journal_entries
        .iter()
        .filter(|entry| {
            matches!(
                &entry.decision,
                qip_edge::journal::Decision::HaltChanged { halted: true, .. }
            )
        })
        .collect();
    assert!(
        !halt_entries.is_empty(),
        "saga compensation should include a HaltChanged entry"
    );

    // Replay verification: verify that from the journal's perspective, the
    // saga is complete (detect + halt). The cell reads the journal and
    // understands it was halted due to a cycle break.
    let decision_sequence: Vec<_> = journal_entries
        .iter()
        .map(|entry| match &entry.decision {
            qip_edge::journal::Decision::Refused { gate, .. }
                if gate == "arbitrage_cycle_broken" =>
            {
                "break_detected"
            }
            qip_edge::journal::Decision::HaltChanged { halted: true, .. } => "halt_engaged",
            _ => "other",
        })
        .collect();

    // The compensation path is: detect break -> engage halt.
    // This sequence must appear in that order.
    let has_break = decision_sequence.contains(&"break_detected");
    let has_halt = decision_sequence.contains(&"halt_engaged");
    let break_before_halt = decision_sequence
        .iter()
        .position(|&d| d == "break_detected")
        .map(|break_pos| decision_sequence[break_pos..].contains(&"halt_engaged"))
        .unwrap_or(false);

    assert!(has_break, "saga must record the break detection");
    assert!(has_halt, "saga compensation must include halt engagement");
    assert!(break_before_halt, "halt must follow break detection");

    Ok(())
}

#[test]
fn a_desk_whose_graph_reaches_a_venue_the_cell_cannot_is_refused_at_installation() -> Result<()> {
    let mut graph = ArbitrageGraph::new();
    let elsewhere = VenueId::new("XNYS");
    graph.register_venue(
        elsewhere.clone(),
        VenueFacts::new(VenueClass::Exchange, VenueStatus::Open),
    );
    graph.add_trade(
        Node::new(object("USD"), elsewhere.clone()),
        Node::new(object("ACME"), elsewhere.clone()),
        Decimal::ONE,
        Decimal::ZERO,
        object("ACME"),
        BookSide::Ask,
        t(0),
        0,
    )?;
    graph.add_trade(
        Node::new(object("ACME"), elsewhere.clone()),
        Node::new(object("USD"), elsewhere),
        Decimal::ONE,
        Decimal::ZERO,
        object("ACME"),
        BookSide::Bid,
        t(0),
        0,
    )?;
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let refusal = Cell::new(config, features)?
        .with_arbitrage(desk(graph, 1)?)
        .expect_err("a graph through XNYS was installed in a cell that trades only CX");
    assert!(refusal.message().contains("XNYS"), "{}", refusal.message());

    // And the desk itself refuses a cap that admits nothing.
    assert!(
        desk(ethereum_graph()?, 0).is_err(),
        "a cap of zero built a desk that refuses everything it finds"
    );
    Ok(())
}

/// A cap is the bound on how much one pass journals and sends; a cap past
/// `MAX_CYCLES_PER_PASS` is refused at construction rather than honoured as a
/// limit no pass could reach. The ceiling itself is admitted, so the refusal
/// is the ceiling and not an off-by-one below it.
#[test]
fn a_desk_whose_cycle_cap_is_above_the_ceiling_is_refused_and_the_ceiling_is_admitted() -> Result<()>
{
    let refusal = desk(ethereum_graph()?, MAX_CYCLES_PER_PASS + 1)
        .err()
        .map(|error| error.message().to_owned());
    assert!(
        refusal
            .as_deref()
            .is_some_and(|message| message.contains("above the ceiling")),
        "a cap past the ceiling built a desk: {refusal:?}"
    );
    assert!(
        desk(ethereum_graph()?, MAX_CYCLES_PER_PASS).is_ok(),
        "the ceiling itself was refused"
    );
    Ok(())
}

#[test]
fn a_running_cell_takes_a_desk_once_and_refuses_a_second() -> Result<()> {
    // `install_arbitrage` is what a composition root calls on a cell that is
    // already running, once the whitelist and the grant have both arrived.
    // A second desk would discard the utilisation the first has committed
    // and hand the strategy its gross limit again, so it is refused by the
    // cell itself and not only by whoever calls it.
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    assert!(
        cell.arbitrage().is_none(),
        "the premise is a cell with no desk"
    );

    cell.install_arbitrage(desk(ethereum_graph()?, 1)?)?;
    assert!(cell.arbitrage().is_some(), "the desk was not installed");

    let refusal = cell
        .install_arbitrage(desk(two_triangle_graph()?, 1)?)
        .expect_err("a second desk replaced the first and reset its committed capital");
    assert!(
        refusal.message().contains("already holds"),
        "the refusal does not say why: {}",
        refusal.message()
    );
    assert_eq!(
        cell.arbitrage().map(|desk| desk.graph().edge_count()),
        Some(3),
        "the refused desk replaced the installed one"
    );
    Ok(())
}

#[test]
fn a_cycle_the_region_allocation_cannot_hold_is_refused_whole() -> Result<()> {
    // A cycle is admitted and refused whole. The region bound holds once for
    // the sum of the legs, after every leg has been admitted, because holding
    // leg by leg would leave a partial hold behind when a later leg is
    // vetoed — and a cycle short one leg is a position, not a smaller cycle.
    //
    // Premise: the same fixture with no region allocation places all three
    // legs, so what stops them below is the bound and not the scanner.
    let (mut unbounded, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway::default();
    let baseline = unbounded.work(t(10), &mut gateway)?;
    assert_eq!(
        baseline.orders.len(),
        3,
        "the premise failed: the cycle's legs did not go out without a region bound: {baseline:?}"
    );

    let (cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    // A unit of the start instrument against a cycle sized in thousands.
    let mut cell = cell.with_region_allocation(d("1"))?;
    let mut gateway = RecordingGateway::default();
    let report = cell.work(t(10), &mut gateway)?;

    assert!(
        report.orders.is_empty(),
        "a cycle the region cannot hold still sent legs: {:?}",
        report.orders
    );
    assert!(gateway.placed.is_empty(), "a leg reached the venue");
    assert_eq!(
        refusals_under(&report, "region_reservation").len(),
        1,
        "the region gate did not refuse the cycle exactly once: {:?}",
        report.refusals
    );
    let whole = refusals_under(&report, "arbitrage_cycle");
    assert!(
        whole
            .iter()
            .any(|reason| reason.contains("the region allocation cannot hold")),
        "the cycle was not refused whole for want of a region hold: {whole:?}"
    );
    // Nothing was held: the refusal path returns what it could not take.
    assert_eq!(
        cell.region_allocation_free(),
        Some(d("1")),
        "a refused cycle kept part of the region's capital"
    );
    Ok(())
}

#[test]
fn a_cycle_whose_legs_all_go_out_spends_the_region_allocation_and_does_not_get_it_back()
-> Result<()> {
    // The other half of the cycle's hold: admitted, sent, and *committed*, so
    // the capital does not return to the region at the next pass's sweep. A
    // hold released instead of committed would let the same budget fund a
    // second cycle a pass later, which is the double-spend the bound exists
    // to stop.
    let opening = d("100000000");
    let (cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut cell = cell.with_region_allocation(opening)?;
    let mut gateway = RecordingGateway::default();
    let report = cell.work(t(10), &mut gateway)?;

    // Premise: the cycle went out whole. A cycle the region refused would
    // also leave the balance where the assertion below wants it.
    assert_eq!(
        report.orders.len(),
        3,
        "the premise failed: the cycle's legs did not go out: {:?}",
        report.refusals
    );
    let after = cell
        .region_allocation_free()
        .expect("the cell was given an allocation");
    assert!(
        after < opening,
        "a cycle that reached the venue spent none of the region's capital"
    );

    // The next pass sweeps abandoned holds. A committed one is gone, not
    // merely out of scope, so the balance may fall further and never rises.
    cell.work(t(20), &mut gateway)?;
    assert!(
        cell.region_allocation_free().expect("still allocated") <= after,
        "the sweep returned capital a sent cycle had already spent"
    );
    Ok(())
}

#[test]
fn a_desk_installed_before_a_withdrawal_stops_trading_the_withdrawn_venue_on_its_next_pass()
-> Result<()> {
    // The limit ADR 0062 stated in words and this closes in code, and it was
    // real rather than hypothetical: a venue withdrawn at the centre was
    // omitted from the next `CycleWhitelist`, which only ever reached a desk
    // installed *after* the withdrawal. `install_arbitrage` refuses a second
    // desk, nothing sets `self.desk` back to `None`, and `refresh` re-quotes
    // the edges it already holds over a fixed `edge_count()` without adding
    // or removing any — so a cell that had already installed its desk kept
    // routing through the withdrawn venue until the node process restarted.
    //
    // Premise, asserted first and in three parts, because each is a way this
    // test could pass while proving nothing: the same fixture really does
    // send three legs before the withdrawal; the desk really is installed and
    // really cannot be replaced; and the graph really does still hold its
    // edges afterwards, so what stops the legs below is the pass-time gate
    // and not a desk that was quietly torn down.
    let (mut cell, metrics) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = RecordingGateway::default();
    let before = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        before.orders.len(),
        3,
        "the premise failed: the cycle's legs did not go out before the withdrawal: {before:?}"
    );
    assert_eq!(gateway.placed.len(), 3, "the legs did not reach the venue");

    let refusal = cell
        .install_arbitrage(desk(ethereum_graph()?, 4)?)
        .expect_err("the premise failed: a second desk was installable, so the limit is not this");
    assert!(
        refusal.message().contains("already holds"),
        "the refusal does not say why: {}",
        refusal.message()
    );
    let edges = cell
        .arbitrage()
        .map(|desk| desk.graph().edge_count())
        .expect("the premise failed: no desk is installed");
    assert_eq!(
        edges, 3,
        "the premise failed: the graph is not the triangle"
    );

    // The centre withdraws the venue. Nothing tears the desk down.
    cell.apply_policy(policy_withdrawing(2, t(11), &[VENUE])?, t(11))?;
    let mut after_gateway = RecordingGateway::default();
    let after = cell.work(t(12), &mut after_gateway)?;

    assert!(
        after.orders.is_empty(),
        "a desk installed before the withdrawal still sent legs to the withdrawn venue: {:?}",
        after.orders
    );
    assert!(
        after_gateway.placed.is_empty(),
        "a leg reached a withdrawn venue: {:?}",
        after_gateway.placed
    );
    assert_eq!(
        cell.arbitrage().map(|desk| desk.graph().edge_count()),
        Some(edges),
        "the desk lost its graph, so this proves a teardown rather than a pass-time refusal"
    );

    let withdrawn = refusals_under(&after, "feasibility_withdrawn_venue");
    assert_eq!(
        withdrawn.len(),
        1,
        "the withdrawn-venue gate did not refuse the cycle's first leg exactly once: {:?}",
        after.refusals
    );
    assert!(
        withdrawn[0].contains(VENUE) && withdrawn[0].contains("countersign"),
        "the refusal names neither the venue nor the way back: {}",
        withdrawn[0]
    );
    assert_eq!(
        refusals_under(&after, "arbitrage_cycle").len(),
        1,
        "the cycle was not vetoed whole: {:?}",
        after.refusals
    );
    assert_eq!(
        metrics.snapshot().counter(
            names::EDGE_REFUSALS,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("gate", "feasibility_withdrawn_venue")
            ])
        ),
        1,
        "the refusal did not reach the series under its own gate literal"
    );
    Ok(())
}

#[test]
fn a_policy_payload_cannot_make_a_venue_this_cell_is_not_configured_for_reachable() -> Result<()> {
    // The other direction, and the one that would be a capital-boundary
    // defect rather than an availability one. Slot 11 travels over a mesh
    // that authenticates nobody, so the only safe shape for it is one that
    // can subtract and cannot add — and the structural guard that makes
    // adding impossible is `Cell::install_arbitrage` checking every edge
    // against the cell's *own* configured venue list, not against anything
    // the payload says. This asserts that guard still holds with a payload
    // applied: a graph through XNYS is refused by a cell configured for CX
    // whether or not a payload has ever mentioned XNYS.
    let mut graph = ArbitrageGraph::new();
    let elsewhere = VenueId::new("XNYS");
    graph.register_venue(
        elsewhere.clone(),
        VenueFacts::new(VenueClass::Exchange, VenueStatus::Open),
    );
    graph.add_trade(
        Node::new(object("USD"), elsewhere.clone()),
        Node::new(object("ACME"), elsewhere.clone()),
        Decimal::ONE,
        Decimal::ZERO,
        object("ACME"),
        BookSide::Ask,
        t(0),
        0,
    )?;
    graph.add_trade(
        Node::new(object("ACME"), elsewhere.clone()),
        Node::new(object("USD"), elsewhere),
        Decimal::ONE,
        Decimal::ZERO,
        object("ACME"),
        BookSide::Bid,
        t(0),
        0,
    )?;

    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    // A payload naming XNYS in the only venue-bearing field slot 11 has. The
    // premise: it really was applied, so a refusal below cannot be a payload
    // the cell ignored.
    cell.apply_policy(policy_withdrawing(1, t(5), &["XNYS"])?, t(5))?;
    assert!(
        cell.policy_sequence() == Some(1),
        "the premise failed: the payload was not applied"
    );

    let refusal = cell
        .install_arbitrage(desk(graph, 1)?)
        .expect_err("a payload made a venue the cell is not configured for installable");
    assert!(
        refusal.message().contains("XNYS") && refusal.message().contains("may not trade"),
        "the refusal is not the cell's own venue check: {}",
        refusal.message()
    );
    assert!(
        cell.arbitrage().is_none(),
        "a desk through an unconfigured venue was installed anyway"
    );
    Ok(())
}

// --- §30.1's edge update: affected edges only --------------------------------

/// A decoder that turns one tab-separated line into one `LevelSet`, so a test
/// can move a tracked book by the path a packet takes — decoded, sequenced,
/// applied — rather than by replacing the state, which is the one path the
/// affected-edge filter is told to distrust.
#[derive(Debug)]
struct PreparedDecoder {
    venue: VenueId,
    sequence: u64,
    consumed: usize,
    diagnostics: qip_protocols::decoder::Diagnostics,
}

impl qip_protocols::decoder::Decoder for PreparedDecoder {
    fn decode(&mut self, bytes: &[u8], captured_at: Timestamp) -> Result<Vec<MarketMessage>> {
        let text = std::str::from_utf8(bytes).map_err(|e| Error::invalid(e.to_string()))?;
        let fields: Vec<&str> = text.trim().split('\t').collect();
        let [market, side, price, size] = fields[..] else {
            return Err(Error::invalid("a prepared line has four fields"));
        };
        let side = match side {
            "B" => BookSide::Bid,
            "A" => BookSide::Ask,
            other => return Err(Error::invalid(format!("side {other} is neither B nor A"))),
        };
        let message = MarketMessage::new(
            object(market),
            Origin::new(self.venue.clone(), "feed-b", 0, self.sequence),
            MessageBody::LevelSet {
                side,
                price: d(price),
                quantity: d(size),
                order_count: None,
            },
            captured_at,
            captured_at,
        );
        self.sequence += 1;
        self.consumed = bytes.len();
        Ok(vec![message])
    }

    fn protocol(&self) -> &str {
        "prepared"
    }

    fn consumed(&self) -> usize {
        self.consumed
    }

    fn diagnostics(&self) -> &qip_protocols::decoder::Diagnostics {
        &self.diagnostics
    }
}

#[test]
fn a_pass_re_quotes_only_the_edges_whose_book_moved_and_charts_both_counts() -> Result<()> {
    // The failure this closes: `refresh` walked every trade edge on every
    // pass whether its book had moved or not, so §30.1's "recompute weight
    // for affected edges only" was claimed by a row and done by nothing. The
    // affected set is now computed, and — the half that makes it checkable —
    // returned, charted and reported rather than dropped.
    use qip_arbitrage::graph::EdgeKind;
    use qip_edge::arbitrage::EdgeRefresh;
    use qip_edge::telemetry::EDGE_ARBITRAGE_EDGE_REFRESHES;
    use qip_protocols::FeedKey;

    let (mut cell, metrics) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    cell.protocols_mut().register(
        venue(),
        "feed-b",
        Box::new(PreparedDecoder {
            venue: venue(),
            sequence: 0,
            consumed: 0,
            diagnostics: qip_protocols::decoder::Diagnostics::default(),
        }),
    )?;
    let mut gateway = RecordingGateway::default();

    // Premise: the desk's graph holds three trade edges — one over each of
    // the three books, the ETHUSDT one consuming asks — so the counts below
    // are about the filter and not about the graph's shape.
    let trade_edges = cell
        .arbitrage()
        .expect("the desk was installed")
        .graph()
        .edges()
        .iter()
        .filter(|edge| matches!(edge.kind, EdgeKind::Trade { .. }))
        .count();
    assert_eq!(
        trade_edges, 3,
        "the premise failed: the graph is not three trade edges"
    );

    // The first pass has read no book, so the template's placeholder rate
    // on every edge is replaced.
    let first = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        first.edge_refresh,
        Some(EdgeRefresh {
            repriced: 3,
            unchanged: 0
        }),
        "the first pass did not re-quote every edge: {:?}",
        first.edge_refresh
    );
    // No book has moved since, so nothing is re-quoted — and the pass says
    // so with a count, rather than reading like a pass that ran no desk.
    let second = cell.work(t(11), &mut gateway)?;
    assert_eq!(
        second.edge_refresh,
        Some(EdgeRefresh {
            repriced: 0,
            unchanged: 3
        }),
        "a pass over unchanged books re-quoted something: {:?}",
        second.edge_refresh
    );

    // Move exactly one book, by the production path: a better ask on
    // ETHUSDT arrives as a decoded, sequenced message.
    let decoded = cell.on_bytes(
        &FeedKey::new(venue(), "feed-b"),
        b"ETHUSDT\tA\t3000.05\t150",
        t(12),
    )?;
    assert_eq!(decoded, 1, "the premise failed: the line did not decode");
    let best_ask = cell
        .liquidity()
        .get(&venue(), &object("ETHUSDT"))
        .and_then(|state| state.best_ask())
        .map(|level| level.price);
    assert_eq!(
        best_ask,
        Some(d("3000.05")),
        "the premise failed: the ETHUSDT book did not move"
    );

    // Only the edge over that book is re-quoted; the two over the books
    // that did not move keep their rate.
    let third = cell.work(t(12), &mut gateway)?;
    assert_eq!(
        third.edge_refresh,
        Some(EdgeRefresh {
            repriced: 1,
            unchanged: 2
        }),
        "the affected set was not the one edge over the moved book: {:?}",
        third.edge_refresh
    );
    // And the re-quoted edge holds the new touch, not the old one — the
    // filter must skip only what did not move, never what did.
    let ask_rate = cell
        .arbitrage()
        .expect("the desk was installed")
        .graph()
        .edges()
        .iter()
        .find_map(|edge| match &edge.kind {
            EdgeKind::Trade {
                market,
                side: BookSide::Ask,
            } if market.as_str() == "ETHUSDT" => Some(edge.indicative_rate),
            _ => None,
        });
    assert_eq!(
        ask_rate,
        Decimal::ONE.checked_div(d("3000.05")),
        "the ETHUSDT ask edge does not hold the new touch"
    );

    // The series: both arms, summed over the three passes, so a scraper can
    // tell a desk whose books never move from a desk with no trade edge.
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(
            EDGE_ARBITRAGE_EDGE_REFRESHES,
            &labels([("cell", CELL), ("region", REGION), ("outcome", "repriced")]),
        ),
        4,
        "the repriced arm did not sum to 3 + 0 + 1"
    );
    assert_eq!(
        snapshot.counter(
            EDGE_ARBITRAGE_EDGE_REFRESHES,
            &labels([("cell", CELL), ("region", REGION), ("outcome", "unchanged")]),
        ),
        5,
        "the unchanged arm did not sum to 0 + 3 + 2"
    );
    Ok(())
}

/// A venue that fills every order it accepts in full at once, and refuses
/// the placement attempt with this ordinal (1-based) — counted by attempt,
/// so the orders sent after the refusal are accepted.
#[derive(Debug, Default)]
struct FillingGateway {
    attempts: usize,
    refuse_attempt: usize,
    placed: Vec<(String, ObjectId, BookSide, Decimal)>,
    pending: Vec<ExecutionReport>,
}

impl Placer for FillingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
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
            .push((order_id.to_string(), object_id.clone(), side, quantity));
        self.pending.push(ExecutionReport {
            order_id: order_id.to_string(),
            venue: venue.clone(),
            quantity,
            price,
            at,
        });
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.pending)
    }
}

#[test]
fn a_three_leg_cycle_whose_third_leg_is_refused_sends_one_offsetting_order_per_filled_leg_then_halts()
-> Result<()> {
    // The failure this prevents: a cycle that broke after two legs filled
    // halted the cell and left both fills standing — a position in two
    // instruments nobody decided to hold, at prices chosen for an arbitrage
    // that no longer existed, watched by a cell that had stopped trading.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = FillingGateway {
        refuse_attempt: 3,
        ..FillingGateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "the premise failed: the refused leg did not fail the pass"
    );

    // Premise: the first two legs went out and filled, on two different
    // books, and the third was refused.
    let legs: Vec<_> = gateway.placed.iter().take(2).cloned().collect();
    assert_eq!(legs.len(), 2, "the premise failed: {:?}", gateway.placed);
    assert_ne!(legs[0].1, legs[1].1, "the premise failed: one book twice");

    // Then exactly one offset per filled leg: the same book, the other
    // side, the size that filled, each journaled as a hedge.
    let offsets: Vec<_> = gateway.placed.iter().skip(2).cloned().collect();
    assert_eq!(
        offsets.len(),
        2,
        "the filled legs were not each offset: {:?}",
        gateway.placed
    );
    for (_, object_id, side, quantity) in &legs {
        let opposite = match side {
            BookSide::Ask => BookSide::Bid,
            BookSide::Bid => BookSide::Ask,
        };
        assert!(
            offsets
                .iter()
                .any(|(_, o, s, q)| o == object_id && *s == opposite && q == quantity),
            "no offset of {quantity} {object_id:?} on the {opposite:?} side: {offsets:?}"
        );
    }
    let hedged: Vec<String> = cell
        .journal()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::Hedged { order_id, .. } => Some(order_id.clone()),
            _ => None,
        })
        .collect();
    let mut sent: Vec<String> = offsets.iter().map(|(id, ..)| id.clone()).collect();
    let mut journaled = hedged.clone();
    sent.sort();
    journaled.sort();
    assert_eq!(journaled, sent, "the offsets were not journaled as hedges");

    // The halt is unchanged: the operator still looks.
    assert!(
        cell.is_halted(),
        "the cell kept trading after a broken cycle"
    );
    Ok(())
}

/// A sent leg's recorded grounds beside the grants it was charged to.
type LegRecord<'a> = (&'a Vec<String>, &'a Vec<(String, String)>);

#[test]
fn every_leg_cites_its_desks_mandate_and_its_books_and_every_offset_cites_the_break() -> Result<()>
{
    // ADR 0200 (R12-GOV-6127). A leg was grounded on `cycle:{id}`, the name
    // of the trade and not a reason for it, and an offset on
    // `cycle_broken:{id}`, which nothing checked. A leg now cites each book
    // of its cycle by the venue message the cell last applied to it, and an
    // offset the journaled refusal that broke the cycle; `Cell::send`
    // resolves both, and the records carry them. The books are the price
    // discrepancy, so they corroborate and cannot carry a leg alone: each
    // leg also cites the signed grant that mandates the desk, the same
    // signature its `grants` charge names.
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    let mut gateway = FillingGateway {
        refuse_attempt: 3,
        ..FillingGateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "the premise failed: no break"
    );
    let entries = cell.journal().entries();
    let legs: Vec<LegRecord<'_>> = entries
        .iter()
        .filter_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::OrderSent {
                grounds, grants, ..
            } => Some((grounds, grants)),
            _ => None,
        })
        .collect();
    let breaks: Vec<u64> = entries
        .iter()
        .filter_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::Refused { gate, .. }
                if gate == "arbitrage_cycle_broken" =>
            {
                Some(entry.sequence)
            }
            _ => None,
        })
        .collect();
    let offsets: Vec<&Vec<String>> = entries
        .iter()
        .filter_map(|entry| match &entry.decision {
            qip_edge::journal::Decision::Hedged { grounds, .. } => Some(grounds),
            _ => None,
        })
        .collect();
    assert_eq!(legs.len(), 2, "the premise failed: legs {legs:?}");
    assert_eq!(breaks.len(), 1, "the premise failed: breaks {breaks:?}");
    assert_eq!(offsets.len(), 2, "the premise failed: offsets {offsets:?}");
    for (grounds, grants) in &legs {
        let books: Vec<&String> = grounds.iter().filter(|g| g.starts_with("book:")).collect();
        assert_eq!(
            books.len(),
            3,
            "a leg does not cite its cycle's three books: {grounds:?}"
        );
        let mandates: Vec<&String> = grounds.iter().filter(|g| g.starts_with("grant:")).collect();
        assert_eq!(grants.len(), 1, "the premise failed: grants {grants:?}");
        assert_eq!(
            mandates,
            vec![&format!("grant:{}", grants[0].0)],
            "a leg does not cite the grant it was charged to: {grounds:?}"
        );
        // R12-GOV-6127, decision 33.401: the anchor is the signal the desk
        // journaled for the cycle it found, and nothing else on the leg is one.
        let signals: Vec<&String> = grounds
            .iter()
            .filter(|g| g.starts_with("journal:signal_raised:"))
            .collect();
        assert_eq!(
            signals.len(),
            1,
            "a leg does not cite the signal its cycle was found on: {grounds:?}"
        );
        let cited: u64 = signals[0]
            .trim_start_matches("journal:signal_raised:")
            .parse()
            .expect("a journal sequence");
        let raised = entries
            .iter()
            .find(|entry| entry.sequence == cited)
            .expect("the cited signal is in the journal");
        assert!(
            matches!(
                &raised.decision,
                qip_edge::journal::Decision::SignalRaised { kind, .. } if kind == "arbitrage_cycle"
            ),
            "the signal a leg cites is not the desk's cycle signal: {:?}",
            raised.decision
        );
        assert!(
            grounds.iter().all(|g| g == "expected_profit"
                || g.starts_with("book:")
                || g.starts_with("grant:")
                || g.starts_with("journal:signal_raised:")),
            "a leg cites something other than its signal, mandate and books: {grounds:?}"
        );
    }
    for grounds in &offsets {
        assert_eq!(
            **grounds,
            vec![format!("journal:cycle_broken:{}", breaks[0])],
            "an offset does not cite the break it answers"
        );
    }
    Ok(())
}

/// A feed that repeats ETHUSDT's best bid exactly as the book holds it, so the
/// book is unchanged, stamped `lead` ahead of the cell's capture instant.
#[derive(Debug)]
struct LeadingDecoder {
    lead: Duration,
    diagnostics: Diagnostics,
}

impl Decoder for LeadingDecoder {
    fn decode(&mut self, _bytes: &[u8], captured_at: Timestamp) -> Result<Vec<MarketMessage>> {
        Ok(vec![MarketMessage::new(
            object("ETHUSDT"),
            Origin::new(venue(), "feed-a", 0, 1),
            MessageBody::LevelSet {
                side: BookSide::Bid,
                price: d("3000"),
                quantity: d("200"),
                order_count: None,
            },
            captured_at.saturating_add(self.lead),
            captured_at,
        )])
    }
    fn protocol(&self) -> &str {
        "leading"
    }
    fn consumed(&self) -> usize {
        1
    }
    fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }
}

fn desk_cell_hearing(lead: Duration) -> Result<Cell> {
    let (mut cell, _) = cell_with(ethereum_books()?, desk(ethereum_graph()?, 4)?, None)?;
    cell.protocols_mut().register(
        venue(),
        "feed-a",
        Box::new(LeadingDecoder {
            lead,
            diagnostics: Diagnostics::default(),
        }),
    )?;
    cell.on_bytes(&FeedKey::new(venue(), "feed-a"), b"x", t(9))?;
    Ok(cell)
}

#[test]
fn the_desk_opens_no_cycle_while_a_venues_clock_cannot_be_placed_against_the_cells() -> Result<()> {
    // The failure this prevents: a cycle is a claim about the order two
    // venues' prices stood in at one instant, and with a venue's clock ahead
    // of the cell's that order is unknown. §6.2's clock row switches off the
    // strategies that depend on it.
    let mut level = desk_cell_hearing(Duration::ZERO)?;
    let mut gateway = RecordingGateway::default();
    let report = level.work(t(10), &mut gateway)?;
    // Premise: with the clock level the same books and the same desk send the
    // triangle, so the pause below is the clock's doing and not the books'.
    assert_eq!(report.orders.len(), 3, "the premise failed: {report:?}");

    let mut skewed = desk_cell_hearing(Duration::from_secs(2))?;
    let mut gateway = RecordingGateway::default();
    let report = skewed.work(t(10), &mut gateway)?;
    assert!(
        report.orders.is_empty() && gateway.placed.is_empty(),
        "a cycle went out on a clock the cell could not place: {report:?}"
    );
    let refusals = refusals_under(&report, GATE_CLOCK_SKEW);
    assert!(
        refusals
            .iter()
            .any(|reason| reason.contains("the arbitrage desk pauses while a venue's clock")),
        "the desk did not pause on the clock row: {:?}",
        report.refusals
    );
    Ok(())
}

/// A desk whose grant states exposure bounds and an authority block naming
/// `functions` over the one class `equity` (ADR 0155: both blocks at unit
/// leverage, the one measure).
fn authority_desk(functions: &[&str]) -> Result<ArbitrageDesk> {
    let unsigned = CapitalEnvelope::new(
        StrategyId::new(DESK),
        CELL,
        dec!("1000000"),
        dec!("100000"),
        dec!("50000"),
        vec![venue()],
        t(0),
        t(3600),
        "alice@example.com",
        "",
    )?
    .with_exposure(ExposureBounds::bounded(
        2_500,
        Decimal::ONE,
        dec!("1000000"),
    )?)?
    .bound(AuthorityBounds::new(
        Decimal::ONE,
        vec!["equity".to_string()],
        functions.iter().map(|f| (*f).to_string()).collect(),
    )?)?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    let envelope = VerifiedEnvelope::verify(unsigned.signed(signature), ENVELOPE_KEY, CELL, t(1))?;
    ArbitrageDesk::new(
        StrategyId::new(DESK),
        scanner(),
        ethereum_graph()?,
        sizes(),
        envelope,
        4,
        Duration::from_secs(30),
    )
}

/// One pass of an armed cell holding the ethereum books, with the class map
/// built for every instrument unless `classed` is false.
fn authority_pass(functions: &[&str], classed: bool) -> Result<(usize, WorkReport)> {
    let mut config = CellConfig::new(CELL, REGION)
        .with_venue(venue())
        .with_authority_bounds_required();
    if classed {
        for market in ["ETHUSDT", "ETHBTC", "BTCUSDT"] {
            config = config.with_product_class(object(market), "equity");
        }
    }
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_arbitrage(authority_desk(functions)?)?;
    cell.apply_policy(fresh_policy(t(5))?, t(5))?;
    for state in ethereum_books()? {
        cell.track(state);
    }
    let mut gateway = RecordingGateway::default();
    let report = cell.work(t(10), &mut gateway)?;
    Ok((gateway.placed.len(), report))
}

#[test]
fn a_cycle_leg_is_checked_against_the_desks_authority_bounds() -> Result<()> {
    // R12-GOV-6120, ADR 0155 section 6 step three: `admit_leg` met the
    // exposure bounds and not the authority block, so a desk granted order
    // taking only could still send a three-leg routing cycle. The grant that
    // names routing, over classes the cell can map, is the premise: it goes.
    let (sent, report) = authority_pass(&["routing"], true)?;
    assert_eq!(
        sent, 3,
        "the premise failed, the permitted cycle did not go: {:?}",
        report.refusals
    );

    let (sent, report) = authority_pass(&["order_taking"], true)?;
    assert_eq!(
        sent, 0,
        "a cycle went out under a grant that does not name routing"
    );
    assert!(
        !refusals_under(&report, GATE_ENVELOPE_UNBOUNDED).is_empty(),
        "the refusal was not journaled under the bounds gate: {:?}",
        report.refusals
    );

    // An armed cell with no class for the legs' instruments refuses them by
    // name rather than read the first class on the list.
    let (sent, report) = authority_pass(&["routing"], false)?;
    assert_eq!(
        sent, 0,
        "a cycle went out on an instrument with no product class"
    );
    assert!(
        !refusals_under(&report, GATE_ENVELOPE_PRODUCT).is_empty(),
        "{:?}",
        report.refusals
    );
    Ok(())
}
