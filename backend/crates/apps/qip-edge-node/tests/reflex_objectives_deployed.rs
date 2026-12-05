//! Which reflex objectives a node measures on what it is deployed with
//! (R12-OBS-9159).
//!
//! `tests/pass.rs` proves each of the six reflex objectives is measured once
//! its recording site is reached, and it reaches them by seeding the venue's
//! book by hand and deploying a strategy of its own. A deployed node has
//! neither: the committed template gives it the simulated venue, an empty
//! strategy plan and no market source. So those tests say the wiring works
//! and say nothing about what a node started from the template records.
//!
//! This suite says it. The cell is built by `qip_edge_node::cell_configuration`
//! and `assemble`, as `main.rs` builds it, with nothing seeded and no strategy
//! deployed, and metered passes are run through `PassMeter` and `run_pass`
//! as the scheduler runs them. The reading is asserted both ways: which
//! objectives are measured, and which stay unmeasured and why. It is a
//! statement of the present truth, written to fail when the truth changes,
//! so a market source or a strategy plan wired into the node later moves an
//! objective from one list to the other in a reviewed change.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::venue::VenueId;
use qip_core::SystemClock;
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_edge::pressure::JournalPressure;
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::feed::SimulatedFeed;
use qip_edge_node::gateway::SimulatedGateway;
use qip_edge_node::pass::{PassMeter, PassOutcome, PassStats, run_pass};
use qip_edge_node::quote_limits::VenueQuoteLimits;
use qip_edge_node::{NodeAssembly, assemble};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_observability::metrics::{labels, names};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Every reflex objective `slo::default_slos` declares for the edge node.
const REFLEX: [&str; 6] = [
    "decision-latency-p99",
    "decision-latency-p99.9",
    "venue-round-trip-time-p99",
    "stale-book-age-max",
    "risk-gate-latency-p99",
    "dropped-feed-messages-zero",
];

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn venue() -> VenueId {
    VenueId::new("XNYS")
}

/// The node as `main.rs` assembles it: the library's own configuration, the
/// simulated venue, the simulated feed attached. Nothing seeded, no strategy.
fn deployed_node() -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    let config = qip_edge_node::cell_configuration(
        "newyork-1",
        "us-east4",
        &[venue()],
        &VenueQuoteLimits::default(),
    )?;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    let mut node = assemble(config, features, Arc::new(SystemClock), allocation, None)?;
    let gateway = SimulatedGateway::new(venue(), 7, t(0))?;
    let feed = SimulatedFeed::new(venue());
    feed.attach(&mut node.cell)?;
    Ok((node, gateway, feed))
}

/// Each reflex objective's observation count, as the node's scrape
/// evaluates it.
fn observations(node: &NodeAssembly) -> BTreeMap<&'static str, f64> {
    let registry = node.scrape_registry();
    let _ = qip_edge_node::telemetry::respond(b"GET /metrics HTTP/1.1\r\n\r\n", registry, "{}");
    let snapshot = registry.snapshot();
    REFLEX
        .iter()
        .map(|name| {
            let seen = snapshot
                .gauge(names::SLO_OBSERVATIONS, &labels([("objective", *name)]))
                .unwrap_or(f64::NAN);
            (*name, seen)
        })
        .collect()
}

/// On what a node is deployed with, three reflex objectives are measured:
/// the two decision-latency objectives, once per metered pass, and
/// `stale-book-age-max`, once per pass for the venue the feed attached,
/// whose heartbeat the pass stamps even when the venue lists no instrument.
/// The other three are evaluated on every scrape and read zero
/// observations, each for a reason this test names:
///
/// - `venue-round-trip-time-p99` and `risk-gate-latency-p99` are recorded
///   when an order is priced and answered, and a node with no strategy plan
///   places none;
/// - `dropped-feed-messages-zero` is recorded per message the sequencer
///   releases, and a simulated venue nobody feeds a market publishes none.
///
/// A reading of zero observations is not a met objective. Anything that
/// reports these three as healthy from a node started this way is reporting
/// silence.
///
/// Mutations: delete the `EDGE_DECISION_LATENCY_MS` recording site in
/// `PassMeter::measure`, or the `book_age` call in `Cell::work` (the measured
/// half fails); record `feed_messages` for a frame that released nothing
/// (the unmeasured half fails, which is the point: the list moves only in a
/// change that says so).
#[test]
fn a_node_started_from_the_template_measures_three_reflex_objectives_and_leaves_three_unmeasured()
-> Result<()> {
    let (mut node, mut gateway, mut feed) = deployed_node()?;
    let before = observations(&node);
    for name in REFLEX {
        assert!(
            before[name].abs() < f64::EPSILON,
            "premise: before any pass {name} is evaluated and reads no observation: {before:?}"
        );
    }
    assert!(
        node.cell.deployed_strategies().is_empty(),
        "premise: the node holds no strategy, as with an empty plan"
    );

    let registry = Arc::clone(node.scrape_registry());
    let meter = PassMeter::new(registry, std::time::Duration::from_secs(2))?;
    let mut stats = PassStats::default();
    const PASSES: i64 = 5;
    for i in 0..PASSES {
        // The decision loop hands the cell its spool reading before every
        // pass (`Scheduler::apply_pressure`); a wired cell nobody feeds stays
        // halted and would run no pass at all.
        node.cell
            .apply_journal_pressure(JournalPressure::Normal, t(10 + i))?;
        let ran = meter.measure(|| {
            run_pass(
                &mut node.cell,
                &mut gateway,
                &mut feed,
                None,
                &mut stats,
                t(10 + i),
            )
        })?;
        assert!(
            matches!(ran, PassOutcome::Ran { .. }),
            "premise: the pass ran: {ran:?}"
        );
    }
    assert_eq!(feed.tracked(), 0, "premise: the venue listed no instrument");
    assert_eq!(stats.orders, 0, "premise: no order was placed");

    let after = observations(&node);
    for measured in [
        "decision-latency-p99",
        "decision-latency-p99.9",
        "stale-book-age-max",
    ] {
        assert!(
            after[measured] >= PASSES as f64,
            "{measured} read {} observation(s) after {PASSES} metered passes",
            after[measured]
        );
    }
    for unmeasured in [
        "venue-round-trip-time-p99",
        "risk-gate-latency-p99",
        "dropped-feed-messages-zero",
    ] {
        assert!(
            after[unmeasured].abs() < f64::EPSILON,
            "{unmeasured} read {} observation(s) on a node with no market and no strategy: \
             something now feeds it. Move it to the measured list, with the reason, and \
             correct the R12-OBS-9159 record",
            after[unmeasured]
        );
    }
    Ok(())
}
