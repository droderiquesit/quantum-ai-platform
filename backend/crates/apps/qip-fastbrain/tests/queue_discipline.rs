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

/// Long enough for the first question (cycle 750, MRDN's VolatilityShift),
/// its refresh (cycle 810, MRDN's LiquidityDeterioration) and a second live
/// opportunity (VNTG, from cycle 1,292, worked in turn with MRDN) on this
/// configuration; measured with the committed probe on 2026-11-29.
const CYCLES: u64 = 1_300;

/// The probe's start, 2025-11-29 08:00 UTC.
const START_SECS: i64 = 1_764_403_200;

/// The committed fast brain, run `CYCLES` steps. Returns the platform and,
/// per cycle on which the panel was convened, the opportunity REASON asked.
fn run() -> (Platform, BTreeMap<u64, String>, BTreeMap<u64, Vec<String>>) {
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
    let mut live = BTreeMap::new();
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
        // The queue as REASON saw it: DISCOVER admits and lapses before
        // REASON, and nothing after REASON in the cycle changes the queue.
        live.insert(
            outcome.report.cycle,
            platform
                .queue()
                .iter()
                .map(|o| o.opportunity_id.as_str().to_string())
                .collect(),
        );
    }
    (platform, asked, live)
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

/// REASON declines a question on its evidence, and asks it again only
/// once its evidence was refreshed or every other live question has had its
/// turn since (decision 24 as amended on 2026-11-29). The journal alone,
/// with the queue's membership, reproduces which question it was free to
/// ask: every asking is journaled as declined or kept on its cycle, and
/// every question asked was eligible by that rule, worked out here
/// independently of the kernel's own `is_eligible`.
///
/// Mutations:
/// - `next_question` returning `Some(0)` (head-only) asks the declined head
///   while a rival it has not yet waited for is live, and the replay fails;
/// - the decline not journaled leaves no decline record, and the first
///   `expect` fails;
/// - the refresh disabled leaves no refresh record, and its assertion fails.
#[test]
fn reason_declines_a_question_and_asks_it_again_only_on_new_evidence_or_its_turn_and_the_journal_replays_it()
 {
    let (platform, asked, live) = run();
    let records = journal(&platform);

    let (first_cycle, first) = asked.iter().next().expect("premise: REASON convened");
    assert_eq!(
        *first_cycle, 750,
        "premise: the first question is asked at cycle 750"
    );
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
    assert!(
        records.iter().any(|r| r.action == QueueAction::Refreshed),
        "no refresh is journaled, so no question was asked on new evidence"
    );
    // Premise for the round-robin half: some cycle asked a question while a
    // rival was live, or the replay below only ever sees a lone question.
    let contested = asked
        .keys()
        .filter(|cycle| live.get(cycle).is_some_and(|ids| ids.len() >= 2))
        .count();
    assert!(
        contested > 0,
        "premise: no question was asked with a rival live, so the round-robin is not exercised"
    );

    let mut by_cycle: BTreeMap<u64, Vec<&QueueDiscipline>> = BTreeMap::new();
    for record in &records {
        by_cycle.entry(record.cycle).or_default().push(record);
    }
    let mut declined: BTreeSet<String> = BTreeSet::new();
    let mut last_asked: BTreeMap<String, u64> = BTreeMap::new();
    for cycle in 1..=CYCLES {
        let records = by_cycle.get(&cycle).cloned().unwrap_or_default();
        // DISCOVER runs before REASON, so a refresh written this cycle frees
        // the question before it is asked.
        for record in records
            .iter()
            .filter(|r| r.action == QueueAction::Refreshed)
        {
            declined.remove(&record.opportunity_id);
        }
        let Some(id) = asked.get(&cycle) else {
            continue;
        };
        let rivals: Vec<&String> = live
            .get(&cycle)
            .map(|ids| ids.iter().filter(|other| *other != id).collect())
            .unwrap_or_default();
        if declined.contains(id) {
            let mine = last_asked.get(id).copied().unwrap_or(0);
            let waiting: Vec<&&String> = rivals
                .iter()
                .filter(|other| {
                    last_asked
                        .get(other.as_str())
                        .is_none_or(|theirs| *theirs < mine)
                })
                .collect();
            assert!(
                waiting.is_empty(),
                "cycle {cycle} asked {id}, declined and not refreshed, while {waiting:?} had not \
                 been asked since"
            );
        }
        let answers: Vec<&&QueueDiscipline> = records
            .iter()
            .filter(|r| {
                &r.opportunity_id == id
                    && matches!(r.action, QueueAction::Declined | QueueAction::Kept)
            })
            .collect();
        assert_eq!(
            answers.len(),
            1,
            "cycle {cycle} asked {id}; the journal holds {} declined-or-kept record(s) for it",
            answers.len()
        );
        last_asked.insert(id.clone(), cycle);
        if answers[0].action == QueueAction::Declined {
            declined.insert(id.clone());
        } else {
            declined.remove(id);
        }
    }
}
