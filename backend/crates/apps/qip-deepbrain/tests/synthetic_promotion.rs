//! R12-MODEL-4021 on committed configuration: the deep brain's synthetic arm
//! states a signal strength, a fit on it reaches the adversarial attack and the
//! promotion clearance, and the model it promotes is labelled `synthetic`
//! (owner decision 4 of 2026-11-28).
//!
//! Until the arm stated a strength its returns owed nothing to their past, no
//! fit cleared the learning desk's skill bar (a 400-cycle probe refused every
//! one of its rounds), and every round was refused before the attack: the
//! promotion path and each safeguard on it were controls that could not fire.
//!
//! Everything here is built the way `main.rs` builds it: the arm from
//! `reference::node_assembly` (or, for the measurement, the same
//! `synthetic_arm_config` with one figure changed), the platform from
//! `assembly::assemble`, `PlatformConfig::default`'s seed, the committed
//! five-minute cadence, `EvolutionConfig::default`. The cycle loop calls the
//! engine exactly as `node::run_with` does each cycle — `sense`, then
//! `maybe_learn` — without the platform's own `run_cycle`, which the learning
//! desk does not read and which would make a thousand-cycle run take a
//! quarter of an hour.

#![allow(clippy::panic_in_result_fn)] // a failed assertion is the test's failure report

use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_core::time::Timestamp;
use qip_core::{Clock, Context, ManualClock};
use qip_deepbrain::assembly::{Inputs, assemble};
use qip_deepbrain::config::DEFAULT_CYCLE_INTERVAL;
use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
use qip_deepbrain::learning::PromotionOutcome;
use qip_deepbrain::reference::{
    SYNTHETIC_SIGNAL_STRENGTH, node_assembly, platform_universe, synthetic_arm_config,
};
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_market_ingestion::synthetic::SyntheticEnvironment;
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::sync::Arc;

/// The probe the strength was measured in: 400 cycles at the committed
/// cadence, which on `EvolutionConfig::default` is 18 learning rounds.
const PROBE_CYCLES: u64 = 400;

/// How far below the stated strength the measurement found nothing clearing
/// the bar: the grid's step.
const GRID_STEP: f64 = 0.01;

/// The bound on the promotion run. The first promotion on committed
/// configuration came at cycle 1208 when measured; this leaves room and still
/// fails rather than running forever.
const PROMOTION_CYCLES: u64 = 1_400;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn platform(environment: &SyntheticEnvironment, clock: Arc<dyn Clock>) -> Result<Platform> {
    let config = PlatformConfig::default();
    let universe = platform_universe(Universe::new(), Some(environment), start())?;
    Ok(assemble(Inputs {
        context: Context::new(clock, config.seed),
        config,
        telemetry: Telemetry::silent(),
        universe,
        limits: LimitSet::conservative_default(),
        language_model: Arc::new(qip_ai::language::DeterministicModel::default()),
        envelope_key: None,
        deployment: Deployment::Local,
    })?
    .platform)
}

/// What a run of the learning loop produced, round by round.
#[derive(Default)]
struct Run {
    rounds: usize,
    cleared_skill_bar: usize,
    /// Rounds whose candidate passed the adversarial attack and entered
    /// shadow: the stage's own sentence says it was attacked.
    attacked_and_shadowed: usize,
    promoted: Vec<(u64, String)>,
}

/// Drive the arm over `environment` for up to `cycles` cycles, stopping at the
/// first promotion when `stop_at_promotion`.
fn run(
    environment: SyntheticEnvironment,
    cycles: u64,
    stop_at_promotion: bool,
) -> Result<(Run, Platform)> {
    let manual = Arc::new(ManualClock::new(start()));
    let clock: Arc<dyn Clock> = manual.clone();
    let mut platform = platform(&environment, clock)?;
    let seed = platform.config().seed;
    let mut engine =
        EvolutionEngine::over_synthetic(EvolutionConfig::default(), environment, seed, start())?;
    let mut run = Run::default();
    let mut now = start();
    for cycle in 1..=cycles {
        now = now.saturating_add(DEFAULT_CYCLE_INTERVAL);
        manual.advance(DEFAULT_CYCLE_INTERVAL);
        engine.sense(&mut platform, now)?;
        let Some(round) = engine.maybe_learn(&mut platform, cycle, now)? else {
            continue;
        };
        run.rounds += 1;
        if round.registration.as_ref().is_some_and(|r| r.passed) {
            run.cleared_skill_bar += 1;
        }
        match &round.promotion {
            Some(PromotionOutcome::Shadowed { reason, .. })
                if reason.contains("adversarial and verifier checks, and entered shadow") =>
            {
                run.attacked_and_shadowed += 1;
            }
            Some(PromotionOutcome::Promoted { reference, .. }) => {
                run.promoted.push((cycle, reference.clone()));
                if stop_at_promotion {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok((run, platform))
}

fn probe(strength: f64) -> Result<Run> {
    let config = synthetic_arm_config(
        PlatformConfig::default().seed,
        DEFAULT_CYCLE_INTERVAL,
        strength,
    )?;
    Ok(run(
        SyntheticEnvironment::demo(start(), config),
        PROBE_CYCLES,
        false,
    )?
    .0)
}

/// The stated strength is the smallest at which a fit clears the unchanged
/// skill bar in the 400-cycle probe: at it some round clears, one grid step
/// below it none does. Fails if the constant moves out of the band the
/// measurement found, in either direction — raised, it overstates the signal
/// a model needs; lowered, the arm is back to refusing every round.
///
/// Mutations: set `SYNTHETIC_SIGNAL_STRENGTH` to 0.55 — "at the stated
/// strength 0.55 no round cleared the skill bar"; set it to 0.57 — "one grid
/// step below the stated strength, at 0.56, 4 round(s) cleared the skill
/// bar".
#[test]
fn the_synthetic_arm_states_the_smallest_signal_strength_whose_fits_clear_the_skill_bar()
-> Result<()> {
    let at = probe(SYNTHETIC_SIGNAL_STRENGTH)?;
    assert_eq!(
        at.rounds, 18,
        "premise: the probe ran the 18 rounds the measurement did"
    );
    assert!(
        at.cleared_skill_bar > 0,
        "at the stated strength {SYNTHETIC_SIGNAL_STRENGTH} no round cleared the skill bar"
    );
    let below = SYNTHETIC_SIGNAL_STRENGTH - GRID_STEP;
    let under = probe(below)?;
    assert_eq!(under.rounds, 18, "premise: the probe below ran 18 rounds");
    assert_eq!(
        under.cleared_skill_bar, 0,
        "one grid step below the stated strength, at {below:.2}, {} round(s) cleared the skill bar",
        under.cleared_skill_bar
    );
    Ok(())
}

/// The committed arm, end to end: a fit trained on it is attacked, earns its
/// clearance, is promoted, and its card says it was trained on synthetic data.
///
/// The arm is `node_assembly`'s, so the strength is the one the binary runs.
/// The promotion record shows every promotion test — the adversarial attack
/// among them — which is the only record `promote_artifact` writes after
/// spending a `PromotionClearance`, and the only one a restart readmits.
///
/// Mutations: set `SYNTHETIC_SIGNAL_STRENGTH` to 0.0 — "no candidate on the
/// committed arm passed the attack"; drop the `note_training_provenance`
/// call from `EvolutionEngine::maybe_learn` — "the promoted card records
/// training provenance None"; restore `let reference_share =
/// width.max(FLOOR);` in `StreamingDrift::compare` — "nothing was promoted
/// within 1400 cycles" (every shadowed model is refused by the drift critic).
#[test]
fn a_fit_on_the_committed_synthetic_arm_is_attacked_cleared_and_promoted_labelled_synthetic()
-> Result<()> {
    let (_, environment) = node_assembly(
        Universe::new(),
        false,
        false,
        PlatformConfig::default().seed,
        DEFAULT_CYCLE_INTERVAL,
        start(),
    )?;
    let environment = environment.ok_or_else(|| {
        Error::invalid("premise: neither tape nor replay yields the synthetic arm")
    })?;
    let (run, platform) = run(environment, PROMOTION_CYCLES, true)?;

    assert!(
        run.attacked_and_shadowed > 0,
        "no candidate on the committed arm passed the attack ({} round(s), {} cleared the skill \
         bar)",
        run.rounds,
        run.cleared_skill_bar
    );
    let Some((cycle, reference)) = run.promoted.first().cloned() else {
        return Err(Error::invalid(format!(
            "nothing was promoted within {PROMOTION_CYCLES} cycles ({} round(s), {} attacked and \
             shadowed)",
            run.rounds, run.attacked_and_shadowed
        )));
    };
    let record = platform.model_promotions().get(&reference).ok_or_else(|| {
        Error::invalid(format!(
            "{reference} was promoted at cycle {cycle} and the log holds no record"
        ))
    })?;
    assert!(
        record.records_every_promotion_test(),
        "{reference}'s promotion record does not show every promotion test: {:?}",
        record.stages
    );
    let card = platform
        .registered_model_cards()
        .find(|card| card.reference() == reference)
        .ok_or_else(|| Error::invalid(format!("{reference} has no journaled card")))?;
    assert_eq!(
        card.stage,
        qip_ai::registry::ModelStage::Production,
        "premise: the journaled card is the promoted one"
    );
    assert_eq!(
        card.training_provenance,
        Some(qip_ai::registry::TrainingProvenance::Synthetic),
        "the promoted card records training provenance {:?}",
        card.training_provenance
    );
    assert_eq!(platform.model_training_provenance(&reference), "synthetic");
    Ok(())
}
