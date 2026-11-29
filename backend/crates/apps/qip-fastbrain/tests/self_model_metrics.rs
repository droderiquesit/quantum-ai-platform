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

/// Steps the node runs before the reading is asked for.
const STEPS: usize = 40;

#[test]
fn every_component_the_fast_brain_grades_has_its_uncertainty_reading_served_on_metrics() {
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

    let mut now = started;
    for _ in 0..STEPS {
        node::step(&mut platform, &mut feed, now, Duration::from_secs(600))
            .expect("the node steps");
        now = now.saturating_add(Duration::from_secs(60));
    }

    // The premise: the node's own cycles put components on the self-model.
    // Read from the estimates, not from the reading under test.
    let expected: BTreeMap<String, usize> = platform
        .self_model()
        .iter()
        .map(|(key, estimate)| (key.to_string(), estimate.sample_count()))
        .collect();
    assert!(
        expected.values().any(|n| *n > 0),
        "premise: the synthetic steps graded no component: {expected:?}"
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
