//! Decision 27 (`docs/blueprint/owner-decisions-2026-11-28.md`, under
//! decision 9): a convening on an opportunity whose tournament question is
//! still open goes to that question, on the path a deployed fast brain runs.
//!
//! The failure this file exists to stop. Every convening opened a question
//! of its own. Under decision 24's round-robin REASON convenes once a cycle,
//! so on this exact configuration the tournament's `MAX_OPEN_QUESTIONS`
//! (1,024) was full of duplicates by about cycle 1,774. From then on every
//! approved thesis was refused as "it could not be attacked": a control that
//! saturates on duplicates has stopped guarding.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_events::{EventFilter, Topic};
use qip_fastbrain::config::{DEFAULT_CYCLE_INTERVAL, FastBrainConfig};
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::model_tournament::TournamentReview;
use qip_kernel::{Platform, PlatformConfig, Stage};
use qip_learning_engine::tournament::{MAX_OPEN_QUESTIONS, QuestionSpec, Tournament};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Long enough that REASON convenes more times than `MAX_OPEN_QUESTIONS`:
/// it first convenes at cycle 750 on this configuration and then once a
/// cycle, so 1,900 cycles is more than 1,100 convenings.
const CYCLES: u64 = 1_900;

/// The probe's start, 2025-11-29 08:00 UTC.
const START_SECS: i64 = 1_764_403_200;

#[test]
fn a_convening_on_an_open_question_reuses_it_so_the_open_question_bound_never_fills_with_duplicates()
 {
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

    let mut convenings = 0usize;
    let mut most_open = 0usize;
    let mut refused_at_cap = 0usize;
    for n in 1..=CYCLES {
        let now = start.saturating_add(Duration::from_nanos(
            DEFAULT_CYCLE_INTERVAL.as_nanos() * n as i64,
        ));
        manual.set(now);
        let outcome = node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)
            .expect("a step runs");
        let reason = outcome.report.stage(Stage::Reason).expect("REASON ran");
        if reason.detail.contains(" finding(s) from ") {
            convenings += 1;
        }
        if reason
            .problems
            .iter()
            .any(|p| p.contains("questions are open"))
        {
            refused_at_cap += 1;
        }
        most_open = most_open.max(platform.model_tournament().open_questions().count());
    }

    // Premise: there were more convenings than the bound, so a tournament
    // that opened a question per convening would have filled it.
    assert!(
        convenings > MAX_OPEN_QUESTIONS,
        "premise: REASON convened {convenings} times, not more than the {MAX_OPEN_QUESTIONS} \
         the bound holds"
    );
    assert!(
        most_open < MAX_OPEN_QUESTIONS,
        "the tournament held {most_open} open questions after {convenings} convenings: the \
         bound filled with duplicates"
    );
    assert_eq!(
        refused_at_cap, 0,
        "an approved thesis was refused because the open-question bound was full"
    );

    // The reuse is on the record, so a replay shows which question each
    // convening went to.
    let reviews: Vec<TournamentReview> = platform
        .replay_journal(&EventFilter::new().topic(Topic::HypothesisScored))
        .expect("the journal replays")
        .iter()
        .filter_map(|envelope| envelope.decode::<TournamentReview>().ok())
        .map(|decoded| decoded.body)
        .collect();
    let reused: usize = reviews.iter().map(|r| r.reused.len()).sum();
    let opened: usize = reviews.iter().map(|r| r.opened.len()).sum();
    assert!(
        reused > 0,
        "no convening was journaled as reusing an open question ({opened} opened)"
    );
    assert!(
        reviews.iter().flat_map(|r| &r.reused).all(|q| reviews
            .iter()
            .flat_map(|r| &r.opened)
            .any(|o| o.question == q.question)),
        "a convening was journaled as reusing a question no review opened"
    );

    // The bound itself is untouched: a genuinely new question is still
    // refused once `MAX_OPEN_QUESTIONS` are open.
    let at = Timestamp::from_secs(START_SECS);
    let spec = |id: usize| QuestionSpec {
        id: format!("q-{id}"),
        target: format!("obj-{id}/close-direction"),
        outcomes: vec!["not_up".to_string(), "up".to_string()],
        regime: "quiet/normal".to_string(),
        resolves_at: at.saturating_add(Duration::from_days(1)),
        tail_threshold: None,
    };
    let mut full = Tournament::new();
    for id in 0..MAX_OPEN_QUESTIONS {
        full.open(spec(id), at)
            .expect("below the bound a question opens");
    }
    let refusal = full
        .open(spec(MAX_OPEN_QUESTIONS), at)
        .expect_err("a new question is refused at the bound");
    assert!(
        refusal
            .message()
            .starts_with(&format!("{MAX_OPEN_QUESTIONS} questions are open")),
        "{}",
        refusal.message()
    );
}
