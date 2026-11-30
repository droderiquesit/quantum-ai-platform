//! The fast brain's memory, bounded beyond the event log (the orchestrator's
//! task 2 after decision 27, recorded under decision 9 of
//! `docs/blueprint/owner-decisions-2026-11-28.md`), on the path a deployed
//! fast brain runs: `node::step_with` over `Feed::synthetic` at the
//! committed seed and cadence, from an in-session start, where the panel is
//! convened on every cycle.
//!
//! With the log ceiling of ADR 0748 in place, resident memory still grew by
//! about 185 KB a cycle. A heap profile (valgrind massif, 1,500 cycles) put
//! that growth on two structures, each a second copy of something already
//! bounded or already answered:
//! - the organisation's `AuditTrail`, every agent run's record with its
//!   brief and finding, which is also journaled to the bounded log;
//! - each federation member's `forecasts` map. Propositions carry the cycle
//!   they were asked in, a resolution removed the view and left its
//!   forecast, and so every cycle added a forecast per member for ever.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_agents::governance::AUDIT_TRAIL_CAPACITY;
use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_fastbrain::config::{DEFAULT_CYCLE_INTERVAL, FastBrainConfig, MEMORY_LOG_CEILING_BYTES};
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::path::PathBuf;
use std::sync::Arc;

/// 15:00 UTC, inside the synthetic session: the panel is first convened at
/// cycle 620 and then on every cycle.
const START_SECS: i64 = 1_764_342_000;

/// Enough convenings to take the trail past its drain point (1.25 times
/// `AUDIT_TRAIL_CAPACITY` runs, about 43 convenings of the 30-member panel)
/// and enough resolved propositions to read the federation's invariant on.
const CYCLES: u64 = 760;

#[test]
fn the_audit_trail_and_the_federations_forecasts_stay_bounded_on_the_committed_path() {
    let start = Timestamp::from_secs(START_SECS);
    let manual = Arc::new(ManualClock::new(start));
    let clock: Arc<dyn Clock> = manual.clone();
    let config = PlatformConfig::default();
    let context = qip_core::Context::new(clock, config.seed);
    let catalogue =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../data/datasets/universe.json");
    let text = std::fs::read_to_string(&catalogue).expect("the committed catalogue reads");
    let universe = qip_financial::catalogue::load(&text, SystemClock.now())
        .expect("the committed catalogue loads")
        .universe;
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles");
    // As `main.rs` installs it on the committed `memory` store.
    platform
        .bound_memory_log(MEMORY_LOG_CEILING_BYTES)
        .expect("the ceiling installs");
    let mut feed = Feed::synthetic(
        FastBrainConfig::default().seed,
        DEFAULT_CYCLE_INTERVAL,
        start,
    );
    let mut sensing = SensePath::new(&platform).expect("the sense path opens");
    let mut most_held = 0usize;
    for n in 1..=CYCLES {
        let now = start.saturating_add(Duration::from_nanos(
            DEFAULT_CYCLE_INTERVAL.as_nanos() * n as i64,
        ));
        manual.set(now);
        node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)
            .expect("a step runs");
        most_held = most_held.max(platform.organisation().audit().len());
    }

    // The audit trail: premise, more runs than the trail may hold.
    let trail = platform.organisation().audit();
    let ceiling = AUDIT_TRAIL_CAPACITY + AUDIT_TRAIL_CAPACITY / 4;
    assert!(
        trail.totals().runs > ceiling as u64,
        "premise: {} agent runs, not more than the {ceiling} the trail may hold",
        trail.totals().runs
    );
    assert!(
        most_held <= ceiling,
        "the audit trail held {most_held} runs after {} were made, past its {ceiling}",
        trail.totals().runs
    );
    // The totals still count every run, not only those held.
    assert!(
        trail.totals().runs > trail.len() as u64,
        "the trail's totals count only the runs it holds"
    );

    // The federation: premise, members have formed views and had some
    // resolved, so the invariant below is read on a federation that has
    // both added and removed.
    let held = platform.federation().federation().held();
    assert!(
        held.scored > 0 && held.forecasts > 0,
        "premise: no resolved view ({}) or no held forecast ({})",
        held.scored,
        held.forecasts
    );
    assert_eq!(
        held.forecasts, held.views,
        "members hold {} forecasts for {} current views, after {} resolutions: a resolution \
         left its forecast behind",
        held.forecasts, held.views, held.scored
    );
}
