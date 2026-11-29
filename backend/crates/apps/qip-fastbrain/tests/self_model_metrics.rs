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
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, Duration, SystemClock};
use qip_fastbrain::config::FastBrainConfig;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::health::{self, Request};
use qip_fastbrain::status::NodeStatus;
use qip_fastbrain::{node, roster};
use qip_financial::universe::Universe;
use qip_kernel::platform::{
    SELF_MODEL_BELOW_MINIMUM_SAMPLE, SELF_MODEL_PRIOR_SHARE, SELF_MODEL_RESOLVED_THESES,
};
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::BTreeMap;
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

#[test]
fn every_component_the_fast_brain_grades_has_its_uncertainty_reading_served_on_metrics() {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let started = clock.now();
    let config = PlatformConfig::default();
    let context = qip_core::Context::new(clock.clone(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles");
    let mut feed = Feed::synthetic(
        5,
        Duration::from_secs(60),
        started.saturating_sub(Duration::from_mins(30)),
    );

    let mut now = started;
    for _ in 0..12 {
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
        !expected.is_empty(),
        "premise: twelve synthetic steps graded no component"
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
}
