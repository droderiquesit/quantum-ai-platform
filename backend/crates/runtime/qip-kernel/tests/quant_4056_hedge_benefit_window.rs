//! R12-QUANT-4056: the A2 benefit measurement for the hedge-basket family
//! (ADR 0150 A2, ADR 0190 decision 3, owner decision 12).
//!
//! A quantum hedge family is eligible only when the problem the default cycle
//! poses has more binaries than the exact enumeration limit and no more than
//! `MAX_QUBITS`. One binary per hedge candidate `paper_hedge_candidates`
//! yields on the committed catalogue, one per forecast world the search
//! protects. This test takes that count on the committed catalogue, with a book
//! that fails a library world (the shipped cycle holds no book, so no world is
//! stressed and none protected), and refuses a figure inside the window. The
//! note is `docs/blueprint/lanes/wave1204-B03-a2-benefit-note-hedge-basket.md`.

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
use qip_financial::universe::Universe;
use qip_kernel::config::{PlatformConfig, paper_hedge_candidates};
use qip_kernel::hedge::HedgePlanned;
use qip_kernel::platform::Platform;
use qip_kernel::survival::SurvivalPolicy;
use qip_market::bar::{Bar, Interval};
use qip_market::quote::{Trade, TradeCondition};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_reasoning_engine::redteam::ReviewPolicy;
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
    let candidates = paper_hedge_candidates(&universe);
    let config = PlatformConfig {
        initial_equity: dec!("1000000"),
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    }
    .with_hedge_candidates(candidates);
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
fn the_hedge_basket_problem_on_the_committed_catalogue_is_outside_the_benefit_window() -> Result<()>
{
    let floor = qip_optimization_engine::router::RoutingPolicy::default().exact_enumeration_limit;
    let ceiling = qip_quantum::statevector::MAX_QUBITS;
    assert_eq!(
        (floor, ceiling),
        (22, 24),
        "premise: the window this note was written against"
    );

    let universe = catalogue();
    let candidates = paper_hedge_candidates(&universe).len();
    assert!(
        candidates >= 1,
        "premise: the catalogue declares a candidate"
    );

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
    let _report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));

    let plans = logged_plans(&platform);
    assert_eq!(
        plans.len(),
        1,
        "premise: one cycle journals one hedge-brain record"
    );
    let protected = plans[0].protected.len();
    assert!(
        protected >= 1,
        "premise: the book fails a world, so the search had one to protect"
    );

    let stress = platform.stress_report().expect("the book was stressed");
    let mut names: std::collections::BTreeSet<&str> = stress
        .scenarios
        .iter()
        .map(|r| r.scenario.as_str())
        .collect();
    names.extend(stress.causal.iter().map(|r| r.scenario.as_str()));
    names.extend(stress.tail_worlds.iter().map(|w| w.scenario.as_str()));
    if stress.adversarial.is_some() {
        names.insert(qip_simulation_engine::scenario::ADVERSARIAL_SCENARIO_NAME);
    }
    let every_world = names.len();
    assert!(
        every_world >= protected,
        "premise: protected worlds are a subset of the stressed worlds"
    );

    // Both readings of "forecast world": the ones the search protects, and
    // every world it is asked about.
    for (reading, n) in [
        ("protected", candidates + protected),
        ("every", candidates + every_world),
    ] {
        assert!(
            !(n > floor && n <= ceiling),
            "the hedge-basket problem has {n} binaries on the {reading} reading, which is inside the benefit window ({floor}, {ceiling}]: the note must be retaken and ADR 0190 decision 3 re-read"
        );
    }
    Ok(())
}
