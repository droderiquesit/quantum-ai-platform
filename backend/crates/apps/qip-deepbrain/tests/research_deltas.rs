//! R12-MODEL-1198: the node's research sweep admits a concluded
//! microstructure delta to its platform through the production run loop, so
//! the next LEARN folds it into the tick/microstructure model.
//!
//! The gap named this call as untested: `ResearchRound::admit_deltas` had a
//! unit test, but the node's call to it did not. This drives `node::run_with`
//! over two sweeps — the first opens a fill-prediction campaign from the
//! desk's scored fills, the second concludes it once the venue has been
//! re-measured — and asserts the admitted delta is on the platform and then
//! folded by a LEARN cycle. No registered strategy trades at the desk's venue
//! here, so the test also pins the admission of the desk's own venue (the
//! production mismatch the gap named: the deep brain's foundry registers at
//! XSIM while its campaigns conclude on the desk venue's fills).
//!
//! Mutations: delete the `round.admit_deltas(platform)` line in
//! `node::research_pass` — the delta never reaches the platform and
//! `microstructure_delta` is `None`; remove the desk-venue arm in
//! `Platform::admit_microstructure_delta` — the delta is refused by name on
//! the cycle line and the same assertion fails.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use qip_core::error::Result;
use qip_core::{Clock, Context, Decimal, Duration, ManualClock, ObjectId, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::research::ResearchLoop;
use qip_deepbrain::status::NodeStatus;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_storage::{ChainArchive, MemoryKeyValueStore};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

const VENUE: &str = "XNYS";
const SYMBOL: &str = "AAA";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

fn bar(at: Timestamp, close: f64) -> SensedRecord {
    let price = |value: f64| Decimal::from_f64(value).expect("a price");
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string(format!("obj-{SYMBOL}")),
        venue: VENUE.to_string(),
        interval: Interval::Day,
        open_time: at,
        open: price(close),
        high: price(close * 1.001),
        low: price(close * 0.999),
        close: price(close),
        volume: Decimal::from_int(1_000_000),
        trade_count: 5_000,
        vwap: None,
        quality: DataQuality::default(),
    }))
}

/// Ninety quiet days ending at `start()` with the last open at 90, so the
/// twin's predicted entry for a fill at 100 is ten per cent off (well past
/// the campaign threshold).
fn tape_before(at: Timestamp) -> Vec<SensedRecord> {
    let count = 90usize;
    (0..count)
        .map(|index| {
            let day = at.saturating_sub(Duration::from_days((count - index) as i64));
            if index + 1 == count {
                bar(day, 90.0)
            } else {
                bar(day, if index % 2 == 0 { 100.3 } else { 99.7 })
            }
        })
        .collect()
}

/// Five flat days after `base` at 100, so every fill's horizon has a bar to
/// be marked against.
fn tape_after(base: Timestamp) -> Vec<SensedRecord> {
    (1..=5)
        .map(|day| bar(base.saturating_add(Duration::from_days(day)), 100.0))
        .collect()
}

fn platform(clock: Arc<dyn Clock>) -> Result<Platform> {
    let config = PlatformConfig::default().with_initial_equity(Decimal::from_int(10_000_000));
    let context = Context::new(clock, config.seed);
    let object = FinancialObject::builder(
        ObjectId::from_string(format!("obj-{SYMBOL}")),
        SYMBOL,
        InstrumentType::CommonStock,
        LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
    )
    .venue(VENUE)
    .geography("US")
    .sector(Sector::InformationTechnology)
    .price(Decimal::from_int(100))
    .provenance(Provenance::synthetic("test", start()))
    .build(start())
    .expect("the fixture instrument builds");
    let mut universe = Universe::new();
    universe
        .insert(object)
        .expect("the fixture instrument is admitted");
    let limits = LimitSet::new("research-deltas-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    );
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits)?;
    platform.observe_listed_closes(start());
    platform.observe(tape_before(start()));
    Ok(platform)
}

fn fill_batch(platform: &mut Platform, count: usize, at: Timestamp) -> Result<()> {
    for n in 0..count {
        let order = platform.order_from(
            ObjectId::from_string(format!("obj-{SYMBOL}")),
            Side::Buy,
            Decimal::from_int(100),
            Decimal::from_int(100),
            &format!("prop-delta-{n}-{}", at.as_nanos()),
            vec![format!("hyp-delta-{n}")],
            at,
        );
        platform.submit_order(order, at)?;
    }
    Ok(())
}

#[test]
fn a_research_sweep_concludes_a_campaign_and_the_node_admits_the_delta_for_learn() -> Result<()> {
    let t0 = start();
    let manual = Arc::new(ManualClock::new(t0));
    let clock: Arc<dyn Clock> = manual.clone();
    let mut platform = platform(clock.clone())?;

    // Batch one: ten desk fills at 100 against a twin that predicts 90 open a
    // fill-prediction campaign, scored by two LEARN cycles three days on.
    fill_batch(&mut platform, 10, t0)?;
    platform.observe(tape_after(t0));
    let score1 = t0.saturating_add(Duration::from_days(3));
    manual.set(score1);
    platform.run_cycle(score1);
    platform.run_cycle(score1);
    assert_eq!(
        platform.fill_scores().len(),
        10,
        "premise: LEARN scored the first batch of fills"
    );
    assert!(
        platform
            .fill_scores()
            .iter()
            .all(|score| score.trade_error_bps.is_some_and(|bps| bps.abs() > 25.0)),
        "premise: the twin was not past the campaign threshold: {:?}",
        platform.fill_scores()
    );

    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(1),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(t0)?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(&roster, &node_config, t0)));
    let stop = Arc::new(AtomicBool::new(false));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    let mut research = ResearchLoop::new(
        qip_deepbrain::research::ResearchConfig {
            every_cycles: 1,
            ..qip_deepbrain::research::ResearchConfig::default()
        },
        BTreeMap::from([("Equity".to_string(), set(&["obj-AAA"]))]),
    )?;

    // Sweep one opens the campaign at `t1`; no delta concludes yet.
    let t1 = t0.saturating_add(Duration::from_days(6));
    manual.set(t1);
    let mut first_failures = Vec::new();
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &stop,
        &clock,
        0,
        None,
        Loops {
            research: Some(&mut research),
            ..Loops::default()
        },
        |outcome| first_failures.extend(outcome.side_failures.clone()),
    )?;
    assert!(
        platform.microstructure_model().venues().is_empty(),
        "premise: no delta has been admitted after the first sweep: {first_failures:?}"
    );

    // Batch two: eight further desk fills one hour later, re-measuring the
    // venue after the campaign opened; scored three days on.
    let t2 = t1.saturating_add(Duration::from_hours(1));
    manual.set(t2);
    platform.observe(vec![bar(t2, 100.0)]);
    fill_batch(&mut platform, 8, t2)?;
    platform.observe(tape_after(t2));
    let score2 = t2.saturating_add(Duration::from_days(3));
    manual.set(score2);
    platform.run_cycle(score2);
    platform.run_cycle(score2);
    assert!(
        platform.fill_scores().len() >= 18,
        "premise: LEARN did not score both batches: {}",
        platform.fill_scores().len()
    );

    // Sweep two concludes the campaign on the re-measured venue and the node
    // admits its delta through `research_pass`'s `round.admit_deltas` call.
    let t3 = score2.saturating_add(Duration::from_hours(1));
    manual.set(t3);
    let mut second_failures = Vec::new();
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &stop,
        &clock,
        0,
        None,
        Loops {
            research: Some(&mut research),
            ..Loops::default()
        },
        |outcome| second_failures.extend(outcome.side_failures.clone()),
    )?;
    let venue = platform.desk_venue().to_string();
    let admitted = platform
        .microstructure_delta(&venue, "qip-deepbrain")
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "the concluded delta did not reach the platform; side failures: {second_failures:?}"
            )
        });
    assert_eq!(admitted.venue.as_str(), venue);
    assert!(
        !second_failures
            .iter()
            .any(|line| line.contains("microstructure delta") && line.contains("not admitted")),
        "a delta refusal was reported: {second_failures:?}"
    );

    // The next LEARN folds the admitted delta into the tick/microstructure
    // model, which is the requirement's update half.
    let learned = t3.saturating_add(Duration::from_mins(5));
    manual.set(learned);
    platform.run_cycle(learned);
    let model = platform
        .microstructure_model()
        .venue(&venue)
        .unwrap_or_else(|| panic!("LEARN did not fold the admitted delta into the model"));
    assert!(
        model.fill_probability.is_some() || model.slippage.is_some() || model.impact.is_some(),
        "the folded delta left no estimate at the venue: {model:?}"
    );
    Ok(())
}
