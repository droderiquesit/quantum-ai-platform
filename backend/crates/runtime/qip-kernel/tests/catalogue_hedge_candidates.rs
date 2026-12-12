//! The Hedge Brain plans over the candidates a composition root declares from
//! the committed catalogue (blueprint §14.1, R12-RISK-4106, R12-RISK-4109,
//! R12-CONTRACT-6114).
//!
//! Until `paper_hedge_candidates` existed every binary handed the Hedge Brain
//! an empty candidate list. The search still ran every DECIDE and reported
//! each failing world as unprotectable, which reads like a working control
//! and could never plan a hedge. These tests assemble the platform the way
//! the three central roots now do — over `data/datasets/universe.json`, with
//! `PlatformConfig::with_hedge_candidates(paper_hedge_candidates(..))` and the
//! shipped survival policy — and hold that a book failing a library world is
//! planned a hedge from that catalogue, with every measure §14.1 names
//! recorded on the journalled plan.

#![allow(clippy::panic_in_result_fn)]
// The equalities below compare a figure copied from the catalogue, or a
// measure that is exactly zero by construction, not a computed float.
#![allow(clippy::float_cmp)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::Topic;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::InstrumentType;
use qip_financial::universe::Universe;
use qip_kernel::config::{PlatformConfig, paper_hedge_candidates};
use qip_kernel::cycle::Stage;
use qip_kernel::hedge::HedgePlanned;
use qip_kernel::platform::Platform;
use qip_kernel::survival::SurvivalPolicy;
use qip_market::bar::{Bar, Interval};
use qip_market::quote::{Trade, TradeCondition};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_reasoning_engine::redteam::ReviewPolicy;
use qip_risk::hedge_search::InstrumentClass;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_streaming::envelope::StreamEnvelope;

/// The file every central root reads, relative to this crate so the test
/// reads the committed artefact and not a copy of it.
const COMMITTED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../data/datasets/universe.json"
);

/// The name the book is long, and the one the tape gives a thesis on.
const EXPOSED: &str = "OBJ00000000000000000NWSC";
const SUBJECT: &str = "OBJ00000000000000000VNTG";

fn start() -> Timestamp {
    Timestamp::from_civil(2026, 10, 1)
}

fn catalogue() -> Universe {
    let text = std::fs::read_to_string(COMMITTED).expect("the committed catalogue is readable");
    qip_financial::catalogue::load(&text, start())
        .expect("the committed catalogue loads")
        .universe
}

fn leverage_only() -> LimitSet {
    LimitSet::new("hedge-candidates-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 3.0 })
            .with_rationale("gross exposure is capped at 3x equity"),
    )
}

fn platform(universe: Universe) -> Result<Platform> {
    platform_with(universe, false)
}

fn platform_with(universe: Universe, quantum: bool) -> Result<Platform> {
    let candidates = paper_hedge_candidates(&universe);
    let mut config = PlatformConfig {
        initial_equity: dec!("1000000"),
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    }
    .with_hedge_candidates(candidates);
    if quantum {
        config = config.with_quantum();
    }
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        leverage_only(),
    )?;
    platform.set_survival_policy(SurvivalPolicy::shipped());
    Ok(platform)
}

fn bar(object: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string(object),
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
fn tape(object: &str, phase: f64, drop: f64) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..120)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662 + phase) % 1.0 - 0.5) * 0.008;
            let last = if i == 119 { drop } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + last;
            let at = start().saturating_sub(Duration::from_days(120 - i));
            bar(object, at, open, price)
        })
        .collect()
}

/// A print in every catalogue name, which is the only thing that gives a
/// candidate a reference price to be sized against.
fn print_every_name(platform: &mut Platform, universe: &Universe, at: Timestamp) {
    let prints: Vec<SensedRecord> = universe
        .iter()
        .map(|record| {
            SensedRecord::Trade(Trade {
                object_id: record.object_id.clone(),
                venue: record.venue.clone(),
                at,
                capture_time: at,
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
    let count = prints.len();
    assert_eq!(
        platform.observe(prints),
        count,
        "every print must reach the snapshot"
    );
}

fn logged_plans(platform: &Platform) -> Vec<HedgePlanned> {
    platform
        .event_log()
        .by_topic(Topic::RiskEvaluated)
        .into_iter()
        .filter_map(|record| StreamEnvelope::from_frame(record).ok())
        .filter_map(|envelope| envelope.decode::<HedgePlanned>().ok())
        .map(|decoded| decoded.body)
        .collect()
}

#[test]
fn a_book_failing_a_library_world_is_planned_a_hedge_from_the_committed_catalogue() -> Result<()> {
    let universe = catalogue();
    let declared = paper_hedge_candidates(&universe);
    assert!(
        !declared.is_empty(),
        "premise: the committed catalogue declares at least one hedge candidate"
    );
    let mut platform = platform(catalogue())?;
    // Two names on one tape, so each loads fully on the equity factor the
    // library shocks; the final drop gives the cycle a thesis to construct,
    // and a construction is what withholds the hedge capacity the plan is
    // budgeted from.
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    platform.observe(tape(SUBJECT, 0.0, -0.09));
    // 720,000 long on a 1,000,000 book: the 2008 world takes about 22% of
    // equity, past the 20% floor, and the shortfall is small enough to be
    // bought back inside the shipped 5% hedge capacity.
    let order = platform.order_from(
        ObjectId::from_string(EXPOSED),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-exposed",
        vec!["hyp-exposed".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;
    print_every_name(&mut platform, &universe, start());

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let decide = report.stage(Stage::Decide).expect("the cycle runs DECIDE");

    let plans = logged_plans(&platform);
    assert_eq!(plans.len(), 1, "one cycle journals one hedge-brain record");
    let record = &plans[0];
    assert!(
        record
            .protected
            .iter()
            .any(|world| world == "credit-crisis-2008"),
        "premise: the book fails the 2008 world: {:?}",
        record.protected
    );
    let plan = record
        .plan
        .as_ref()
        .unwrap_or_else(|| panic!("no hedge was planned: {}", decide.detail));
    assert!(!plan.instruments.is_empty());
    for leg in &plan.instruments {
        assert!(
            declared
                .iter()
                .any(|candidate| candidate.instrument.as_str() == leg.instrument),
            "the plan names {}, which no catalogue declaration offered",
            leg.instrument
        );
    }
    assert_eq!(
        plan.scenarios_protected, record.protected,
        "the plan protects every world that failed"
    );

    // R12-RISK-4109: the six measures the choice was made on reach the log.
    let measures = record
        .measures
        .as_ref()
        .expect("a chosen plan journals its measures");
    assert!(measures.cost.is_positive(), "cost: {}", measures.cost);
    assert!(
        measures.basis_risk.is_finite() && measures.basis_risk > 0.0,
        "basis risk: {}",
        measures.basis_risk
    );
    // Linear legs: measured at zero, not unmeasured.
    assert_eq!(measures.convexity, 0.0);
    assert!(
        measures.liquidity_decay_days.is_finite() && measures.liquidity_decay_days > 0.0,
        "liquidity decay: {}",
        measures.liquidity_decay_days
    );
    assert_eq!(measures.counterparty_risk, 0.0, "exchange-cleared legs");
    assert!(measures.unwind_feasible);

    // R12-RISK-9049 (decision 33.306 c): the same cycle submitted the hedge
    // choice to the compute router, and the log carries the router's answer
    // verified classically beside the plan the cycle acted on. Mutation:
    // write `routed: None` in `HedgePlanned::of` and this fails.
    let routed = record
        .routed
        .as_ref()
        .expect("the hedge job's routing is journalled");
    assert_eq!(routed.job_class, "optimisation");
    assert!(
        matches!(
            routed.verdict,
            qip_risk::hedge_search::ProposalVerdict::Verified { .. }
        ),
        "{:?}",
        routed.verdict
    );
    Ok(())
}

/// R12-RISK-9049 (decision 33.306 a): the hedge job goes to the platform's
/// own compute router, not to one the hedge module builds. A platform with
/// the quantum arm enabled answers the job with that router's assessment;
/// a bare classical router would say no quantum provider is configured.
///
/// Mutation: pass `ComputeRouter::classical(self.cycle)` from
/// `Platform::run_hedge_brain` instead of `self.constructor.router()` (the
/// journalled note is the bare router's, and the inequality fails).
#[test]
fn the_hedge_job_is_answered_by_the_platforms_own_compute_router() -> Result<()> {
    let mut platform = platform_with(catalogue(), true)?;
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    platform.observe(tape(SUBJECT, 0.0, -0.09));
    let order = platform.order_from(
        ObjectId::from_string(EXPOSED),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-exposed",
        vec!["hyp-exposed".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;
    let universe = catalogue();
    print_every_name(&mut platform, &universe, start());
    platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let plans = logged_plans(&platform);
    let routed = plans
        .first()
        .and_then(|record| record.routed.as_ref())
        .expect("premise: the hedge job was routed and journalled");
    let bare = "no quantum provider is configured; the classical solver is the default";
    assert_ne!(
        routed.quantum_note, bare,
        "the hedge job was answered by a router without the platform's quantum arm"
    );
    Ok(())
}

/// A router whose answer is the classical baseline's, labelled as the QAOA
/// arm's: the one shape of answer the committed compute router never gives
/// the hedge job (it sits below the exact-enumeration limit, so no
/// non-classical rung runs), and the one the later-cycle rule exists for.
struct LabelledQuantum(qip_optimization_engine::router::ComputeRouter);

impl qip_kernel::hedge::HedgeRouter for LabelledQuantum {
    fn route(
        &self,
        problem: &qip_optimization_engine::problem::PortfolioProblem,
    ) -> Result<qip_optimization_engine::router::RoutingDecision> {
        let mut decision = self.0.solve(problem)?;
        decision.chosen = qip_optimization_engine::router::Solver::Quantum;
        Ok(decision)
    }
}

/// R12-RISK-9049 (decision 33.306), the later-cycle rule through
/// `run_cycle`. Cycle 1's router answers non-classically; the platform
/// carries that answer, and cycle 2 judges it against cycle 2's worlds and
/// journals the verdict on the `HedgePlanned` record — here on a book that
/// has recovered by cycle 2, which is why a judged candidate is a finding of
/// its own. The verdict never beats the classical plan (`hedge::judge_late`
/// says why no carried candidate can).
///
/// Mutations: drop the `self.late_hedge = ..` store in
/// `Platform::run_hedge_brain` (cycle 2 judges nothing); drop
/// `|| report.late.is_some()` from `HedgePlanned::of` (cycle 2 writes no
/// record). Both fail the premise or the `late` assertion.
#[test]
fn a_hedge_candidate_offered_in_one_cycle_is_judged_and_journalled_in_the_next() -> Result<()> {
    let mut platform = platform(catalogue())?.with_hedge_router(std::sync::Arc::new(
        LabelledQuantum(qip_optimization_engine::router::ComputeRouter::classical(7)),
    ));
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    platform.observe(tape(SUBJECT, 0.0, -0.09));
    let order = platform.order_from(
        ObjectId::from_string(EXPOSED),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-exposed",
        vec!["hyp-exposed".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;
    let universe = catalogue();
    print_every_name(&mut platform, &universe, start());
    let first = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(first);
    let offered = logged_plans(&platform);
    let carried = offered
        .last()
        .and_then(|record| record.routed.as_ref())
        .and_then(|routed| routed.late.clone())
        .expect("premise: cycle 1 carried a verified non-classical candidate");
    assert!(
        offered.last().is_some_and(|record| record.late.is_none()),
        "cycle 1 judged a candidate nothing had offered"
    );

    print_every_name(&mut platform, &universe, first);
    platform.run_cycle(first.saturating_add(Duration::from_days(1)));
    let judged = logged_plans(&platform);
    assert!(
        judged.len() > offered.len(),
        "premise: cycle 2 journalled a record"
    );
    let record = judged.last().expect("cycle 2's record");
    let late = record
        .late
        .as_ref()
        .expect("cycle 2 judged the candidate cycle 1 offered");
    assert_eq!(late.from_cycle, carried.from_cycle);
    assert!(late.from_cycle < record.cycle, "{late:?}");
    assert!(
        matches!(
            late.verdict,
            qip_risk::hedge_search::ProposalVerdict::Verified {
                beats_classical: false,
                ..
            }
        ),
        "{:?}",
        late.verdict
    );
    Ok(())
}

/// R12-CAPITAL-10098 (ADR 0407): the Hedge Brain's plan is what the centre
/// derives a cell's narrowing from, and a cell's statement the settled book
/// contradicts is read as no position at all. Premise first: before any
/// cycle the platform has no plan and derives nothing, so the line found
/// after it was written from the plan the cycle made.
#[test]
fn a_cycles_hedge_plan_is_derived_for_a_cell_and_a_statement_the_settled_book_contradicts_binds_nothing()
-> Result<()> {
    let universe = catalogue();
    let mut platform = platform(catalogue())?;
    platform.observe(tape(EXPOSED, 0.0, -0.09));
    platform.observe(tape(SUBJECT, 0.0, -0.09));
    let order = platform.order_from(
        ObjectId::from_string(EXPOSED),
        Side::Buy,
        dec!("7200"),
        dec!("100"),
        "prop-exposed",
        vec!["hyp-exposed".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;
    print_every_name(&mut platform, &universe, start());
    let before = platform.issue_hedge_narrowings(["newyork-1"], start());
    assert!(
        before.narrowings.is_empty() && before.lines.is_empty(),
        "premise: no plan, nothing derived: {before:?}"
    );

    let after = start().saturating_add(Duration::from_days(1));
    platform.run_cycle(after);
    let plans = logged_plans(&platform);
    let plan = plans
        .first()
        .and_then(|record| record.plan.clone())
        .expect("premise: the cycle planned a hedge");
    let leg = plan.instruments.first().expect("a planned leg");
    // The side the leg reduces: a sell narrows a long, a buy a short.
    let held = match leg.side {
        qip_contracts::control::HedgeSide::Sell => leg.quantity,
        qip_contracts::control::HedgeSide::Buy => -leg.quantity,
    };
    platform.ingest_cell_report(
        qip_kernel::CellReport::new("newyork-1", after).with_advisory_positions(
            vec![qip_contracts::wire::AdvisoryPosition {
                object_id: ObjectId::from_string(leg.instrument.clone()),
                venue: leg.venue.clone(),
                quantity: held,
            }],
            1,
        ),
        after,
    )?;
    let derived = platform.issue_hedge_narrowings(["newyork-1"], after);
    assert!(
        derived.narrowings.is_empty(),
        "a target was derived from a position the settled book does not hold: {:?}",
        derived.narrowings
    );
    assert!(
        derived
            .lines
            .iter()
            .any(|line| line.starts_with(plan.plan_id.as_str())
                && line.contains("disagrees with the settled book")
                && line.contains(leg.instrument.as_str())),
        "the plan's derivation does not say why the cell is not narrowed: {:?}",
        derived.lines
    );
    Ok(())
}

/// The declaration is the catalogue's common stock and nothing else: a record
/// of another type has no stated equity loading, and a declared one would be
/// a guessed beta. Every declaration carries the record's own venue, spread
/// and daily volume rather than a restatement of them.
#[test]
fn every_common_stock_in_the_committed_catalogue_is_a_declared_hedge_candidate() {
    let universe = catalogue();
    let stocks: Vec<_> = universe
        .iter()
        .filter(|record| record.instrument_type == InstrumentType::CommonStock)
        .collect();
    assert!(
        !stocks.is_empty(),
        "premise: the catalogue lists common stock"
    );
    let declared = paper_hedge_candidates(&universe);
    assert_eq!(declared.len(), stocks.len());
    for record in stocks {
        let candidate = declared
            .iter()
            .find(|candidate| candidate.instrument == record.object_id)
            .unwrap_or_else(|| panic!("{} is not declared", record.symbol));
        assert_eq!(candidate.class, InstrumentClass::CorrelatedAsset);
        assert_eq!(candidate.venue, record.venue);
        assert_eq!(candidate.spread_bps, record.liquidity.typical_spread_bps);
        assert_eq!(
            candidate.average_daily_volume,
            record.liquidity.average_daily_volume
        );
        assert_eq!(candidate.factor_loadings.get("equity"), Some(&1.0));
        assert!(candidate.carry_bps_per_day > 0.0, "a short is never free");
    }
}
