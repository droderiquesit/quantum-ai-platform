//! R12-WORLD-9025: the fast brain neither issues nor backlogs the strategic
//! rows of the forecast lattice. The deep brain is the strategic forecast
//! service (ADR 0714 d3).
//!
//! Every run is the fast brain as a deployed node steps it: `node::step_with`
//! over `Feed::synthetic` on the committed catalogue, with
//! `PlatformConfig::default()`. The one difference between the runs is the
//! call `main.rs` makes right after `Platform::new`,
//! `node::assemble_lattice`.
//!
//! The failure this guards: the lattice defaults to "strategic service
//! available", so a fast brain forecast weeks-months and quarters-years rows
//! that belong to the deep brain, and the day the flag was lowered it reported
//! a backlog against a service it does not run.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::{Clock, Duration, ManualClock, SystemClock, Timestamp};
use qip_events::Topic;
use qip_fastbrain::feed::Feed;
use qip_fastbrain::node;
use qip_fastbrain::roster::MAXIMUM_BUDGET;
use qip_kernel::bus_bridge::SensePath;
use qip_kernel::lattice_stage::LatticeReview;
use qip_kernel::{Platform, PlatformConfig, Stage};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_streaming::envelope::StreamEnvelope;
use qip_world_model::lattice::LatticeHorizon;
use std::path::PathBuf;
use std::sync::Arc;

const CYCLES: i64 = 24;

struct Run {
    reviews: Vec<LatticeReview>,
    stages_ran: Vec<Vec<(Stage, bool)>>,
    platform: Platform,
}

fn run(decline: bool, strategic_available: bool) -> Result<Run> {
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
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    if decline {
        platform = node::assemble_lattice(platform).into_inner();
    }
    platform
        .lattice_mut()
        .set_strategic_available(strategic_available);
    let mut feed = Feed::synthetic(7, step, start);
    let mut sensing = SensePath::new(&platform)?;
    let mut stages_ran = Vec::new();
    for n in 1..=CYCLES {
        let now = start.saturating_add(Duration::from_nanos(step.as_nanos() * n));
        manual.set(now);
        let outcome = node::step_with(&mut sensing, &mut platform, &mut feed, now, MAXIMUM_BUDGET)?;
        stages_ran.push(
            outcome
                .report
                .stages
                .iter()
                .map(|s| (s.stage, s.ran))
                .collect(),
        );
    }
    let reviews = platform
        .event_log()
        .by_topic(Topic::WorldModelUpdated)
        .into_iter()
        .filter(|e| {
            e.idempotency_key
                .as_deref()
                .is_some_and(|k| k.starts_with("lattice:"))
        })
        .map(|e| {
            StreamEnvelope::from_frame(e)
                .and_then(|envelope| envelope.decode::<LatticeReview>())
                .unwrap()
                .body
        })
        .collect();
    Ok(Run {
        reviews,
        stages_ran,
        platform,
    })
}

fn strategic_issued(run: &Run) -> usize {
    run.reviews
        .iter()
        .flat_map(|r| r.issued.iter())
        .filter(|f| LatticeHorizon::of(f.horizon).is_strategic())
        .count()
}

fn tactical_issued(run: &Run) -> usize {
    run.reviews
        .iter()
        .flat_map(|r| r.issued.iter())
        .filter(|f| !LatticeHorizon::of(f.horizon).is_strategic())
        .count()
}

#[test]
fn a_fast_brain_with_no_deep_brain_issues_no_strategic_forecast_and_holds_no_backlog() -> Result<()>
{
    // Premise: the same node without the root's call does issue strategic
    // rows, so an empty result below is the option working and not a feed
    // that never reaches the lattice.
    let open = run(false, true)?;
    assert!(
        strategic_issued(&open) > 0,
        "premise: the default lattice issues strategic rows over {CYCLES} cycles"
    );
    assert!(
        tactical_issued(&open) > 0,
        "premise: the default lattice issues tactical rows too"
    );

    let fast = run(true, true)?;
    assert!(
        !fast.platform.lattice().strategic_hosted(),
        "assemble_lattice must decline the strategic rows"
    );
    assert_eq!(strategic_issued(&fast), 0, "no strategic forecast");
    assert!(
        fast.reviews.iter().all(|r| r.backlog == 0),
        "no backlog in any cycle's review"
    );
    assert!(
        tactical_issued(&fast) > 0,
        "the fast brain still forecasts its own rows"
    );
    // The stage record is the one an unmodified node produces: declining
    // the rows changes no stage.
    assert_eq!(
        fast.stages_ran, open.stages_ran,
        "every stage runs as before"
    );
    Ok(())
}

#[test]
fn a_declined_lattice_holds_no_backlog_even_when_the_service_flag_is_lowered() -> Result<()> {
    // Lowering the flag on a lattice that hosts the rows backlogs them; on a
    // declined one it must not, or the fast brain reports an outage of a
    // service it does not run.
    let hosted = run(false, false)?;
    assert!(
        hosted.reviews.iter().any(|r| r.backlog > 0),
        "premise: a hosting lattice with the service down backlogs strategic rows"
    );
    let declined = run(true, false)?;
    assert!(declined.reviews.iter().all(|r| r.backlog == 0));
    assert_eq!(strategic_issued(&declined), 0);
    Ok(())
}

#[test]
fn the_fast_brains_root_binds_the_assembled_lattice_token() {
    let main =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs")).unwrap();
    // Code only: a call commented out, or quoted in a comment or a string
    // literal's line comment, is not a call. The binding consumes the
    // Platform and yields the proof token main must hold for the rest of
    // `run`; an early return, early `?`, uncalled nested fn or `if` wrapper
    // leaves main without a platform to use (R12-WORLD-9025).
    let code: String = main
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let built = code
        .find("let platform = Platform::new(")
        .expect("main builds the platform");
    let call = "let mut platform = qip_fastbrain::node::assemble_lattice(platform);";
    assert_eq!(
        code.matches(call).count(),
        1,
        "main.rs must bind the assembled lattice token exactly once, outside any comment"
    );
    let called = code.find(call).unwrap();
    let line_start = code[..called].rfind('\n').map_or(0, |i| i + 1);
    assert_eq!(
        &code[line_start..called],
        "    ",
        "the token binding must be an unconditional top-level statement of `run`"
    );
    assert!(
        called > built,
        "the token binding follows the platform it consumes"
    );
    assert!(
        called - built < 900,
        "the token binding is no longer straight after the platform is built"
    );
}
