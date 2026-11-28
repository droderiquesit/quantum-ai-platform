//! R12-WORLD-1181 on the feed a deployed fast brain reads, through the fast
//! brain's own step and `PlatformConfig::default()`: what the platform does
//! when two world models contradict each other, and where the margin that
//! decides what counts as a contradiction sits in the view gaps that feed
//! produces.
//!
//! The feed is `Feed::synthetic` on the committed seed and cycle interval
//! (`FastBrainConfig::default()`), because no committed configuration sets
//! `QIP_FASTBRAIN_TAPE_PATH`: the demonstration tape is what a developer
//! selects, and a measurement taken on it said nothing about a deployment.
//! That was the first of the grounds two readers refuted the earlier version
//! of this file on; the second was that its margin test compared
//! `contradictions_in` with a copy of the same rule, so it passed for any
//! margin the copy agreed with.
//!
//! Three failures this file exists to stop:
//! - A contradiction was journaled and REASON admitted the thesis anyway,
//!   at a capped 0.5 and then approved, which is not abstaining (owner
//!   decision 1 of 2026-11-28 replaced the cap with withholding).
//! - A scenario member opposing a reading of the present was counted as a
//!   contradiction, so the detector fired on every opposed arbitration.
//! - `CONTRADICTION_MARGIN` could move anywhere without a test noticing.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, ManualClock, Timestamp};
use qip_fastbrain::config::FastBrainConfig;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::federation_stage::{
    self, ALTERNATE_FUTURE, CONTRADICTION_MARGIN, FederationReview, RARE_REGIME, STANDING_ASIDE,
    STRESS_SCENARIO,
};
use qip_kernel::{Platform, PlatformConfig, Stage};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// Cycles run. The first thesis on this feed is formed near cycle 750 (the
/// detectors need history first), so 900 holds a stretch of theses, both
/// contradicted and not.
const CYCLES: usize = 900;

/// The measured band (2026-11-28, this file, `CYCLES` cycles from the
/// committed seed): the largest present-state opposition depth below the
/// margin, and the smallest at or above it. Every margin in `(LOW, HIGH]`
/// records the same contradictions on this feed.
///
/// Said out loud, because it is the finding: the shipped 0.1 is the upper
/// edge of that band, not the middle of an empty one. 250 of the run's
/// present-state opposed arbitrations sit at a depth of exactly 0.1 -- the
/// regional microstructure member reads on a 0.05 grid, so a view at 0.6 or
/// 0.4 is common -- and a margin a hair above 0.1 would drop every one of
/// them. The depths are otherwise continuous from near zero to about 0.28,
/// so no margin on this feed separates opposition from noise by a gap. The
/// figure is kept because no record states another; the distribution is in
/// `docs/blueprint/owner-decisions-2026-11-28.md` under decision 1.
const LOW: f64 = 0.099_967_871_561;
const HIGH: f64 = 0.1;

/// The scenario and counterfactual worlds, by the names the stage declares
/// them under. Stated here rather than read from `state_claim`, so a
/// classifier that breaks cannot also break the measurement or the premise
/// that would catch it.
const WORLDS: [&str; 4] = [
    STRESS_SCENARIO,
    RARE_REGIME,
    ALTERNATE_FUTURE,
    STANDING_ASIDE,
];

/// A root member reading the present: not a scenario world, and not a
/// branch or merge carrying a copy of some member's reading.
fn reads_the_present(model: &str) -> bool {
    !WORLDS.contains(&model) && !model.contains('~') && !model.starts_with("merge-")
}

/// One run's record: every review read back from the log, and per cycle
/// the REASON outcome's detail and problems.
struct Run {
    reviews: Vec<FederationReview>,
    reason: Vec<(String, Vec<String>)>,
}

fn run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| {
        let committed = FastBrainConfig::default();
        let start = Timestamp::from_secs(1_790_000_000);
        // The node's wall clock, moved one committed interval per cycle:
        // the cadence a deployed loop keeps, without waiting for it.
        let wall = Arc::new(ManualClock::new(start));
        let mut feed = Feed::synthetic(committed.seed, committed.cycle_interval, start);
        let config = PlatformConfig::default();
        let clock: Arc<dyn Clock> = wall.clone();
        let context = qip_core::Context::new(clock, config.seed);
        let catalogue = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../data/datasets/universe.json");
        let text = std::fs::read_to_string(&catalogue).expect("the committed catalogue reads");
        let universe = qip_financial::catalogue::load(&text, start)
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
        let mut reason = Vec::new();
        for _ in 0..CYCLES {
            wall.advance(committed.cycle_interval);
            let now = feed
                .cycle_instant(wall.as_ref())
                .expect("the synthetic feed never runs out");
            let outcome =
                node::step(&mut platform, &mut feed, now, MAXIMUM_BUDGET).expect("a step runs");
            let stage = outcome.report.stage(Stage::Reason).expect("REASON ran");
            reason.push((stage.detail.clone(), stage.problems.clone()));
        }
        let reviews = federation_stage::replay(&platform).expect("every review replays");
        Run { reviews, reason }
    })
}

/// How far from even odds the nearer of the most-for and most-against
/// present-state views sits, where the present-state views straddle even
/// odds at all. The view gap a contradiction is read from, measured here
/// so its distribution is on the record.
fn present_depth<'a>(views: impl Iterator<Item = (&'a str, f64)>) -> Option<f64> {
    let present: Vec<f64> = views
        .filter(|(model, _)| reads_the_present(model))
        .map(|(_, probability)| probability)
        .collect();
    let most_for = present.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let most_against = present.iter().copied().fold(f64::INFINITY, f64::min);
    // Rounded to 1e-12, because `0.6 - 0.5` is not `0.1` in binary and the
    // microstructure member's 0.05 grid puts a view at exactly 0.6 or 0.4:
    // without it a depth production reads as at the margin (`0.6 >= 0.5 +
    // 0.1` holds) would be measured as just below it.
    (most_for > 0.5 && most_against < 0.5)
        .then(|| ((most_for - 0.5).min(0.5 - most_against) * 1e12).round() / 1e12)
}

/// The measurement `CONTRADICTION_MARGIN`'s doc cites. Every arbitration
/// the run journaled gives its present-state opposition depth; the
/// histogram is printed so the distribution is on the record. The test
/// fails when the margin leaves the band the measurement found, `(LOW,
/// HIGH]`, and when the feed's distribution moves so that the band is no
/// longer where it was measured.
///
/// Mutation: set `CONTRADICTION_MARGIN` to 0.15 -- it leaves the band and
/// the band assertion fails.
#[test]
fn the_contradiction_margin_sits_in_the_band_measured_on_the_deployed_synthetic_feed() {
    let run = run();
    assert_eq!(run.reviews.len(), CYCLES, "premise: one review per cycle");
    let mut depths: Vec<f64> = run
        .reviews
        .iter()
        .flat_map(|r| {
            r.arbitrations.iter().filter_map(|a| {
                present_depth(
                    a.disagreement
                        .views
                        .iter()
                        .map(|v| (v.model.as_str(), v.probability)),
                )
            })
        })
        .collect();
    depths.sort_by(f64::total_cmp);
    let mut histogram = [0usize; 20];
    for depth in &depths {
        histogram[((depth / 0.025) as usize).min(19)] += 1;
    }
    for (bucket, count) in histogram.iter().enumerate() {
        eprintln!(
            "present-state opposition depth [{:.3}, {:.3}): {count}",
            bucket as f64 * 0.025,
            (bucket + 1) as f64 * 0.025
        );
    }
    let low = depths
        .iter()
        .copied()
        .filter(|d| *d < CONTRADICTION_MARGIN)
        .fold(f64::NEG_INFINITY, f64::max);
    let high = depths
        .iter()
        .copied()
        .filter(|d| *d >= CONTRADICTION_MARGIN)
        .fold(f64::INFINITY, f64::min);
    let recorded: usize = run.reviews.iter().map(|r| r.contradictions.len()).sum();
    let at_margin = depths
        .iter()
        .filter(|d| (**d - CONTRADICTION_MARGIN).abs() < 1e-12)
        .count();
    eprintln!(
        "{} present-state opposed arbitrations; depths {:?} to {:?}; nearest below the margin \
         {low:?}, nearest at or above {high:?}; {at_margin} exactly at it; {recorded} \
         contradiction(s) recorded",
        depths.len(),
        depths.first(),
        depths.last()
    );
    // Premise: the feed holds present-state opposition on both sides of the
    // margin, or there is no band to measure.
    assert!(
        depths.len() > 100 && low.is_finite() && high.is_finite(),
        "premise: only {} present-state opposed arbitration(s) on this feed",
        depths.len()
    );
    // Constant on both sides on purpose: the margin is a constant, and the
    // band is the measurement pinned beside it. The assertion after this one
    // checks the pin against the live feed, so between them a moved margin
    // and a moved feed both fail.
    #[allow(clippy::assertions_on_constants)]
    let () = assert!(
        LOW < CONTRADICTION_MARGIN && CONTRADICTION_MARGIN <= HIGH,
        "CONTRADICTION_MARGIN {CONTRADICTION_MARGIN} has left the band ({LOW}, {HIGH}] measured on \
         the deployed synthetic feed; re-measure and record it under owner decision 1"
    );
    assert!(
        (low - LOW).abs() < 1e-11 && (high - HIGH).abs() < 1e-12,
        "the feed's present-state gaps moved: the band is now ({low}, {high}], recorded as \
         ({LOW}, {HIGH}]; re-measure and record it under owner decision 1"
    );
    assert!(recorded > 0, "the feed's contradictions were not recorded");
}

/// Owner decision 1 on the deployed feed: every recorded contradiction is
/// two readings of the present, never a scenario or counterfactual world
/// against one, and on that same feed scenario members do oppose the
/// present — so the rule is excluding something real, not nothing.
///
/// Mutation: make `state_claim` return `Present` for every member -- the
/// stress world and its inverse are named in recorded contradictions and
/// the per-contradiction assertion fails.
#[test]
fn every_contradiction_on_the_deployed_feed_pairs_two_readings_of_the_present() {
    let run = run();
    let mut cross_kind = 0usize;
    let mut recorded = 0usize;
    for review in &run.reviews {
        for a in &review.arbitrations {
            let views = &a.disagreement.views;
            let present_for = views.iter().any(|v| {
                reads_the_present(&v.model) && v.probability >= 0.5 + CONTRADICTION_MARGIN
            });
            let present_against = views.iter().any(|v| {
                reads_the_present(&v.model) && v.probability <= 0.5 - CONTRADICTION_MARGIN
            });
            let scenario_far = views.iter().any(|v| {
                WORLDS.contains(&v.model.as_str())
                    && (v.probability - 0.5).abs() >= CONTRADICTION_MARGIN
            });
            if scenario_far && (present_for || present_against) && !(present_for && present_against)
            {
                cross_kind += 1;
            }
        }
        for c in &review.contradictions {
            recorded += 1;
            for model in [&c.for_model, &c.against_model] {
                assert!(
                    reads_the_present(model),
                    "cycle {}: {model} is one side of a recorded contradiction on {}",
                    review.cycle,
                    c.proposition
                );
            }
        }
    }
    eprintln!("{recorded} contradiction(s); {cross_kind} cross-kind-only opposition(s)");
    assert!(
        cross_kind > 0,
        "premise: on this feed a scenario member opposes a lone side of the present somewhere"
    );
    assert!(recorded > 0, "premise: the feed records contradictions");
}

/// The abstention on the deployed feed: a cycle whose REASON abstains names
/// a contradiction its own UNDERSTAND recorded, with the request naming both
/// views, and its thesis is neither approved nor sized. Theses that are
/// withheld and theses that are not both occur on this feed, asserted as
/// premises, so the abstention is neither vacuous nor applied to every
/// thesis. (That the same thesis is admitted once the contradiction is
/// gone is proven on a controlled twin in `qip-kernel/tests/abstention.rs`.)
///
/// Mutation: delete the abstention arm in `stage_reason` (and the demotion
/// beside the veto) -- no cycle abstains and the first premise fails.
#[test]
fn a_thesis_on_a_contradicted_instrument_is_withheld_on_the_deployed_synthetic_feed() {
    let run = run();
    let formed =
        |detail: &str| detail.contains("hypothesis ") && detail.contains(" at confidence ");
    let mut abstained = 0usize;
    let mut not_abstained = 0usize;
    for (index, (detail, problems)) in run.reason.iter().enumerate() {
        if !formed(detail) {
            continue;
        }
        let review = &run.reviews[index];
        let abstention: Vec<&String> = problems
            .iter()
            .filter(|p| p.starts_with("abstained: world models contradict on "))
            .collect();
        if abstention.is_empty() {
            not_abstained += 1;
            continue;
        }
        abstained += 1;
        assert_eq!(abstention.len(), 1, "one thesis per cycle: {problems:?}");
        let named = review.contradictions.iter().find(|c| {
            *abstention[0]
                == format!(
                    "abstained: world models contradict on {}: {} at {:.3} against {} at {:.3}; \
                     the thesis is withheld for this pass and the question asked",
                    c.proposition,
                    c.for_model,
                    c.for_probability,
                    c.against_model,
                    c.against_probability
                )
        });
        let c = named.unwrap_or_else(|| {
            panic!(
                "cycle {}: the abstention names no contradiction its review recorded: {}",
                review.cycle, abstention[0]
            )
        });
        // The request naming both views was journaled beside it.
        let position = review
            .contradictions
            .iter()
            .position(|x| x == c)
            .expect("found above");
        assert_eq!(
            review.contradiction_requests[position].models,
            vec![c.for_model.clone(), c.against_model.clone()]
        );
        assert!(
            !detail.contains("hypothesis approved at confidence ")
                && !detail.contains("; sized on conviction"),
            "cycle {}: a withheld thesis was approved or sized: {detail}",
            review.cycle
        );
    }
    eprintln!("{abstained} thesis cycle(s) abstained, {not_abstained} did not");
    assert!(
        abstained > 0,
        "premise: no thesis on this feed was formed on a contradicted instrument"
    );
    assert!(
        not_abstained > 0,
        "premise: every thesis on this feed was on a contradicted instrument"
    );
}
