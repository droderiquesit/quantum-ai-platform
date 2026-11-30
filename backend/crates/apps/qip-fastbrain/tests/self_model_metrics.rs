//! The self-model's uncertainty reading, as a deployed surface serves it
//! (R12-WORLD-3036, owner decision 2 of 2026-11-28).
//!
//! Until this test the reading reached two places: `qip-api`'s
//! `/cognition/self-model`, which on committed configuration reads a platform
//! with no feed and so serves an empty components list, and the fast brain's
//! in-memory journal, which no deployed surface reads. The fast brain runs
//! cycles on the synthetic feed, and its health server's `/metrics` serves the
//! platform's own registry; this drives the node's own step and asks that
//! surface, so a reading that stops reaching it fails here.
//!
//! Both tests assemble on the committed catalogue, read the way `main.rs`'s
//! `load_universe` reads it: until 2026-11-29 the first assembled on
//! `Universe::new()`, which that root refuses to start on, so it proved a
//! reading on a platform no deployed fast brain could be.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, Duration, SystemClock};
use qip_fastbrain::config::FastBrainConfig;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::health::{self, Request};
use qip_fastbrain::status::NodeStatus;
use qip_fastbrain::{node, roster};
use qip_kernel::platform::{
    SELF_MODEL_BELOW_MINIMUM_SAMPLE, SELF_MODEL_PRIOR_SHARE, SELF_MODEL_RESOLVED_THESES,
};
use qip_kernel::{Platform, PlatformConfig};
use qip_learning_engine::self_model::BoundaryReading;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// The prior's pseudo-observations, restated here rather than read from the
/// crate: the test checks the arithmetic the owner decision states,
/// `4 / (4 + n)`, not whatever the constant became.
const PSEUDO_COUNTS: f64 = 4.0;
/// The minimum sample the owner decision names, restated for the same reason.
const MINIMUM_SAMPLE: usize = 10;

/// Every `name{component="..."} value` line in a Prometheus exposition, by
/// component. Parsed from the served text, not looked up in the registry the
/// recording wrote to, so a series the surface does not serve is absent here.
fn served(exposition: &str, name: &str) -> BTreeMap<String, f64> {
    let prefix = format!("{name}{{component=\"");
    exposition
        .lines()
        .filter_map(|line| line.strip_prefix(&prefix))
        .map(|rest| {
            let (component, value) = rest.split_once("\"} ").expect("a labelled gauge line");
            (
                component.to_string(),
                value.trim().parse::<f64>().expect("a numeric gauge"),
            )
        })
        .collect()
}

/// The committed catalogue, read the way `main.rs`'s `load_universe` reads
/// the file `QIP_UNIVERSE_PATH` names: `Universe::new()` is the universe that
/// root refuses to start on, so a reading taken on it is a reading no
/// deployed fast brain could serve.
fn committed_platform(clock: Arc<dyn Clock>) -> Platform {
    let universe = committed_universe(clock.now());
    let config = PlatformConfig::default();
    let context = qip_core::Context::new(clock, config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles on the committed catalogue")
}

/// The committed catalogue itself.
fn committed_universe(now: qip_core::Timestamp) -> qip_financial::universe::Universe {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../data/datasets/universe.json");
    let text = std::fs::read_to_string(&path).expect("the committed catalogue reads");
    qip_financial::catalogue::load(&text, now)
        .expect("the committed catalogue loads")
        .universe
}

/// The node's committed feed and platform, as `main.rs` opens them on
/// `FastBrainConfig::default()`: `Feed::open` with no live, connector, replay
/// or tape source (every committed deployment), the committed seed and cycle
/// interval, and the platform on the committed catalogue, on a `ManualClock`
/// the test moves one cycle interval per step where `node::run` reads the
/// wall clock.
fn committed_node(
    started: qip_core::Timestamp,
) -> (FastBrainConfig, Feed, Platform, Arc<qip_core::ManualClock>) {
    let config = FastBrainConfig::default();
    assert_eq!(
        (config.seed, config.cycle_interval),
        (20_260_822, Duration::from_millis(100)),
        "premise: the fast brain's committed seed and cadence"
    );
    let platform_config = PlatformConfig::default();
    let registrations = platform_config
        .registration_registry()
        .expect("the shipped registry");
    let feed = Feed::open(
        None,
        None,
        None,
        None,
        &registrations,
        config.seed,
        config.cycle_interval,
        started,
    )
    .expect("the committed feed opens");
    let clock = Arc::new(qip_core::ManualClock::new(started));
    let context = qip_core::Context::new(clock.clone(), platform_config.seed);
    let platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        committed_universe(started),
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles on the committed catalogue");
    (config, feed, platform, clock)
}

/// How far before the first thesis's horizon the fast-forward stops and the
/// node steps again: long enough for the second bars the settlement reads to
/// arrive before the horizon.
const RESUME_BEFORE_HORIZON: Duration = Duration::from_secs(40);

/// The failure this guards (reader's refutation of round 2, 2026-11-29): the
/// served reading was proven on `Feed::synthetic(5, 60 s)`, a feed no
/// deployed fast brain opens, and every component it graded was a
/// world-model member, which REASON's `Platform::synthesise` never weighs.
/// So nothing showed that a detector or panel analyst whose evidence REASON
/// scales was graded on the node's own feed and served.
///
/// Driven on the committed feed through `node::step_with` over one
/// `SensePath`. The first thesis on the committed seed forms some 750 steps
/// in, a `volatility_shift` thesis whose horizon is twenty days. Twenty days
/// at 100 ms is some seventeen million cycles, so the feed alone is polled
/// across them (its records discarded) to [`RESUME_BEFORE_HORIZON`] before
/// that horizon, the way `tests/world_reaction.rs` fast-forwards, and the
/// node steps again until the thesis settles. That is the one departure from
/// a deployed node, which would cycle throughout; it is said here because a
/// deployed node on committed configuration does not live twenty days
/// (`tests/world_reaction.rs` records the memory growth that kills it).
///
/// Mutation: `Platform::components_of` charges no detector (its
/// `ComponentKey::detector` entry removed) -- the detector the thesis was
/// formed under is never graded, and is not served.
#[test]
fn every_component_the_fast_brain_grades_has_its_uncertainty_reading_served_on_metrics() {
    use qip_kernel::bus_bridge::SensePath;
    use qip_learning_engine::self_model::ComponentKey;
    let started = qip_core::Timestamp::from_civil(2026, 10, 1);
    let (config, mut feed, mut platform, clock) = committed_node(started);
    let mut sensing = SensePath::new(&platform).expect("a sense path");
    let mut now = started;
    let mut step = |platform: &mut Platform, feed: &mut Feed, now: &mut qip_core::Timestamp| {
        *now = now.saturating_add(config.cycle_interval);
        clock.set(*now);
        node::step_with(&mut sensing, platform, feed, *now, config.cycle_budget)
            .expect("the node steps");
    };

    // Step until the node forms its first thesis.
    let mut first = None;
    for _ in 0..2_000 {
        step(&mut platform, &mut feed, &mut now);
        first = platform
            .predictions()
            .iter()
            .find_map(|prediction| prediction.claim.clone());
        if first.is_some() {
            break;
        }
    }
    let first = first.expect("premise: the committed feed formed a thesis in 2,000 steps");
    let detector = ComponentKey::detector(first.class.as_str()).expect("a detector key");
    assert!(
        platform
            .self_model()
            .iter()
            .all(|(key, _)| *key != detector),
        "premise: the detector {detector} is ungraded before its thesis resolves"
    );

    // The feed alone, to just before the horizon; then the node again.
    let resume = first.resolves_at.saturating_sub(RESUME_BEFORE_HORIZON);
    while now.saturating_add(Duration::from_secs(1)) <= resume {
        now = now.saturating_add(Duration::from_secs(1));
        feed.poll(now, &mut |_| Ok(())).expect("the feed polls");
    }
    clock.set(now);
    let graded = |platform: &Platform| {
        platform
            .self_model()
            .iter()
            .any(|(key, estimate)| *key == detector && estimate.sample_count() > 0)
    };
    for _ in 0..1_000 {
        step(&mut platform, &mut feed, &mut now);
        if graded(&platform) {
            break;
        }
    }
    assert!(
        graded(&platform),
        "the detector {detector} the first thesis was formed under was not graded by {now:?}, \
         its horizon {:?}",
        first.resolves_at
    );

    // The premise: the node's own cycles put components on the self-model.
    // Read from the estimates, not from the reading under test.
    let expected: BTreeMap<String, usize> = platform
        .self_model()
        .iter()
        .map(|(key, estimate)| (key.to_string(), estimate.sample_count()))
        .collect();
    // Components REASON weighs: the detector the thesis was formed under and
    // the panel's analysts, graded on this run.
    let weighed: Vec<&String> = expected
        .iter()
        .filter(|(key, n)| **n > 0 && (key.starts_with("detector:") || key.starts_with("analyst:")))
        .map(|(key, _)| key)
        .collect();
    assert!(
        weighed.contains(&&detector.to_string())
            && weighed.iter().any(|k| k.starts_with("analyst:")),
        "premise: the detector and at least one analyst REASON weighs are graded: {weighed:?}"
    );
    // Both sides of the minimum sample, so the below-minimum flag is checked
    // as a flag that reads 1 and a flag that reads 0, on the same scrape. A
    // run where every component sat on one side would pass a flag that was
    // a constant.
    let below_premise = expected.values().filter(|n| **n < MINIMUM_SAMPLE).count();
    let above_premise = expected.values().filter(|n| **n >= MINIMUM_SAMPLE).count();
    assert!(
        below_premise > 0 && above_premise > 0,
        "premise: components on both sides of the minimum sample, read {below_premise} below \
         and {above_premise} at or above: {expected:?}"
    );

    // The surface the deployed binary serves, over the registry it serves.
    let cleared = roster::clear(started).expect("the deployed roster clears its own check");
    let status = NodeStatus::opening(
        &cleared,
        &FastBrainConfig::default(),
        "synthetic-exchange",
        false,
        started,
    )
    .with_metrics(platform.telemetry().metrics.clone());
    let request = Request::parse("GET /metrics", false).expect("a request line");
    let response = health::respond(&request, &status, now);
    assert_eq!(
        response.code, 200,
        "the scrape surface answered {}",
        response.body
    );

    let resolved = served(&response.body, SELF_MODEL_RESOLVED_THESES);
    let prior = served(&response.body, SELF_MODEL_PRIOR_SHARE);
    let below = served(&response.body, SELF_MODEL_BELOW_MINIMUM_SAMPLE);

    // Exactly the components the model holds: none missing, none extra.
    let components: Vec<&String> = expected.keys().collect();
    assert_eq!(
        resolved.keys().collect::<Vec<_>>(),
        components,
        "the served resolved-theses series are not exactly the graded components"
    );
    assert_eq!(prior.keys().collect::<Vec<_>>(), components, "prior share");
    assert_eq!(
        below.keys().collect::<Vec<_>>(),
        components,
        "below minimum"
    );

    // And each one says what the estimate behind it says.
    for (component, n) in &expected {
        assert_eq!(
            resolved[component], *n as f64,
            "{component}: resolved theses served"
        );
        let share = PSEUDO_COUNTS / (PSEUDO_COUNTS + *n as f64);
        assert!(
            (prior[component] - share).abs() < 1e-9,
            "{component}: prior share served {} where 4/(4+{n}) is {share}",
            prior[component]
        );
        let flag = if *n < MINIMUM_SAMPLE { 1.0 } else { 0.0 };
        assert_eq!(below[component], flag, "{component}: below minimum served");
    }
    // The components REASON weighs, served by name with their own counts.
    for component in &weighed {
        assert_eq!(
            resolved.get(*component).copied(),
            Some(expected[*component] as f64),
            "{component}, which REASON weighs, is not served with its graded count"
        );
    }
    let served_flags: Vec<f64> = below.values().copied().collect();
    assert!(
        served_flags.contains(&1.0) && served_flags.contains(&0.0),
        "the served below-minimum flags are not two-sided: {served_flags:?}"
    );
}

/// The committed catalogue's two instruments no committed feed serves: the
/// synthetic environment the fast brain runs on emits bars for the other four
/// and none for these.
const HLCX: &str = "OBJ00000000000000000HLCX";
const RSRC: &str = "OBJ00000000000000000RSRC";

/// The self-model's stale-area and capability-boundary readings, as the
/// deployed cycle takes them on committed configuration (owner decision 23
/// of 2026-11-29): the fast brain's own step, the committed catalogue, the
/// synthetic feed. The guard is evaluated on every cycle, so its healthy
/// reading has to be stated and true, or a guard that had silently stopped
/// reading would look the same as one with nothing to report.
///
/// The committed reading is: nothing is stale, because every series the feed
/// serves is fresh at every step; and HLCX and RSRC lie outside the
/// per-instrument boundary, because no committed feed serves either, while
/// every instrument the feed does serve lies inside.
///
/// Mutations: `observe_served_boundary` puts every universe instrument
/// inside -- HLCX reads inside; the stale-area filter in
/// `observe_own_health` keeps every input -- the stale set is not empty.
#[test]
fn on_committed_configuration_nothing_is_stale_and_the_two_unserved_instruments_are_outside() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let mut platform = committed_platform(clock.clone());
    // Read after assembly: the platform refuses a cycle dated before the
    // instant it assembled at.
    let started = clock.now();
    let mut feed = Feed::synthetic(
        5,
        Duration::from_secs(60),
        started.saturating_sub(Duration::from_mins(30)),
    );
    let universe: Vec<String> = committed_universe(started)
        .ids()
        .map(|id| id.as_str().to_string())
        .collect();
    assert!(
        universe.iter().any(|id| id == HLCX) && universe.iter().any(|id| id == RSRC),
        "premise: the committed catalogue holds HLCX and RSRC: {universe:?}"
    );
    let mut now = started;
    for step in 0..6 {
        node::step(&mut platform, &mut feed, now, Duration::from_secs(600))
            .expect("the node steps");
        let model = platform.self_model();
        assert!(
            model.stale_inputs().is_empty(),
            "step {step}: the committed feed read a stale area: {:?}",
            model.stale_inputs()
        );
        let served = model
            .served_instruments()
            .unwrap_or_else(|| panic!("step {step}: the cycle declared no instrument boundary"));
        assert!(
            !served.is_empty(),
            "premise: step {step}: the feed served an instrument"
        );
        for id in &universe {
            let expected = if id == HLCX || id == RSRC {
                BoundaryReading::Outside
            } else {
                BoundaryReading::Inside
            };
            assert_eq!(
                model.instrument_boundary_of(id),
                expected,
                "step {step}: {id} against the instrument boundary {served:?}"
            );
        }
        now = now.saturating_add(Duration::from_secs(60));
    }
}

/// A series whose second half is far more volatile than its first: the shape
/// the population stability index exists to catch. Day bars ending at `end`,
/// more of them than `FEATURE_STATISTICS_MIN_RETURNS` asks for.
fn shifted_day_bars(
    object_id: &str,
    count: usize,
    end: qip_core::Timestamp,
) -> Vec<qip_market_ingestion::adapter::SensedRecord> {
    use qip_core::Decimal;
    use qip_market::bar::{Bar, Interval};
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let scale = if i < count / 2 { 0.002 } else { 0.03 };
            let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * scale;
            let open = price;
            price *= 1.0 + noise;
            let at = end.saturating_sub(Duration::from_days((count - i) as i64));
            qip_market_ingestion::adapter::SensedRecord::Bar(Box::new(Bar {
                object_id: qip_core::ids::ObjectId::from_string(object_id.to_string()),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).expect("a price"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("a price"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("a price"),
                close: Decimal::from_f64(price).expect("a price"),
                volume: Decimal::from_int(1_000_000),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: qip_financial::quality::DataQuality::default(),
            }))
        })
        .collect()
}

/// The self-model's drift reading, as the deployed cycle takes it on
/// committed configuration (owner decision 23 of 2026-11-29, criterion 2):
/// the fast brain's feed opened the way `main.rs` opens it, on
/// `FastBrainConfig::default()`'s seed and 100 ms cycle interval, stepped
/// through `node::step_with` over one `SensePath` as `node::run` holds it.
///
/// The committed reading over the node's first steps is: nothing has
/// drifted, because no input the feed serves yet holds the
/// `FEATURE_STATISTICS_MIN_RETURNS` returns the measurement needs, so the
/// measurement the reading is fed from lists every served input as
/// unmeasured and finds no shift. That is stated against the measurement
/// itself, recomputed from the platform's price history, not against the
/// reading under test.
///
/// Then the fault, through the same step: an instrument of the committed
/// catalogue the feed does not serve (HLCX) is handed a series whose second
/// half is fifteen times as volatile as its first, and the next step reads
/// it drifted, at the index the measurement gives.
///
/// Mutation: the `observe_input_drift` call in `Platform::stage_understand`
/// deleted -- the shifted HLCX never reads drifted.
#[test]
fn on_committed_configuration_no_input_has_drifted_and_a_shifted_input_reads_drifted_through_the_step()
 {
    use qip_core::ManualClock;
    use qip_kernel::bus_bridge::SensePath;
    use qip_kernel::feature_statistics::measure;
    use qip_learning_engine::self_model::INPUT_DRIFT_PSI;

    let config = FastBrainConfig::default();
    assert_eq!(
        (config.seed, config.cycle_interval),
        (20_260_822, Duration::from_millis(100)),
        "premise: the fast brain's committed seed and cadence"
    );
    let started = qip_core::Timestamp::from_civil(2026, 10, 1);
    let platform_config = PlatformConfig::default();
    let registrations = platform_config
        .registration_registry()
        .expect("the shipped registry");
    let mut feed = Feed::open(
        None,
        None,
        None,
        None,
        &registrations,
        config.seed,
        config.cycle_interval,
        started,
    )
    .expect("the committed feed opens");
    let clock = Arc::new(ManualClock::new(started));
    let context = qip_core::Context::new(clock.clone(), platform_config.seed);
    let mut platform = Platform::new(
        platform_config,
        context,
        Telemetry::silent(),
        committed_universe(started),
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles on the committed catalogue");
    let mut sensing = SensePath::new(&platform).expect("a sense path");

    let mut now = started;
    for step in 0..30 {
        now = now.saturating_add(config.cycle_interval);
        clock.set(now);
        node::step_with(
            &mut sensing,
            &mut platform,
            &mut feed,
            now,
            config.cycle_budget,
        )
        .expect("the node steps");
        let measured = measure(platform.price_history(), 0, now);
        assert!(
            measured.instruments.is_empty() && measured.shifted.is_empty(),
            "step {step}: the committed reading moved: {} measured, {} shifted",
            measured.instruments.len(),
            measured.shifted.len()
        );
        assert_eq!(
            measured.unmeasured.len(),
            platform.price_history().len(),
            "step {step}: an input left the measurement silently"
        );
        assert!(
            platform.self_model().drifted_inputs().is_empty(),
            "step {step}: the committed feed read a drifted input: {:?}",
            platform.self_model().drifted_inputs()
        );
    }
    assert!(
        !platform.price_history().is_empty(),
        "premise: the steps put price history on the platform"
    );

    platform.observe(shifted_day_bars(HLCX, 260, now));
    now = now.saturating_add(config.cycle_interval);
    clock.set(now);
    node::step_with(
        &mut sensing,
        &mut platform,
        &mut feed,
        now,
        config.cycle_budget,
    )
    .expect("the node steps");
    let measured = measure(platform.price_history(), 0, now);
    let expected: BTreeMap<String, f64> = measured
        .shifted
        .iter()
        .map(|shift| {
            (
                shift.object_id.clone(),
                shift.drift.population_stability_index,
            )
        })
        .filter(|(_, index)| !index.is_finite() || *index >= INPUT_DRIFT_PSI)
        .collect();
    assert_eq!(
        expected.keys().collect::<Vec<_>>(),
        vec![HLCX],
        "premise: the measurement finds HLCX, and only HLCX, past the threshold: {expected:?}"
    );
    assert_eq!(
        platform.self_model().drifted_inputs(),
        &expected,
        "the step did not read the shifted input drifted at the measured index"
    );
}
