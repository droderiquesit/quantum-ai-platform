//! R12-WORLD-9035, R12-TICK-3096, R12-TICK-7199, R12-CONTRACT-6110: does the
//! shipped fast brain, fed by `Feed::synthetic` on committed configuration,
//! grow the cycle's future tree?
//!
//! It does not, and this test records that in those words and pins why, so the
//! record cannot drift from the tree. `Platform::tend_futures` makes a driver
//! of each held world event that has a direction, is knowable, and whose
//! subject is an instrument with bars. The synthetic feed's directed events
//! name entities (`ent-northwind`), never instruments, so `tend_futures` finds
//! no driver on any cycle: no tree is grown, none is observed, no branch is
//! flagged `beyond_history`, none is journaled, and no branch reached its
//! horizon.
//!
//! The converse is asserted too (a directed event on an instrument with bars
//! does grow and journal a tree), in the kernel's
//! `the_cycle_grows_a_future_tree_partitioned_by_event_class_and_the_next_bars_prune_it`,
//! so this is a statement about the feed and not about the tree.
//!
//! The day the feed's events name instruments, or a mapping from entity to
//! instrument exists, the first assertion below fails and says what to do:
//! replace this record with the composition-root tests the four rows ask for.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_events::Topic;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn the_default_synthetic_feed_grows_no_future_tree_because_its_directed_events_name_entities_not_instruments()
-> Result<()> {
    let start = Timestamp::from_civil(2026, 10, 5).saturating_add(Duration::from_hours(14));
    let step = Duration::from_mins(5);
    let manual = Arc::new(ManualClock::new(start));
    let clock: Arc<dyn Clock> = manual.clone();
    let config = PlatformConfig::default();
    let context = qip_core::Context::new(clock, config.seed);
    let catalogue =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../data/datasets/universe.json");
    let text = std::fs::read_to_string(&catalogue)
        .map_err(|error| qip_core::error::Error::io(format!("the catalogue: {error}")))?;
    let universe = qip_financial::catalogue::load(&text, SystemClock.now())?.universe;
    let instruments: Vec<String> = ["VNTG", "NWSC", "KSTL", "MRDN"]
        .iter()
        .flat_map(|symbol| universe.by_symbol(symbol))
        .map(|object| object.object_id.to_string())
        .collect();
    let platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    let mut platform = node::assemble_lattice(platform);
    let mut feed = Feed::synthetic(7, step, start);
    let mut sensing = SensePath::new(&platform)?;
    let mut ever_grown = 0usize;
    // Past the first directed release the feed publishes (about 27 hours in).
    for n in 1..=360i64 {
        let now = start.saturating_add(Duration::from_nanos(step.as_nanos() * n));
        manual.set(now);
        node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)?;
        if platform.future_tree().is_some() {
            ever_grown += 1;
        }
    }

    // Premise: the feed did publish directed, knowable world events, so an
    // empty result is the subjects and not a feed that said nothing.
    let directed: Vec<_> = platform
        .market_events()
        .iter()
        .filter(|e| e.direction != 0.0)
        .collect();
    assert!(
        directed.len() >= 3,
        "premise: the feed published directed world events, got {}",
        directed.len()
    );
    assert!(
        !instruments.is_empty(),
        "premise: the catalogue names the instruments"
    );
    let on_instruments = directed
        .iter()
        .filter(|e| instruments.contains(&e.subject))
        .count();
    assert_eq!(
        on_instruments, 0,
        "a directed synthetic event now names an instrument: tend_futures can grow a tree on \
         the shipped feed, so replace this record with the composition-root tests of \
         R12-TICK-3096, R12-TICK-7199 and R12-CONTRACT-6110"
    );
    assert!(
        directed.iter().all(|e| e.subject.starts_with("ent-")),
        "the directed events name entities"
    );

    // The recorded finding, in the words the rows ask for.
    assert_eq!(ever_grown, 0, "Feed::synthetic grows no future tree");
    assert!(platform.future_tree().is_none());
    assert!(
        platform.world_branches_by_family().is_none(),
        "no branch exists to reach its horizon, to be beyond_history, or to be journaled"
    );
    let journaled = platform
        .event_log()
        .by_topic(Topic::WorldModelUpdated)
        .into_iter()
        .filter(|e| {
            e.idempotency_key
                .as_deref()
                .is_some_and(|k| k.starts_with("future-tree:"))
        })
        .count();
    assert_eq!(journaled, 0, "no future-tree record was journaled");
    Ok(())
}
