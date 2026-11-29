//! The feasibility gate as the cell applies it: ahead of netting, counted by
//! rule, fed from the venue model and from the policy payload's item 11.
//!
//! The pure rules are held beside the gate in `feasibility.rs`. What is held
//! here is the seam: that an infeasible intent is refused *before* the netting
//! set is built, so it never rides a feasible strategy's order to the venue;
//! that the refusal reaches the metric series under its own gate literal; and
//! that a constraint the centre ships is the one the cell judges by.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{
    BeliefPriors, CausalDigest, EpisodicDigest, FeasibilityConstraints, PolicyPayload, Slot,
};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueClass, VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::cell::{Cell, CellConfig, InstrumentCosts, Placer, PricingPolicy, WorkReport};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::feasibility::{Granularity, VenueModel};
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_financial::TransactionCostModel;
use qip_observability::metrics::{Metrics, labels, names};
use qip_orderbook::venue::VenueState;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-tests";
const POLICY_KEY: &[u8] = b"a-cell-policy-key-for-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn object() -> ObjectId {
    ObjectId::from_string("obj-ACME")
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

/// 99 bid for 500, 101 offered for 400: a mid of 100 and a known touch size
/// on each side, which is what the depth rule is judged against.
fn book() -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "500"), (BookSide::Ask, "101", "400")]
            .iter()
            .enumerate()
    {
        state.apply(&level(index as u64, *side, price, size, t(index as i64)))?;
    }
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
struct PaperGateway;

impl Placer for PaperGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        Ok(())
    }
}

/// Lot 1, tick 0.01, no minimum, no fee — a model whose only bite is the
/// grid, so a test that names the lot rule is refused by the lot rule.
fn lot_model() -> Result<VenueModel> {
    VenueModel::new(
        VenueClass::Exchange,
        Granularity::new(dec!("1"), dec!("0.01"), Decimal::ZERO)?,
        Decimal::ZERO,
        None,
    )
}

fn trading_cell(
    model: Option<VenueModel>,
    strategies: &[(&str, SignalKind, &str)],
) -> Result<(Cell, Arc<Metrics>)> {
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut config = CellConfig::new(CELL, REGION).with_venue(venue());
    if let Some(model) = model {
        config = config.with_feasibility(&venue(), model);
    }
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(&metrics));
    // With no policy the degradation table sizes at its conservative floor,
    // and a size of 10 would reach the gate as 3.75. Every size a test names
    // below is the size the gate judges, so the payload's capability slots
    // are produced and fresh.
    let fresh = fresh_payload(1, t(5)).signed(POLICY_KEY)?;
    cell.apply_policy(VerifiedPolicy::verify(fresh, POLICY_KEY, CELL, t(5))?, t(5))?;
    cell.track(book()?);
    for (id, kind, size) in strategies {
        let (compiled, program) = firing_strategy(id, *kind, size)?;
        cell.deploy_with_pricing(
            compiled,
            program,
            signed_envelope(id)?,
            PricingPolicy::Marketable,
        )?;
    }
    Ok((cell, metrics))
}

fn work(cell: &mut Cell) -> Result<WorkReport> {
    cell.work(t(10), &mut PaperGateway)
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
fn an_off_lot_intent_is_refused_before_netting_and_never_rides_a_feasible_strategys_order()
-> Result<()> {
    // The failure this prevents: the gate placed after `net`. Alpha wants 10
    // and beta wants 10.5; netted first they become one order for 20.5, the
    // venue rejects it for being off-lot, and alpha — whose intent was fine —
    // trades nothing. Judged first, beta is refused alone and alpha's order
    // goes out carrying alpha and nobody else.
    //
    // Premise first: with no model both strategies net into one order, so
    // the refusal below is the model's doing and not something else's.
    let (mut cell, _) = trading_cell(
        None,
        &[
            ("alpha", SignalKind::Enter, "10"),
            ("beta", SignalKind::Enter, "10.5"),
        ],
    )?;
    let unmodelled = work(&mut cell)?;
    assert_eq!(
        unmodelled.orders.len(),
        1,
        "the premise failed: without a model the two intents did not net: {unmodelled:?}"
    );
    assert_eq!(unmodelled.orders[0].quantity, dec!("20.5"));
    assert_eq!(unmodelled.orders[0].contributors.len(), 2);

    let (mut cell, metrics) = trading_cell(
        Some(lot_model()?),
        &[
            ("alpha", SignalKind::Enter, "10"),
            ("beta", SignalKind::Enter, "10.5"),
        ],
    )?;
    let report = work(&mut cell)?;

    let lot = refusals_under(&report, "feasibility_lot");
    assert_eq!(
        lot.len(),
        1,
        "beta was not refused by the lot rule: {report:?}"
    );
    assert!(
        lot[0].contains("10.5") && lot[0].contains("refused rather than rounded"),
        "the refusal does not name the size or the policy: {}",
        lot[0]
    );
    assert_eq!(
        report.orders.len(),
        1,
        "alpha's order did not go out: {report:?}"
    );
    let order = &report.orders[0];
    assert_eq!(order.quantity, dec!("10"), "the order carries beta's size");
    assert_eq!(
        order
            .contributors
            .iter()
            .map(|c| c.strategy.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha"],
        "beta entered the netting set despite being refused"
    );

    // The series moved under the rule's own literal, which is what makes the
    // distribution of feasibility refusals chartable at all.
    let snapshot = metrics.snapshot();
    assert_eq!(
        snapshot.counter(
            names::EDGE_REFUSALS,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("gate", "feasibility_lot")
            ])
        ),
        1,
        "the refusal did not reach qip_edge_refusals_total{{gate=feasibility_lot}}"
    );
    Ok(())
}

/// Keeps every order the venue adapter was handed, so a test can look at what
/// actually reached the venue rather than at what the cell reported.
#[derive(Debug, Default)]
struct RecordingGateway {
    received: Vec<(Decimal, Decimal)>,
}

impl Placer for RecordingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        quantity: Decimal,
        price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.received.push((quantity, price));
        Ok(())
    }
}

/// REFLEX-072's second half: no order reaches the venue adapter without the
/// local risk gate's approval. Judged at the adapter, over many generated
/// sizes, by the gate's own rules restated independently here (whole lots, no
/// more than the 400 resting at the touch), so a pipeline that skipped the
/// gate fails this by delivering an order the rules forbid.
#[test]
fn no_order_reaches_the_venue_adapter_that_the_feasibility_gate_would_have_refused() -> Result<()> {
    let sizes = [
        "1", "2.5", "10", "10.5", "399", "400", "401", "0.5", "37", "1000", "7.25", "250",
    ];
    // A fixed linear congruence rather than a random source: the stream is
    // generated, and a failure replays.
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize
    };

    let (mut admitted, mut refused) = (0, 0);
    for _ in 0..40 {
        let size = sizes[next() % sizes.len()];
        let (mut cell, _) = trading_cell(
            Some(lot_model()?),
            &[("generated", SignalKind::Enter, size)],
        )?;
        let mut gateway = RecordingGateway::default();
        let report = cell.work(t(10), &mut gateway)?;

        let on_lots = d(size).floor_to_step(dec!("1")) == d(size);
        let within_touch = d(size) <= dec!("400");
        if on_lots && within_touch {
            admitted += 1;
            assert_eq!(
                gateway.received.len(),
                1,
                "{size} is feasible and was not sent: {report:?}"
            );
        } else {
            refused += 1;
        }
        for (quantity, _) in &gateway.received {
            assert!(
                quantity.floor_to_step(dec!("1")) == *quantity && *quantity <= dec!("400"),
                "an order of {quantity} reached the venue adapter without clearing the gate \
                 (generated size {size})"
            );
        }
        assert_eq!(
            gateway.received.len(),
            report.orders.len(),
            "the adapter received a different set of orders from the one the cell reported"
        );
    }
    // Premise: the stream exercised both verdicts, or "nothing forbidden was
    // delivered" is true of a stream the gate never had to refuse anything in.
    assert!(admitted >= 5 && refused >= 5, "{admitted} / {refused}");
    Ok(())
}

#[test]
fn a_feasibility_refusal_on_the_pass_carries_its_venue_into_the_delta() -> Result<()> {
    // The failure this guards: the delta carried a refusal's gate and its
    // reason and not the venue it was about, so the centre could count that
    // the lot gate fired at some cell and never that every firing was at
    // one venue — blueprint §12.3's fourth row, "feasibility rejections
    // cluster on one venue", had no key on the edge half. The venue rides
    // only on the feasibility refusal; a posture refusal on the same pass
    // names none, which is asserted alongside so a join that attached the
    // venue to every entry cannot pass.
    let (mut cell, _) = trading_cell(
        Some(lot_model()?),
        &[
            ("alpha", SignalKind::Enter, "10"),
            ("beta", SignalKind::Enter, "10.5"),
        ],
    )?;
    let report = work(&mut cell)?;
    assert_eq!(
        refusals_under(&report, "feasibility_lot").len(),
        1,
        "the premise failed: beta was not refused by the lot rule: {report:?}"
    );

    let delta = cell.state_delta(&report, t(10));
    let carried: Vec<&qip_edge::mesh::DeltaRefusal> = delta
        .refusals
        .iter()
        .filter(|refusal| refusal.gate == "feasibility_lot")
        .collect();
    assert_eq!(carried.len(), 1, "the lot refusal did not reach the delta");
    assert_eq!(
        carried[0].venue.as_deref(),
        Some(venue().as_str()),
        "the feasibility refusal does not name the venue it was about"
    );
    assert!(
        delta
            .refusals
            .iter()
            .filter(|refusal| refusal.gate != "feasibility_lot")
            .all(|refusal| refusal.venue.is_none()),
        "a refusal that is not about a venue was given one: {:?}",
        delta.refusals
    );
    Ok(())
}

#[test]
fn an_intent_larger_than_the_touch_is_refused_without_any_model_at_all() -> Result<()> {
    // Depth is the rule that needs only the book, so it must bind on a venue
    // nobody modelled. 400 is offered; 401 is asked for.
    let (mut cell, _) = trading_cell(None, &[("alpha", SignalKind::Enter, "401")])?;
    let report = work(&mut cell)?;
    assert!(
        report.orders.is_empty(),
        "an order larger than the touch went out: {report:?}"
    );
    let depth = refusals_under(&report, "feasibility_depth");
    assert_eq!(depth.len(), 1, "the depth rule did not fire: {report:?}");
    assert!(
        depth[0].contains("401") && depth[0].contains("400"),
        "{}",
        depth[0]
    );

    // And the size that fits goes out, so the rule is a bound and not a wall.
    let (mut cell, _) = trading_cell(None, &[("alpha", SignalKind::Enter, "400")])?;
    let report = work(&mut cell)?;
    assert_eq!(
        report.orders.len(),
        1,
        "a size at the touch was refused: {report:?}"
    );
    Ok(())
}

#[test]
fn a_sell_is_judged_against_the_bid_side_and_a_buy_against_the_ask() -> Result<()> {
    // The touch size read for the wrong side would let a 450 sell through
    // on the strength of the 400 offered, and refuse a 450 buy on the 500
    // bid. 450 sells fit the 500 bid; 450 buys exceed the 400 offer.
    let (mut cell, _) = trading_cell(None, &[("alpha", SignalKind::Exit, "450")])?;
    let sold = work(&mut cell)?;
    assert_eq!(
        sold.orders.len(),
        1,
        "a sell inside the bid was refused: {sold:?}"
    );
    assert_eq!(sold.orders[0].side, BookSide::Bid);

    let (mut cell, _) = trading_cell(None, &[("alpha", SignalKind::Enter, "450")])?;
    let bought = work(&mut cell)?;
    assert!(
        bought.orders.is_empty(),
        "a buy larger than the offer went out: {bought:?}"
    );
    assert_eq!(refusals_under(&bought, "feasibility_depth").len(), 1);
    Ok(())
}

/// A payload whose three capability-bearing slots were produced at
/// `issued_at`, so the sizing multiplier is one and the feasibility slot is
/// still unproduced.
fn fresh_payload(sequence: u64, issued_at: Timestamp) -> PolicyPayload {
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
    payload
}

/// A fresh payload whose feasibility slot names a minimum order for the venue.
fn policy_with_minimum(
    sequence: u64,
    issued_at: Timestamp,
    minimum: &str,
) -> Result<VerifiedPolicy> {
    let mut payload = fresh_payload(sequence, issued_at);
    let mut minimum_order = BTreeMap::new();
    minimum_order.insert(VENUE.to_string(), d(minimum));
    payload.feasibility_constraints = Slot::produced(
        FeasibilityConstraints {
            minimum_order,
            fee_floor: BTreeMap::new(),
            tick: BTreeMap::new(),
            withdrawn_venues: BTreeSet::new(),
            dark_regions: BTreeSet::new(),
        },
        issued_at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, issued_at)
}

#[test]
fn the_policy_payloads_feasibility_slot_is_the_constraint_the_cell_judges_by() -> Result<()> {
    // Item 11 of the payload was shipped and read by nothing. This proves the
    // cell now reads it: the same intent goes out before the payload and is
    // refused under the minimum-notional gate after it, on the centre's
    // number and with no venue model configured at all.
    let (mut cell, metrics) = trading_cell(None, &[("alpha", SignalKind::Enter, "10")])?;
    let before = work(&mut cell)?;
    assert_eq!(
        before.orders.len(),
        1,
        "the premise failed: the intent was refused before any constraint applied: {before:?}"
    );

    // 10 × 100 = 1000 notional; the centre says 5000 is the least accepted.
    cell.apply_policy(policy_with_minimum(2, t(6), "5000")?, t(6))?;
    let after = work(&mut cell)?;
    assert!(
        after.orders.is_empty(),
        "the centre's minimum was not applied: {after:?}"
    );
    let minimum = refusals_under(&after, "feasibility_minimum_notional");
    assert_eq!(minimum.len(), 1, "{after:?}");
    assert!(
        minimum[0].contains("5000") && minimum[0].contains("1000"),
        "the refusal names neither the centre's minimum nor the notional: {}",
        minimum[0]
    );
    assert_eq!(
        metrics.snapshot().counter(
            names::EDGE_REFUSALS,
            &labels([
                ("cell", CELL),
                ("region", REGION),
                ("gate", "feasibility_minimum_notional")
            ])
        ),
        1
    );
    Ok(())
}

// --- the net-edge gate (ADR 0155 §8, §9) ------------------------------------

fn edge_strategy(id: &str, edge: Option<f64>) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let mut rule = Rule::new(
        "always",
        SignalKind::Enter,
        Expr::Flag(true),
        Expr::Exact(d("10")),
        Expr::Statistic(0.5),
        10,
    );
    if let Some(edge) = edge {
        rule = rule.with_expected_edge(Expr::Statistic(edge));
    }
    let spec =
        StrategySpec::new(StrategyId::new(id), object(), Duration::from_secs(30)).with_rule(rule);
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

/// A book two basis points either side of 100, so a marketable buy sent at
/// the touch slips two basis points from the mid it was reasoned at.
fn tight_book() -> Result<VenueState> {
    book_at("99.98", "100.02")
}

fn book_at(bid: &str, ask: &str) -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
    for (index, (side, price, size)) in [(BookSide::Bid, bid, "500"), (BookSide::Ask, ask, "400")]
        .iter()
        .enumerate()
    {
        state.apply(&level(index as u64, *side, price, size, t(index as i64)))?;
    }
    Ok(state)
}

/// The default cost model (40 bp square-root impact coefficient) against a
/// daily volume of `volume`.
fn costs(volume: &str) -> Result<InstrumentCosts> {
    InstrumentCosts::new(TransactionCostModel::default(), d(volume))
}

/// A venue charging a fee floor of 1 on a size-10 order priced near 100: the
/// fixed cost is roughly ten basis points of notional. The book is the tight
/// one (two basis points of slippage) and the instrument trades a million a
/// day, so a size-10 order's impact is 40 × √(10⁻⁵) ≈ 0.13 bp.
fn edge_cell(
    metrics: &Arc<Metrics>,
    config: impl FnOnce(CellConfig) -> Result<CellConfig>,
    strategies: &[(&str, Option<f64>)],
) -> Result<Cell> {
    edge_cell_on(
        tight_book()?,
        metrics,
        |c| config(c.with_instrument_costs(object(), costs("1000000")?)?),
        strategies,
    )
}

fn edge_cell_on(
    tracked: VenueState,
    metrics: &Arc<Metrics>,
    config: impl FnOnce(CellConfig) -> Result<CellConfig>,
    strategies: &[(&str, Option<f64>)],
) -> Result<Cell> {
    let model = VenueModel::new(
        VenueClass::Exchange,
        Granularity::new(dec!("1"), dec!("0.01"), Decimal::ZERO)?,
        dec!("1"),
        None,
    )?;
    let config = config(
        CellConfig::new(CELL, REGION)
            .with_venue(venue())
            .with_feasibility(&venue(), model),
    )?;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?.with_metrics(Arc::clone(metrics));
    let fresh = fresh_payload(1, t(5)).signed(POLICY_KEY)?;
    cell.apply_policy(VerifiedPolicy::verify(fresh, POLICY_KEY, CELL, t(5))?, t(5))?;
    cell.track(tracked);
    for (id, edge) in strategies {
        let (compiled, program) = edge_strategy(id, *edge)?;
        cell.deploy_with_pricing(
            compiled,
            program,
            signed_envelope(id)?,
            PricingPolicy::Marketable,
        )?;
    }
    Ok(cell)
}

fn edgeless_gauge(metrics: &Metrics) -> Option<f64> {
    metrics.snapshot().gauge(
        qip_edge::telemetry::EDGE_EDGELESS_SIGNALS,
        &labels([("cell", CELL), ("region", REGION)]),
    )
}

fn contributors(report: &WorkReport) -> BTreeSet<String> {
    report
        .orders
        .iter()
        .flat_map(|order| order.contributors.iter())
        .map(|c| c.strategy.as_str().to_string())
        .collect()
}

#[test]
fn a_signal_whose_stated_edge_is_below_its_fixed_cost_plus_margin_is_refused_before_netting_while_a_signal_stating_none_and_an_unarmed_cell_pass()
-> Result<()> {
    let strategies = [("thin", Some(12.0)), ("rich", Some(60.0)), ("silent", None)];

    // Premise: with no margin configured the gate is not built, so the thin
    // edge trades. A gate that refused here would be refusing everything.
    let unarmed_metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut unarmed = edge_cell(&unarmed_metrics, Ok, &strategies)?;
    let report = work(&mut unarmed)?;
    assert_eq!(
        contributors(&report),
        ["rich", "silent", "thin"]
            .map(String::from)
            .into_iter()
            .collect(),
        "the premise failed: an unarmed cell must trade all three: {report:?}"
    );
    assert!(refusals_under(&report, "net_edge").is_empty());
    assert_eq!(report.edgeless_signals, 0, "an unarmed cell judges nothing");
    assert_eq!(
        edgeless_gauge(&unarmed_metrics),
        None,
        "a cell that built no gate reports no gauge: zero would read as all judged"
    );

    // Armed at a 5 bp margin: roughly 10 bp of fixed cost, 2 of slippage and
    // 0.13 of impact plus 5 puts the bar near 17, above the thin 12 and below
    // the rich 60.
    let armed_metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut armed = edge_cell(
        &armed_metrics,
        |c| c.with_net_edge_margin_bp(dec!("5")),
        &strategies,
    )?;
    let report = work(&mut armed)?;
    let refused = refusals_under(&report, "net_edge");
    assert_eq!(
        refused.len(),
        1,
        "only the thin edge is refused: {report:?}"
    );
    assert!(
        refused[0].contains("thin") && refused[0].contains("12"),
        "the refusal must name the strategy and its edge: {}",
        refused[0]
    );
    assert_eq!(
        contributors(&report),
        ["rich", "silent"].map(String::from).into_iter().collect(),
        "the thin edge must not reach netting; the rich and the edgeless pass: {report:?}"
    );
    assert_eq!(
        report.edgeless_signals, 1,
        "the edgeless signal passes and is counted"
    );
    assert_eq!(edgeless_gauge(&armed_metrics), Some(1.0));

    // The second switch refuses what the gate cannot judge.
    let strict_metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut strict = edge_cell(
        &strict_metrics,
        |c| {
            Ok(c.with_net_edge_margin_bp(dec!("5"))?
                .with_edgeless_signals_refused())
        },
        &strategies,
    )?;
    let report = work(&mut strict)?;
    let refused = refusals_under(&report, "net_edge");
    assert_eq!(refused.len(), 2, "thin and silent: {report:?}");
    assert!(
        refused
            .iter()
            .any(|r| r.contains("silent") && r.contains("no edge"))
    );
    assert_eq!(contributors(&report), BTreeSet::from(["rich".to_string()]));

    // The gate must never feed the window a venue is withdrawn on (ADR 0062).
    assert!(
        !qip_contracts::feasibility::EDGE_GATES.contains(&"net_edge"),
        "a thin strategy edge is not evidence about a venue"
    );
    Ok(())
}

#[test]
fn a_negative_net_edge_margin_is_refused_because_it_would_admit_an_edge_below_its_own_cost() {
    let refused = CellConfig::new(CELL, REGION)
        .with_net_edge_margin_bp(dec!("-1"))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("negative"), "{refused}");
}

/// The decided margin (25 bp) is what the roots arm: fixed cost ~10 bp, 2 bp of
/// slippage and 0.13 bp of impact plus 25 puts the bar near 37, so a 30 bp edge
/// is refused and a 60 bp edge trades.
#[test]
fn the_decided_margin_refuses_a_thirty_basis_point_edge_and_admits_sixty() -> Result<()> {
    assert_eq!(qip_edge::cell::NET_EDGE_MARGIN_BP, dec!("25"));
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut cell = edge_cell(
        &metrics,
        |c| c.with_net_edge_margin_bp(qip_edge::cell::NET_EDGE_MARGIN_BP),
        &[("marginal", Some(30.0)), ("rich", Some(60.0))],
    )?;
    let report = work(&mut cell)?;
    let refused = refusals_under(&report, "net_edge");
    assert_eq!(refused.len(), 1, "{report:?}");
    assert!(refused[0].contains("marginal"), "{}", refused[0]);
    assert_eq!(contributors(&report), BTreeSet::from(["rich".to_string()]));
    Ok(())
}

/// R12-RISK-5044, owner decision 12 of 2026-11-29: the gate charges the
/// slippage of the price an order is sent at against the price it was
/// reasoned at. The same 60 bp edge, on the same venue, size and margin,
/// trades on a book two basis points either side of the mid and is refused
/// on one a whole point either side, where a marketable buy pays 100 bp more
/// than the mid it was reasoned at. Before this term the wide book traded:
/// the gate compared the edge with fixed cost alone.
///
/// Mutation: set `slippage_bp` to zero in `Cell::net_edge_refusal` and the
/// wide book trades, so the second assertion fails.
#[test]
fn an_edge_that_clears_fixed_cost_but_not_the_slippage_to_the_touch_is_refused() -> Result<()> {
    let strategies = [("rich", Some(60.0))];
    let arm = |c: CellConfig| -> Result<CellConfig> {
        c.with_instrument_costs(object(), costs("1000000")?)?
            .with_net_edge_margin_bp(dec!("5"))
    };
    let tight = work(&mut edge_cell_on(
        tight_book()?,
        &Arc::new(Metrics::new("qip-edge-node")),
        arm,
        &strategies,
    )?)?;
    assert_eq!(
        contributors(&tight),
        BTreeSet::from(["rich".to_string()]),
        "premise: on a tight book 60 bp clears fixed cost, slippage, impact and margin: {tight:?}"
    );
    let wide = work(&mut edge_cell_on(
        book_at("99", "101")?,
        &Arc::new(Metrics::new("qip-edge-node")),
        arm,
        &strategies,
    )?)?;
    let refused = refusals_under(&wide, "net_edge");
    assert_eq!(
        refused.len(),
        1,
        "the wide book's slippage was not charged: {wide:?}"
    );
    assert!(
        refused[0].contains(" bp of slippage to the sending price"),
        "{}",
        refused[0]
    );
    assert!(contributors(&wide).is_empty(), "{wide:?}");
    Ok(())
}

/// R12-RISK-5044: the gate charges square-root market impact from the
/// instrument's `TransactionCostModel` at the participation the order takes
/// of the daily volume. A 40 bp edge at the decided 25 bp margin clears
/// fixed cost and slippage (about 37 bp with impact near zero) on an
/// instrument trading a million a day, and is refused on one trading a
/// hundred, where a size-10 order is a tenth of the day and costs
/// 40 × √0.1 ≈ 12.6 bp of impact.
///
/// Mutation: set `impact_bp` to zero in `Cell::net_edge_refusal` and the
/// thin instrument trades, so the second assertion fails.
#[test]
fn an_edge_that_clears_fixed_cost_and_slippage_but_not_its_market_impact_is_refused() -> Result<()>
{
    let strategies = [("sized", Some(40.0))];
    let armed = |volume: &'static str| {
        move |c: CellConfig| -> Result<CellConfig> {
            c.with_instrument_costs(object(), costs(volume)?)?
                .with_net_edge_margin_bp(qip_edge::cell::NET_EDGE_MARGIN_BP)
        }
    };
    let liquid = work(&mut edge_cell_on(
        tight_book()?,
        &Arc::new(Metrics::new("qip-edge-node")),
        armed("1000000"),
        &strategies,
    )?)?;
    assert_eq!(
        contributors(&liquid),
        BTreeSet::from(["sized".to_string()]),
        "premise: on a deep instrument the 40 bp edge clears every term: {liquid:?}"
    );
    let thin = work(&mut edge_cell_on(
        tight_book()?,
        &Arc::new(Metrics::new("qip-edge-node")),
        armed("100"),
        &strategies,
    )?)?;
    let refused = refusals_under(&thin, "net_edge");
    assert_eq!(refused.len(), 1, "the impact was not charged: {thin:?}");
    assert!(
        refused[0].contains(" bp of market impact"),
        "{}",
        refused[0]
    );
    assert!(contributors(&thin).is_empty(), "{thin:?}");
    Ok(())
}

/// R12-RISK-5044: an instrument with no daily volume held cannot have its
/// impact priced, so an entry stating an edge on it is refused rather than
/// priced at zero impact, the least restrictive figure there is. The same
/// cell with the instrument's costs held trades the same edge.
///
/// Mutation: in `Cell::net_edge_refusal`, treat a missing instrument as zero
/// impact instead of refusing, and the uncosted cell trades.
#[test]
fn an_entry_on_an_instrument_with_no_daily_volume_held_is_refused_rather_than_priced_at_zero_impact()
-> Result<()> {
    let strategies = [("rich", Some(60.0))];
    let held = work(&mut edge_cell(
        &Arc::new(Metrics::new("qip-edge-node")),
        |c| c.with_net_edge_margin_bp(dec!("5")),
        &strategies,
    )?)?;
    assert_eq!(
        contributors(&held),
        BTreeSet::from(["rich".to_string()]),
        "premise: with a daily volume held the edge trades: {held:?}"
    );
    let unheld = work(&mut edge_cell_on(
        tight_book()?,
        &Arc::new(Metrics::new("qip-edge-node")),
        |c| c.with_net_edge_margin_bp(dec!("5")),
        &strategies,
    )?)?;
    let refused = refusals_under(&unheld, "net_edge");
    assert_eq!(refused.len(), 1, "{unheld:?}");
    assert!(
        refused[0].contains("an edge on obj-ACME, but this cell holds no daily volume"),
        "{}",
        refused[0]
    );
    assert!(contributors(&unheld).is_empty(), "{unheld:?}");
    Ok(())
}

/// `InstrumentCosts` refuses a daily volume that is not positive: a zero
/// volume makes every order an unbounded share of the day.
#[test]
fn instrument_costs_refuse_a_daily_volume_that_is_not_positive() {
    for volume in ["0", "-5"] {
        let refused = costs(volume).expect_err("a non-positive volume was admitted");
        assert!(
            refused
                .message()
                .contains(&format!("a daily volume of {volume} is not")),
            "{}",
            refused.message()
        );
    }
}
