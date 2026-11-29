//! Decision 24 (`docs/blueprint/owner-decisions-2026-11-28.md`, under
//! decision 9), REASON's queue discipline, on the path a deployed fast
//! brain runs: `node::step_with` over `Feed::synthetic` at the committed seed
//! and cadence, `PlatformConfig::default()`, the committed universe and the
//! shipped limits.
//!
//! The failure this file exists to stop. REASON used to work the head of
//! the queue, and an opportunity leaves the queue only at its five-day time
//! to live. On this exact configuration the first opportunity, detected at
//! cycle 750, was asked and rejected on unchanged evidence on every one of
//! 2,251 consecutive cycles, and nothing queued behind it was ever asked.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_events::{EventFilter, Topic};
use qip_fastbrain::config::{DEFAULT_CYCLE_INTERVAL, FastBrainConfig};
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::queue_discipline::{QueueAction, QueueDiscipline};
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// Long enough for the first question (cycle 750, MRDN's VolatilityShift)
/// and the second (cycle 810, the same opportunity refreshed to MRDN's
/// LiquidityDeterioration) on this configuration; measured with the
/// committed probe on 2026-11-29.
const CYCLES: u64 = 900;

/// The probe's start, 2025-11-29 08:00 UTC.
const START_SECS: i64 = 1_764_403_200;

/// The committed fast brain, run `CYCLES` steps. Returns the platform and,
/// per cycle on which the panel was convened, the opportunity REASON asked.
fn run() -> (Platform, BTreeMap<u64, String>) {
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
    let mut feed = Feed::synthetic(
        FastBrainConfig::default().seed,
        DEFAULT_CYCLE_INTERVAL,
        start,
    );
    let mut sensing = SensePath::new(&platform).expect("the sense path opens");
    let mut asked = BTreeMap::new();
    for n in 1..=CYCLES {
        let now = start.saturating_add(Duration::from_nanos(
            DEFAULT_CYCLE_INTERVAL.as_nanos() * n as i64,
        ));
        manual.set(now);
        let outcome = node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)
            .expect("a step runs");
        let convened = outcome
            .report
            .stage(qip_kernel::Stage::Reason)
            .is_some_and(|reason| reason.detail.contains(" finding(s) from "));
        if convened
            && let Some(routing) = platform.reason_routing()
            && routing.cycle == outcome.report.cycle
        {
            asked.insert(outcome.report.cycle, routing.opportunity_id.clone());
        }
    }
    (platform, asked)
}

fn journal(platform: &Platform) -> Vec<QueueDiscipline> {
    platform
        .replay_journal(&EventFilter::new().topic(Topic::OpportunityRanked))
        .expect("the journal replays")
        .iter()
        .filter_map(|envelope| envelope.decode::<QueueDiscipline>().ok())
        .map(|decoded| decoded.body)
        .collect()
}

/// REASON declines the first question on its evidence and asks it again
/// only once DISCOVER refreshed it with different evidence, and the journal
/// alone reproduces which questions it was free to ask:
/// every cycle's question is one the journal shows as not declined at that
/// cycle, and every question asked and not approved is declined in the
/// journal on the cycle it was asked.
///
/// Mutation: restoring the head-only discipline (`next_question` returning
/// `Some(0)` whenever the queue is not empty) asks the first opportunity on
/// every cycle from 750, and the convened-cycle bound fails.
#[test]
fn reason_declines_a_question_on_unchanged_evidence_and_asks_the_next_one_and_the_journal_replays_it()
 {
    let (platform, asked) = run();
    let records = journal(&platform);

    // Premise: the panel was convened at all, and the first question is the
    // one the 2026-11-29 probe found holding the queue for 2,251 cycles.
    let (first_cycle, first) = asked.iter().next().expect("premise: REASON convened");
    assert_eq!(
        *first_cycle, 750,
        "premise: the first question is asked at cycle 750"
    );

    // The head-only discipline asked the panel on every cycle from 750
    // (151 times in this run). Under decision 24 the declined question is
    // asked again only after DISCOVER refreshed it with new evidence, so it
    // is asked more than once and far fewer times than that.
    assert!(
        asked.len() >= 2,
        "REASON never asked the declined question again on refreshed evidence: {asked:?}"
    );
    assert!(
        records.iter().any(|r| r.action == QueueAction::Refreshed),
        "no refresh is journaled, so the second question was not asked on new evidence"
    );
    assert!(
        (asked.len() as u64) < (CYCLES - first_cycle) / 2,
        "REASON was convened on {} of the {} cycles after the first question: a declined \
         question is being asked again",
        asked.len(),
        CYCLES - first_cycle + 1
    );

    // Replay: walk the cycles in order, applying the journal's declines and
    // refreshes as they were written, and check each question against it.
    let mut declined: BTreeSet<String> = BTreeSet::new();
    let mut by_cycle: BTreeMap<u64, Vec<&QueueDiscipline>> = BTreeMap::new();
    for record in &records {
        by_cycle.entry(record.cycle).or_default().push(record);
    }
    let first_decline = records
        .iter()
        .find(|r| r.action == QueueAction::Declined)
        .expect("no decline is journaled for a question REASON did not approve");
    assert_eq!(
        (&first_decline.opportunity_id, first_decline.cycle),
        (first, *first_cycle),
        "the first question was not declined on the cycle it was asked"
    );
    assert!(
        !first_decline.evidence.is_empty(),
        "the decline does not carry the evidence it was declined on"
    );
    for cycle in 1..=CYCLES {
        let records = by_cycle.get(&cycle).cloned().unwrap_or_default();
        // DISCOVER runs before REASON, so a refresh written this cycle
        // frees the question before it is asked.
        for record in records
            .iter()
            .filter(|r| r.action == QueueAction::Refreshed)
        {
            declined.remove(&record.opportunity_id);
        }
        if let Some(id) = asked.get(&cycle) {
            assert!(
                !declined.contains(id),
                "cycle {cycle} asked {id}, which the journal shows declined and not refreshed"
            );
            assert!(
                records
                    .iter()
                    .any(|r| r.action == QueueAction::Declined && &r.opportunity_id == id),
                "cycle {cycle} asked {id} and approved nothing, yet no decline is journaled"
            );
        }
        for record in records.iter().filter(|r| r.action == QueueAction::Declined) {
            declined.insert(record.opportunity_id.clone());
        }
    }
}
