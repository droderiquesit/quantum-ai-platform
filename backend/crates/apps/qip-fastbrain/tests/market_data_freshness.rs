//! R12-OBS-7123: the fast brain records market-data age from its observe
//! instant minus the latest tick's event instant and evaluates the
//! `market-data-freshness` objective there.
//!
//! On the committed synthetic feed the age is one cadence's publication delay
//! once R12-TICK-2074's delay lands; a stalled feed's age keeps growing and
//! breaches the 1000 ms ceiling. This test drives the real fast-brain step over
//! a replay feed: one fresh tick is observed, the feed then delivers nothing,
//! and the next cycle's observation of the same retained tick breaches.
//!
//! Mutation: drop the `latest_tick_at` recording in `node::step_with` (the
//! stalled reading is absent); record the age as zero (the stalled reading is
//! fresh); or change `market_data_freshness_path`'s ceiling above 5000 ms (the
//! breach assertion fails).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::{Clock, Context, Decimal, Duration, ManualClock, SystemClock, Timestamp};
use qip_fastbrain::config::FastBrainConfig;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_financial::quality::DataQuality;
use qip_financial::universe::Universe;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::{Platform, PlatformConfig};
use qip_market::quote::Tick;
use qip_market_ingestion::ReplayAdapter;
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::critical_paths::evaluate_fastbrain;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::LimitSet;
use std::path::PathBuf;
use std::sync::Arc;

fn committed_universe() -> Universe {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../data/datasets/universe.json");
    let text = std::fs::read_to_string(&path).expect("the committed catalogue reads");
    qip_financial::catalogue::load(&text, SystemClock.now())
        .expect("the committed catalogue loads")
        .universe
}

fn status<'a>(
    statuses: &'a [qip_observability::SloStatus],
    name: &str,
) -> &'a qip_observability::SloStatus {
    statuses
        .iter()
        .find(|status| status.slo.name == name)
        .unwrap_or_else(|| panic!("{name} is not evaluated by the fast brain"))
}

#[test]
fn a_fresh_tick_is_measured_and_a_stalled_feed_breaches_the_fast_brains_market_data_freshness()
-> Result<()> {
    let start = Timestamp::from_secs(1_760_000_000);
    let config = PlatformConfig::default();
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let context = Context::new(clock, config.seed);
    let universe = committed_universe();
    let object_id = universe
        .by_symbol("VNTG")
        .into_iter()
        .next()
        .expect("the committed catalogue names VNTG")
        .object_id
        .clone();
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    let metrics = platform.telemetry().metrics.clone();
    let objective = labels([("objective", "market-data-freshness")]);

    // Premise: before any step the fast brain has evaluated nothing, so the
    // objective reads unmeasured rather than met.
    assert!(
        !status(
            &evaluate_fastbrain(&metrics.snapshot()),
            "market-data-freshness"
        )
        .is_observed(),
        "premise: an unstepped fast brain has measured no market-data age"
    );

    // One fast-brain cadence of publication delay, as owner decision 8 lays
    // down on the synthetic feed: the tick happened at `start` and was
    // captured 100 ms later. The age must measure from the event instant, so
    // the delay counts; measuring from the capture instant would hide it.
    let delay = Duration::from_millis(100);
    let tick = Tick {
        object_id,
        venue: "XNYS".to_string(),
        at: start,
        capture_time: start.saturating_add(delay),
        sequence: Some(1),
        price: Decimal::from_int(100),
        volume: Decimal::ZERO,
        quality: DataQuality::default(),
    };
    let mut feed = Feed::Replay(Box::new(ReplayAdapter::from_records(
        "stalled-feed",
        vec![SensedRecord::Tick(tick)],
    )));
    let mut sensing = SensePath::new(&platform)?;

    let observed_at = start.saturating_add(delay);
    let fresh = node::step_with(
        &mut sensing,
        &mut platform,
        &mut feed,
        observed_at,
        MAXIMUM_BUDGET,
    )?;
    assert_eq!(fresh.observed, 1, "premise: the replay tick was observed");
    assert_eq!(
        platform.latest_tick_at(),
        Some(start),
        "premise: the platform retained the tick's event instant"
    );
    let snapshot = metrics.snapshot();
    let histogram = snapshot
        .histogram(names::FASTBRAIN_MARKET_DATA_AGE_MS, &labels([]))
        .expect("the fast brain recorded its market-data age series");
    assert_eq!(histogram.count, 1);
    assert!(
        (histogram.max - 100.0).abs() < 1e-9,
        "the 100 ms publication delay did not count: {}",
        histogram.max
    );
    assert_eq!(
        snapshot.gauge(names::SLO_OBSERVATIONS, &objective),
        Some(1.0),
        "the fast brain evaluated the objective once"
    );
    let evaluated = evaluate_fastbrain(&snapshot);
    let fresh_status = status(&evaluated, "market-data-freshness");
    assert!(fresh_status.is_observed());
    assert!(
        fresh_status.is_met,
        "the fresh premise stayed inside the ceiling"
    );

    // The feed has no more records. Five seconds later the same retained tick
    // is five seconds old, well past the objective's 1000 ms ceiling.
    let stalled_at = observed_at.saturating_add(Duration::from_secs(5));
    let stalled = node::step_with(
        &mut sensing,
        &mut platform,
        &mut feed,
        stalled_at,
        MAXIMUM_BUDGET,
    )?;
    assert_eq!(
        stalled.observed, 0,
        "premise: the stalled feed delivered nothing"
    );
    let snapshot = metrics.snapshot();
    let histogram = snapshot
        .histogram(names::FASTBRAIN_MARKET_DATA_AGE_MS, &labels([]))
        .expect("the age series survives the stalled cycle");
    assert_eq!(
        histogram.count, 2,
        "the stalled cycle recorded a second age"
    );
    assert!(
        histogram.max >= 5_000.0,
        "the stalled age did not reach five seconds: {}",
        histogram.max
    );
    assert_eq!(
        snapshot.gauge(names::SLO_OBSERVATIONS, &objective),
        Some(2.0),
        "the stalled cycle added a second objective reading"
    );
    let evaluated = evaluate_fastbrain(&snapshot);
    let stalled_status = status(&evaluated, "market-data-freshness");
    assert_eq!(stalled_status.observations, 2);
    assert!(
        !stalled_status.is_met,
        "a five-second-old tick was reported inside the 1000 ms ceiling"
    );
    assert!(
        stalled_status.budget_consumed > 1.0,
        "the objective missed but consumed no budget"
    );
    assert!(
        snapshot
            .gauge(names::SLO_BUDGET_CONSUMED, &objective)
            .is_some_and(|budget| budget > 1.0),
        "the recorded budget gauge did not show the miss"
    );
    Ok(())
}

#[test]
fn on_the_committed_synthetic_feed_the_fast_brain_measures_market_data_age_each_cycle() -> Result<()>
{
    let start = Timestamp::from_secs(1_760_000_000);
    let config = PlatformConfig::default();
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start));
    let context = Context::new(clock, config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        committed_universe(),
        LimitSet::conservative_default(),
    )?;
    let metrics = platform.telemetry().metrics.clone();
    let mut feed = Feed::synthetic(
        FastBrainConfig::default().seed,
        Duration::from_millis(100),
        start,
    );
    let mut sensing = SensePath::new(&platform)?;
    let mut now = start;
    for _ in 0..5 {
        now = now.saturating_add(Duration::from_millis(100));
        node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)?;
    }
    let snapshot = metrics.snapshot();
    let histogram = snapshot
        .histogram(names::FASTBRAIN_MARKET_DATA_AGE_MS, &labels([]))
        .expect("the committed synthetic feed recorded no market-data age");
    assert_eq!(histogram.count, 5, "one age per fast-brain cycle");
    assert!(
        histogram.max <= 1000.0,
        "the committed synthetic feed breached 1000 ms: {}",
        histogram.max
    );
    let evaluated = evaluate_fastbrain(&snapshot);
    let status = status(&evaluated, "market-data-freshness");
    assert_eq!(status.observations, 5);
    assert!(status.is_met);
    Ok(())
}
