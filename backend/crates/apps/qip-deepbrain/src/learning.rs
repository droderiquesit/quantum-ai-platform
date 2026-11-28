//! Where the research node actually learns, and where its models age out.
//!
//! The third gap of exactly the same shape as the foundry's and the succession
//! desk's, and the widest of the three. `qip-training` fits models,
//! `qip_kernel::central::models::register_fit` writes the fit's own holdout
//! verdict onto a model card, `ModelRegistry` governs which cards may inform a
//! decision, and `ModelCard::decision_eligibility` refuses a card whose drift
//! score has passed its threshold.
//!
//! Every one of those worked. No running process built a [`ModelRegistry`],
//! called `register_fit`, or fitted anything at all: the whole model-governance
//! subsystem was reachable only from its own tests. `drift_score` was therefore
//! `0.0` on every card that could exist, and the drift branch of
//! `decision_eligibility` could not fire — the shape this codebase keeps
//! producing, where a control is present, correct, and connected to a value
//! nothing writes.
//!
//! # What a round does
//!
//! 1. **Assemble.** Features from the subject's own observed bars, target the
//!    next bar's return. Every feature at bar *i* reads bars up to and
//!    including *i*, and the target spans *i* to *i+1*, so the label is always
//!    on the far side of everything used to predict it.
//! 2. **Fit and register.** `register_fit` takes no `passed` argument: the
//!    verdict is the fit's own out-of-sample result against the skill policy.
//!    A model with no signal is registered as having none rather than not
//!    registered — a failed fit is a fact worth keeping, and deleting it would
//!    let the node retry until something passed with the failures invisible.
//! 3. **Watch it age.** The feature sample the model was fitted on is kept as
//!    its reference. Each later round compares the current window against it
//!    with [`DriftReport::compare`] and records the largest population
//!    stability index across features.
//! 4. **Watch the features age, which is not the same question.** Step 3
//!    asks how far each model is from its own training sample. This asks
//!    whether a *feature* has moved further than the estimators watching it
//!    can explain, and then marks every card naming that feature —
//!    `qip_training::estimators::degraded_models`, §21.1's "one that drifts
//!    past its bound marks every model depending on it as degraded". The two
//!    disagree in both directions: a model's maximum across five features
//!    hides a sixth that moved less than the worst but still past the
//!    estimators' floor, and a card the desk kept no sample for is invisible
//!    to step 3 entirely. The larger of the two readings is what
//!    `record_drift` is given, never the later of the two — a wire that could
//!    lower a drift score is a control rewired to fire less.
//! 5. **Distil.** `qip_training::distill::distil` had the same shape of gap:
//!    fully implemented, well tested, and reachable only from its own crate's
//!    tests -- nothing ever turned a registered teacher into the
//!    [`qip_strategy::model::DistilledModel`] the execution path is actually
//!    allowed to run. Every round that registers a teacher now distils it on
//!    the same holdout tail the fit's own diagnostics were scored against,
//!    and the result -- or, when the probe set could not support a fit, the
//!    reason -- is held on [`LearningRound::distillation`], and the student
//!    the fidelity policy admits is what a promotion names to the cells —
//!    see "Promotion" below.
//!
//! # Why the maximum across features and not the mean
//!
//! A model reading eight features of which one has moved to a distribution it
//! never saw is a model making predictions from a value outside its training
//! range. Averaging that against seven stable features reports a calm number
//! for a model that is extrapolating, and extrapolation is where a fitted
//! function's error stops being bounded by anything it was measured on.
//!
//! # Which model class, in which regime
//!
//! Blueprint §5.4's meta-learning domain asks "which model class works in
//! which regime". Until 2026-09-19 every round fitted one class — ridge
//! regression — so the question had one possible answer and nothing to
//! learn. A round now fits **two** teachers on the same dataset and the same
//! holdout tail: the linear baseline, always (ADR 0006's classical baseline
//! and ADR 0083's "a learned model against its linear baseline"), and the
//! boosted-stumps challenger. Each class's out-of-sample verdict is scored
//! on a [`Scoreboard`] keyed by class and by the regime the platform itself
//! classified (`Platform::regime_context`) — the same board type §15.1's
//! claim scoreboard and the succession desk use, so a fourth notion of
//! "score by regime" is not invented here.
//!
//! The board is read *before* this round's outcomes are recorded, and it
//! decides one thing: which of the two teachers is registered and distilled.
//! The rule is fail-closed in the direction of the baseline. The challenger
//! is registered only where its precedent in this regime is *established*
//! (the board's own evidence band, not a count chosen here) and its shrunk
//! score is strictly above the baseline's in the same regime. No precedent,
//! an unproven one, or a tie all register the baseline — the class a person
//! can read the coefficients of. The board is bounded by construction: two
//! classes by the product of two regime enums.
//!
//! # Promotion, and the rule it follows
//!
//! Until 2026-09-20 this module did not promote: a registered card entered
//! at development stage and "moving it to one that permits decisions stays a
//! governed act elsewhere" — and there was no elsewhere. The blueprint's
//! promote stage (§21.2) is *candidate against incumbent on held-out
//! folds*, and ADR 0083 §5 makes it `ModelRegistry::promote_artifact` plus
//! the artifact written by the composition root. Both halves are here now,
//! in [`LearningDesk::promote_candidate`], as one deterministic rule rather
//! than a signature, because what a promoted model may do is bounded by
//! the same ADR: it may be an advisory *input* to a deterministic filter,
//! and its distillate may run inline in a plan a cell installs only if the
//! manifest names it. No promoted model sets a size, a limit or a
//! permission, so the rule is evidence, not authority.
//!
//! The rule, in the order it refuses. The round's registration cleared the
//! skill bar. The platform's provider serves the packed artifact and scores
//! every held-out row identically to the fit's own prediction — the ADR's
//! "no second arithmetic", checked rather than assumed. Every production
//! model on the same subject is rescored by the same provider on the same
//! held-out rows, and the candidate's error is strictly lower than each;
//! an incumbent this desk holds no artifact for cannot be rescored and
//! blocks the promotion by name. Then, and only then,
//! `Platform::promote_model` journals the promotion before the registry
//! adopts it, retiring the incumbents it beat on the same record.
//!
//! What it still does not do: write the artifact. That is the composition
//! root's, which puts the returned `<digest>.json` under its storage —
//! `qip-deepbrain/src/main.rs`, beside the cycle line.
//!
//! It does not transfer across venues or asset classes. The board is keyed by
//! regime and by nothing else; a precedent earned on one instrument is read
//! for the next only because the regime key is the platform's, not the
//! instrument's, and that is the whole of what this module claims.

use crate::features::{
    FEATURES, FeatureLineage, LOOKBACK, feature_columns, live_feature_row, next_bar_returns,
};
use qip_ai::evaluation::DriftReport;
use qip_ai::registry::{EvaluationRecord, ModelCard, ModelRegistry, ModelStage, PublishedArtifact};
use qip_ai::serving::ModelArtifact;
use qip_core::error::{Error, Result};
use qip_core::{ObjectId, Timestamp};
use qip_evolution::scoring::{Outcome, Scoreboard};
use qip_kernel::Platform;
use qip_kernel::central::models::{
    ModelRegistration, record_subject, register_fit, require_calibrated_baseline,
};
use qip_kernel::model_serving::{MIN_SHADOW_ROUNDS, ModelProducer};
use qip_kernel::model_tournament::CardForecast;
use qip_lifecycle::{Evaluator, EvaluatorPolicy};
use qip_market::bar::Bar;
use qip_quant::signal::Horizon;
use qip_training::ConformalInterval;
use qip_training::Ensemble;
use qip_training::adversarial::PerturbationPolicy;
use qip_training::campaign::{CampaignDraft, TrainingCampaign};
use qip_training::dataset::TrainingDataset;
use qip_training::distill::{Distillation, FidelityPolicy, StudentForm, distil};
use qip_training::estimators::{DRIFT_BUCKETS, FeatureEstimators, StreamingDrift, degraded_models};
use qip_training::job::{
    Capacity, JobPriority, JobScheduling, LocalTrainingProvider, QueueQuotas, TrainingJob,
    TrainingProvider, TrainingSpec, run_to_completion,
};
use qip_training::local::{ModelFamily, SkillPolicy, TrainedTeacher};
use qip_training::serve::InTreeProvider;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qip_storage::BlobStore;

/// The prefix every dataset this desk fits under carries, ahead of the
/// subject's own identifier.
///
/// Load-bearing rather than cosmetic: `register_fit` copies the dataset name
/// onto the card, and that copy is the only record of *which instrument* a
/// standing model was fitted on that outlives this process's own bookkeeping.
/// Changing the shape here without changing [`card_subject`] would leave every
/// card unattributable, and an unattributable card is one this desk declines to
/// measure.
const DATASET_PREFIX: &str = "bars-";

/// The name this desk moves a model's production alias under (MODEL-057).
///
/// Given to [`Platform::name_model_desk`] before every promotion and
/// rollback, so the journalled record and the registry card both answer
/// "who moved it" with a name somebody can go and read the code of. A
/// promotion here has no person behind it; the honest attribution is the
/// desk, by name, rather than a blank.
pub const MODEL_DESK: &str = "qip-deepbrain/learning-desk";

/// The class every round fits and registers unless the board says otherwise.
///
/// Ridge regression: the class whose coefficients a person can read, and the
/// classical baseline ADR 0006 wants computed every time a learned model is.
const BASELINE_CLASS: ModelFamily = ModelFamily::Linear { ridge: 1e-3 };

/// The class every round fits beside the baseline and registers only on an
/// established precedent in the current regime.
const CHALLENGER_CLASS: ModelFamily = ModelFamily::boosted();

/// Why a round registered the class it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassReason {
    /// The board holds no *established* score for the challenger in this
    /// regime — nothing seen, or too little to act on. The baseline is
    /// registered, which is where a desk with no evidence should be.
    NoEstablishedPrecedent,
    /// The challenger's precedent is established and its score is not above
    /// the baseline's in the same regime. A tie keeps the baseline: the
    /// readable class wins unless the other one has actually done better.
    PrecedentBelowBaseline,
    /// The challenger's precedent is established and above the baseline's.
    PrecedentPrefersChallenger,
}

impl ClassReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoEstablishedPrecedent => "no established precedent",
            Self::PrecedentBelowBaseline => "precedent not above the baseline",
            Self::PrecedentPrefersChallenger => "precedent prefers the challenger",
        }
    }
}

/// Which teacher class a round registered, and what the board was told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassChoice {
    /// The regime key the precedent was read under —
    /// `Platform::regime_context`'s `market/volatility` pair.
    pub regime: String,
    /// The family key of the teacher that was registered and distilled.
    pub registered: &'static str,
    pub reason: ClassReason,
    /// Whether the baseline cleared the skill bar this round: the outcome
    /// the board was given for it.
    pub baseline_skilled: bool,
    /// The same for the challenger. `None` where the challenger could not be
    /// fitted at all; a fit the trainer refused is not an observation of
    /// failure and is not scored as one.
    pub challenger_skilled: Option<bool>,
    /// The baseline (champion) and challenger scorecards side by side in
    /// every regime both have been scored in, after this round's outcomes
    /// joined the board (MODEL-043). One line per regime, and the word
    /// "split" when the challenger leads in some and not all, so a regime
    /// win is not averaged into an overall ranking.
    pub standing: String,
    /// Which classes the regime's precedent blended this round, and the
    /// ensemble card registered for them, if one was (R12-MODEL-4006).
    pub ensemble: EnsembleChoice,
}

/// What a round's ensemble selection came to.
///
/// The members are chosen by [`select_members`] from the board's row for the
/// regime the platform classified, before the round's own outcomes join it.
/// One member is not an ensemble and registers no card: the round's single
/// teacher already carries its own interval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnsembleChoice {
    /// The family keys selected in this regime, baseline first.
    pub members: Vec<&'static str>,
    /// The registry reference of the ensemble's card, where two or more
    /// members were blended and registered.
    pub registered: Option<String>,
    /// Why no card was registered, where none was.
    pub unregistered: Option<String>,
}

impl EnsembleChoice {
    pub fn describe(&self) -> String {
        match (&self.registered, &self.unregistered) {
            (Some(reference), _) => {
                format!("ensemble {reference} of {}", self.members.join(" + "))
            }
            (None, Some(reason)) => format!("no ensemble: {reason}"),
            (None, None) => "no ensemble".to_string(),
        }
    }
}

impl ClassChoice {
    pub fn describe(&self) -> String {
        let challenger = match self.challenger_skilled {
            Some(true) => "cleared".to_string(),
            Some(false) => "missed".to_string(),
            None => "was not fitted".to_string(),
        };
        format!(
            "registered {} in {} ({}); baseline {} the bar, challenger {}; {}; standing by \
             regime: {}",
            self.registered,
            self.regime,
            self.reason.as_str(),
            if self.baseline_skilled {
                "cleared"
            } else {
                "missed"
            },
            challenger,
            self.ensemble.describe(),
            self.standing
        )
    }
}

/// Which class to register in `regime`, read from the board before this
/// round's own outcomes join it.
///
/// Fail-closed toward the baseline three ways: no score for the challenger,
/// a score below the board's established band, or a score not strictly
/// above the baseline's all return the baseline. The baseline's own score is
/// required rather than defaulted to the prior, because a comparison with
/// only one side is not a comparison — and since both classes are fitted on
/// every round, a challenger with a score and a baseline without one is a
/// state production cannot reach.
fn choose_class(board: &Scoreboard, regime: &str) -> (ModelFamily, ClassReason) {
    let Some(challenger) = board.score(CHALLENGER_CLASS.as_str(), regime) else {
        return (BASELINE_CLASS, ClassReason::NoEstablishedPrecedent);
    };
    if !challenger.is_confident() {
        return (BASELINE_CLASS, ClassReason::NoEstablishedPrecedent);
    }
    let Some(baseline) = board.score(BASELINE_CLASS.as_str(), regime) else {
        return (BASELINE_CLASS, ClassReason::NoEstablishedPrecedent);
    };
    if challenger.score() > baseline.score() {
        (CHALLENGER_CLASS, ClassReason::PrecedentPrefersChallenger)
    } else {
        (BASELINE_CLASS, ClassReason::PrecedentBelowBaseline)
    }
}

/// Which classes blend in `regime`, and the weight each carries
/// (R12-MODEL-4006), read from the board before this round's own outcomes
/// join it, as [`choose_class`] is.
///
/// A class is a member where its record in this regime is *established* (the
/// board's own evidence band) and its shrunk score is above zero; its weight
/// is that score. So the selection is the regime's: a class that has kept
/// clearing the skill bar here carries more of the blend, one that never has
/// carries none, and a regime the board has not seen blends nothing. No
/// figure is chosen here — the band and the scores are the board's.
///
/// Fail-closed toward the baseline, as the class choice is: where no class
/// qualifies the selection is the baseline alone, which is not an ensemble.
fn select_members(board: &Scoreboard, regime: &str) -> Vec<(ModelFamily, f64)> {
    let members: Vec<(ModelFamily, f64)> = [BASELINE_CLASS, CHALLENGER_CLASS]
        .into_iter()
        .filter_map(|class| {
            let standing = board.score(class.as_str(), regime)?;
            (standing.is_confident() && standing.score() > 0.0).then(|| (class, standing.score()))
        })
        .collect();
    if members.is_empty() {
        vec![(BASELINE_CLASS, 1.0)]
    } else {
        members
    }
}

/// The miscoverage of the prediction interval a registered card records: 0.1
/// asks for an interval that covers nine in ten realised returns.
const CONFORMAL_ALPHA: f64 = 0.1;

/// The one-sided 95% normal quantile the stressed-regime coverage check
/// (R12-MODEL-6074) allows for sampling: a measured coverage is read as a
/// miss only when it falls below `1 - CONFORMAL_ALPHA` by more than
/// `COVERAGE_TOLERANCE_Z * sqrt(alpha * (1 - alpha) / n)`. The figure is the
/// owner's, not this desk's: decision 7 of
/// `docs/blueprint/owner-decisions-2026-11-28.md` gives the tolerance as
/// `1.645 x sqrt(alpha x (1 - alpha) / n)` on rows later than the ones the
/// interval was calibrated on, for stressed and regime-shifted rows alike.
const COVERAGE_TOLERANCE_Z: f64 = 1.645;

/// Fewest stressed rows on which the desk measures an interval's coverage
/// (R12-MODEL-6074). The smallest `n` at which the sampling tolerance above
/// falls below `CONFORMAL_ALPHA` itself: at 0.1 that is 25 (0.0987), where 24
/// gives 0.1007. On fewer rows a model missing every row its interval was
/// meant to miss *and* as many again would still read as sampling noise, so
/// the measurement would refuse nothing and is not taken.
/// `the_stressed_coverage_floor_is_the_smallest_row_count_whose_tolerance_is_below_alpha`
/// pins the derivation. Decision 7 of
/// `docs/blueprint/owner-decisions-2026-11-28.md` sets this floor at 25 and
/// says what falls short of it does: refused at entry, and a stressed or
/// shifted shadow round on fewer rows is lost, never scored.
const MIN_STRESSED_COVERAGE_ROWS: usize = 25;

/// How far below nominal coverage `rows` measured rows may fall before the
/// shortfall is read as miscalibration rather than sampling.
fn coverage_tolerance(rows: usize) -> f64 {
    COVERAGE_TOLERANCE_Z * (CONFORMAL_ALPHA * (1.0 - CONFORMAL_ALPHA) / rows as f64).sqrt()
}

/// How often a `CONFORMAL_ALPHA` interval of `half_width` around each
/// prediction held the realised target, on rows judged in a stressed regime.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StressedCoverage {
    covered: usize,
    rows: usize,
    /// `1 - CONFORMAL_ALPHA - coverage_tolerance(rows)`.
    floor: f64,
}

impl StressedCoverage {
    /// `None` when fewer than [`MIN_STRESSED_COVERAGE_ROWS`] rows are given:
    /// no measurement, rather than one too noisy to refuse anything.
    fn measure(predictions: &[f64], targets: &[f64], half_width: f64) -> Option<Self> {
        let rows = predictions.len().min(targets.len());
        if rows < MIN_STRESSED_COVERAGE_ROWS {
            return None;
        }
        let covered = predictions
            .iter()
            .zip(targets)
            .filter(|(prediction, target)| (*target - *prediction).abs() <= half_width)
            .count();
        Some(Self {
            covered,
            rows,
            floor: 1.0 - CONFORMAL_ALPHA - coverage_tolerance(rows),
        })
    }

    fn coverage(&self) -> f64 {
        self.covered as f64 / self.rows as f64
    }

    /// Written as "not at or above the floor" so a coverage nobody could
    /// compute (a NaN half-width covers nothing, but an incomparable figure
    /// would too) is a miss, never a pass.
    fn miscalibrated(&self) -> bool {
        !matches!(
            self.coverage().partial_cmp(&self.floor),
            Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
        )
    }

    fn describe(&self) -> String {
        format!(
            "its {:.0}% interval covered {} of {} row(s) ({:.4}), below the {:.4} that nominal \
             coverage less the one-sided 95% sampling tolerance allows",
            (1.0 - CONFORMAL_ALPHA) * 100.0,
            self.covered,
            self.rows,
            self.coverage(),
            self.floor
        )
    }
}

/// Why a candidate fitted in the stressed regime `regime` may not enter
/// shadow on its calibration there (R12-MODEL-6074), measured on its own
/// holdout and with or without an incumbent.
///
/// The card's interval is calibrated on this same holdout, and a split
/// conformal interval covers at least `1 - alpha` of the rows it was
/// calibrated on by construction, so measuring it there could never refuse.
/// The holdout is therefore split in time: the interval is calibrated on the
/// earlier half and its coverage measured on the later half, rows it never
/// saw, which is the question "does this model's stated uncertainty hold up
/// under stress" asked out of sample.
///
/// Too few rows to measure is a refusal here, though the rule asks only that
/// the claim be withdrawn: the card was validated in this one regime alone,
/// and a card with no validated regime reads to `ModelCard::regime_gap` as
/// validated everywhere, so withdrawing the claim would widen it. On the
/// committed configuration (`minimum_bars` 256, holdout 0.25) a holdout is at
/// least 64 rows, so the later half is at least 32 and this does not arise.
fn stressed_entry_refusal(regime: &str, predictions: &[f64], targets: &[f64]) -> Option<String> {
    let split = predictions.len().min(targets.len()) / 2;
    let unmeasured = |why: String| {
        format!(
            "its calibration in the stressed regime {regime} could not be measured: {why}; a \
             card validated only in {regime} cannot have that claim withdrawn without reading \
             as validated everywhere, so it does not enter shadow"
        )
    };
    let interval = match ConformalInterval::of_predictions(
        &predictions[..split],
        &targets[..split],
        CONFORMAL_ALPHA,
    ) {
        Ok(interval) => interval,
        Err(error) => return Some(unmeasured(error.message().to_string())),
    };
    match StressedCoverage::measure(
        &predictions[split..],
        &targets[split..],
        interval.half_width(),
    ) {
        None => Some(unmeasured(format!(
            "the later half of its holdout holds {} row(s) and the measurement needs \
             {MIN_STRESSED_COVERAGE_ROWS}",
            predictions.len().min(targets.len()) - split
        ))),
        Some(coverage) if coverage.miscalibrated() => Some(format!(
            "it is miscalibrated in the stressed regime {regime}: calibrated on the earlier half \
             of its holdout, {} on the later half",
            coverage.describe()
        )),
        Some(_) => None,
    }
}

/// How many subjects' held-out tails the desk keeps past their round. Provisional
/// and restrictive: the deep brain rotates through a handful of subjects, and a
/// subject evicted at the bound is the oldest fitted, whose models then wait
/// for their next round as they did before the tails were kept.
const MAX_EARLIER_TAILS: usize = 16;

/// The dataset name a round on `subject` fits under.
fn dataset_name(subject: &ObjectId) -> String {
    format!("{DATASET_PREFIX}{}", subject.as_str())
}

/// Write what a fit was validated on onto its card: the regime the round
/// classified, and the range each feature took in the rows it was fitted and
/// judged on (the holdout tail is validation evidence too).
///
/// Both are read by `ModelRegistry::ineligible_in_regime`, so a standing model
/// is flagged in a regime it was never scored in and on inputs it would have
/// to extrapolate to answer.
fn record_validation_scope(
    card: &mut ModelCard,
    regime: &str,
    fitted_on: &TrainingDataset,
) -> Result<()> {
    card.validated_regimes.insert(regime.to_string());
    let mut bounds = BTreeMap::new();
    for (index, name) in fitted_on.feature_names().iter().enumerate() {
        let column = fitted_on.rows().iter().map(|row| row[index]);
        let low = column.clone().fold(f64::INFINITY, f64::min);
        let high = column.fold(f64::NEG_INFINITY, f64::max);
        bounds.insert(name.clone(), (low, high));
    }
    *card = card.clone().with_training_bounds(bounds)?;
    Ok(())
}

/// Write the campaign and build a fit is attributed to onto its card.
fn stamp_provenance(card: &mut ModelCard, provenance: &Option<(String, String)>) {
    if let Some((campaign_id, code_version)) = provenance {
        card.campaign_id = Some(campaign_id.clone());
        card.code_version = Some(code_version.clone());
    }
}

/// The instrument a card was fitted on, as the card itself records it.
///
/// `None` when the card names no bar dataset at all, and `None` again when it
/// names two different subjects — refusing rather than picking the first,
/// because a model fitted across two instruments has no single window its
/// drift could honestly be measured against, and guessing one is precisely the
/// failure this function exists to stop.
fn card_subject(card: &ModelCard) -> Option<&str> {
    let mut found: Option<&str> = None;
    for dataset in &card.training_datasets {
        let Some(subject) = dataset.strip_prefix(DATASET_PREFIX) else {
            continue;
        };
        match found {
            None => found = Some(subject),
            Some(seen) if seen == subject => {}
            Some(_) => return None,
        }
    }
    found
}

/// The instrument a promoted model's name says it is of: this desk names
/// every model `bar-{family}-{subject}`, and no family name holds a `-`.
fn promotion_subject(name: &str) -> Option<&str> {
    name.strip_prefix("bar-")?
        .split_once('-')
        .map(|(_, subject)| subject)
}

/// A standing model's fitted feature sample, and the instrument it is of.
///
/// The subject is held beside the columns rather than derived when needed: the
/// desk compares samples long after the round that produced them, and a
/// comparison that has to re-derive which instrument a sample came from is one
/// that will eventually derive it wrongly. See [`LearningDesk::reference`].
#[derive(Clone, Debug)]
struct FittedSample {
    subject: String,
    columns: BTreeMap<String, Vec<f64>>,
}

/// The queue every fit the learning desk runs is charged to (R12-FINOPS-10139).
pub const RESEARCH_TRAINING_QUEUE: &str = "central-research";

/// Unfinished jobs the research queue may hold at once (R12-FINOPS-10139).
///
/// Provisional, stated under the owner's 2026-11-23 instruction to decide
/// for them: one, the smallest bound under which a round still runs, because
/// a round fits its baseline to completion before it submits its challenger.
/// A second unfinished job in the queue — a round started before the last
/// finished, or a fit nobody accounted for — is refused before it runs
/// rather than adding unbudgeted compute behind the desk's back.
pub const RESEARCH_QUEUE_CONCURRENCY: usize = 1;

/// Polls the in-process provider needs to finish a job: one to start it, one
/// to fit it. The bound `run_to_completion` polls within.
const LOCAL_TRAINING_POLLS: usize = 2;

/// Where every desk fit is placed: the research queue, on Spot capacity, at
/// standard priority (R12-FINOPS-10139's "Spot where safe").
///
/// Spot is safe here because a research fit lost mid-run costs a rerun on the
/// next round and nothing else — no model in service waits on it; the
/// incumbent keeps serving. `JobScheduling::validate` refuses the unsafe
/// pairing (Spot with `Critical`) at submit, so a later change marking these
/// fits critical without moving them on demand stops rather than runs. The
/// in-process provider has no capacity classes, so the placement is recorded
/// on the job and carried to any provider the desk is later given.
pub fn research_scheduling() -> JobScheduling {
    JobScheduling {
        queue: RESEARCH_TRAINING_QUEUE.to_string(),
        capacity: Capacity::Spot,
        priority: JobPriority::Standard,
    }
}

/// The training provider a learning round submits through, holding the
/// research queue's concurrency quota (R12-FINOPS-10139).
///
/// Before this the desk called `LocalTrainer::fit` directly, so the quota the
/// provider port enforces bounded nothing in any running process. Built per
/// round so the provider's job table, which keeps each job's dataset, cannot
/// grow for the life of the process.
pub fn research_training_provider(seed: u64) -> LocalTrainingProvider {
    LocalTrainingProvider::new(seed)
        .with_quotas(QueueQuotas::new().with(RESEARCH_TRAINING_QUEUE, RESEARCH_QUEUE_CONCURRENCY))
}

/// How the learning loop is tuned.
#[derive(Clone, Debug)]
pub struct LearningConfig {
    /// Fit a model every this many research cycles. Zero disables the loop.
    pub every_cycles: u64,
    /// Bars a subject needs before a fit is worth attempting.
    pub minimum_bars: usize,
    /// Fraction of the tail held out of fitting, by time.
    pub holdout_fraction: f64,
    /// Histogram bins for the population stability index.
    ///
    /// Ten is the convention the index was tabulated against, and the
    /// interpretation bands on [`DriftReport::population_stability_index`]
    /// assume it. Changing it changes what 0.25 means.
    pub drift_bins: usize,
}

impl Default for LearningConfig {
    fn default() -> Self {
        Self {
            every_cycles: 8,
            minimum_bars: 256,
            holdout_fraction: 0.25,
            drift_bins: 10,
        }
    }
}

/// What one learning round produced.
#[derive(Clone, Debug)]
pub struct LearningRound {
    pub subject: String,
    /// The model registered this round, where one was.
    pub registration: Option<ModelRegistration>,
    /// Drift measured against each standing model's own reference sample.
    pub drift: Vec<DriftObservation>,
    /// Models degraded because a feature they read has moved further than the
    /// estimators watching it can explain, and which of their features did.
    ///
    /// §21.1's "one that drifts past its bound marks every model depending on
    /// it as degraded", as the join
    /// [`qip_training::estimators::degraded_models`] computes. Distinct from
    /// [`Self::drift`], which is each model against *its own* fitted sample: a
    /// model can be absent from this map and present there, and the reverse —
    /// a card fitted before the desk last took a stream reference is measured
    /// here even though the desk kept no sample for it.
    pub degraded: BTreeMap<String, BTreeSet<String>>,
    /// Standing models this round could measure for drift by no route,
    /// because their card names no instrument it was fitted on.
    ///
    /// Reported rather than swallowed. A card nobody measures keeps the drift
    /// score `ModelCard::decision_eligibility` reads at zero, so it reads as
    /// undrifted forever — the `MaxExpectedShortfall` shape, a control
    /// connected to a value nothing writes. The desk will not guess an
    /// instrument for such a card, because a drift score taken against the
    /// wrong one is worse than none; so it names the card instead, on the
    /// round line an operator reads.
    ///
    /// Distinct from a card fitted on a *different* subject, which is absent
    /// from this list and from [`Self::drift`] alike: that is ordinary
    /// rotation, and that card is measured on the round its own instrument
    /// comes up.
    pub unattributed: Vec<String>,
    /// Models the registry will no longer let inform a decision, with why.
    pub ineligible: Vec<String>,
    /// The student distilled from this round's teacher onto the same holdout
    /// tail the fit's own diagnostics were scored against.
    ///
    /// Held here rather than acted on: promoting a distillate to the model
    /// the execution path actually runs is a decision for whatever governs
    /// `qip-contracts::policy::PendingPolicy`, not for the desk that fits it.
    /// `None` when no teacher was registered this round, or when the probe
    /// set could not support a fit -- see `distillation_refusal` for why.
    pub distillation: Option<Distillation>,
    /// Why `distillation` is `None` despite a teacher having been
    /// registered this round: the specific reason `distil` refused, so a
    /// caller need not guess whether nothing was attempted or something
    /// failed.
    pub distillation_refusal: Option<String>,
    /// The campaign the window was assembled through (§22.4), when the
    /// engine assembled it through one — every production round does; a
    /// desk driven directly by a test may not have.
    pub campaign: Option<crate::campaign::CampaignSummary>,
    /// One [`TrainingCampaign`] per standing model this round found past its
    /// own drift threshold and answered with the fit it registered
    /// (R12-EXPAND-6032): which model, how far it had drifted, the window the
    /// successor was fitted on and the lineage it inherits. Distinct from
    /// [`Self::campaign`], which is the data-fetch campaign the window came
    /// through. Empty when nothing drifted past its bound.
    pub training_campaigns: Vec<TrainingCampaign>,
    /// Why no campaign opened this round: the stream was refused at the
    /// door — neither a source the platform holds an admission for nor one
    /// it generated, or a standing admission that has stopped granting.
    /// Nothing else on this round is set when this is: no fit, no drift, no
    /// campaign. A fact about one subject and one round, on the round line
    /// where an operator reads it, rather than the error that stopped the
    /// node loop until 2026-09-12.
    pub refused_by_door: Option<String>,
    /// Which teacher class this round registered and why — the board's
    /// answer to "which model class works in this regime". `None` on a round
    /// that registered nothing.
    pub class_choice: Option<ClassChoice>,
    /// What the promote stage did with this round's candidate, once the
    /// engine asked (`LearningDesk::promote_candidate`). `None` on a round
    /// that fitted nothing, or one a test drove without a platform.
    pub promotion: Option<PromotionOutcome>,
    /// Production models retired this round for drifting past their own
    /// threshold, each with the displaced model reactivated in its place
    /// (`LearningDesk::roll_back_degraded`).
    pub rolled_back: Vec<RollBack>,
    /// What the round did with each production model on this subject whose
    /// evaluation predates the subject's latest regime crossing
    /// (`LearningDesk::reverify_after_crossing`). Empty on a round whose
    /// subject did not cross, or whose models were evaluated since.
    pub reverified: Vec<Reverification>,
    /// The production cards on this subject offered to the tournament as
    /// entrants this round, and each offer that was refused or could not be
    /// made (`LearningDesk::offer_card_forecasts`, ADR 0390). `None` on a
    /// round a test drove without a platform.
    pub card_forecasts: Option<CardOffers>,
}

/// What one round offered the tournament from its fitted cards (ADR 0390,
/// R12-MODEL-3089).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardOffers {
    /// The forecasts standing after the offer.
    pub entered: Vec<CardForecast>,
    /// One sentence per production card on the subject that was not
    /// entered, each naming why.
    pub withheld: Vec<String>,
}

/// What became of one production model whose market crossed a regime boundary
/// after it was last evaluated (R12-MODEL-10096).
#[derive(Clone, Debug, PartialEq)]
pub enum Reverification {
    /// Too few rows after the crossing to say anything. Nothing was recorded
    /// and nothing moved; the next round asks again.
    Waiting {
        reference: String,
        fresh_rows: usize,
        required: usize,
    },
    /// The desk holds no artifact it can rescore, or the provider would not
    /// serve or score it. Nothing was recorded and nothing moved.
    Unscorable { reference: String, reason: String },
    /// Evaluated again on rows after the crossing and left standing by the
    /// verifier society.
    Survived {
        reference: String,
        holdout_r2: f64,
        rows: usize,
    },
    /// Refuted after its renewed evaluation, retired, and the model it
    /// displaced reactivated.
    RolledBack {
        retired: String,
        reactivated: String,
        reason: String,
    },
    /// Refuted after its renewed evaluation and not rolled back, with the
    /// kernel's reason — ordinarily that there is no known-good predecessor
    /// to return to. It stays in the promoted set; its failed evaluation is
    /// on its card and on the log.
    Refuted {
        reference: String,
        reason: String,
        not_rolled_back: String,
    },
}

impl Reverification {
    pub fn describe(&self) -> String {
        match self {
            Self::Waiting {
                reference,
                fresh_rows,
                required,
            } => format!(
                "{reference} awaits re-evaluation after a regime crossing: {fresh_rows} row(s) \
                 since, {required} needed"
            ),
            Self::Unscorable { reference, reason } => {
                format!("{reference} could not be re-evaluated after a regime crossing: {reason}")
            }
            Self::Survived {
                reference,
                holdout_r2,
                rows,
            } => format!(
                "{reference} re-evaluated after a regime crossing at R² {holdout_r2:.4} on \
                 {rows} row(s) and re-verified"
            ),
            Self::RolledBack {
                retired,
                reactivated,
                reason,
            } => format!(
                "{retired} refuted after a regime crossing ({reason}), {reactivated} reactivated"
            ),
            Self::Refuted {
                reference,
                reason,
                not_rolled_back,
            } => format!(
                "{reference} refuted after a regime crossing ({reason}) and not rolled back: \
                 {not_rolled_back}"
            ),
        }
    }
}

/// One automatic retirement and the known-good model that replaced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollBack {
    pub retired: String,
    pub reactivated: String,
}

/// The promote stage's answer for one round's candidate.
#[derive(Clone, Debug, PartialEq)]
pub enum PromotionOutcome {
    /// The candidate beat every incumbent on the held-out rows and the
    /// platform journalled the promotion.
    Promoted {
        reference: String,
        /// The digest-named artifact for the composition root to write.
        published: PublishedArtifact,
        /// `DistilledModel::digest()` of the student the manifest names,
        /// where the fidelity policy admitted one.
        distilled: Option<String>,
        /// The production references this promotion retired.
        displaced: Vec<String>,
        /// Root-mean-square error of the candidate on the held-out rows, as
        /// the provider served it. A statistic (`f64`), never money.
        candidate_rmse: f64,
        /// The best incumbent's error on the same rows, where one stood.
        incumbent_rmse: Option<f64>,
        holdout_rows: usize,
        /// The baseline this promotion beat, by name (EXPAND-055): the
        /// strongest production incumbent's reference where one stood, and
        /// otherwise the held-out mean predictor that the skill bar's
        /// R-squared is measured against. Recorded on the promotion itself
        /// so a reader never has to infer what "better" meant.
        baseline: String,
        /// The declared benchmark: the subject's held-out tail, its row
        /// count and the metric, so the comparison can be re-run.
        benchmark: String,
    },
    /// The candidate stays at development stage, and why.
    NotPromoted { reference: String, reason: String },
    /// The model is in shadow: it runs beside production on data that
    /// arrived after its fit, acted on by nothing, and is promoted only
    /// once it has won `required` rounds (R12-EXPAND-6070).
    Shadowed {
        reference: String,
        rounds_won: u32,
        required: u32,
        /// What this round did: entered shadow, or won a round, and on what.
        reason: String,
    },
}

impl PromotionOutcome {
    pub fn reference(&self) -> &str {
        match self {
            Self::Promoted { reference, .. }
            | Self::NotPromoted { reference, .. }
            | Self::Shadowed { reference, .. } => reference,
        }
    }

    /// The artifact to write, on a promotion.
    pub fn published(&self) -> Option<&PublishedArtifact> {
        match self {
            Self::Promoted { published, .. } => Some(published),
            Self::NotPromoted { .. } | Self::Shadowed { .. } => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Promoted {
                reference,
                published,
                distilled,
                displaced,
                candidate_rmse,
                incumbent_rmse,
                holdout_rows,
                baseline,
                benchmark,
            } => format!(
                "promoted {reference} as {} (rmse {candidate_rmse:.6} on {holdout_rows} held-out \
                 row(s); beat baseline {baseline} on {benchmark}{}), {}, {}",
                published.file_name,
                match incumbent_rmse {
                    Some(rmse) => format!(" against the incumbent's {rmse:.6}"),
                    None => " with no incumbent to beat".to_string(),
                },
                match distilled {
                    Some(digest) => format!("distillate {digest} named to the cells"),
                    None => "no distillate admitted so nothing is named to the cells".to_string(),
                },
                if displaced.is_empty() {
                    "nothing displaced".to_string()
                } else {
                    format!("displaced {}", displaced.join(", "))
                }
            ),
            Self::NotPromoted { reference, reason } => {
                format!("{reference} not promoted: {reason}")
            }
            Self::Shadowed {
                reference,
                rounds_won,
                required,
                reason,
            } => {
                format!("{reference} in shadow, {rounds_won} of {required} round(s) won: {reason}")
            }
        }
    }
}

/// The candidate a round fitted, held until the engine asks the platform's
/// provider to rescore it and every incumbent on the same held-out rows.
///
/// Held rather than promoted inside `learn`, because the desk fits without
/// a platform in hand — its own tests drive it that way — and the provider
/// is the platform's (ADR 0083 §4). One candidate at a time: a round that
/// fits replaces the last, and a round that does not fit clears it, so a
/// stale candidate can never be promoted against a newer window's rows.
#[derive(Clone, Debug)]
struct PromotionCandidate {
    subject: String,
    passed_skill_bar: bool,
    teacher: TrainedTeacher,
    distillation: Option<Distillation>,
    /// The holdout tail the fit was scored on and the student was probed on.
    holdout: TrainingDataset,
    /// The regime the platform classified for this round, which every row
    /// of `holdout` was judged in (R12-MODEL-6074).
    regime: String,
}

impl LearningRound {
    /// A round that opened no campaign because the door refused the stream.
    pub fn refused_at_door(subject: &ObjectId, reason: impl Into<String>) -> Self {
        Self {
            subject: subject.as_str().to_string(),
            registration: None,
            drift: Vec::new(),
            degraded: BTreeMap::new(),
            unattributed: Vec::new(),
            ineligible: Vec::new(),
            distillation: None,
            distillation_refusal: None,
            campaign: None,
            training_campaigns: Vec::new(),
            refused_by_door: Some(reason.into()),
            promotion: None,
            rolled_back: Vec::new(),
            reverified: Vec::new(),
            card_forecasts: None,
            class_choice: None,
        }
    }

    /// Every feature that degraded at least one model this round.
    ///
    /// The union of [`Self::degraded`]'s values rather than a second field:
    /// two claims about which features drifted would disagree eventually, and
    /// the one that reaches an operator would be the wrong one.
    pub fn drifted_features(&self) -> BTreeSet<&str> {
        self.degraded
            .values()
            .flatten()
            .map(String::as_str)
            .collect()
    }

    pub fn describe(&self) -> String {
        if let Some(reason) = &self.refused_by_door {
            return format!(
                "learning: no campaign for {} — refused at the door: {reason}",
                self.subject
            );
        }
        let registered = match &self.registration {
            Some(registration) => registration.summarise(),
            None => "no fit this round".to_string(),
        };
        let class = match &self.class_choice {
            Some(choice) => format!("; {}", choice.describe()),
            None => String::new(),
        };
        let distilled = match &self.distillation {
            Some(distillation) => {
                let approved = distillation.is_promotable(&FidelityPolicy::default());
                format!(
                    "; distilled a {} student whose fidelity is {} the default policy",
                    distillation.form().as_str(),
                    if approved { "within" } else { "short of" }
                )
            }
            None => match &self.distillation_refusal {
                Some(reason) => format!("; no student distilled: {reason}"),
                None => String::new(),
            },
        };
        let campaign = match &self.campaign {
            Some(campaign) => format!("; {}", campaign.describe()),
            None => String::new(),
        };
        let campaign = self
            .training_campaigns
            .iter()
            .fold(campaign, |line, retrain| {
                format!("{line}; {}", retrain.describe())
            });
        let unattributed = if self.unattributed.is_empty() {
            String::new()
        } else {
            format!(
                "; {} model(s) measurable against no instrument",
                self.unattributed.len()
            )
        };
        let degraded = if self.degraded.is_empty() {
            String::new()
        } else {
            format!(
                "; {} model(s) degraded by {} drifted feature(s)",
                self.degraded.len(),
                self.drifted_features().len()
            )
        };
        let promotion = match &self.promotion {
            Some(outcome) => format!("; {}", outcome.describe()),
            None => String::new(),
        };
        let promotion = self.rolled_back.iter().fold(promotion, |line, rolled| {
            format!(
                "{line}; rolled back: {} retired for drift, {} reactivated",
                rolled.retired, rolled.reactivated
            )
        });
        let promotion = self.reverified.iter().fold(promotion, |line, outcome| {
            format!("{line}; {}", outcome.describe())
        });
        let promotion = match &self.card_forecasts {
            Some(offers) if !(offers.entered.is_empty() && offers.withheld.is_empty()) => {
                format!(
                    "{promotion}; {} card(s) entered the tournament, {} withheld",
                    offers.entered.len(),
                    offers.withheld.len()
                )
            }
            _ => promotion,
        };
        format!(
            "learning: {registered}{class}; {} model(s) measured for drift, {} \
             ineligible{unattributed}{degraded}{distilled}{promotion}{campaign}",
            self.drift.len(),
            self.ineligible.len()
        )
    }
}

/// One model's drift, and the feature that produced it.
#[derive(Clone, Debug)]
pub struct DriftObservation {
    pub reference: String,
    /// The largest population stability index across the model's features.
    pub population_stability_index: f64,
    /// The feature that produced it. The number alone tells an operator
    /// something moved; this tells them what to look at.
    pub worst_feature: String,
    /// Whether the index has passed *this card's* drift threshold.
    ///
    /// Deliberately not "is this model still decision-eligible".
    /// `decision_eligibility` refuses a development-stage card before it ever
    /// reads the drift score, so reporting eligibility here would say
    /// "ineligible" for every freshly fitted model and read as though drift had
    /// disqualified it. Conflating a stage with a measurement is how a number
    /// that means nothing ends up on a dashboard meaning something.
    pub above_threshold: bool,
}

/// Running totals for the shutdown report.
#[derive(Clone, Copy, Debug, Default)]
pub struct LearningStats {
    pub rounds: u64,
    pub registered: u64,
    /// Fits that did not clear the skill bar. Kept separately because a node
    /// registering only failures is a different problem from one registering
    /// nothing.
    pub without_skill: u64,
    pub drift_measurements: u64,
    /// Rounds whose campaign was refused at the door and so fitted nothing.
    /// Kept separately from `rounds`, which counts fits attempted: a node
    /// refused every round and a node that never came due read differently.
    pub refused_at_door: u64,
    /// Rounds whose candidate the promote stage promoted.
    pub promoted: u64,
    /// Candidates that passed every check and entered shadow.
    pub shadowed: u64,
}

/// A model in its shadow period: what the desk needs to score it on each
/// later round and to promote it once it has won enough (R12-EXPAND-6070).
#[derive(Clone, Debug)]
struct Shadowing {
    reference: String,
    artifact: ModelArtifact,
    distillation: Option<Distillation>,
    /// The latest instant any row its fit, its holdout or a won round has
    /// read. A round scores only rows strictly after it, and a won round
    /// moves it forward, so no round is a win on data the model has seen.
    seen_through: Timestamp,
    /// The regime the shadowed model's training window was judged in. A
    /// round judged in any other regime is a regime shift (owner decision 7,
    /// R12-MODEL-6074) and the model's interval is measured on it whether or
    /// not the new regime is labelled stressed.
    trained_in: String,
}

/// Rows after `seen_through` a shadow round needs before it is scored. Fewer
/// is a window that has not moved on enough to say anything new, and the
/// round waits rather than being judged on a handful of bars.
pub const MIN_FRESH_SHADOW_ROWS: usize = 20;

/// Fits models from observed bars and watches the ones it has fitted age.
pub struct LearningDesk {
    /// Cards the restore could not re-register because the registry was at
    /// `qip_ai::registry::MAX_CARDS`, with the refusal, for the caller to
    /// count and journal (R12-MODEL-9003). Drained by
    /// [`Self::take_cap_refusals`].
    cap_refusals: Vec<(String, String)>,
    /// References already reported refused, so a restore that runs before
    /// every round reports each one once rather than once a round. Bounded
    /// by the cards the log holds.
    cap_reported: BTreeSet<String>,
    config: LearningConfig,
    policy: SkillPolicy,
    registry: ModelRegistry,
    /// This round's candidate for the promote stage; see
    /// [`PromotionCandidate`].
    candidate: Option<PromotionCandidate>,
    /// The newest round's subject and its held-out tail, kept past the
    /// promote stage (which takes `candidate`) so a production model whose
    /// subject crossed a regime boundary can be evaluated again on rows after
    /// the crossing (R12-MODEL-10096). Replaced by every round that fits and
    /// cleared by every round that does not, exactly as `candidate` is.
    renewal_rows: Option<(String, TrainingDataset)>,
    /// The held-out tail of each subject an earlier round fitted, replaced
    /// when the subject is fitted again and bounded by
    /// [`MAX_EARLIER_TAILS`], so a subject the deep brain has rotated away
    /// from is still judged when it crosses a regime boundary
    /// (R12-MODEL-10096, remainder 3: only the round's own subject was
    /// examined, and a production model on any other subject kept its
    /// authority however its regime moved).
    earlier_tails: BTreeMap<String, (u64, TrainingDataset)>,
    /// Counts tails retained, so the oldest can be evicted at the bound.
    tail_clock: u64,
    /// Per subject, the model in shadow, if any. One at a time: a subject
    /// with a model in shadow scores that model on each new window and
    /// fits nothing new into production until it is decided.
    shadowing: BTreeMap<String, Shadowing>,
    /// The artifact of every model this desk promoted, by reference, so an
    /// incumbent can be rescored on a later candidate's held-out rows by
    /// the same provider. Bounded by the registry: a displaced reference is
    /// dropped when its promotion record names it displaced. An incumbent
    /// absent here — a card promoted by a process this desk did not run —
    /// blocks a promotion by name rather than being assumed beaten.
    promoted_artifacts: BTreeMap<String, ModelArtifact>,
    /// Artifacts of models a promotion displaced, kept so a rollback can put
    /// the incumbent back in the position to be rescored (MODEL-045). Bounded
    /// by the number of references ever displaced — in this process, and
    /// since R12-MODEL-9003 in the log a restart restores from — one entry
    /// each, and an entry leaves when its model is reactivated.
    displaced_artifacts: BTreeMap<String, ModelArtifact>,
    /// Per registered model, the feature columns it was fitted on and the
    /// instrument those columns are of.
    ///
    /// Kept because drift is a comparison against *what this model saw*, and
    /// nothing else in the platform remembers that. A drift score computed
    /// against the current window's own earlier half would be measuring the
    /// data's recent stability rather than this model's distance from its
    /// training set.
    ///
    /// The subject is half the key in practice. The deep brain rotates
    /// subjects — `EvolutionEngine::maybe_learn` re-takes the choice every
    /// round from whichever instrument currently carries the greatest notional
    /// depth — and this map was once compared wholesale against whatever
    /// window the round brought. A model fitted on one instrument was then
    /// scored against another's bars, and `ModelCard::decision_eligibility`
    /// refuses on that score: a model could be ruled out of decisions by a
    /// stability index of 12.4 that was about a different instrument. That is
    /// worse than no score, because it reads as a measurement.
    reference: BTreeMap<String, FittedSample>,
    /// The campaign and build the next fit is attributed to
    /// (R12-EXPAND-6076), set by the engine before each round.
    provenance: Option<(String, String)>,
    /// Whether [`Self::promote_candidate`] refuses a card with no campaign
    /// or code version. The engine, which always supplies both, sets it; a
    /// desk driven alone in a test does not.
    require_provenance: bool,
    /// The feature stream as it stood when the desk last fitted, held as
    /// summaries rather than as the stream.
    ///
    /// The reference the *stream-level* drift is taken against, and
    /// deliberately not the same thing as `reference` above. That map answers
    /// "how far is this model from the sample it was fitted on", which is a
    /// question per model and needs the model's own rows. This answers "has
    /// this feature moved further than the estimators watching it can
    /// explain", which is a question about the feature and has one answer for
    /// every model that reads it — which is what makes
    /// [`degraded_models`]' join sound. A drifted set derived per model could
    /// not be joined onto another model's card without asserting that one
    /// model's distance from its own training window says something about a
    /// second model's, which it does not.
    ///
    /// Refreshed on every successful fit, so the comparison is always against
    /// the most recent distribution the desk trained on. A card fitted before
    /// that is compared against a reference newer than its own, which can
    /// only mark it degraded where its own window would not have — the
    /// direction a control is allowed to be wrong in, and it is re-measured
    /// from scratch every round rather than latched.
    ///
    /// Keyed by subject, and that is the narrowest keying the join stays
    /// sound under. "One answer for every model reading this feature" has to
    /// hold, or `degraded_models` is joining one model's distance from its
    /// own training window onto another's card. It holds *within* a subject:
    /// every model fitted on this instrument reads the same `return_1` and the
    /// question "has it moved" has one answer for all of them. It does not
    /// hold across subjects, because `return_1` on one instrument moving says
    /// nothing about `return_1` on another — so a single global reference made
    /// the join unsound in exactly the way the per-model derivation it was
    /// built to avoid would have.
    stream_reference: BTreeMap<String, FeatureEstimators>,
    /// How often each teacher class cleared the skill bar, by regime — the
    /// §5.4 meta-learning board for model classes. Subjects are the two
    /// family keys, contexts are `Platform::regime_context` pairs, so it is
    /// bounded by construction and does not grow with uptime. Read by
    /// [`choose_class`] before a round's own fits are scored onto it.
    classes: Scoreboard,
    /// Where a promoted model's bytes are stored, written before its
    /// promotion record (R12-MODEL-9003). `None` keeps them only in memory,
    /// which is what a desk under test does; the deep brain's root installs
    /// its blob store.
    artifact_store: Option<Arc<dyn BlobStore>>,
    /// The adversarial perturbation suite every candidate must survive before
    /// promotion (R12-MODEL-4021).
    perturbation: PerturbationPolicy,
    /// Whether the registry has been refilled from the log's registration
    /// records this process (R12-MODEL-9003). Done once, before the first
    /// round, so a restart does not lose the cards it registered and never
    /// promoted.
    restored: bool,
    /// Fits attempted, which is what a model's version is drawn from.
    fits: u64,
    seed: u64,
    stats: LearningStats,
    /// The jobs of the latest round that produced a model, as the provider
    /// left them: queue, capacity and terminal state (R12-FINOPS-10139).
    training_jobs: Vec<TrainingJob>,
}

impl std::fmt::Debug for LearningDesk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LearningDesk")
            .field("config", &self.config)
            .field("models", &self.reference.len())
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

/// What [`LearningDesk::restore_artifacts`] fetched: the references whose
/// artifact came back, and those that did not, each with why.
pub type ArtifactRestore = (Vec<String>, Vec<(String, String)>);

impl LearningDesk {
    pub fn new(config: LearningConfig, seed: u64) -> Self {
        Self {
            cap_refusals: Vec::new(),
            cap_reported: BTreeSet::new(),
            config,
            policy: SkillPolicy::default(),
            registry: ModelRegistry::new(),
            candidate: None,
            renewal_rows: None,
            earlier_tails: BTreeMap::new(),
            tail_clock: 0,
            shadowing: BTreeMap::new(),
            promoted_artifacts: BTreeMap::new(),
            displaced_artifacts: BTreeMap::new(),
            reference: BTreeMap::new(),
            provenance: None,
            require_provenance: false,
            stream_reference: BTreeMap::new(),
            classes: Scoreboard::models(),
            artifact_store: None,
            perturbation: PerturbationPolicy::default(),
            restored: false,
            fits: 0,
            seed,
            stats: LearningStats::default(),
            training_jobs: Vec::new(),
        }
    }

    /// Fetch the artifact of every model the platform's log says was
    /// promoted, by the digest its promotion record names, and hold it as
    /// this desk's own (R12-MODEL-9003): the promoted set's under
    /// `promoted_artifacts`, so a restored incumbent can be rescored against
    /// a later candidate, and the rest under `displaced_artifacts`, so a
    /// rollback can reactivate a predecessor. Returns the references fetched
    /// and those that could not be, with why; a missing artifact is reported
    /// rather than assumed, and its incumbent blocks promotion by name.
    pub fn restore_artifacts(
        &mut self,
        platform: &Platform,
        fetch: impl Fn(&str) -> Result<ModelArtifact>,
    ) -> Result<ArtifactRestore> {
        let promoted = platform.model_promotions();
        let mut fetched = Vec::new();
        let mut missing = Vec::new();
        let mut seen = BTreeSet::new();
        for record in platform.model_promotion_history()?.into_iter().rev() {
            if !seen.insert(record.reference.clone()) {
                continue;
            }
            match fetch(&record.artifact_digest) {
                Ok(artifact) => {
                    if promoted.contains_key(&record.reference) {
                        self.promoted_artifacts
                            .insert(record.reference.clone(), artifact);
                    } else {
                        self.displaced_artifacts
                            .insert(record.reference.clone(), artifact);
                    }
                    fetched.push(record.reference);
                }
                Err(error) => missing.push((record.reference, error.message().to_string())),
            }
        }
        Ok((fetched, missing))
    }

    /// Store every candidate's artifact in `store`, under the digest-named
    /// key the store's reader fetches by, before its promotion record is
    /// written (R12-MODEL-9003). A promoted incumbent whose bytes were never
    /// stored could not be rescored after a restart, which stopped promotion
    /// on its subject; written first, a refused write refuses the promotion
    /// instead.
    pub fn with_artifact_store(mut self, store: Arc<dyn BlobStore>) -> Self {
        self.artifact_store = Some(store);
        self
    }

    /// Attack every candidate under `policy` before promotion instead of the
    /// default (R12-MODEL-4021). Refuses a policy that is not one.
    pub fn with_perturbation_policy(mut self, policy: PerturbationPolicy) -> Result<Self> {
        // Validated by attacking a trivially smooth function: the suite's own
        // check, rather than a second copy of it here.
        qip_training::adversarial::attack(|row| Ok(row[0]), &[vec![0.0], vec![1.0]], &policy)?;
        self.perturbation = policy;
        Ok(self)
    }

    /// Refuse to promote a card that cannot be traced to a research campaign
    /// and a build (R12-EXPAND-6076). The production engine turns this on.
    pub const fn requiring_provenance(mut self) -> Self {
        self.require_provenance = true;
        self
    }

    /// Attribute the next round's fits to `campaign_id` and `code_version`.
    pub fn note_provenance(
        &mut self,
        campaign_id: impl Into<String>,
        code_version: impl Into<String>,
    ) {
        self.provenance = Some((campaign_id.into(), code_version.into()));
    }

    /// The model-class board: how often each teacher class cleared the skill
    /// bar, by regime. For an operator reading why a round registered the
    /// class it did; nothing outside this desk writes to it.
    pub const fn class_board(&self) -> &Scoreboard {
        &self.classes
    }

    /// Seed the class board with an outcome a real fit would have produced.
    /// Test-only: the one production writer is a round's own fit, and a
    /// public writer here would let anything forge the precedent the
    /// registration decision reads.
    #[cfg(test)]
    fn observe_class(&mut self, family: &ModelFamily, regime: &str, skilled: bool) {
        self.classes
            .observe(Outcome::binary(family.as_str(), regime, skilled));
    }

    pub const fn stats(&self) -> LearningStats {
        self.stats
    }

    /// The training jobs the latest round submitted (R12-FINOPS-10139).
    pub fn training_jobs(&self) -> &[TrainingJob] {
        &self.training_jobs
    }

    /// Refill the registry from the cards the platform's log holds, once
    /// per process, and return how many were registered (R12-MODEL-9003).
    /// A card already in the registry is left as it is: the in-memory card
    /// is never older than the log's.
    ///
    /// Production cards are restored like any other: the strictly-better
    /// gate in `promote_candidate` reads its incumbents from this registry,
    /// so a production card left out would let any candidate that clears
    /// the skill bar in unopposed, beside the incumbent it never displaced.
    /// An incumbent is rescored by its artifact, which
    /// [`Self::restore_artifacts`] fetches by the digest its promotion
    /// record names; an incumbent whose artifact could not be fetched blocks
    /// promotion on its subject by name, the fail-closed direction. Paired with
    /// `Platform::journal_model_registry` after every round, this is what
    /// makes a registered-but-unpromoted version and its evaluations survive
    /// the restart that rebuilds this desk's registry empty.
    pub fn restore_registry(&mut self, platform: &Platform) -> usize {
        if self.restored {
            return 0;
        }
        self.restored = true;
        let mut restored = 0;
        // The promotion records are the source of truth for what is in
        // production; the registration records are a mirror written beside
        // them, and a process can die between the two writes. So each
        // restored card's stage is reconciled against the promoted set: a
        // card the log promoted is Production, one it promoted and has since
        // displaced is Retired, and a Production card the log never promoted
        // goes back to Validation. Without this a crash between the writes
        // restored a displaced model as the incumbent, which no artifact
        // could rescore, and stopped promotion on its subject for good.
        let promoted: BTreeSet<String> = platform.model_promotions().keys().cloned().collect();
        // When each reference last went into production and last came out of
        // it, by the promotion records' own instants: what a card's lifecycle
        // fields are reconciled to when its stage is.
        let history = platform.model_promotion_history().unwrap_or_default();
        let mut promoted_at: BTreeMap<String, Timestamp> = BTreeMap::new();
        let mut displaced_at: BTreeMap<String, Timestamp> = BTreeMap::new();
        for record in &history {
            promoted_at.insert(record.reference.clone(), record.at);
            for displaced in &record.displaced {
                displaced_at.insert(displaced.clone(), record.at);
            }
        }
        let ever_promoted: BTreeSet<String> = promoted_at.keys().cloned().collect();
        // Versions are also drawn past every promoted one, so a fit after a
        // crash that lost the promoted version's card does not take its name.
        for reference in &ever_promoted {
            if let Some(fit) = reference
                .rsplit_once('@')
                .and_then(|(_, version)| version.strip_prefix("0."))
                .and_then(|rest| rest.strip_suffix(".0"))
                .and_then(|n| n.parse::<u64>().ok())
            {
                self.fits = self.fits.max(fit);
            }
        }
        for card in platform.registered_model_cards() {
            let reference = card.reference();
            let mut card = card.clone();
            // The lifecycle instants follow the stage, from the same records,
            // so a reconciled card does not read as retired while it is in
            // production (decision_eligibility refuses a retired card) or
            // as deployed when it never was.
            if promoted.contains(&reference) {
                card.stage = ModelStage::Production;
                card.retired_at = None;
                card.deployed_at = promoted_at.get(&reference).copied().or(card.deployed_at);
            } else if ever_promoted.contains(&reference) {
                if card.stage == ModelStage::Production {
                    card.stage = ModelStage::Retired;
                }
                if card.stage == ModelStage::Retired {
                    card.retired_at = card.retired_at.or(displaced_at.get(&reference).copied());
                }
            } else if card.stage == ModelStage::Production {
                card.stage = ModelStage::Validation;
                card.deployed_at = None;
                card.retired_at = None;
            }
            // What every promotion record says about this card, replayed in
            // log order: the artifact it was promoted with, the alias move it
            // was promoted or displaced by, and on its first promotion the
            // version it displaced. A card written before its record lacks
            // these, and without them a later rollback to it is refused as
            // "never promoted with an artifact" and its alias history
            // contradicts the log. A move the card already holds (same
            // instant, same direction) is not added twice.
            //
            // The displaced card's move is worded as the kernel worded it
            // live: "displaced by <promoted>: <evidence>" on a promotion, the
            // bare evidence on a rollback, whose two moves share one reading.
            // A rollback record re-promotes a reference an earlier record
            // already promoted, which is how the two are told apart; read
            // bare, a restored history said the displaced model was moved on
            // its successor's evaluation, and what it said depended on where
            // the crash fell.
            let mut first_promotion = true;
            let mut promoted_before: BTreeSet<&str> = BTreeSet::new();
            for record in &history {
                let rollback = !promoted_before.insert(record.reference.as_str());
                let moved_by = record
                    .moved_by
                    .clone()
                    .unwrap_or_else(|| "the promotion log".to_string());
                let evidence = record
                    .evidence
                    .clone()
                    .unwrap_or_else(|| format!("promotion record at {}", record.at));
                let note = |card: &mut ModelCard, assigned: bool| {
                    let held = card
                        .alias_moves
                        .iter()
                        .any(|m| m.at == record.at && m.assigned == assigned);
                    if !held {
                        let evidence = if assigned || rollback {
                            evidence.clone()
                        } else {
                            format!("displaced by {}: {evidence}", record.reference)
                        };
                        card.alias_moves.push(qip_ai::registry::AliasMove {
                            alias: qip_ai::registry::PRODUCTION_ALIAS.to_string(),
                            assigned,
                            moved_by: moved_by.clone(),
                            evidence,
                            at: record.at,
                        });
                    }
                };
                if record.reference == reference {
                    card.artifact_digest = Some(record.artifact_digest.clone());
                    // The parent the registry chose live, when the record
                    // carries it: the most recently deployed of the
                    // displaced, which differs from the first of them when a
                    // promotion displaces two production cards. A record
                    // written before the field existed falls back to the
                    // first displaced reference, as before.
                    if let (Some(parent), false) = (&record.rollback_parent, rollback) {
                        card.rollback_parent = Some(parent.clone());
                    } else if first_promotion && card.rollback_parent.is_none() {
                        card.rollback_parent = record.displaced.first().cloned();
                    }
                    first_promotion = false;
                    note(&mut card, true);
                } else if record.displaced.contains(&reference) {
                    note(&mut card, false);
                }
            }
            card.alias_moves.sort_by_key(|m| m.at);
            let excess = card
                .alias_moves
                .len()
                .saturating_sub(qip_ai::registry::ALIAS_MOVES_RETAINED);
            card.alias_moves.drain(..excess);
            let card = &card;
            // The fit count is what versions are drawn from, and it restarts
            // at zero with the process; left there, the next fit would reuse
            // a restored card's version and `register` would replace it,
            // drift score and evaluations with it. Continue past the highest
            // version the log holds instead.
            if let Some(fit) = card
                .version
                .strip_prefix("0.")
                .and_then(|rest| rest.strip_suffix(".0"))
                .and_then(|n| n.parse::<u64>().ok())
            {
                self.fits = self.fits.max(fit);
            }
            if self.registry.get(&card.reference()).is_none() {
                // The same cap the live registry refused at, so a restored
                // registry refuses where the run did: a replay that admitted
                // what the run refused would not be a replay.
                // R12-MODEL-4021: a card the log promoted comes back on the
                // log's record of that promotion, never on its own say-so.
                match platform.readmit_promoted_card(&mut self.registry, card.clone()) {
                    Ok(()) => restored += 1,
                    Err(refusal) => {
                        if self.cap_reported.insert(card.reference()) {
                            self.cap_refusals
                                .push((card.reference(), refusal.message().to_string()));
                        }
                    }
                }
            }
        }
        restored
    }

    pub const fn enabled(&self) -> bool {
        self.config.every_cycles > 0
    }

    pub const fn registry(&self) -> &ModelRegistry {
        &self.registry
    }

    /// Train and register the microstructure models the cells' folded
    /// residuals on `platform`'s log support (R12-MODEL-7022), into this
    /// desk's registry so the round's journal carries them. Registers only:
    /// promotion needs a recorded trial and then a verified release pack
    /// (ADR 0480).
    pub fn train_microstructure_models(
        &mut self,
        platform: &Platform,
        now: Timestamp,
    ) -> Result<qip_kernel::microstructure_training::MicrostructureTrainingPass> {
        qip_kernel::microstructure_training::train_and_register_all(
            platform.event_log(),
            &mut self.registry,
            &self.policy,
            "qip-deepbrain/microstructure-trainer",
            now,
        )
    }

    /// The registry, mutably, for the governed acts this module does not
    /// perform itself -- promotion above all. Kept separate from `registry`
    /// so that "this desk fitted a model" and "somebody staged it for
    /// decisions" stay two different sentences in the call graph.
    pub const fn registry_mut(&mut self) -> &mut ModelRegistry {
        &mut self.registry
    }

    /// Models this desk has fitted and still holds a reference sample for.
    pub fn tracked(&self) -> usize {
        self.reference.len()
    }

    /// Fit a model if the cadence says so, then measure every standing model
    /// against the window that has arrived since it was fitted.
    ///
    /// `None` means "not this cycle", which is the normal case.
    ///
    /// `regime` is the key the platform classified for this subject
    /// (`Platform::regime_context`), read by the caller and handed in rather
    /// than recomputed here: a desk that classified its own regime would be
    /// a second answer to a question the platform has already answered.
    pub fn maybe_learn(
        &mut self,
        subject: &ObjectId,
        bars: &[Bar],
        regime: &str,
        cycle: u64,
        now: Timestamp,
    ) -> Result<Option<LearningRound>> {
        if !self.due(cycle) || bars.len() < self.config.minimum_bars {
            return Ok(None);
        }
        Ok(Some(self.learn(subject, bars, regime, now)?))
    }

    /// The promote stage for the last round's candidate (blueprint §21.2,
    /// ADR 0083 §5), against the platform's provider.
    ///
    /// `Ok(None)` when no round has fitted since the last call. Every
    /// refusal short of an `Err` is a [`PromotionOutcome::NotPromoted`]
    /// naming its reason, because a candidate that stays at development
    /// stage is a fact for the round line and not a failure of the node
    /// loop. An `Err` is a held-out row the fit itself could not score,
    /// which is a defect in the fit rather than a verdict on it.
    pub fn promote_candidate(
        &mut self,
        platform: &mut Platform,
        now: Timestamp,
    ) -> Result<Option<PromotionOutcome>> {
        let Some(candidate) = self.candidate.take() else {
            return Ok(None);
        };
        if let Some(shadow) = self.shadowing.get(&candidate.subject).cloned() {
            return self.shadow_round(platform, shadow, &candidate, now);
        }
        let reference = candidate.teacher.reference();
        let not_promoted = |reason: String| {
            Ok(Some(PromotionOutcome::NotPromoted {
                reference: reference.clone(),
                reason,
            }))
        };
        if !candidate.passed_skill_bar {
            return not_promoted("it did not clear the skill bar on its own holdout".to_string());
        }
        // Where every feature came from, and that it was audited as of its
        // decision instant (R12-MODEL-4016). The registry refuses a recorded
        // look-ahead at promotion; a card recording no lineage at all is
        // refused here, because the desk is the one producer that always
        // writes it and a card without it was not registered by a fit.
        if let Some(card) = self.registry.get(&reference) {
            if self.require_provenance
                && let Some(gap) = card.provenance_gap()
            {
                return not_promoted(gap);
            }
            let missing = card.features_without_lineage();
            if !missing.is_empty() {
                return not_promoted(format!(
                    "its card records no lineage for {}",
                    missing.join(", ")
                ));
            }
            let findings = card.lineage_findings();
            if !findings.is_empty() {
                return not_promoted(findings.join("; "));
            }
        }
        let artifact = InTreeProvider::pack(&candidate.teacher)?;
        let served = match platform.serve_model(&artifact) {
            Ok(served) => served,
            Err(error) => return not_promoted(error.message().to_string()),
        };
        let rows = candidate.holdout.rows();
        let targets = candidate.holdout.targets();
        if rows.is_empty() {
            return not_promoted("its holdout tail holds no row to score it on".to_string());
        }
        // ADR 0083's "no second arithmetic", checked: the provider's score
        // on every held-out row is the fit's own prediction, exactly. A
        // provider whose arithmetic differed by an ulp would be a second
        // implementation of the model, and the promotion refuses it.
        let mut candidate_scores = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let own = candidate.teacher.predict(row)?;
            let score = match served.score(row) {
                Ok(score) => score,
                Err(error) => return not_promoted(error.message().to_string()),
            };
            if score.to_bits() != own.to_bits() {
                return not_promoted(format!(
                    "the provider scored held-out row {index} at {score} where the fit \
                     predicts {own}; a served model that disagrees with the function it \
                     claims to be is not the model that was evaluated"
                ));
            }
            candidate_scores.push(score);
        }
        // Validated adversarially before acceptance (R12-MODEL-4021): the
        // served model, attacked on the held-out rows by nudging each feature
        // a fraction of its spread either way, must not swing its output on
        // more rows than the policy tolerates. A suite that cannot run (a
        // constant model, too few rows) is a refusal too: robustness that
        // could not be measured was not shown.
        let attacked =
            qip_training::adversarial::attack(|row| served.score(row), rows, &self.perturbation);
        match attacked {
            Ok(report) => {
                if let Some(why) = report.refusal(&self.perturbation) {
                    return not_promoted(format!(
                        "it failed the adversarial perturbation suite: {why}"
                    ));
                }
            }
            Err(error) => {
                return not_promoted(format!(
                    "the adversarial perturbation suite could not run: {}",
                    error.message()
                ));
            }
        }
        let candidate_rmse = rmse(&candidate_scores, targets);
        // R12-MODEL-6074: a candidate fitted in a stressed regime must show
        // its stated uncertainty holds there, before any incumbent is
        // consulted, so a first promotion on an empty subject is held to it
        // as well. Owner decision 7 also measures rows in a shifted regime,
        // one other than the training window's; at entry there are none to
        // measure, because the round classifies one regime and every row of
        // the fit and of its holdout was judged in it
        // (`PromotionCandidate::regime`). A shift first appears in a later
        // window, and `shadow_round` measures it there.
        if qip_ai::registry::is_stressed_regime(&candidate.regime)
            && let Some(refusal) =
                stressed_entry_refusal(&candidate.regime, &candidate_scores, targets)
        {
            return not_promoted(refusal);
        }
        // Every production model on this subject, rescored by the same
        // provider on the same rows. Strictly lower error or nothing: on a
        // tie the incumbent keeps its place, which is the fail-closed
        // direction for a rule with no person behind it.
        let incumbents: Vec<String> = self
            .registry
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .filter(|card| card_subject(card) == Some(candidate.subject.as_str()))
            .map(ModelCard::reference)
            .collect();
        // An incumbent the promotion log names on this subject with no card
        // in the registry — a crash between the promotion record and its
        // cards — is still the incumbent. It is refused by name rather than
        // ignored: ignoring it would let the candidate in unopposed beside a
        // model it never displaced.
        if let Some(orphan) = platform.model_promotions().values().find(|promotion| {
            promotion_subject(&promotion.name) == Some(candidate.subject.as_str())
                && self.registry.get(&promotion.reference).is_none()
        }) {
            return not_promoted(format!(
                "incumbent {} is promoted on this subject by the log but its card is not in the \
                 registry; a candidate cannot be shown better than a model the desk cannot read",
                orphan.reference
            ));
        }
        let mut best_incumbent: Option<f64> = None;
        let mut baseline_name = "the held-out mean predictor (skill bar)".to_string();
        for incumbent in &incumbents {
            if let Some(refusal) = self.stressed_claim_refusal(&reference, incumbent) {
                return not_promoted(refusal);
            }
            let Some(held) = self.promoted_artifacts.get(incumbent) else {
                return not_promoted(format!(
                    "incumbent {incumbent} stands in production and this desk holds no \
                     artifact to rescore it with; a candidate cannot be shown better than a \
                     model nobody can score"
                ));
            };
            let served_incumbent = match platform.serve_model(held) {
                Ok(served) => served,
                Err(error) => return not_promoted(error.message().to_string()),
            };
            let mut scores = Vec::with_capacity(rows.len());
            for row in rows {
                match served_incumbent.score(row) {
                    Ok(score) => scores.push(score),
                    Err(error) => return not_promoted(error.message().to_string()),
                }
            }
            let incumbent_rmse = rmse(&scores, targets);
            // Strictly less, and written as a `partial_cmp` rather than as
            // `>=` because the two differ on the case that matters: an
            // incomparable pair. `candidate >= incumbent` is *false* when
            // either error is NaN, so the `>=` form would promote a
            // candidate whose error could not be computed; this form
            // promotes only on a definite `Less` and refuses everything
            // else, which is the fail-closed direction for a rule with no
            // person behind it.
            if !matches!(
                candidate_rmse.partial_cmp(&incumbent_rmse),
                Some(std::cmp::Ordering::Less)
            ) {
                return not_promoted(format!(
                    "incumbent {incumbent} scores rmse {incumbent_rmse:.6} on the {} held-out \
                     row(s) and the candidate {candidate_rmse:.6}; a candidate that is not \
                     strictly better keeps the incumbent in place",
                    rows.len()
                ));
            }
            if best_incumbent.is_none_or(|best| incumbent_rmse < best) {
                baseline_name.clone_from(incumbent);
            }
            best_incumbent =
                Some(best_incumbent.map_or(incumbent_rmse, |best| best.min(incumbent_rmse)));
        }
        // R12-EXPAND-6070: every check above is a check on the past the fit
        // was handed. The candidate now runs beside production, acted on by
        // nothing (`ModelStage::Shadow` allows no decision), and is promoted
        // only after it beats production on [`MIN_SHADOW_ROUNDS`] later
        // windows (`Self::shadow_round`). The kernel refuses a self-fitted
        // promotion that skipped this stage, so the desk cannot.
        if let Err(error) = self.registry.enter_shadow(&reference, now) {
            return not_promoted(error.message().to_string());
        }
        self.shadowing.insert(
            candidate.subject.clone(),
            Shadowing {
                reference: reference.clone(),
                artifact,
                distillation: candidate.distillation.clone(),
                seen_through: candidate
                    .holdout
                    .times()
                    .iter()
                    .copied()
                    .max()
                    .unwrap_or(now),
                trained_in: candidate.regime.clone(),
            },
        );
        self.stats.shadowed += 1;
        let against = match best_incumbent {
            Some(rmse) => format!("{baseline_name} at rmse {rmse:.6}"),
            None => "no incumbent".to_string(),
        };
        Ok(Some(PromotionOutcome::Shadowed {
            reference,
            rounds_won: 0,
            required: MIN_SHADOW_ROUNDS,
            reason: format!(
                "passed holdout (rmse {candidate_rmse:.6} on {} row(s) against {against}), \
                 adversarial and verifier checks, and entered shadow",
                rows.len()
            ),
        }))
    }

    /// One shadow round for the model in shadow on `candidate`'s subject,
    /// scored on the rows the new window held out (R12-EXPAND-6070).
    ///
    /// Won when the shadowed model's error on those rows is strictly below
    /// production's — every incumbent on the subject, rescored by the same
    /// provider on the same rows — or, with no incumbent, below the
    /// zero-return predictor's. A martingale is the honest no-skill
    /// baseline here: the held-out mean would be computed from the very
    /// targets it is scored on. A lost round retires the shadowed model; the
    /// last of [`MIN_SHADOW_ROUNDS`] won promotes it as
    /// [`ModelProducer::SelfFitted`]. The new window's own fit is not
    /// promoted this round: one model per subject is decided at a time.
    fn shadow_round(
        &mut self,
        platform: &mut Platform,
        shadow: Shadowing,
        candidate: &PromotionCandidate,
        now: Timestamp,
    ) -> Result<Option<PromotionOutcome>> {
        let reference = shadow.reference.clone();
        // Only rows after everything the shadowed model has read: the fit's
        // window, its holdout, and every round it already won. Without this a
        // window that moved on by less than its holdout share scores the
        // model on rows it was trained on, and a win there is an in-sample
        // win counted as a round.
        let fresh: Vec<usize> = candidate
            .holdout
            .times()
            .iter()
            .enumerate()
            .filter(|(_, at)| **at > shadow.seen_through)
            .map(|(index, _)| index)
            .collect();
        if fresh.len() < MIN_FRESH_SHADOW_ROWS {
            return Ok(Some(PromotionOutcome::Shadowed {
                reference: reference.clone(),
                rounds_won: self
                    .registry
                    .get(&reference)
                    .and_then(|card| card.shadow.as_ref())
                    .map_or(0, |record| record.rounds_won),
                required: MIN_SHADOW_ROUNDS,
                reason: format!(
                    "waiting: the new window holds {} row(s) after {}, the latest the shadowed \
                     model has read, and a round needs {MIN_FRESH_SHADOW_ROWS}",
                    fresh.len(),
                    shadow.seen_through.as_secs()
                ),
            }));
        }
        let scored = candidate.holdout.select(&fresh)?;
        let latest = scored.times().iter().copied().max().unwrap_or(now);
        let rows = scored.rows();
        let targets = scored.targets();
        let lost = |desk: &mut Self, reason: String| -> Result<Option<PromotionOutcome>> {
            desk.shadowing.remove(&candidate.subject);
            desk.registry.retire(&reference, now)?;
            Ok(Some(PromotionOutcome::NotPromoted {
                reference: reference.clone(),
                reason: format!("lost its shadow round and is retired: {reason}"),
            }))
        };
        if rows.is_empty() {
            return Ok(Some(PromotionOutcome::NotPromoted {
                reference: reference.clone(),
                reason: "the new window holds no row to score the shadowed model on".to_string(),
            }));
        }
        let served = match platform.serve_model(&shadow.artifact) {
            Ok(served) => served,
            Err(error) => return lost(self, error.message().to_string()),
        };
        let mut scores = Vec::with_capacity(rows.len());
        for row in rows {
            match served.score(row) {
                Ok(score) => scores.push(score),
                Err(error) => return lost(self, error.message().to_string()),
            }
        }
        let shadow_rmse = rmse(&scores, targets);
        // R12-MODEL-6074: rows judged in a stressed regime, or in any regime
        // other than the one the shadowed model's training window was judged
        // in (a regime shift, owner decision 7), are scored for the shadowed
        // model's calibration too, against the interval its card recorded at
        // the fit — rows the interval never saw. With or without an
        // incumbent. A round here needs only `MIN_FRESH_SHADOW_ROWS` (20)
        // fresh rows while the coverage measurement needs
        // `MIN_STRESSED_COVERAGE_ROWS` (25); a stressed or shifted round on
        // 20 to 24 rows is lost, not scored, because decision 7 says a round
        // cannot be won on rows too few to measure, and skipping the
        // measurement there let exactly such a round be won on rmse alone.
        let stressed = qip_ai::registry::is_stressed_regime(&candidate.regime);
        let shifted = candidate.regime != shadow.trained_in;
        if stressed || shifted {
            let judged = if stressed {
                format!("the stressed regime {}", candidate.regime)
            } else {
                format!(
                    "the regime {} (shifted from {}, the regime its training window was judged \
                     in)",
                    candidate.regime, shadow.trained_in
                )
            };
            let half_width = self
                .registry
                .get(&reference)
                .and_then(|card| card.parameters.get("conformal_half_width"))
                .and_then(|value| value.parse::<f64>().ok());
            let Some(half_width) = half_width else {
                return lost(
                    self,
                    format!("its card records no calibrated interval to measure in {judged} on"),
                );
            };
            match StressedCoverage::measure(&scores, targets, half_width) {
                None => {
                    return lost(
                        self,
                        format!(
                            "its calibration in {judged} could not be measured: the round holds \
                             {} new row(s) and a stressed or shifted round needs \
                             {MIN_STRESSED_COVERAGE_ROWS} (owner decision 7)",
                            rows.len()
                        ),
                    );
                }
                Some(coverage) if coverage.miscalibrated() => {
                    return lost(
                        self,
                        format!(
                            "it is miscalibrated in {judged}: {} the fit never saw",
                            coverage.describe()
                        ),
                    );
                }
                Some(_) => {}
            }
        }
        let incumbents: Vec<String> = self
            .registry
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .filter(|card| card_subject(card) == Some(candidate.subject.as_str()))
            .map(ModelCard::reference)
            .collect();
        let mut production: Option<(String, f64)> = None;
        for incumbent in &incumbents {
            if let Some(refusal) = self.stressed_claim_refusal(&reference, incumbent) {
                return lost(self, refusal);
            }
            let Some(held) = self.promoted_artifacts.get(incumbent) else {
                return lost(
                    self,
                    format!("incumbent {incumbent} has no artifact this desk can rescore"),
                );
            };
            let served_incumbent = match platform.serve_model(held) {
                Ok(served) => served,
                Err(error) => return lost(self, error.message().to_string()),
            };
            let mut incumbent_scores = Vec::with_capacity(rows.len());
            for row in rows {
                match served_incumbent.score(row) {
                    Ok(score) => incumbent_scores.push(score),
                    Err(error) => return lost(self, error.message().to_string()),
                }
            }
            let incumbent_rmse = rmse(&incumbent_scores, targets);
            if production
                .as_ref()
                .is_none_or(|(_, best)| incumbent_rmse < *best)
            {
                production = Some((incumbent.clone(), incumbent_rmse));
            }
        }
        let (against, baseline_rmse) = production.clone().unwrap_or_else(|| {
            (
                "the zero-return predictor".to_string(),
                rmse(&vec![0.0; targets.len()], targets),
            )
        });
        // Strictly less, as a `partial_cmp`: an incomparable pair (a NaN
        // error) is a lost round, never a won one.
        if !matches!(
            shadow_rmse.partial_cmp(&baseline_rmse),
            Some(std::cmp::Ordering::Less)
        ) {
            return lost(
                self,
                format!(
                    "rmse {shadow_rmse:.6} against {against}'s {baseline_rmse:.6} on {} row(s) \
                     the fit never saw",
                    rows.len()
                ),
            );
        }
        let evidence = format!(
            "rmse {shadow_rmse:.6} against {against}'s {baseline_rmse:.6} on {} new row(s) of {}",
            rows.len(),
            candidate.subject
        );
        let rounds_won = match self
            .registry
            .record_shadow_round(&reference, &evidence, now)
        {
            Ok(rounds) => rounds,
            Err(error) => {
                return Ok(Some(PromotionOutcome::NotPromoted {
                    reference: reference.clone(),
                    reason: error.message().to_string(),
                }));
            }
        };
        if let Some(held) = self.shadowing.get_mut(&candidate.subject) {
            held.seen_through = latest;
        }
        if rounds_won < MIN_SHADOW_ROUNDS {
            return Ok(Some(PromotionOutcome::Shadowed {
                reference,
                rounds_won,
                required: MIN_SHADOW_ROUNDS,
                reason: format!("won a shadow round: {evidence}"),
            }));
        }
        let student = shadow.distillation.as_ref().and_then(|distillation| {
            distillation
                .approved_student(&FidelityPolicy::default())
                .ok()
        });
        // MODEL-057: the desk names itself before it moves an alias, so
        // the promotion record and the registry both say who moved it. The
        // same name every time; a platform some other desk already named
        // refuses, and that refusal is this candidate's verdict.
        if let Err(error) = platform.name_model_desk(MODEL_DESK) {
            return Ok(Some(PromotionOutcome::NotPromoted {
                reference,
                reason: error.message().to_string(),
            }));
        }
        // ADR 0392 (R12-MODEL-10202): the four promotion tests, run by the
        // kernel on the rows this round scored — bars this process observed
        // after the fit, with the move each one's next bar realised. A
        // failed test is written on the card and the promotion below refuses
        // naming it; a window the tests cannot run on is refused here.
        // R12-MODEL-4021: the student this promotion would name to the
        // cells is attacked by the same suite; one the clearance does not
        // name is not named, and the teacher is promoted without it.
        if let Err(error) = platform.test_model_and_student_for_promotion(
            &mut self.registry,
            &shadow.artifact,
            &scored,
            student,
            now,
        ) {
            return Ok(Some(PromotionOutcome::NotPromoted {
                reference,
                reason: format!("its promotion tests could not run: {}", error.message()),
            }));
        }
        let student = student.filter(|model| {
            self.registry
                .clearance(&reference)
                .and_then(qip_ai::registry::PromotionClearance::distilled_digest)
                == Some(model.digest().as_str())
        });
        // The bytes first (R12-MODEL-9003): a promotion whose artifact is not
        // stored could not be rescored after a restart, so a store that
        // refuses the write refuses the promotion. Rendered as the registry
        // renders a published artifact, under the key its reader fetches by.
        if let Some(store) = &self.artifact_store {
            let stored = serde_json::to_string_pretty(&shadow.artifact)
                .map_err(|error| Error::schema(format!("the artifact cannot be rendered: {error}")))
                .and_then(|contents| {
                    store.put(
                        &format!("{}.json", shadow.artifact.digest),
                        contents.into_bytes(),
                    )
                });
            if let Err(error) = stored {
                return Ok(Some(PromotionOutcome::NotPromoted {
                    reference,
                    reason: format!(
                        "its artifact could not be stored before promotion: {}",
                        error.message()
                    ),
                }));
            }
        }
        let published = match platform.promote_model_from(
            ModelProducer::SelfFitted,
            &mut self.registry,
            &shadow.artifact,
            student,
            &incumbents,
            now,
        ) {
            Ok(published) => published,
            Err(error) => {
                return Ok(Some(PromotionOutcome::NotPromoted {
                    reference,
                    reason: error.message().to_string(),
                }));
            }
        };
        self.shadowing.remove(&candidate.subject);
        for incumbent in &incumbents {
            if let Some(artifact) = self.promoted_artifacts.remove(incumbent) {
                self.displaced_artifacts.insert(incumbent.clone(), artifact);
            }
        }
        self.promoted_artifacts
            .insert(reference.clone(), shadow.artifact.clone());
        self.stats.promoted += 1;
        Ok(Some(PromotionOutcome::Promoted {
            reference,
            published,
            distilled: student.map(|model| model.digest()),
            displaced: incumbents,
            candidate_rmse: shadow_rmse,
            incumbent_rmse: production.map(|(_, rmse)| rmse),
            holdout_rows: rows.len(),
            baseline: against,
            benchmark: format!(
                "rmse on the {} held-out row(s) of {}, the newest window's, after {rounds_won} \
                 shadow round(s)",
                rows.len(),
                candidate.subject
            ),
        }))
    }

    /// Retire every production model that has drifted past its own threshold
    /// and reactivate the one it displaced (blueprint §21.2, MODEL-045).
    ///
    /// Run after the promote stage, so a model this round's candidate already
    /// displaced is not rolled back to. A degraded model with no known-good
    /// predecessor is left where it is: `decision_eligibility` already refuses
    /// it a decision on its drift, and retiring it with nothing behind it
    /// would only empty the slot. Returns what was rolled back.
    pub fn roll_back_degraded(
        &mut self,
        platform: &mut Platform,
        now: Timestamp,
    ) -> Result<Vec<RollBack>> {
        let degraded: Vec<String> = self
            .registry
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .filter(|card| card.drift_score > card.drift_threshold)
            .map(ModelCard::reference)
            .collect();
        if degraded.is_empty() {
            // Said even when nothing drifted, so a drift the last round saw
            // and this one does not is cleared rather than remembered.
            platform.observe_model_drift(&self.registry);
            return Ok(Vec::new());
        }
        // MODEL-057: a rollback moves the alias too, and names this desk.
        platform.name_model_desk(MODEL_DESK)?;
        let mut rolled_back = Vec::new();
        for reference in degraded {
            let Ok(reactivated) = platform.rollback_model(&mut self.registry, &reference, now)
            else {
                continue;
            };
            if let Some(artifact) = self.promoted_artifacts.remove(&reference) {
                self.displaced_artifacts.insert(reference.clone(), artifact);
            }
            if let Some(artifact) = self.displaced_artifacts.remove(&reactivated) {
                self.promoted_artifacts
                    .insert(reactivated.clone(), artifact);
            }
            rolled_back.push(RollBack {
                retired: reference,
                reactivated,
            });
        }
        // What is still drifted after the rollbacks narrows the centre's
        // sizing through the self-model row (R12-RES-7101): a card the
        // rollback retired no longer counts, one it could not roll back does.
        platform.observe_model_drift(&self.registry);
        Ok(rolled_back)
    }

    /// Evaluate again, re-verify, and where refuted roll back every production
    /// model on this round's subject whose latest evaluation predates that
    /// subject's latest regime crossing (R12-MODEL-10096).
    ///
    /// The failure this closes: a regime crossing was read only at promotion.
    /// A model already in production when its market changed kept the
    /// evaluation it was promoted on, from a market that no longer existed,
    /// and nothing looked at it again unless its features happened to drift.
    ///
    /// The order is the point, and a version of this without it was built
    /// and reverted on 2026-10-30. Evaluations were written once, at
    /// registration, so re-verifying against a crossing refuted every
    /// production model on every round after its subject crossed and would
    /// have rolled healthy models back. So the evaluation is renewed first,
    /// on held-out rows *after* the crossing and nothing else, and only a
    /// model with a renewed evaluation is put in front of the society. A
    /// model the new regime has too few rows for waits, unjudged: there is no
    /// evidence against it yet, and `decision_eligibility` already withholds
    /// a card fitted in another regime from decisions.
    ///
    /// The bar is the one the model was registered against, the desk's
    /// [`SkillPolicy`]: held-out R² over the mean predictor, on at least the
    /// policy's minimum of observations. A model that still clears it in the
    /// new regime is recorded as passing and survives the structural-break
    /// critic because its evaluation is now newer than the crossing; one that
    /// does not is recorded as failing, refuted, and rolled back through
    /// [`Platform::rollback_model`].
    ///
    /// A predecessor a rollback reactivates is judged in the same round, on
    /// the same rows, before any cycle reads it, and rolled back in turn if
    /// it fails; each reference is judged at most once a round.
    ///
    /// Only this round's subject is examined, because only its rows are in
    /// hand. A model on another subject is reached on the round that subject
    /// is fitted.
    pub fn reverify_after_crossing(
        &mut self,
        platform: &mut Platform,
        now: Timestamp,
    ) -> Result<Vec<Reverification>> {
        self.reverify_against(platform, Platform::reevaluation_due, now)
    }

    /// Offer the tournament a forecast from each production card on this
    /// round's subject (ADR 0390, R12-MODEL-3089), replacing the subject's
    /// previous offers.
    ///
    /// Each card is scored through the platform's provider on the round's
    /// held-out tail — rows no fit this round saw — and on the newest bar's
    /// feature row. The held-out rows whose realised error, added to the
    /// newest prediction, leaves the next return above zero are counted, and
    /// the count and the row total are what is offered: the kernel derives
    /// the probability, so this desk asserts none. Nothing new is spent: the
    /// serve is the one promotion and renewal already use.
    ///
    /// A production card this desk holds no artifact for, or whose serve
    /// refuses, is withheld with the reason; the platform withholds a card
    /// no decision may use. No card is entered to reach a count.
    ///
    /// Only this round's subject is offered, because only its rows are in
    /// hand; another subject's cards stand until their own bar ends.
    pub fn offer_card_forecasts(
        &mut self,
        platform: &mut Platform,
        bars: &[Bar],
        now: Timestamp,
    ) -> Result<CardOffers> {
        let Some((subject, holdout)) = self.renewal_rows.clone() else {
            return Ok(CardOffers::default());
        };
        let mut offers = CardOffers::default();
        let (Some(newest), Some(live)) = (bars.last(), live_feature_row(bars)) else {
            platform.stage_card_forecasts(&self.registry, &subject, Vec::new(), now);
            return Ok(offers);
        };
        let spacing = bars
            .len()
            .checked_sub(2)
            .and_then(|previous| bars.get(previous))
            .map(|previous| newest.close_time().since(previous.close_time()));
        let Some(bar) = spacing else {
            platform.stage_card_forecasts(&self.registry, &subject, Vec::new(), now);
            return Ok(offers);
        };
        let references: Vec<String> = self
            .registry
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .filter(|card| card_subject(card) == Some(subject.as_str()))
            .map(ModelCard::reference)
            .collect();
        let mut offered = Vec::new();
        for reference in references {
            let Some(held) = self.promoted_artifacts.get(&reference) else {
                offers.withheld.push(format!(
                    "{reference}: this desk holds no artifact for it to score"
                ));
                continue;
            };
            let scored: Result<(Vec<f64>, f64)> = platform.serve_model(held).and_then(|served| {
                let scores: Result<Vec<f64>> =
                    holdout.rows().iter().map(|row| served.score(row)).collect();
                Ok((scores?, served.score(&live)?))
            });
            let (scores, prediction) = match scored {
                Ok(scored) => scored,
                Err(error) => {
                    offers
                        .withheld
                        .push(format!("{reference}: {}", error.message()));
                    continue;
                }
            };
            // The realised error on each held-out row, added to the newest
            // prediction: the next return had the card erred as it did there.
            let ups = scores
                .iter()
                .zip(holdout.targets())
                .filter(|(score, target)| prediction + (**target - **score) > 0.0)
                .count();
            let (Ok(holdout_ups), Ok(holdout_rows)) =
                (u32::try_from(ups), u32::try_from(scores.len()))
            else {
                offers.withheld.push(format!(
                    "{reference}: {} held-out rows is more than a forecast can count",
                    scores.len()
                ));
                continue;
            };
            offered.push(CardForecast {
                reference,
                subject: subject.clone(),
                holdout_ups,
                holdout_rows,
                // The crossing from money to statistics: the close is a
                // price, and the question measures a direction from it.
                from_close: newest.close.to_f64(),
                from_close_time: newest.close_time(),
                bar,
            });
        }
        offers.withheld.extend(platform.stage_card_forecasts(
            &self.registry,
            &subject,
            offered,
            now,
        ));
        offers.entered = platform.standing_card_forecasts(&subject);
        Ok(offers)
    }

    /// [`Self::reverify_after_crossing`] with the reader of "which crossing
    /// has this card not been evaluated since" named, so the renewal and the
    /// rollback can be driven in a test without first staging a market that
    /// crosses a regime boundary.
    fn reverify_against(
        &mut self,
        platform: &mut Platform,
        due: impl Fn(&Platform, &ModelCard) -> Option<Timestamp>,
        now: Timestamp,
    ) -> Result<Vec<Reverification>> {
        let mut outcomes = Vec::new();
        if let Some((subject, holdout)) = self.renewal_rows.clone() {
            outcomes.extend(self.reverify_subject(platform, &due, now, &subject, &holdout)?);
        }
        // Every other subject whose tail is retained, in name order so the
        // round's outcomes are reproducible.
        let others: Vec<(String, TrainingDataset)> = self
            .earlier_tails
            .iter()
            .filter(|(subject, _)| {
                self.renewal_rows
                    .as_ref()
                    .is_none_or(|(current, _)| current != *subject)
            })
            .map(|(subject, (_, tail))| (subject.clone(), tail.clone()))
            .collect();
        for (subject, holdout) in others {
            outcomes.extend(self.reverify_subject(platform, &due, now, &subject, &holdout)?);
        }
        Ok(outcomes)
    }

    /// Move the newest round's tail into the retained set, evicting the
    /// oldest at the bound, before a round replaces or clears it.
    fn retire_renewal_rows(&mut self) {
        if let Some((subject, tail)) = self.renewal_rows.take() {
            self.tail_clock += 1;
            self.earlier_tails.insert(subject, (self.tail_clock, tail));
            while self.earlier_tails.len() > MAX_EARLIER_TAILS {
                let oldest = self
                    .earlier_tails
                    .iter()
                    .min_by_key(|(_, (clock, _))| *clock)
                    .map(|(subject, _)| subject.clone());
                match oldest {
                    Some(subject) => self.earlier_tails.remove(&subject),
                    None => break,
                };
            }
        }
    }

    /// One subject's production models, judged on `holdout`.
    fn reverify_subject(
        &mut self,
        platform: &mut Platform,
        due: &impl Fn(&Platform, &ModelCard) -> Option<Timestamp>,
        now: Timestamp,
        subject: &str,
        holdout: &TrainingDataset,
    ) -> Result<Vec<Reverification>> {
        let mut pending: std::collections::VecDeque<(String, Timestamp)> = self
            .registry
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .filter(|card| card_subject(card) == Some(subject))
            .filter_map(|card| due(platform, card).map(|crossing| (card.reference(), crossing)))
            .collect();
        // Each reference is judged at most once a round. A rollback retires
        // the refuted card and reactivates one it displaced, so the chain is
        // finite already; the set makes that a property of this loop rather
        // than of the registry's history.
        let mut judged: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut outcomes = Vec::new();
        while let Some((reference, crossing)) = pending.pop_front() {
            if !judged.insert(reference.clone()) {
                continue;
            }
            // Strictly after the crossing: a row at or before it describes
            // the regime the model was already evaluated in.
            let fresh: Vec<usize> = holdout
                .times()
                .iter()
                .enumerate()
                .filter(|(_, at)| **at > crossing)
                .map(|(index, _)| index)
                .collect();
            let required = self.policy.minimum_holdout_observations;
            if fresh.len() < required {
                outcomes.push(Reverification::Waiting {
                    reference,
                    fresh_rows: fresh.len(),
                    required,
                });
                continue;
            }
            let Some(held) = self.promoted_artifacts.get(&reference) else {
                outcomes.push(Reverification::Unscorable {
                    reference,
                    reason: "this desk holds no artifact for it to rescore".to_string(),
                });
                continue;
            };
            let scored = holdout.select(&fresh)?;
            let scores: Result<Vec<f64>> = platform
                .serve_model(held)
                .and_then(|served| scored.rows().iter().map(|row| served.score(row)).collect());
            let scores = match scores {
                Ok(scores) => scores,
                Err(error) => {
                    outcomes.push(Reverification::Unscorable {
                        reference,
                        reason: error.message().to_string(),
                    });
                    continue;
                }
            };
            let targets = scored.targets();
            let holdout_r2 = r_squared(&scores, targets);
            // A comparison, so a NaN R² is a failed evaluation and never a
            // passed one.
            let passed = holdout_r2 >= self.policy.minimum_holdout_r2;
            let mut metrics = BTreeMap::new();
            metrics.insert("holdout_r2".to_string(), holdout_r2);
            metrics.insert("holdout_rmse".to_string(), rmse(&scores, targets));
            metrics.insert("holdout_observations".to_string(), fresh.len() as f64);
            self.registry.record_evaluation(
                &reference,
                EvaluationRecord {
                    evaluated_at: now,
                    dataset: scored.name().to_string(),
                    metrics,
                    passed,
                },
            )?;
            let Some(reason) = platform.reverify_model(&self.registry, &reference, now)? else {
                outcomes.push(Reverification::Survived {
                    reference,
                    holdout_r2,
                    rows: fresh.len(),
                });
                continue;
            };
            // MODEL-057: a rollback moves the alias, and names this desk.
            platform.name_model_desk(MODEL_DESK)?;
            match platform.rollback_model(&mut self.registry, &reference, now) {
                Ok(reactivated) => {
                    if let Some(artifact) = self.promoted_artifacts.remove(&reference) {
                        self.displaced_artifacts.insert(reference.clone(), artifact);
                    }
                    if let Some(artifact) = self.displaced_artifacts.remove(&reactivated) {
                        self.promoted_artifacts
                            .insert(reactivated.clone(), artifact);
                    }
                    // The predecessor comes back on an evaluation older
                    // than the crossing that just refuted its successor.
                    // Judged now, on the same rows, before any cycle reads
                    // it: left for the next round it would serve decisions
                    // on a regime it was never evaluated in, which is the
                    // stale authority this re-verification exists to end.
                    if let Some(card) = self.registry.get(&reactivated)
                        && card_subject(card) == Some(subject)
                        && let Some(crossing) = due(platform, card)
                    {
                        pending.push_back((reactivated.clone(), crossing));
                    }
                    outcomes.push(Reverification::RolledBack {
                        retired: reference,
                        reactivated,
                        reason,
                    });
                }
                // The refusal is kept on the outcome: "nothing to roll back
                // to" and "the log could not be written" are different
                // problems, and a swallowed one reads as the first.
                Err(error) => outcomes.push(Reverification::Refuted {
                    reference,
                    reason,
                    not_rolled_back: error.message().to_string(),
                }),
            }
        }
        Ok(outcomes)
    }

    /// Whether the cadence says a round runs this cycle. Split from
    /// [`Self::maybe_learn`] so the engine can assemble the window through a
    /// campaign only on the cycles a fit will actually use it.
    pub const fn due(&self, cycle: u64) -> bool {
        self.config.every_cycles != 0 && cycle.is_multiple_of(self.config.every_cycles)
    }

    /// Bars a subject needs before a fit is worth attempting.
    pub const fn minimum_bars(&self) -> usize {
        self.config.minimum_bars
    }

    /// Why `candidate` may not be promoted on beating `incumbent`, when the
    /// claim is about a stressed regime the incumbent was never validated in
    /// (ADR 0149 decision 10, R12-MODEL-6074).
    ///
    /// The candidate's card names the regime its round was judged in. Where
    /// that regime is stressed, "it beats the incumbent there" is a claim
    /// about a regime the incumbent may never have been scored in, and a win
    /// over a baseline nobody validated under stress is not evidence the
    /// candidate stays calibrated under it.
    fn stressed_claim_refusal(&self, candidate: &str, incumbent: &str) -> Option<String> {
        let claimed = self.registry.get(candidate)?;
        let baseline = self.registry.get(incumbent);
        claimed
            .validated_regimes
            .iter()
            .filter(|regime| qip_ai::registry::is_stressed_regime(regime))
            .find(|regime| baseline.is_none_or(|card| !card.validated_regimes.contains(*regime)))
            .map(|regime| {
                format!(
                    "{candidate} would be promoted on beating {incumbent} in the stressed regime \
                     {regime}, and {incumbent} was never validated in it; a comparative claim \
                     about a stressed regime needs a baseline scored there (ADR 0149 decision 10)"
                )
            })
    }

    /// The cards the restore refused at the registry's cap since the last
    /// call, each with its refusal, for the caller to count and journal.
    pub fn take_cap_refusals(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.cap_refusals)
    }

    /// Whether the registry is at its cap, so the next fit would be refused.
    pub fn registry_full(&self) -> bool {
        self.registry.len() >= qip_ai::registry::MAX_CARDS
    }

    /// Note a round that opened no campaign because the door refused it.
    pub const fn note_door_refusal(&mut self) {
        self.stats.refused_at_door = self.stats.refused_at_door.saturating_add(1);
    }

    /// Fit on a window the caller has already assembled — through a
    /// campaign, in production — refusing one shorter than the minimum
    /// rather than fitting on it.
    pub fn learn_window(
        &mut self,
        subject: &ObjectId,
        bars: &[Bar],
        regime: &str,
        now: Timestamp,
    ) -> Result<LearningRound> {
        if bars.len() < self.config.minimum_bars {
            return Err(Error::invalid(format!(
                "a window of {} bar(s) is below the {} the desk fits on; the campaign that \
                 assembled it should not have",
                bars.len(),
                self.config.minimum_bars
            )));
        }
        self.learn(subject, bars, regime, now)
    }

    fn learn(
        &mut self,
        subject: &ObjectId,
        bars: &[Bar],
        regime: &str,
        now: Timestamp,
    ) -> Result<LearningRound> {
        if regime.trim().is_empty() {
            return Err(Error::invalid(
                "a learning round needs the regime the platform classified for its subject; \
                 an empty key would score every class under one context and the board would \
                 learn which class works in no regime at all — pass `Platform::regime_context`",
            ));
        }
        self.stats.rounds += 1;
        let columns = feature_columns(bars);
        // The newest feature row stands for the inputs the standing models
        // would be asked about next: a model is judged in the regime this
        // round classified and on a window it was not fitted to extrapolate
        // across (R12-MODEL-4020, R12-RISK-4099).
        let latest: BTreeMap<String, f64> = columns
            .iter()
            .filter_map(|(name, column)| column.last().map(|value| (name.clone(), *value)))
            .collect();
        // Every comparison below is scoped to this instrument. A model fitted
        // on another one is left alone this round, not measured against these
        // bars; it is measured when its own subject next comes round.
        let on_subject = subject.as_str();

        // Drift first, against the window as it stands *before* this round's
        // fit joins the registry. Measuring a model against a window that
        // includes the data a newer model was fitted on would be comparing two
        // different questions.
        //
        // Two independent readings feed one score per model, and they are
        // merged by `max` rather than by whichever ran last. A model's own
        // comparison against the sample it was fitted on can be calm while a
        // feature it reads has moved past what the estimators watching it can
        // explain — the maximum across a model's features hides a feature that
        // moved less than another one did. Letting the second reading *lower*
        // the first would be the `MaxExpectedShortfall` failure inverted: not
        // a control that cannot fire, but one rewired to fire less than it did
        // before the wire was added.
        let (stream, current) = self.stream_drift(on_subject, &columns)?;
        let drifted: BTreeSet<String> = stream.keys().cloned().collect();
        // Collected before the registry is borrowed mutably below, and owned
        // because `record_drift` needs the mutable borrow while the join's
        // result is still being read.
        //
        // Only cards this instrument's features can speak for. A card the desk
        // kept no sample for is still here — that is the whole point of the
        // feature-level join — provided the card itself says it was fitted on
        // this subject. One that says nothing is carried out as `unattributed`
        // rather than measured or silently dropped.
        let mut unattributed: Vec<String> = Vec::new();
        let mut dependencies: Vec<(String, Vec<String>)> = Vec::new();
        for card in self.registry.iter() {
            match card_subject(card) {
                Some(fitted_on) if fitted_on == on_subject => {
                    dependencies.push((card.reference(), card.features.clone()));
                }
                Some(_) => {}
                None => unattributed.push(card.reference()),
            }
        }
        let degraded = degraded_models(
            &drifted,
            dependencies
                .iter()
                .map(|(reference, features)| (reference.as_str(), features.as_slice())),
        );

        let mut measured: BTreeMap<String, (f64, String)> = BTreeMap::new();
        for (reference, sample) in &self.reference {
            if sample.subject != on_subject {
                continue;
            }
            if let Some((worst_feature, index)) =
                worst_drift(&sample.columns, &columns, self.config.drift_bins)
            {
                measured.insert(reference.clone(), (index, worst_feature));
            }
        }
        for (reference, features) in &degraded {
            for feature in features {
                let Some(observed) = stream.get(feature) else {
                    continue;
                };
                let index = observed.population_stability_index;
                let entry = measured
                    .entry(reference.clone())
                    .or_insert_with(|| (index, feature.clone()));
                if index > entry.0 {
                    *entry = (index, feature.clone());
                }
            }
        }

        let mut drift = Vec::new();
        for (reference, (index, worst_feature)) in measured {
            self.registry.record_drift(&reference, index)?;
            let above_threshold = self
                .registry
                .get(&reference)
                .is_some_and(|card| index > card.drift_threshold);
            self.stats.drift_measurements += 1;
            drift.push(DriftObservation {
                reference,
                population_stability_index: index,
                worst_feature,
                above_threshold,
            });
        }

        let (registration, distillation, distillation_refusal, class_choice) =
            match self.fit(subject, bars, &columns, regime, now) {
                Ok((registration, distillation, distillation_refusal, choice)) => {
                    if registration.passed {
                        self.stats.registered += 1;
                    } else {
                        self.stats.without_skill += 1;
                    }
                    self.reference.insert(
                        registration.reference.clone(),
                        FittedSample {
                            subject: on_subject.to_string(),
                            columns,
                        },
                    );
                    // The stream reference moves forward only on a round that
                    // fitted, and only for the subject that round fitted on. A
                    // round that could not fit leaves it where it was, so the
                    // next comparison is still against a distribution some
                    // model was actually trained on rather than against the
                    // last window that happened to arrive — and a round on a
                    // different instrument leaves this one's alone, so
                    // rotation does not silently replace one instrument's
                    // reference distribution with another's.
                    self.stream_reference
                        .insert(on_subject.to_string(), current);
                    (
                        Some(registration),
                        distillation,
                        distillation_refusal,
                        Some(choice),
                    )
                }
                // A round that could not fit is not a round that found
                // nothing: too little history, a degenerate target, a
                // dataset the trainer refused. Returned on the round rather
                // than propagated, so one unfittable subject does not stop
                // the node.
                Err(error) => {
                    // A round that could not fit leaves no candidate, so the
                    // engine's promote step cannot promote the previous
                    // window's fit against this one.
                    self.candidate = None;
                    self.retire_renewal_rows();
                    return Ok(LearningRound {
                        subject: subject.as_str().to_string(),
                        registration: None,
                        drift,
                        degraded,
                        unattributed,
                        ineligible: vec![error.message().to_string()],
                        distillation: None,
                        distillation_refusal: None,
                        campaign: None,
                        training_campaigns: Vec::new(),
                        refused_by_door: None,
                        class_choice: None,
                        promotion: None,
                        rolled_back: Vec::new(),
                        reverified: Vec::new(),
                        card_forecasts: None,
                    });
                }
            };

        let ineligible = self
            .registry
            .ineligible_in_regime(now, regime, |card| {
                (card_subject(card) == Some(on_subject)).then_some(&latest)
            })
            .into_iter()
            .map(|(card, reason)| format!("{}: {reason}", card.reference()))
            .collect();

        let training_campaigns = match &registration {
            Some(registered) => {
                self.open_training_campaigns(subject, &drift, &registered.reference, bars, now)?
            }
            None => Vec::new(),
        };
        Ok(LearningRound {
            subject: subject.as_str().to_string(),
            registration,
            drift,
            degraded,
            unattributed,
            ineligible,
            distillation,
            distillation_refusal,
            campaign: None,
            training_campaigns,
            refused_by_door: None,
            class_choice,
            promotion: None,
            rolled_back: Vec::new(),
            reverified: Vec::new(),
            card_forecasts: None,
        })
    }

    /// One campaign per model this round measured past its own threshold,
    /// each naming the fit that answered it.
    ///
    /// The lineage is read off the drifted card itself: the model, and the
    /// source window and feature code it was fitted from, which
    /// [`FeatureLineage::record_on`] wrote there. A card that predates the
    /// lineage carries the model alone rather than an invented digest.
    fn open_training_campaigns(
        &self,
        subject: &ObjectId,
        drift: &[DriftObservation],
        successor: &str,
        bars: &[Bar],
        now: Timestamp,
    ) -> Result<Vec<TrainingCampaign>> {
        let dataset_digest = crate::features::source_digest(bars);
        let mut opened = Vec::new();
        for observed in drift.iter().filter(|o| o.above_threshold) {
            let Some(card) = self.registry.get(&observed.reference) else {
                continue;
            };
            if observed.reference == successor {
                continue;
            }
            let mut teacher_lineage = vec![format!("model:{}", observed.reference)];
            for (key, label) in [
                ("feature_source_digest", "fitted-on"),
                ("feature_code_digest", "feature-code"),
            ] {
                if let Some(value) = card.parameters.get(key) {
                    teacher_lineage.push(format!("{label}:{value}"));
                }
            }
            opened.push(TrainingCampaign::open(CampaignDraft {
                subject: subject.as_str().to_string(),
                replaces: observed.reference.clone(),
                drift_score: observed.population_stability_index,
                drift_threshold: card.drift_threshold,
                worst_feature: observed.worst_feature.clone(),
                dataset_digest: dataset_digest.clone(),
                teacher_lineage,
                successor: successor.to_string(),
                opened_at: now,
            })?);
        }
        Ok(opened)
    }

    /// The features whose distribution has moved further than the estimators
    /// watching them can explain, and the summaries this round produced.
    ///
    /// §21.1's streaming half, as the thing it is for. The four estimators
    /// each declare their own error;
    /// [`StreamingDrift::is_material`] compares the index against the floor
    /// those errors imply, so a feature is "drifted" only when the shift is
    /// larger than two digests of one distribution could manufacture between
    /// them. A fixed threshold here would be comparing signal plus estimator
    /// noise against a number chosen without knowing how much noise there was.
    ///
    /// Empty on this subject's first round, and after any round on this
    /// subject that could not fit, because there is no reference for *this
    /// instrument* to compare against. That is reported as "nothing measured"
    /// by there being no entry, not as "nothing moved" by an index of zero —
    /// and, since the reference is per subject, never as a shift measured
    /// against a distribution belonging to some other instrument.
    ///
    /// The returned summaries are the caller's to install as the next
    /// reference, and are deliberately *not* installed here: a round that
    /// fails to fit must not move the reference, and a function that both
    /// measures and advances the thing it measures against cannot be asked
    /// for one without the other.
    fn stream_drift(
        &mut self,
        on_subject: &str,
        columns: &BTreeMap<String, Vec<f64>>,
    ) -> Result<(BTreeMap<String, StreamingDrift>, FeatureEstimators)> {
        let seed = self.seed;
        let mut current = FeatureEstimators::standard(seed)?;
        for (name, values) in columns {
            for value in values {
                current.observe(name, *value)?;
            }
        }
        let material = match self.stream_reference.get_mut(on_subject) {
            None => BTreeMap::new(),
            Some(reference) => current
                .drift_against(reference, DRIFT_BUCKETS)?
                .into_iter()
                .filter(|(_, drift)| drift.is_material())
                .collect(),
        };
        Ok((material, current))
    }

    fn fit(
        &mut self,
        subject: &ObjectId,
        bars: &[Bar],
        columns: &BTreeMap<String, Vec<f64>>,
        regime: &str,
        now: Timestamp,
    ) -> Result<(
        ModelRegistration,
        Option<Distillation>,
        Option<String>,
        ClassChoice,
    )> {
        let targets = next_bar_returns(bars);
        let audited_rows = audit_features_as_of(bars, columns)?;
        let times: Vec<Timestamp> = bars
            .iter()
            .skip(LOOKBACK)
            .take(targets.len())
            .map(Bar::close_time)
            .collect();
        let names: Vec<String> = FEATURES.iter().map(|name| (*name).to_string()).collect();
        let rows: Vec<Vec<f64>> = (0..targets.len())
            .map(|row| {
                names
                    .iter()
                    .map(|name| {
                        columns
                            .get(name)
                            .and_then(|c| c.get(row))
                            .copied()
                            .unwrap_or(0.0)
                    })
                    .collect()
            })
            .collect();
        if rows.len() != times.len() {
            return Err(Error::invalid(format!(
                "{} feature row(s) against {} timestamp(s); a row whose instant is unknown \
                 cannot be split by time, and a split that is not by time leaks the future",
                rows.len(),
                times.len()
            )));
        }

        let dataset = TrainingDataset::new(dataset_name(subject), names, rows, targets, times)?;
        // Versioned by the desk's own fit count, not by the observation
        // count. `ModelRegistry::register` replaces a card of the same
        // reference outright, and two rounds over the same amount of history
        // produced the same version -- so the second fit silently overwrote the
        // first, taking its drift score back to zero with it. A model whose
        // measured drift is erased by the arrival of its successor is a control
        // that resets itself exactly when it matters.
        self.fits += 1;
        // The precedent is read before this round's fits are scored onto the
        // board, so a round cannot vote for itself: the class registered now
        // is decided by what earlier rounds in this regime showed.
        let (chosen, reason) = choose_class(&self.classes, regime);
        // The blend's members are read at the same point, for the same
        // reason: weights taken after this round's outcomes joined the board
        // would be weights the round's own holdout had a vote in.
        let selection = select_members(&self.classes, regime);
        // The class is in the model's name, so the registry reference a
        // strategy candidate carries says which function it is. Nothing
        // else on the card records the class: `register_fit` copies the
        // features, the dataset and the holdout figures, and a card that
        // could be a linear fit or a sixty-stump ensemble without saying
        // which is a card a reviewer cannot read.
        let spec_for = |family: ModelFamily| {
            TrainingSpec::new(
                format!("bar-{}-{}", family.as_str(), subject.as_str()),
                format!("0.{}.0", self.fits),
                "central-research",
                dataset.name(),
                family,
            )
            .with_purpose(format!(
                "predicts the next bar's return on {} from its own observed bars",
                subject.as_str()
            ))
            .with_horizon(Horizon::Intraday)
            .with_holdout(self.config.holdout_fraction)
            .with_seed(self.seed)
            .with_scheduling(research_scheduling())
        };
        let spec = spec_for(chosen);

        // Both classes are fitted on the same dataset and scored on the same
        // holdout tail, whichever one is registered. The baseline's fit is
        // the round's — a baseline the trainer refuses is a round that could
        // not fit. The challenger's is not: a refused challenger is reported
        // on the choice and given no outcome on the board, because a fit
        // that never happened is not evidence that the class fails here.
        //
        // Both fits go through the research queue's provider, through the
        // training port's own door, `run_to_completion`, so the queue's
        // concurrency quota bounds every fit this desk makes
        // (R12-FINOPS-10139). One fit at a time: the baseline finishes
        // before the challenger is submitted.
        let mut provider = research_training_provider(self.seed ^ self.fits);
        let fitted_baseline = run_to_completion(
            &mut provider,
            spec_for(BASELINE_CLASS),
            &dataset,
            now,
            LOCAL_TRAINING_POLLS,
        );
        let fitted_challenger = run_to_completion(
            &mut provider,
            spec_for(CHALLENGER_CLASS),
            &dataset,
            now,
            LOCAL_TRAINING_POLLS,
        );
        self.training_jobs = [&fitted_baseline, &fitted_challenger]
            .into_iter()
            .filter_map(|fitted| fitted.as_ref().ok())
            .map(|artifact| provider.poll(&artifact.job, now))
            .collect::<Result<Vec<_>>>()?;
        let challenger = fitted_challenger.map(|artifact| artifact.teacher);
        // The baseline is calibrated on the fit set (never the holdout its
        // skill is judged on) and put on record before the challenger is
        // fitted: a challenger is only ever evaluated against a baseline the
        // registry can show, calibration included (ADR 0006, MODEL-031).
        //
        // A baseline whose calibration cannot be fitted (predictions that do
        // not vary over the fit set, a fit set too short to pair) is put on
        // record uncalibrated rather than aborting the round before the
        // record exists, so that `require_calibrated_baseline` below is the
        // gate that refuses it (R12-MODEL-6074): a candidate without a
        // calibrated baseline on record is refused, by the check the
        // requirement names, on the record the registry holds. Until
        // 2026-11-28 the `?` on `calibrated_on` refused first and the
        // requirement check one line later could never fire.
        let (fit_set, _) = dataset.split_at_fraction(spec.holdout_fraction)?;
        let uncalibrated = fitted_baseline?.teacher;
        let baseline = uncalibrated
            .clone()
            .calibrated_on(&fit_set)
            .unwrap_or(uncalibrated);
        let baseline_registration = register_fit(
            &mut self.registry,
            &baseline,
            &self.policy,
            "central-research",
            now,
        )?;
        // Refused, the baseline's card is retired before the refusal returns:
        // it stays on record as the baseline that was refused, and no later
        // round reads it as a standing model.
        if let Err(refusal) =
            require_calibrated_baseline(&self.registry, &baseline_registration.reference)
        {
            self.registry
                .retire(&baseline_registration.reference, now)?;
            return Err(refusal);
        }
        // Every card this round registers names the source window and the
        // code its features came from (MODEL-029).
        let lineage = FeatureLineage::of(bars, now).audited(audited_rows);
        let provenance = self.provenance.clone();
        if self
            .registry
            .get(&baseline_registration.reference)
            .is_some()
        {
            self.registry
                .amend(&baseline_registration.reference, |card| {
                    lineage.record_on(card);
                    record_validation_scope(card, regime, &dataset)?;
                    record_subject(card, subject.as_str())?;
                    stamp_provenance(card, &provenance);
                    card.self_fitted = true;
                    Ok(())
                })?;
        }
        // Skill is judged by the evaluator from the predictions each class
        // made on the holdout tail, never read from the fit's own
        // diagnostics (R12-MODEL-6001): the trainer that produced a model is
        // not the party that says it learned something.
        let (_, holdout) = dataset.split_at_fraction(spec.holdout_fraction)?;
        let evaluator = Evaluator::new(EvaluatorPolicy {
            minimum_observations: self.policy.minimum_holdout_observations,
            minimum_r2: self.policy.minimum_holdout_r2,
        });
        let judged = |teacher: &TrainedTeacher| -> Result<bool> {
            Ok(evaluator
                .judge(&teacher.predict_all(&holdout)?, holdout.targets())?
                .skilled)
        };
        let baseline_skilled = judged(&baseline)?;
        let challenger_skilled = challenger.as_ref().ok().map(judged).transpose()?;
        self.classes.observe(Outcome::binary(
            BASELINE_CLASS.as_str(),
            regime,
            baseline_skilled,
        ));
        if let Some(skilled) = challenger_skilled {
            self.classes
                .observe(Outcome::binary(CHALLENGER_CLASS.as_str(), regime, skilled));
        }
        let ensemble = self.register_ensemble(
            subject,
            regime,
            &selection,
            &baseline,
            challenger.as_ref().ok(),
            &holdout,
            &evaluator,
            (&lineage, &provenance, &dataset),
            now,
        )?;
        let teacher = match chosen {
            ModelFamily::Linear { .. } => baseline,
            ModelFamily::BoostedStumps { .. } => challenger?,
        };
        let choice = ClassChoice {
            ensemble,
            regime: regime.to_string(),
            registered: chosen.as_str(),
            reason,
            baseline_skilled,
            challenger_skilled,
            standing: self
                .classes
                .head_to_head(BASELINE_CLASS.as_str(), CHALLENGER_CLASS.as_str())
                .summarise(),
        };
        // The baseline is already on record; only a challenger still needs
        // registering.
        let registration = match chosen {
            ModelFamily::Linear { .. } => baseline_registration,
            ModelFamily::BoostedStumps { .. } => {
                let registration = register_fit(
                    &mut self.registry,
                    &teacher,
                    &self.policy,
                    "central-research",
                    now,
                )?;
                if self.registry.get(&registration.reference).is_some() {
                    self.registry.amend(&registration.reference, |card| {
                        lineage.record_on(card);
                        record_validation_scope(card, regime, &dataset)?;
                        record_subject(card, subject.as_str())?;
                        stamp_provenance(card, &provenance);
                        card.self_fitted = true;
                        Ok(())
                    })?;
                }
                registration
            }
        };

        // How wide the prediction's error band is, calibrated on the holdout
        // tail the fit never saw (R12-MODEL-4006). A holdout too small for the
        // requested coverage leaves a stated limitation instead of a number
        // that would be a guess.
        if self.registry.get(&registration.reference).is_some() {
            self.registry.amend(&registration.reference, |card| {
                match ConformalInterval::calibrate(&teacher, &holdout, CONFORMAL_ALPHA) {
                    Ok(interval) => {
                        card.parameters.insert(
                            "conformal_alpha".to_string(),
                            format!("{}", interval.alpha()),
                        );
                        card.parameters.insert(
                            "conformal_half_width".to_string(),
                            format!("{}", interval.half_width()),
                        );
                        card.parameters.insert(
                            "conformal_calibration_rows".to_string(),
                            interval.calibration_rows().to_string(),
                        );
                    }
                    Err(error) => card.limitations.push(format!(
                        "no calibrated prediction interval: {}",
                        error.message()
                    )),
                }
                Ok(())
            })?;
        }

        // Distil the teacher into the linear form the execution path is
        // actually allowed to run, probed on the same holdout tail the
        // fit's own diagnostics were scored against. Reusing the training
        // rows as a probe would measure how well the student memorised the
        // teacher's training set, not how well it tracks the teacher's
        // actual behaviour -- the same reason the fit itself is scored on a
        // holdout rather than in sample.
        let probe = dataset
            .split_at_fraction(spec.holdout_fraction)
            .map(|(_, probe)| probe);
        let (distillation, distillation_refusal) = match &probe {
            Ok(probe) => match distil(&teacher, probe, StudentForm::Linear { ridge: 1e-3 }, 0.0) {
                Ok(distillation) => (Some(distillation), None),
                Err(error) => (None, Some(error.message().to_string())),
            },
            Err(error) => (None, Some(error.message().to_string())),
        };
        // Held for the promote stage, which the engine runs with the
        // platform in hand. A holdout the dataset could not split leaves no
        // candidate: there are no rows to rescore an incumbent on, and a
        // promotion decided on nothing is the thing this stage exists to
        // refuse.
        self.retire_renewal_rows();
        self.renewal_rows = probe
            .as_ref()
            .ok()
            .map(|holdout| (subject.as_str().to_string(), holdout.clone()));
        self.candidate = probe.ok().map(|holdout| PromotionCandidate {
            subject: subject.as_str().to_string(),
            passed_skill_bar: registration.passed,
            teacher,
            distillation: distillation.clone(),
            holdout,
            regime: regime.to_string(),
        });

        Ok((registration, distillation, distillation_refusal, choice))
    }

    /// Blend the classes the regime selected and register the blend's card
    /// (R12-MODEL-4006).
    ///
    /// The card is the ensemble's own: its members and their shares, the
    /// regime the shares were read under, how far the members stand apart on
    /// the holdout, the evaluator's judgement of the *blend's* predictions,
    /// and a conformal interval calibrated on the blend's own holdout errors
    /// — not a member's interval, which describes a different function. The
    /// weights come from earlier rounds' outcomes, so the holdout the
    /// interval is calibrated on had no part in choosing them.
    ///
    /// It stays at development stage and is not offered for promotion: the
    /// platform's provider serves the two teacher forms and a blend is
    /// neither, and the card says so. One selected member, or a selected
    /// class the trainer could not fit, registers nothing and says why.
    #[allow(clippy::too_many_arguments)]
    fn register_ensemble(
        &mut self,
        subject: &ObjectId,
        regime: &str,
        selection: &[(ModelFamily, f64)],
        baseline: &TrainedTeacher,
        challenger: Option<&TrainedTeacher>,
        holdout: &TrainingDataset,
        evaluator: &Evaluator,
        (lineage, provenance, dataset): (
            &FeatureLineage,
            &Option<(String, String)>,
            &TrainingDataset,
        ),
        now: Timestamp,
    ) -> Result<EnsembleChoice> {
        let members: Vec<&'static str> =
            selection.iter().map(|(class, _)| class.as_str()).collect();
        let unregistered = |reason: String| EnsembleChoice {
            members: members.clone(),
            registered: None,
            unregistered: Some(reason),
        };
        if selection.len() < 2 {
            return Ok(unregistered(format!(
                "{regime} selects {} alone",
                members.join(", ")
            )));
        }
        let mut fitted = Vec::with_capacity(selection.len());
        for (class, weight) in selection {
            let teacher = match class {
                ModelFamily::Linear { .. } => Some(baseline),
                ModelFamily::BoostedStumps { .. } => challenger,
            };
            let Some(teacher) = teacher else {
                return Ok(unregistered(format!(
                    "{regime} selects {} and it could not be fitted this round",
                    class.as_str()
                )));
            };
            fitted.push((teacher.clone(), *weight));
        }
        let ensemble = Ensemble::weighted(fitted)?;
        let predictions = ensemble.predict_all(holdout)?;
        let judgement = evaluator.judge(&predictions, holdout.targets())?;

        let mut metrics = BTreeMap::new();
        metrics.insert("holdout_r2".to_string(), judgement.r2);
        metrics.insert(
            "holdout_rmse".to_string(),
            rmse(&predictions, holdout.targets()),
        );
        metrics.insert(
            "holdout_observations".to_string(),
            judgement.observations as f64,
        );
        let name = format!("bar-ensemble-{}", subject.as_str());
        let version = format!("0.{}.0", self.fits);
        let mut card = ModelCard::new(
            qip_core::ModelId::from_string(format!("{name}@{version}")),
            name,
            version,
            "central-research",
            now,
        )
        .with_features(baseline.feature_names().to_vec())
        .with_training_data(vec![dataset.name().to_string()])
        .with_benchmark(format!(
            "holdout R-squared over the mean predictor on {}",
            dataset.name()
        ))
        .with_purpose(format!(
            "share-weighted blend of {} for the next bar's return on {}, members and shares \
             selected by the class board in {regime}",
            members.join(" and "),
            subject.as_str()
        ))
        .with_limitation(
            "a research-lane blend, not a served form: the provider serves a single teacher \
             and this card is not offered for promotion",
        );
        if !judgement.skilled {
            card = card.with_limitation("the blend did not clear the skill bar on its holdout");
        }
        card.parameters
            .insert("ensemble_regime".to_string(), regime.to_string());
        for (reference, share) in ensemble.shares() {
            card.parameters
                .insert(format!("ensemble_share:{reference}"), format!("{share}"));
        }
        card.parameters.insert(
            "ensemble_disagreement".to_string(),
            format!("{}", ensemble.disagreement(holdout)?),
        );
        match ConformalInterval::of_predictions(&predictions, holdout.targets(), CONFORMAL_ALPHA) {
            Ok(interval) => {
                card.parameters.insert(
                    "conformal_alpha".to_string(),
                    format!("{}", interval.alpha()),
                );
                card.parameters.insert(
                    "conformal_half_width".to_string(),
                    format!("{}", interval.half_width()),
                );
                card.parameters.insert(
                    "conformal_calibration_rows".to_string(),
                    interval.calibration_rows().to_string(),
                );
            }
            Err(error) => card.limitations.push(format!(
                "no calibrated prediction interval: {}",
                error.message()
            )),
        }
        card.evaluations.push(EvaluationRecord {
            evaluated_at: now,
            dataset: dataset.name().to_string(),
            metrics,
            passed: judgement.skilled,
        });
        lineage.record_on(&mut card);
        record_validation_scope(&mut card, regime, dataset)?;
        record_subject(&mut card, subject.as_str())?;
        stamp_provenance(&mut card, provenance);
        card.self_fitted = true;
        let reference = card.reference();
        self.registry.register(card)?;
        Ok(EnsembleChoice {
            members,
            registered: Some(reference),
            unregistered: None,
        })
    }
}

/// Root-mean-square error of scores against targets, over the rows both
/// have. A statistic over returns, `f64` throughout; nothing here is money.
fn rmse(scores: &[f64], targets: &[f64]) -> f64 {
    let n = scores.len().min(targets.len());
    if n == 0 {
        return f64::INFINITY;
    }
    let sum: f64 = scores
        .iter()
        .zip(targets)
        .map(|(score, target)| (score - target).powi(2))
        .sum();
    (sum / n as f64).sqrt()
}

/// R² of scores against targets over the mean predictor, as
/// `qip_training::local` scores a holdout: one minus the residual sum of
/// squares over the total about the targets' own mean, and zero where the
/// targets have no variance to be a share of. A statistic, `f64` throughout.
fn r_squared(scores: &[f64], targets: &[f64]) -> f64 {
    let n = scores.len().min(targets.len());
    if n == 0 {
        return f64::NAN;
    }
    let mean = targets.iter().take(n).sum::<f64>() / n as f64;
    let mut residual = 0.0;
    let mut total = 0.0;
    for (score, target) in scores.iter().zip(targets) {
        residual += (target - score).powi(2);
        total += (target - mean).powi(2);
    }
    if total > 1e-18 {
        1.0 - residual / total
    } else {
        0.0
    }
}

/// The largest population stability index across the features two samples
/// share, and the feature that produced it.
///
/// The maximum and not the mean: a model reading eight features of which one
/// has moved outside its training range is extrapolating, and averaging that
/// against seven stable features reports a calm number for exactly the case
/// where a fitted function's error stops being bounded by anything measured.
fn worst_drift(
    reference: &BTreeMap<String, Vec<f64>>,
    current: &BTreeMap<String, Vec<f64>>,
    bins: usize,
) -> Option<(String, f64)> {
    reference
        .iter()
        .filter_map(|(name, sample)| {
            let live = current.get(name)?;
            let report = DriftReport::compare(sample, live, bins);
            Some((name.clone(), report.population_stability_index))
        })
        .max_by(|left, right| left.1.total_cmp(&right.1))
}

/// Rows the as-of audit recomputes. Each recomputation is linear in the
/// window, so the audit samples evenly (always including the first and last
/// row) rather than turning a fit quadratic.
const AUDIT_ROWS: usize = 48;

/// Recompute sampled feature rows as of their own decision instant and refuse
/// a stored value that differs (MODEL-030).
///
/// Row `i` is decided at `bars[LOOKBACK + i]`, so it may read nothing later.
/// Two recomputations hold it to that: with every bar after the decision bar
/// removed, and with the bar after it (the one the target spans) overwritten
/// by a copy of the decision bar. A feature that reads past the decision
/// instant, or the very bar its own target is made of, comes out different
/// in one of the two, and the fit is refused rather than the leak being
/// carried into a model that backtests beautifully and cannot trade.
/// (A target bar identical to its decision bar would hide a read of it; the
/// truncation recomputation still catches anything further out.)
///
/// Returns the number of rows audited, so a caller can tell "examined and
/// clean" from "examined nothing".
fn audit_features_as_of(bars: &[Bar], columns: &BTreeMap<String, Vec<f64>>) -> Result<usize> {
    let rows = columns.values().next().map_or(0, Vec::len);
    if rows == 0 {
        return Err(Error::invalid(
            "no feature rows to audit; an audit that examined nothing is not a clean audit",
        ));
    }
    let step = rows.div_ceil(AUDIT_ROWS).max(1);
    let mut sampled: Vec<usize> = (0..rows).step_by(step).collect();
    if sampled.last() != Some(&(rows - 1)) {
        sampled.push(rows - 1);
    }
    for &row in &sampled {
        let at = LOOKBACK + row;
        let truncated = feature_columns(&bars[..=at + 1]);
        let mut perturbed_bars = bars[..=at + 1].to_vec();
        perturbed_bars[at + 1] = bars[at].clone();
        let perturbed = feature_columns(&perturbed_bars);
        for (name, stored) in columns {
            let held = stored.get(row).map(|value| value.to_bits());
            for (how, recomputed) in [("truncated", &truncated), ("perturbed", &perturbed)] {
                let again = recomputed
                    .get(name)
                    .and_then(|column| column.get(row))
                    .map(|value| value.to_bits());
                if held != again {
                    return Err(Error::invalid(format!(
                        "feature {name} at row {row} is not the value computable as of its \
                         decision bar ({how} recomputation differs); a value that depends on \
                         bars after the decision instant is look-ahead, and a model fitted on it \
                         would be fitted on the future"
                    )));
                }
            }
        }
    }
    Ok(sampled.len())
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use crate::features::ratio;

    /// R12-MODEL-4021: `ModelRegistry::promote` is private, and production is
    /// entered only by `promote_artifact` spending a measured promotion
    /// clearance. These tests are about what a production card does, not about
    /// how it was measured, so they stage the promotion as the kernel would: a
    /// passing record on fixture bytes named for the reference, the clearance
    /// that record earns (tests may mint one; production may not), and the real
    /// `promote_artifact`, whose own refusals still apply.
    trait PromoteCleared {
        fn promote_cleared(
            &mut self,
            reference: &str,
            at: qip_core::Timestamp,
        ) -> qip_core::error::Result<()>;
    }

    impl PromoteCleared for qip_ai::registry::ModelRegistry {
        fn promote_cleared(
            &mut self,
            reference: &str,
            at: qip_core::Timestamp,
        ) -> qip_core::error::Result<()> {
            let artifact = qip_ai::serving::ModelArtifact::new(
                reference,
                qip_ai::serving::ModelFormat::DistilledLinear,
                serde_json::Value::String(format!("test fixture for {reference}")),
            );
            let tests = qip_ai::registry::PromotionTests {
                artifact_digest: artifact.digest.clone(),
                window: "test-fixture".to_string(),
                rows: 1,
                ran_at: at,
                results: qip_ai::registry::PROMOTION_TESTS
                    .iter()
                    .map(|name| {
                        (
                            (*name).to_string(),
                            qip_ai::registry::PromotionTest {
                                passed: true,
                                evidence: "test fixture".to_string(),
                            },
                        )
                    })
                    .collect(),
            };
            if self.get(reference).is_some() {
                self.lodge_clearance(
                    qip_ai::registry::PromotionClearance::minted_by_measured_promotion_tests(
                        reference,
                        &tests,
                        "test-fixture",
                        None,
                    )?,
                );
            }
            self.promote_artifact(&artifact, at).map(|_| ())
        }
    }

    fn subject() -> ObjectId {
        ObjectId::from_string("OBJ0000000000000000000AAA")
    }

    /// A second instrument. The deep brain rotates subjects, so two of them
    /// reaching one desk is the ordinary case rather than a contrived one.
    fn other_subject() -> ObjectId {
        ObjectId::from_string("OBJ0000000000000000000ZZZ")
    }

    fn at() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    /// The regime key a production round hands in from
    /// `Platform::regime_context`; the pair shape is the platform's.
    const REGIME: &str = "trending/calm";

    /// Record a completed shadow stage for a desk-fitted card, for a test that
    /// stages a promotion by hand to reach a branch past it. The registry
    /// refuses to promote a self-fitted card any other way (R12-EXPAND-6070).
    /// ADR 0392 fixture: the four promotion tests, run on the held-out rows
    /// of the desk's current candidate, with the premise that it passed
    /// them. For the tests here that promote through the platform directly
    /// and are about what follows a promotion.
    fn tested(desk: &mut LearningDesk, artifact: &ModelArtifact) -> Result<()> {
        let recorded = desk
            .candidate
            .as_ref()
            .ok_or_else(|| Error::not_found("a candidate to test"))?
            .holdout
            .clone();
        let tests = qip_kernel::central::models::run_promotion_tests(
            &InTreeProvider,
            &mut desk.registry,
            artifact,
            &recorded,
            at(),
        )?;
        assert_eq!(
            tests.gap(&artifact.digest),
            None,
            "premise: the candidate passed its four promotion tests"
        );
        Ok(())
    }

    fn completed_shadow(registry: &mut ModelRegistry, reference: &str) -> Result<()> {
        registry.enter_shadow(reference, at())?;
        for round in 1..=i64::from(MIN_SHADOW_ROUNDS) {
            registry.record_shadow_round(
                reference,
                "staged by the test",
                at().saturating_add(qip_core::Duration::from_secs(round)),
            )?;
        }
        Ok(())
    }

    /// A completed paper trial (ADR 0436): what `Platform::promote_model`
    /// requires of a training-pipeline candidate, staged for the tests here
    /// that promote through it rather than through the desk's own shadow.
    fn tried(registry: &mut ModelRegistry, reference: &str) -> Result<()> {
        for round in 1..=i64::from(qip_ai::registry::MIN_TRIAL_ROUNDS) {
            registry.record_trial_round(
                reference,
                qip_ai::registry::TrialVenue::Paper,
                "staged by the test",
                at().saturating_add(qip_core::Duration::from_secs(round)),
            )?;
        }
        Ok(())
    }

    /// Drive the candidate `desk` holds through its shadow stage
    /// (R12-EXPAND-6070): the first call enters shadow, and each round fits
    /// the same learnable series extended by `SHADOW_STEP` bars per round, a
    /// minute apart, so every round holds rows after everything the shadowed
    /// model has read. `bars` must be `tests_support::learnable(n)`; only its
    /// length is read. Returns the last outcome: `Promoted` after
    /// `MIN_SHADOW_ROUNDS` won rounds, or whatever stopped it first.
    fn through_shadow(
        desk: &mut LearningDesk,
        platform: &mut Platform,
        bars: &[Bar],
        from_cycle: u64,
        start: Timestamp,
    ) -> Result<Option<PromotionOutcome>> {
        let len = bars.len();
        through_shadow_on(
            desk,
            platform,
            |step| super::tests_support::learnable(len + step)[step..].to_vec(),
            from_cycle,
            start,
        )
    }

    /// Bars per shadow round: each round's window has moved on by this many.
    const SHADOW_STEP: usize = 150;

    /// [`through_shadow`] over any window: round `n` fits the bars
    /// `window(n * SHADOW_STEP)` returns, which must be the same window moved
    /// on by that many bars. For a test whose premise needs a later fit to
    /// beat an earlier one, the window must make that true by construction
    /// (`learnable_regimes`, with each fit's window inside one regime),
    /// because on a stationary series the rounds are a coin flip between two
    /// fits of the same model.
    fn through_shadow_on(
        desk: &mut LearningDesk,
        platform: &mut Platform,
        window: impl Fn(usize) -> Vec<Bar>,
        from_cycle: u64,
        start: Timestamp,
    ) -> Result<Option<PromotionOutcome>> {
        through_shadow_for(desk, platform, &subject(), window, from_cycle, start)
    }

    /// [`through_shadow_on`] for a named subject, for a test whose platform
    /// must know the instrument the desk fits.
    fn through_shadow_for(
        desk: &mut LearningDesk,
        platform: &mut Platform,
        subject: &ObjectId,
        window: impl Fn(usize) -> Vec<Bar>,
        from_cycle: u64,
        start: Timestamp,
    ) -> Result<Option<PromotionOutcome>> {
        let Some(entered) = desk.promote_candidate(platform, start)? else {
            return Ok(None);
        };
        if !matches!(entered, PromotionOutcome::Shadowed { .. }) {
            return Ok(Some(entered));
        }
        let mut last = entered;
        for round in 1..=u64::from(MIN_SHADOW_ROUNDS) {
            let at = start.saturating_add(qip_core::Duration::from_mins(round as i64));
            let moved = window(SHADOW_STEP * round as usize);
            desk.maybe_learn(subject, &moved, REGIME, from_cycle + round, at)?;
            last = desk
                .promote_candidate(platform, at)?
                .ok_or_else(|| Error::not_found("a shadow round's candidate"))?;
            if !matches!(last, PromotionOutcome::Shadowed { .. }) {
                break;
            }
        }
        Ok(Some(last))
    }

    /// R12-MODEL-4021, the reader's distilled-student finding: the promote
    /// stage named its student to the cells on fidelity to the teacher
    /// alone. It now runs the promotion tests with the student, so the
    /// adversarial suite attacks the student's own outputs, and names a
    /// student only when the clearance does. Premise first: the round
    /// distilled a student, so a `None` below would be a finding, not an
    /// absence.
    ///
    /// Mutation: pass `None` for the student to
    /// `test_model_and_student_for_promotion` in `shadow_round` — the
    /// clearance names no student, none is named, and the first
    /// `assert_eq!` fires.
    #[test]
    fn the_promote_stage_names_a_distilled_student_only_after_the_attack_ran_on_it() -> Result<()> {
        let mut platform = serving_platform()?;
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(400);
        desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        // A student the fidelity policy admits, distilled from the round's
        // own teacher with a vanishing ridge: the desk's fixture distils
        // one the policy refuses, so without this the stage would name
        // nothing and the test would prove nothing.
        let (teacher, probe) = desk
            .candidate
            .as_ref()
            .map(|candidate| (candidate.teacher.clone(), candidate.holdout.clone()))
            .ok_or_else(|| Error::not_found("premise: a candidate"))?;
        let faithful = distil(&teacher, &probe, StudentForm::Linear { ridge: 1e-12 }, 0.0)?;
        assert!(
            faithful.is_promotable(&FidelityPolicy::default()),
            "premise: the student is faithful enough to be named: {:?}",
            FidelityPolicy::default().shortfalls(faithful.fidelity())
        );
        let Some(PromotionOutcome::Shadowed { .. }) =
            desk.promote_candidate(&mut platform, at())?
        else {
            return Err(Error::invalid("premise: the candidate entered shadow"));
        };
        if let Some(shadow) = desk.shadowing.get_mut(subject().as_str()) {
            shadow.distillation = Some(faithful.clone());
        }
        let mut outcome = None;
        for round in 1..=u64::from(MIN_SHADOW_ROUNDS) {
            let later = at().saturating_add(qip_core::Duration::from_mins(round as i64));
            let moved = super::tests_support::learnable(400 + SHADOW_STEP * round as usize)
                [SHADOW_STEP * round as usize..]
                .to_vec();
            desk.maybe_learn(&subject(), &moved, REGIME, 1 + round, later)?;
            outcome = desk.promote_candidate(&mut platform, later)?;
            if !matches!(outcome, Some(PromotionOutcome::Shadowed { .. })) {
                break;
            }
        }
        let outcome = outcome.ok_or_else(|| Error::not_found("a promotion outcome"))?;
        let PromotionOutcome::Promoted {
            reference,
            distilled,
            ..
        } = &outcome
        else {
            return Err(Error::invalid(format!(
                "premise: the candidate was promoted: {}",
                outcome.describe()
            )));
        };
        let card = desk
            .registry()
            .get(reference)
            .ok_or_else(|| Error::not_found("the promoted card"))?;
        let attacked = card
            .promotion_tests
            .as_ref()
            .and_then(|tests| {
                tests
                    .results
                    .get(qip_ai::registry::DISTILLED_ADVERSARIAL_TEST)
            })
            .cloned();
        let digest = faithful.student().digest();
        assert_eq!(
            attacked.as_ref().map(|test| test.passed),
            Some(true),
            "the student the stage would name was not attacked: {attacked:?}"
        );
        assert!(
            attacked
                .as_ref()
                .is_some_and(|test| test.evidence.starts_with(&format!("student {digest}:"))),
            "the attack ran on another student than the one named: {attacked:?}"
        );
        assert_eq!(distilled.as_deref(), Some(digest.as_str()));
        assert_eq!(
            platform
                .model_promotions()
                .get(reference)
                .and_then(|record| record.distilled.as_ref())
                .map(|entry| entry.digest.clone()),
            Some(digest),
            "the signed record names a different student"
        );
        Ok(())
    }

    /// R12-EXPAND-6034: a challenger the learning desk promotes over the
    /// champion advances the platform's model pack. The new pack names the
    /// previous pack as its predecessor, lists the displaced champion as
    /// removed and the challenger as added, and `pack_membership` rebuilds
    /// it from `model_pack_lineage`. Until this test, the pack lineage was
    /// proven only by kernel tests calling `promote_model` themselves, so a
    /// desk whose promotion stopped reaching the kernel would have left the
    /// lineage frozen at its first pack with nothing failing.
    ///
    /// Mutations: delete the `promote_model_from` call in
    /// `LearningDesk::shadow_round`; skip `succeed_model_pack` in the
    /// kernel's promotion path.
    #[test]
    fn a_challenger_the_learning_desk_promotes_over_the_champion_advances_the_platforms_model_pack()
    -> Result<()> {
        let mut platform = serving_platform()?;
        let mut desk = learning_desk();
        // One window per regime of `learnable_regimes`, so the challenger
        // beats the champion by construction (see `through_shadow_on`).
        let window = |offset: usize, len: usize| {
            move |step: usize| {
                super::tests_support::learnable_regimes(offset + len + step)[offset + step..]
                    .to_vec()
            }
        };
        desk.maybe_learn(&subject(), &window(0, 400)(0), REGIME, 1, at())?;
        let first = through_shadow_on(&mut desk, &mut platform, window(0, 400), 1, at())?
            .ok_or_else(|| Error::not_found("a champion candidate"))?;
        let PromotionOutcome::Promoted {
            reference: champion,
            ..
        } = &first
        else {
            return Err(Error::invalid(format!(
                "premise: the champion was promoted: {}",
                first.describe()
            )));
        };
        let before = platform
            .model_pack()
            .cloned()
            .ok_or_else(|| Error::not_found("the champion's pack"))?;
        assert!(
            before.added.contains_key(champion),
            "premise: the first pack holds the champion"
        );

        let later = at().saturating_add(qip_core::Duration::from_hours(1));
        desk.maybe_learn(&subject(), &window(1_000, 1_200)(0), REGIME, 10, later)?;
        let second = through_shadow_on(&mut desk, &mut platform, window(1_000, 1_200), 10, later)?
            .ok_or_else(|| Error::not_found("a challenger candidate"))?;
        let PromotionOutcome::Promoted {
            reference: challenger,
            displaced,
            ..
        } = &second
        else {
            return Err(Error::invalid(format!(
                "premise: the challenger was promoted: {}",
                second.describe()
            )));
        };
        assert!(
            displaced.contains(champion),
            "premise: the challenger displaced the champion: {}",
            second.describe()
        );

        let after = platform
            .model_pack()
            .cloned()
            .ok_or_else(|| Error::not_found("the challenger's pack"))?;
        assert_ne!(after.id, before.id, "the pack did not advance");
        assert_eq!(after.predecessor.as_deref(), Some(before.id.as_str()));
        assert!(after.removed.contains(champion), "{after:?}");
        assert!(after.added.contains_key(challenger), "{after:?}");
        assert!(!after.kept.contains(champion), "{after:?}");

        let lineage = platform.model_pack_lineage()?;
        assert_eq!(
            lineage.last(),
            Some(&after),
            "the log's lineage ends elsewhere"
        );
        let members = qip_kernel::model_serving::pack_membership(&lineage, &after.id)?;
        assert_eq!(
            members.get(challenger),
            after.added.get(challenger),
            "the rebuilt pack lost the challenger"
        );
        assert!(
            !members.contains_key(champion),
            "the rebuilt pack still holds the champion"
        );
        Ok(())
    }

    /// R12-MODEL-9003: a restore applies the live registry's cap. A log
    /// holding more cards than the cap (two registries journaled into it)
    /// restores up to the cap and reports each card it refused once, for
    /// the engine to count and journal. Mutation: drop the push in
    /// `restore_registry`'s refusal arm — the overflow card is refused
    /// silently and the report assertion fails.
    #[test]
    fn a_restore_past_the_cap_refuses_the_overflow_and_reports_it_once() -> Result<()> {
        use qip_ai::registry::{MAX_CARDS, ModelCard};
        let mut platform = serving_platform()?;
        let card = |n: usize| {
            ModelCard::new(
                qip_core::ModelId::from_string(format!("m-overflow-{n}")),
                "overflow",
                format!("7.{n}.0"),
                "research",
                at(),
            )
        };
        let mut first = ModelRegistry::new();
        for n in 0..MAX_CARDS {
            first.register(card(n))?;
        }
        let mut second = ModelRegistry::new();
        second.register(card(MAX_CARDS))?;
        platform.journal_model_registry(&first, at())?;
        platform.journal_model_registry(&second, at())?;
        assert_eq!(
            platform.registered_model_cards().count(),
            MAX_CARDS + 1,
            "premise: the log holds one card past the cap"
        );

        let mut desk = learning_desk();
        desk.restore_registry(&platform);
        assert_eq!(desk.registry().len(), MAX_CARDS);
        let refused = desk.take_cap_refusals();
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].1.contains("its cap"), "{:?}", refused[0]);
        // Reported once: a second restore finds the same overflow and stays
        // quiet about it.
        desk.restore_registry(&platform);
        assert!(desk.take_cap_refusals().is_empty());
        Ok(())
    }

    fn learning_desk() -> LearningDesk {
        LearningDesk::new(
            LearningConfig {
                every_cycles: 1,
                minimum_bars: 64,
                ..LearningConfig::default()
            },
            7,
        )
    }

    /// A platform serving through the in-tree provider, as the deep brain's
    /// root assembles one (ADR 0083 §4).
    fn serving_platform() -> Result<Platform> {
        let config = qip_kernel::PlatformConfig::default();
        let (context, _clock) = qip_core::Context::deterministic(at(), config.seed);
        Platform::new_serving(
            config,
            context,
            qip_observability::Telemetry::silent(),
            qip_financial::universe::Universe::new(),
            qip_risk::limits::LimitSet::conservative_default(),
            Box::new(InTreeProvider),
        )
    }

    #[test]
    fn a_drifted_model_with_nothing_to_return_to_still_narrows_the_centre_until_it_recovers()
    -> Result<()> {
        // The failure this guards (R12-RES-7101): a model that drifted with no
        // predecessor to fall back to was refused decisions and nothing else,
        // so the centre kept sizing as if its panel were healthy. The round
        // reports what is still drifted after it has rolled back what it could.
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;

        // Premise: healthy, and nothing is named.
        assert!(desk.roll_back_degraded(&mut platform, at())?.is_empty());
        assert!(platform.drifted_models().is_empty());

        let threshold = desk
            .registry
            .get(&reference)
            .map(|card| card.drift_threshold)
            .ok_or_else(|| Error::not_found("the card"))?;
        desk.registry.record_drift(&reference, threshold * 2.0)?;
        let later = at().saturating_add(qip_core::Duration::from_mins(1));
        assert!(
            desk.roll_back_degraded(&mut platform, later)?.is_empty(),
            "premise: a lone model has nothing to roll back to"
        );
        assert!(
            platform.drifted_models().contains(&reference),
            "the drifted model is not named to the platform: {:?}",
            platform.drifted_models()
        );

        // Recovery clears the reading on the next round.
        desk.registry.record_drift(&reference, 0.0)?;
        desk.roll_back_degraded(&mut platform, later)?;
        assert!(platform.drifted_models().is_empty());
        Ok(())
    }

    #[test]
    fn a_production_model_that_drifts_past_its_threshold_is_retired_and_the_one_it_displaced_returns()
    -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);

        let first_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let first_reference = first_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a first candidate"))?;

        // A successor the platform promotes over it, as a better fit would be.
        let second_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;
        let second_reference = second_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a second registration"))?
            .reference
            .clone();
        let second_artifact = InTreeProvider::pack(
            &desk
                .candidate
                .as_ref()
                .ok_or_else(|| Error::not_found("the second candidate"))?
                .teacher,
        )?;
        let later = at().saturating_add(qip_core::Duration::from_mins(1));
        completed_shadow(&mut desk.registry, &second_reference)?;
        tried(&mut desk.registry, &second_reference)?;
        tested(&mut desk, &second_artifact)?;
        platform.promote_model(
            &mut desk.registry,
            &second_artifact,
            None,
            std::slice::from_ref(&first_reference),
            later,
        )?;
        // The bookkeeping `promote_candidate` does when it displaces.
        if let Some(artifact) = desk.promoted_artifacts.remove(&first_reference) {
            desk.displaced_artifacts
                .insert(first_reference.clone(), artifact);
        }
        desk.promoted_artifacts
            .insert(second_reference.clone(), second_artifact);
        assert!(
            !desk.promoted_artifacts.contains_key(&first_reference),
            "premise: the displaced model is no longer held for rescoring"
        );

        // Premise: the successor stands, undrifted, so a rollback now would be
        // a rollback of a healthy model.
        assert_eq!(
            desk.registry.get(&second_reference).map(|card| card.stage),
            Some(ModelStage::Production)
        );
        assert!(
            desk.roll_back_degraded(&mut platform, later)?.is_empty(),
            "a model within its drift threshold was rolled back"
        );

        let threshold = desk
            .registry
            .get(&second_reference)
            .map(|card| card.drift_threshold)
            .ok_or_else(|| Error::not_found("the second card"))?;
        desk.registry
            .record_drift(&second_reference, threshold * 2.0)?;
        let rolled = desk.roll_back_degraded(
            &mut platform,
            later.saturating_add(qip_core::Duration::from_mins(1)),
        )?;
        assert_eq!(
            rolled,
            vec![RollBack {
                retired: second_reference.clone(),
                reactivated: first_reference.clone()
            }]
        );
        assert_eq!(
            desk.registry.get(&second_reference).map(|card| card.stage),
            Some(ModelStage::Retired)
        );
        assert_eq!(
            desk.registry.get(&first_reference).map(|card| card.stage),
            Some(ModelStage::Production)
        );
        assert!(platform.model_promotions().contains_key(&first_reference));
        assert!(!platform.model_promotions().contains_key(&second_reference));
        assert!(
            desk.promoted_artifacts.contains_key(&first_reference),
            "the reactivated model cannot be rescored by the next candidate"
        );
        Ok(())
    }

    /// A serving platform that watches `obj-BBB` under a tight quoted spread,
    /// as `qip-kernel/tests/regime_boundary.rs` stages one, so a later spread
    /// blow-out moves the subject's regime key and the platform marks a
    /// crossing.
    fn regime_platform() -> Result<Platform> {
        use qip_financial::asset_class::{InstrumentType, Sector};
        use qip_financial::object::FinancialObject;
        use qip_financial::quality::Provenance;
        use qip_market::bar::Interval;
        use qip_market_ingestion::adapter::SensedRecord;

        let mut universe = qip_financial::universe::Universe::new();
        for symbol in ["AAA", "BBB"] {
            universe.insert(
                FinancialObject::builder(
                    ObjectId::from_string(format!("obj-{symbol}")),
                    symbol,
                    InstrumentType::CommonStock,
                    qip_financial::costs::LiquidityProfile::listed(
                        qip_core::Decimal::from_int(5_000_000),
                        3.0,
                    ),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(qip_core::dec!("100"))
                .provenance(Provenance::synthetic("test", at()))
                .build(at())?,
            )?;
        }
        let config =
            qip_kernel::PlatformConfig::default().with_exploration_share(qip_core::dec!("0.05"));
        let (context, _clock) = qip_core::Context::deterministic(at(), config.seed);
        let mut platform = Platform::new_serving(
            config,
            context,
            qip_observability::Telemetry::silent(),
            universe,
            qip_risk::limits::LimitSet::conservative_default(),
            Box::new(InTreeProvider),
        )?;
        let count = 120_usize;
        for (symbol, seed) in [("AAA", 11_u64), ("BBB", 22_u64)] {
            let mut state = seed;
            let mut price = 100.0_f64;
            let bars: Vec<SensedRecord> = (0..count)
                .map(|i| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    let step = ((state % 1_000_000) as f64 / 1_000_000.0 - 0.5) * 0.02;
                    let open = price;
                    price *= step.exp();
                    SensedRecord::Bar(Box::new(Bar {
                        object_id: ObjectId::from_string(format!("obj-{symbol}")),
                        venue: "XNYS".to_string(),
                        interval: Interval::Day,
                        open_time: at()
                            .saturating_sub(qip_core::Duration::from_days((count - i) as i64)),
                        open: qip_core::Decimal::from_f64(open).unwrap_or(qip_core::Decimal::ONE),
                        high: qip_core::Decimal::from_f64(open.max(price) * 1.002)
                            .unwrap_or(qip_core::Decimal::ONE),
                        low: qip_core::Decimal::from_f64(open.min(price) * 0.998)
                            .unwrap_or(qip_core::Decimal::ONE),
                        close: qip_core::Decimal::from_f64(price).unwrap_or(qip_core::Decimal::ONE),
                        volume: qip_core::dec!("1000000"),
                        trade_count: 5_000,
                        vwap: qip_core::Decimal::from_f64((open + price) / 2.0),
                        quality: qip_financial::quality::DataQuality::default(),
                    }))
                })
                .collect();
            platform.observe(bars);
        }
        for day in 0..3 {
            platform.observe(vec![spread_quote(
                at().saturating_sub(qip_core::Duration::from_days(3 - day)),
                10.0,
            )]);
        }
        platform.run_cycle(at());
        Ok(platform)
    }

    /// A quote on `obj-BBB` whose half-spread is `bps` basis points of a
    /// hundred-dollar mid.
    fn spread_quote(at: Timestamp, bps: f64) -> qip_market_ingestion::adapter::SensedRecord {
        let half = 100.0 * bps / 20_000.0;
        qip_market_ingestion::adapter::SensedRecord::Quote(qip_market::quote::Quote {
            object_id: ObjectId::from_string("obj-BBB"),
            venue: "XNYS".to_string(),
            at,
            capture_time: at,
            sequence: None,
            bid: qip_core::Decimal::from_f64(100.0 - half).unwrap_or(qip_core::Decimal::ONE),
            ask: qip_core::Decimal::from_f64(100.0 + half).unwrap_or(qip_core::Decimal::ONE),
            bid_size: qip_core::dec!("1000"),
            ask_size: qip_core::dec!("1000"),
            quality: qip_financial::quality::DataQuality::default(),
        })
    }

    /// The reader `reverify_after_crossing` takes from the platform, for a
    /// test that names the crossing instead of staging a market that makes
    /// one: due while the card's latest evaluation is older than `crossing`.
    fn due_since(crossing: Timestamp) -> impl Fn(&Platform, &ModelCard) -> Option<Timestamp> {
        move |_, card| {
            card.latest_evaluation()
                .is_none_or(|evaluation| evaluation.evaluated_at < crossing)
                .then_some(crossing)
        }
    }

    /// R12-MODEL-10096, the half that was missing and the half that was
    /// reverted. The subject's quoted spread blows out after its model was
    /// promoted, the platform marks the crossing, and the next round
    /// evaluates the model again on rows after it. The series did not change
    /// character, so the model still clears the bar: it is recorded as
    /// passing, re-verified, left in production, and not asked again.
    ///
    /// A version of this built on 2026-10-30 re-verified without renewing the
    /// evaluation, and so refuted every production model on every round after
    /// its subject crossed. The last two assertions are that failure.
    ///
    /// Mutations: hand `|_, _| None` to `reverify_against` in
    /// `reverify_after_crossing` — nothing is reverified and the first
    /// assertion fails; skip `record_evaluation` — the evaluation instant
    /// assertion fails and the second call reverifies again.
    /// R12-MODEL-3089, ADR 0390. Until this the desk's production models
    /// never forecast anything the tournament scored. The count is recounted
    /// here from the served model and the round's own held-out rows, so a
    /// desk that offered a figure it did not count is caught.
    #[test]
    fn a_production_card_is_offered_to_the_tournament_with_the_count_of_held_out_errors_that_leave_the_next_bar_up()
    -> Result<()> {
        let bbb = ObjectId::from_string("obj-BBB");
        let mut desk = learning_desk();
        let mut platform = regime_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&bbb, &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        // Premise: before it is promoted the card is not an entrant.
        let before = desk.offer_card_forecasts(&mut platform, &bars, at())?;
        assert!(before.entered.is_empty(), "{before:?}");
        let promoted = through_shadow_for(
            &mut desk,
            &mut platform,
            &bbb,
            |step| super::tests_support::learnable(400 + step)[step..].to_vec(),
            1,
            at(),
        )?;
        assert!(
            matches!(promoted, Some(PromotionOutcome::Promoted { .. })),
            "premise: the model reached production: {promoted:?}"
        );
        let window = super::tests_support::learnable(460)[60..].to_vec();
        desk.maybe_learn(&bbb, &window, REGIME, 9, at())?;

        let offers = desk.offer_card_forecasts(&mut platform, &window, at())?;
        let entered = offers
            .entered
            .iter()
            .find(|forecast| forecast.reference == reference)
            .ok_or_else(|| Error::not_found(format!("the production card's offer: {offers:?}")))?;

        let (_, holdout) = desk
            .renewal_rows
            .clone()
            .ok_or_else(|| Error::not_found("the round's held-out rows"))?;
        let held = desk
            .promoted_artifacts
            .get(&reference)
            .ok_or_else(|| Error::not_found("the promoted artifact"))?;
        let served = platform.serve_model(held)?;
        let live = crate::features::live_feature_row(&window)
            .ok_or_else(|| Error::not_found("the newest feature row"))?;
        let prediction = served.score(&live)?;
        let mut ups = 0_u32;
        for (row, target) in holdout.rows().iter().zip(holdout.targets()) {
            if prediction + (target - served.score(row)?) > 0.0 {
                ups += 1;
            }
        }
        let rows = u32::try_from(holdout.rows().len()).map_err(|_| Error::invalid("rows"))?;
        assert!(rows > 0, "premise: the round held rows out");
        assert!(
            ups > 0 && ups < rows,
            "premise: the held-out errors disagree about the next bar ({ups} of {rows}), so a \
             count that ignored them would not match"
        );
        assert_eq!((entered.holdout_ups, entered.holdout_rows), (ups, rows));
        let newest = &window[window.len() - 1];
        let previous = &window[window.len() - 2];
        assert_eq!(
            entered.from_close.to_bits(),
            newest.close.to_f64().to_bits()
        );
        assert_eq!(entered.from_close_time, newest.close_time());
        assert_eq!(
            entered.bar,
            newest.close_time().since(previous.close_time()),
            "the span is the bars' own spacing"
        );
        assert_eq!(entered.subject, "obj-BBB");
        assert_eq!(
            platform.standing_card_forecasts("obj-BBB"),
            offers.entered,
            "what the desk reports entered is what the tournament holds"
        );

        // The platform, not the desk, is the door: a card no decision may
        // use, another subject's card and an unregistered one are refused.
        let development = desk
            .registry
            .iter()
            .find(|card| card.stage != ModelStage::Production)
            .map(ModelCard::reference)
            .ok_or_else(|| Error::not_found("premise: a card that is not in production"))?;
        let offer = |reference: &str, subject: &str| CardForecast {
            reference: reference.to_string(),
            subject: subject.to_string(),
            ..entered.clone()
        };
        let refused = platform.stage_card_forecasts(
            &desk.registry,
            "obj-BBB",
            vec![
                offer(&development, "obj-BBB"),
                offer("nobody@1", "obj-BBB"),
                offer(&reference, "obj-BBB"),
            ],
            at(),
        );
        assert_eq!(refused.len(), 2, "{refused:?}");
        let standing = platform.standing_card_forecasts("obj-BBB");
        assert_eq!(standing.len(), 1, "{standing:?}");
        assert_eq!(standing[0].reference, reference);
        let refused = platform.stage_card_forecasts(
            &desk.registry,
            "obj-AAA",
            vec![offer(&reference, "obj-AAA")],
            at(),
        );
        assert_eq!(
            refused.len(),
            1,
            "a card entered another instrument's question"
        );
        assert!(platform.standing_card_forecasts("obj-AAA").is_empty());
        Ok(())
    }

    #[test]
    fn a_healthy_production_model_is_evaluated_again_after_its_subject_crosses_and_left_standing()
    -> Result<()> {
        let bbb = ObjectId::from_string("obj-BBB");
        let mut desk = learning_desk();
        let mut platform = regime_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&bbb, &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        let promoted = through_shadow_for(
            &mut desk,
            &mut platform,
            &bbb,
            |step| super::tests_support::learnable(400 + step)[step..].to_vec(),
            1,
            at(),
        )?;
        assert!(
            matches!(promoted, Some(PromotionOutcome::Promoted { .. })),
            "premise: the model reached production: {promoted:?}"
        );
        // Premise: nothing has crossed, so nothing is due and nothing is done.
        assert!(
            desk.reverify_after_crossing(&mut platform, at())?
                .is_empty()
        );

        let settled = platform.regime_context("obj-BBB");
        let crossing = at().saturating_add(qip_core::Duration::from_mins(10));
        platform.observe(vec![spread_quote(crossing, 300.0)]);
        platform.run_cycle(crossing);
        assert_ne!(
            settled,
            platform.regime_context("obj-BBB"),
            "premise: the subject's regime key changed, so a crossing was marked"
        );
        let card = desk
            .registry
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(platform.reevaluation_due(card), Some(crossing), "premise");

        // The next round's window, whose held-out tail lies after the crossing.
        let now = at().saturating_add(qip_core::Duration::from_days(2));
        let later = super::tests_support::learnable(1_000)[600..].to_vec();
        desk.maybe_learn(&bbb, &later, REGIME, 9, now)?;

        let outcomes = desk.reverify_after_crossing(&mut platform, now)?;
        assert!(
            matches!(
                outcomes.as_slice(),
                [Reverification::Survived { reference: survived, holdout_r2, .. }]
                    if *survived == reference && *holdout_r2 >= 0.05
            ),
            "{outcomes:?}"
        );
        let card = desk
            .registry
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(card.stage, ModelStage::Production);
        assert_eq!(
            card.latest_evaluation()
                .map(|evaluation| (evaluation.evaluated_at, evaluation.passed)),
            Some((now, true))
        );
        assert!(platform.model_promotions().contains_key(&reference));
        // Evaluated since the crossing: not asked again.
        assert!(
            desk.reverify_after_crossing(&mut platform, now)?.is_empty(),
            "a model evaluated after the crossing was reverified again"
        );
        Ok(())
    }

    /// A production model on a subject the deep brain has rotated away from is
    /// still judged after its subject crosses, on the held-out tail its last
    /// round kept (R12-MODEL-10096, remainder 3). Before the tails were kept
    /// only the newest round's subject was examined, so a model on any other
    /// subject kept its authority however its regime moved.
    ///
    /// Mutation: drop the loop over `earlier_tails` in `reverify_against` and
    /// the outcomes are empty; this fails on the `Survived` match.
    #[test]
    fn a_production_model_on_a_subject_the_desk_has_rotated_away_from_is_still_judged() -> Result<()>
    {
        let bbb = ObjectId::from_string("obj-BBB");
        let ccc = ObjectId::from_string("obj-CCC");
        let mut desk = learning_desk();
        let mut platform = regime_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&bbb, &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        let promoted = through_shadow_for(
            &mut desk,
            &mut platform,
            &bbb,
            |step| super::tests_support::learnable(400 + step)[step..].to_vec(),
            1,
            at(),
        )?;
        assert!(
            matches!(promoted, Some(PromotionOutcome::Promoted { .. })),
            "premise: the model reached production: {promoted:?}"
        );
        let crossing = at().saturating_add(qip_core::Duration::from_mins(10));
        platform.observe(vec![spread_quote(crossing, 300.0)]);
        platform.run_cycle(crossing);

        let now = at().saturating_add(qip_core::Duration::from_days(2));
        let later = super::tests_support::learnable(1_000)[600..].to_vec();
        desk.maybe_learn(&bbb, &later, REGIME, 9, now)?;
        // The desk moves on to another subject; BBB's tail is no longer the
        // newest round's.
        desk.maybe_learn(&ccc, &later, REGIME, 10, now)?;
        assert_eq!(
            desk.renewal_rows
                .as_ref()
                .map(|(subject, _)| subject.as_str()),
            Some("obj-CCC"),
            "premise: the newest round is on another subject"
        );

        let outcomes = desk.reverify_after_crossing(&mut platform, now)?;
        assert!(
            outcomes.iter().any(|outcome| matches!(
                outcome,
                Reverification::Survived { reference: judged, .. } if *judged == reference
            )),
            "{outcomes:?}"
        );
        Ok(())
    }

    /// A model the new regime holds too few rows for is not judged: no
    /// evaluation is recorded and nothing moves. Rolling it back on no
    /// evidence would retire a model because its market changed, not because
    /// it stopped working.
    ///
    /// Mutation: drop the `fresh.len() < required` check, or select every
    /// held-out row instead of those after the crossing — the model is
    /// evaluated on rows from the regime it was already evaluated in.
    #[test]
    fn a_production_model_with_too_few_rows_since_the_crossing_waits_unjudged() -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        let now = at().saturating_add(qip_core::Duration::from_days(2));
        let later = super::tests_support::learnable(1_000)[600..].to_vec();
        desk.maybe_learn(&subject(), &later, REGIME, 9, now)?;
        let held: Vec<Timestamp> = desk
            .renewal_rows
            .as_ref()
            .map(|(_, holdout)| holdout.times().to_vec())
            .ok_or_else(|| Error::not_found("the held-out tail"))?;
        assert!(held.len() >= 40, "premise: {} held-out row(s)", held.len());
        // Ten rows lie strictly after the crossing.
        let crossing = held[held.len() - 11];
        let evaluations = |desk: &LearningDesk| {
            desk.registry
                .get(&reference)
                .map_or(0, |card| card.evaluations.len())
        };
        let before = evaluations(&desk);

        let outcomes = desk.reverify_against(&mut platform, due_since(crossing), now)?;

        assert_eq!(
            outcomes,
            vec![Reverification::Waiting {
                reference: reference.clone(),
                fresh_rows: 10,
                required: SkillPolicy::default().minimum_holdout_observations,
            }]
        );
        assert_eq!(evaluations(&desk), before);
        assert_eq!(
            desk.registry.get(&reference).map(|card| card.stage),
            Some(ModelStage::Production)
        );
        Ok(())
    }

    /// The series changes character at bar 1000: what predicted the next
    /// return now predicts its opposite. The production model, fitted before,
    /// is evaluated on rows after the change, fails the bar it was registered
    /// against, is refuted by the verifier society and rolled back to the
    /// model it displaced. That model is then judged the same way in the same
    /// round, fails too, and has nothing behind it — the one it could return
    /// to has a failed evaluation — so it is reported refuted in place rather
    /// than swapped back and forth.
    ///
    /// Mutations: record every renewed evaluation as passed — nothing is
    /// rolled back; treat a refutation as survival — the same; drop the
    /// artifact bookkeeping after the rollback — the reactivated model is
    /// reported unscorable instead of refuted; drop the push of the
    /// reactivated model onto the worklist — it is judged a round late.
    #[test]
    fn a_production_model_refuted_after_its_subject_crosses_is_rolled_back_and_its_predecessor_judged_in_the_same_round()
    -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        let first_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let first = first_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a first candidate"))?;
        // A successor promoted over it by hand, as the drift rollback test
        // stages one.
        let second_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 5, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;
        let second = second_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a second registration"))?
            .reference
            .clone();
        let second_artifact = InTreeProvider::pack(
            &desk
                .candidate
                .as_ref()
                .ok_or_else(|| Error::not_found("the second candidate"))?
                .teacher,
        )?;
        let promoted_at = at().saturating_add(qip_core::Duration::from_mins(10));
        completed_shadow(&mut desk.registry, &second)?;
        tried(&mut desk.registry, &second)?;
        tested(&mut desk, &second_artifact)?;
        platform.promote_model(
            &mut desk.registry,
            &second_artifact,
            None,
            std::slice::from_ref(&first),
            promoted_at,
        )?;
        if let Some(artifact) = desk.promoted_artifacts.remove(&first) {
            desk.displaced_artifacts.insert(first.clone(), artifact);
        }
        desk.promoted_artifacts
            .insert(second.clone(), second_artifact);

        // The crossing is where the series changes; the next round's window
        // and its held-out tail lie wholly after it.
        let crossing = at().saturating_add(qip_core::Duration::from_mins(1_000));
        let now = at().saturating_add(qip_core::Duration::from_days(3));
        let after = super::tests_support::learnable_regimes(2_300)[1_100..].to_vec();
        desk.maybe_learn(&subject(), &after, REGIME, 9, now)?;
        assert!(
            desk.renewal_rows
                .as_ref()
                .is_some_and(|(_, holdout)| holdout.times().iter().all(|at| *at > crossing)),
            "premise: every held-out row is after the crossing"
        );

        // The round above measured the displaced model's features against the
        // new regime's bars and found them drifted, as a real change of
        // regime usually would; the registry refuses to reactivate a drifted
        // card. This test is about the refutation path, so the predecessor is
        // staged as within its threshold. `roll_back_degraded`'s own test
        // covers a drifted one.
        desk.registry.record_drift(&first, 0.0)?;

        // One call: the successor is refuted and rolled back, and the
        // predecessor it returns to — evaluated before the crossing too — is
        // judged on the same rows in the same round, before any cycle reads
        // it. Until 2026-11-12 it came back standing on its pre-crossing
        // evaluation and was judged only on the following round.
        let outcomes = desk.reverify_against(&mut platform, due_since(crossing), now)?;
        assert!(
            matches!(
                outcomes.as_slice(),
                [
                    Reverification::RolledBack { retired, reactivated, reason },
                    Reverification::Refuted { reference, reason: refuted, not_rolled_back },
                ]
                    if *retired == second && *reactivated == first
                        && reason.contains("did not pass")
                        && *reference == first
                        && refuted.contains("did not pass")
                        && not_rolled_back.contains("no known-good predecessor")
            ),
            "{outcomes:?}"
        );
        assert_eq!(
            desk.registry.get(&second).map(|card| card.stage),
            Some(ModelStage::Retired),
            "the refuted successor was swapped back in"
        );
        assert!(!platform.model_promotions().contains_key(&second));
        assert_eq!(
            desk.registry
                .get(&first)
                .and_then(|card| card.latest_evaluation())
                .map(|evaluation| (evaluation.passed, evaluation.evaluated_at)),
            Some((false, now)),
            "the predecessor was not judged in the round it returned"
        );

        // Judged once: the next round finds it evaluated since the crossing
        // and asks nothing again.
        let next = now.saturating_add(qip_core::Duration::from_mins(1));
        let outcomes = desk.reverify_against(&mut platform, due_since(crossing), next)?;
        assert!(outcomes.is_empty(), "{outcomes:?}");
        Ok(())
    }

    /// R12-MODEL-4021: acceptance runs the adversarial perturbation suite on
    /// the served candidate, and a model whose output moves beyond tolerance
    /// is refused. The same fit is promoted under the default policy and
    /// refused under one that tolerates no movement at all, so the refusal is
    /// the suite and not a broken fit. Mutation: delete the attack in
    /// `promote_candidate` — the strict desk promotes and the refusal
    /// assertion fails.
    #[test]
    fn a_candidate_that_fails_the_adversarial_perturbation_suite_is_not_promoted() -> Result<()> {
        let bars = super::tests_support::learnable(400);
        let mut lenient = learning_desk();
        let mut platform = serving_platform()?;
        lenient.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        let promoted = through_shadow(&mut lenient, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(promoted, PromotionOutcome::Promoted { .. }),
            "premise: the fit survives the default suite: {}",
            promoted.describe()
        );

        let strict = qip_training::adversarial::PerturbationPolicy {
            max_movement_sd: 1e-9,
            max_fragile_share: 0.0,
            ..qip_training::adversarial::PerturbationPolicy::default()
        };
        let mut desk = learning_desk().with_perturbation_policy(strict)?;
        let mut platform = serving_platform()?;
        desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        let refused = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(&refused, PromotionOutcome::NotPromoted { reason, .. }
                if reason.contains("adversarial perturbation suite")),
            "{}",
            refused.describe()
        );
        assert!(platform.model_promotions().is_empty());
        Ok(())
    }

    /// R12-MODEL-4021, the case the default policy was calibrated for and an
    /// independent skeptic showed no promote-stage test refused: a really
    /// fitted boosted-stumps candidate whose prediction hangs on one split
    /// in the middle of its data. The series' next return is a fixed size in
    /// the direction of the last one, so the challenger the board prefers
    /// fits a split on `return_1` at zero, where the last return is densest.
    /// Under the DEFAULT policy — the one the deployed desk holds — it is
    /// refused at the promote stage for that one feature. The control is the
    /// same series fitted by the readable baseline, which the same default
    /// suite admits and the desk promotes through its shadow stage, so the
    /// refusal is the split and not the series or the suite.
    ///
    /// Mutation: open the single-feature share in `PerturbationPolicy::default`
    /// (`max_single_feature_share: 1.0`) — the stump is no longer refused for
    /// feature 0 and the refusal assertion fails.
    #[test]
    fn a_fitted_candidate_hanging_on_one_split_is_refused_under_the_default_policy() -> Result<()> {
        let bars = super::tests_support::split_driven(400);
        let mut desk = learning_desk();
        for _ in 0..60 {
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, false);
        }
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice"))?;
        assert_eq!(
            choice.registered,
            CHALLENGER_CLASS.as_str(),
            "premise: the candidate is the fitted boosted stumps"
        );
        assert_eq!(
            desk.perturbation,
            qip_training::adversarial::PerturbationPolicy::default(),
            "premise: the desk attacks under the default policy"
        );
        assert!(
            desk.candidate
                .as_ref()
                .is_some_and(|candidate| candidate.passed_skill_bar),
            "premise: the stump cleared the skill bar, so only the attack can refuse it"
        );
        let mut platform = serving_platform()?;
        let refused = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(&refused, PromotionOutcome::NotPromoted { reason, .. }
                if reason.contains("adversarial perturbation suite: a nudge of feature 0 alone")),
            "{}",
            refused.describe()
        );
        assert!(platform.model_promotions().is_empty());

        // The control: the same series, the baseline class, the same default
        // suite, promoted through its shadow stage.
        let mut baseline = learning_desk();
        let mut platform = serving_platform()?;
        baseline.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        assert_eq!(
            baseline.perturbation,
            qip_training::adversarial::PerturbationPolicy::default()
        );
        let promoted = through_shadow_on(
            &mut baseline,
            &mut platform,
            |step| super::tests_support::split_driven(400 + step)[step..].to_vec(),
            1,
            at(),
        )?
        .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(promoted, PromotionOutcome::Promoted { .. }),
            "{}",
            promoted.describe()
        );
        Ok(())
    }

    /// R12-MODEL-9003: a process that dies anywhere around a promotion
    /// restarts able to read every version and still promote on the subject.
    /// The cards a promotion moves are journaled before its record, and the
    /// promoted bytes are stored before either; the crash is reproduced by
    /// truncating the log file, which leaves a valid prefix of the hash
    /// chain. Cut before v2's promotion record: its cards claim a promotion
    /// the log does not hold, so v2 comes back in Validation and v1 is the
    /// incumbent. Cut just after it: v2 is the incumbent. Either way a better
    /// candidate is promoted against the true incumbent, displacing it, and
    /// the next fit does not take a version already on the log. Four
    /// skeptic rounds found a stuck subject, an unopposed promotion and a
    /// lost card in earlier cuts of this restore; this is their scenario.
    ///
    /// Mutations: journal the cards after the record in `promote_model_from`
    /// — the cut after it loses v2's card and the subject blocks; drop the
    /// stage reconciliation — the cut before it restores v2 in production
    /// with v1 also there; store no bytes before promotion — the restarted
    /// desk cannot rescore its incumbent.
    #[test]
    fn a_crash_around_a_promotion_leaves_every_version_readable_and_the_subject_promotable()
    -> Result<()> {
        for cut_after_record in [false, true] {
            let directory = std::env::temp_dir().join(format!(
                "qip-deepbrain-promotion-crash-{}-{}-{cut_after_record}",
                std::process::id(),
                at().as_nanos()
            ));
            let _ = std::fs::remove_dir_all(&directory);
            let path = directory.join("events.jsonl");
            let file_platform = || -> Result<Platform> {
                let config = qip_kernel::PlatformConfig::default().with_event_log_file(&path);
                let (context, _clock) = qip_core::Context::deterministic(at(), config.seed);
                Platform::new_serving(
                    config,
                    context,
                    qip_observability::Telemetry::silent(),
                    qip_financial::universe::Universe::new(),
                    qip_risk::limits::LimitSet::conservative_default(),
                    Box::new(InTreeProvider),
                )
            };
            let store: Arc<dyn BlobStore> = Arc::new(qip_storage::MemoryBlobStore::new());
            let (v1, v2) = {
                let mut platform = file_platform()?;
                let mut desk = learning_desk().with_artifact_store(store.clone());
                // One window per regime of `learnable_regimes`, so each fit
                // displaces the one before it by construction: the model from
                // the regime before predicts the wrong sign on the rows after.
                let window = |offset: usize, len: usize| {
                    move |step: usize| {
                        super::tests_support::learnable_regimes(offset + len + step)
                            [offset + step..]
                            .to_vec()
                    }
                };
                desk.maybe_learn(&subject(), &window(0, 400)(0), REGIME, 1, at())?;
                // Each fit is driven through its shadow stage (R12-EXPAND-6070),
                // the second an hour after the first so its rounds are new ones.
                let first = through_shadow_on(&mut desk, &mut platform, window(0, 400), 1, at())?
                    .ok_or_else(|| Error::not_found("a first candidate"))?;
                let second_start = at().saturating_add(qip_core::Duration::from_hours(1));
                desk.maybe_learn(
                    &subject(),
                    &window(1_000, 1_200)(0),
                    REGIME,
                    10,
                    second_start,
                )?;
                let second = through_shadow_on(
                    &mut desk,
                    &mut platform,
                    window(1_000, 1_200),
                    10,
                    second_start,
                )?
                .ok_or_else(|| Error::not_found("a second candidate"))?;
                match (&first, &second) {
                    (
                        PromotionOutcome::Promoted { reference: v1, .. },
                        PromotionOutcome::Promoted {
                            reference: v2,
                            displaced,
                            ..
                        },
                    ) if displaced.contains(v1) => (v1.clone(), v2.clone()),
                    _ => {
                        return Err(Error::invalid(format!(
                            "premise: v2 displaced v1: {} / {}",
                            first.describe(),
                            second.describe()
                        )));
                    }
                }
            };
            let text = std::fs::read_to_string(&path)
                .map_err(|e| Error::io(format!("read the log: {e}")))?;
            let lines: Vec<&str> = text.lines().collect();
            let record = lines
                .iter()
                .rposition(|line| line.contains(qip_kernel::model_serving::MODEL_PROMOTION_ORIGIN))
                .ok_or_else(|| Error::not_found("v2's promotion record"))?;
            assert!(
                lines[..record].iter().any(|line| line.contains(&v2)
                    && line.contains(qip_kernel::model_serving::MODEL_REGISTRATION_ORIGIN)),
                "premise: v2's card precedes its promotion record"
            );
            let keep = if cut_after_record { record + 1 } else { record };
            std::fs::write(&path, lines[..keep].join("\n") + "\n")
                .map_err(|e| Error::io(format!("truncate the log: {e}")))?;

            let mut platform = file_platform()?;
            let incumbent = if cut_after_record { &v2 } else { &v1 };
            assert!(
                platform.model_promotions().contains_key(incumbent),
                "premise: the log promotes {incumbent}"
            );
            let mut restarted = learning_desk().with_artifact_store(store.clone());
            let (_, missing) = restarted.restore_artifacts(&platform, |digest| {
                crate::artifacts::read_model_artifact(store.as_ref(), digest)
            })?;
            assert!(missing.is_empty(), "{missing:?}");
            restarted.restore_registry(&platform);
            for version in [&v1, &v2] {
                let card = restarted.registry().get(version).ok_or_else(|| {
                    Error::not_found(format!("{version} is not readable after the crash"))
                })?;
                assert!(
                    card.latest_evaluation().is_some(),
                    "{version} lost its evaluation"
                );
            }
            let production: Vec<String> = restarted
                .registry()
                .iter()
                .filter(|card| card.stage == ModelStage::Production)
                .map(ModelCard::reference)
                .collect();
            assert_eq!(
                &production,
                &vec![incumbent.clone()],
                "cut after record: {cut_after_record}"
            );
            // The restored incumbent is not read as retired (the lifecycle
            // follows the reconciled stage). Its drift is the fixture's real
            // reading against its own fit, so eligibility is checked for the
            // retirement alone.
            let incumbent_card = restarted
                .registry()
                .get(incumbent)
                .ok_or_else(|| Error::not_found("the incumbent"))?;
            assert_eq!(incumbent_card.retired_at, None);
            if let Err(why) = incumbent_card.decision_eligibility(at()) {
                assert!(!why.contains("retired"), "{why}");
            }
            // The card carries what its promotion records say: the artifact
            // it was promoted with and the alias move that put it there, even
            // when the card on the log was written before the record.
            let history = platform.model_promotion_history()?;
            let last = history
                .iter()
                .rev()
                .find(|record| &record.reference == incumbent)
                .ok_or_else(|| Error::not_found("the incumbent's promotion record"))?;
            assert_eq!(
                incumbent_card.artifact_digest.as_deref(),
                Some(last.artifact_digest.as_str()),
                "the restored incumbent lost its artifact digest"
            );
            assert!(
                incumbent_card
                    .alias_moves
                    .iter()
                    .any(|m| m.assigned && m.at == last.at),
                "the restored incumbent's alias history lacks its promotion"
            );
            if cut_after_record {
                let displaced = restarted
                    .registry()
                    .get(&v1)
                    .ok_or_else(|| Error::not_found("v1"))?;
                let moved = displaced
                    .alias_moves
                    .iter()
                    .find(|m| !m.assigned && m.at == last.at)
                    .ok_or_else(|| {
                        Error::not_found(
                            "v1's alias history lacks the displacement the log records",
                        )
                    })?;
                // Worded as the uncrashed kernel wrote it, so the history
                // does not depend on where the crash fell.
                let evidence = last
                    .evidence
                    .as_deref()
                    .ok_or_else(|| Error::not_found("premise: the record carries evidence"))?;
                assert_eq!(moved.evidence, format!("displaced by {v2}: {evidence}"));
                assert_eq!(Some(moved.moved_by.as_str()), last.moved_by.as_deref());
                // The lifecycle the moved cards would have carried, from the
                // record: the card on the log for each is the one written
                // before the move.
                assert_eq!(displaced.retired_at, Some(last.at), "v1's retirement");
                let promoted = restarted
                    .registry()
                    .get(&v2)
                    .ok_or_else(|| Error::not_found("v2"))?;
                assert_eq!(promoted.deployed_at, Some(last.at), "v2's deployment");
                assert_eq!(
                    promoted.rollback_parent.as_deref(),
                    Some(v1.as_str()),
                    "v2's rollback parent"
                );
            }
            // And nothing on the log claims a move the promotion records do
            // not hold: the card written before the record is the unmoved one.
            if !cut_after_record {
                let other = restarted
                    .registry()
                    .get(&v2)
                    .ok_or_else(|| Error::not_found("v2"))?;
                assert_eq!(other.artifact_digest, None, "v2 reads as promoted");
                let incumbent_card = restarted
                    .registry()
                    .get(incumbent)
                    .ok_or_else(|| Error::not_found("the incumbent"))?;
                assert!(
                    incumbent_card
                        .alias_moves
                        .iter()
                        .all(|alias| !format!("{alias:?}").contains(&v2)),
                    "the incumbent's alias history names a displacement that never happened"
                );
            }

            // Promotable means it can complete the shadow stage after the
            // restart (R12-EXPAND-6070), at an instant past every round above.
            let third_start = at().saturating_add(qip_core::Duration::from_hours(3));
            let window = |step: usize| {
                super::tests_support::learnable_regimes(2_700 + 2_400 + step)[2_700 + step..]
                    .to_vec()
            };
            restarted.maybe_learn(&subject(), &window(0), REGIME, 20, third_start)?;
            let after = through_shadow_on(&mut restarted, &mut platform, window, 20, third_start)?
                .ok_or_else(|| Error::not_found("a candidate after the crash"))?;
            let PromotionOutcome::Promoted {
                reference,
                displaced,
                ..
            } = &after
            else {
                return Err(Error::invalid(format!(
                    "the subject is not promotable after the crash (cut after record: \
                     {cut_after_record}): {}",
                    after.describe()
                )));
            };
            assert!(displaced.contains(incumbent), "{}", after.describe());
            assert!(
                reference != &v1 && reference != &v2,
                "the next fit took a version already on the log"
            );
            // And the restored incumbent is a known-good version a rollback
            // can return to. (The fixture's windows drift it against its own
            // fit; a rollback needs it to read as known-good.)
            let reference = reference.clone();
            restarted.registry_mut().record_drift(incumbent, 0.0)?;
            let later = at().saturating_add(qip_core::Duration::from_mins(1));
            let back = platform.rollback_model(restarted.registry_mut(), &reference, later)?;
            assert_eq!(
                &back, incumbent,
                "the rollback did not return to the restored incumbent"
            );
            let _ = std::fs::remove_dir_all(&directory);
        }
        Ok(())
    }

    /// R12-MODEL-9003: a crash just after a promotion that displaced two
    /// production cards restores the rollback parent the live registry
    /// chose — the more recently deployed of the two — not the first
    /// displaced reference. The card on the log is the one written before the
    /// move, with no parent, so the restored parent can only come from the
    /// record. Mutation: replay `displaced.first()` in `restore_registry`
    /// regardless of the record's parent — the restored card names v1.
    #[test]
    fn a_crash_after_a_promotion_displacing_two_production_cards_restores_the_parent_chosen_live()
    -> Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "qip-deepbrain-two-parents-{}-{}",
            std::process::id(),
            at().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("events.jsonl");
        let file_platform = || -> Result<Platform> {
            let config = qip_kernel::PlatformConfig::default().with_event_log_file(&path);
            let (context, _clock) = qip_core::Context::deterministic(at(), config.seed);
            Platform::new_serving(
                config,
                context,
                qip_observability::Telemetry::silent(),
                qip_financial::universe::Universe::new(),
                qip_risk::limits::LimitSet::conservative_default(),
                Box::new(InTreeProvider),
            )
        };
        let (v1, v2, v3) = {
            let mut platform = file_platform()?;
            platform.name_model_desk("two-parents/model-desk")?;
            let mut desk = learning_desk();
            let bars = super::tests_support::learnable(400);
            let fit = |desk: &mut LearningDesk, round: u64| -> Result<(String, ModelArtifact)> {
                let reference = desk
                    .maybe_learn(&subject(), &bars, REGIME, round, at())?
                    .ok_or_else(|| Error::not_found("a learning round"))?
                    .registration
                    .ok_or_else(|| Error::not_found("a registration"))?
                    .reference;
                let artifact = InTreeProvider::pack(
                    &desk
                        .candidate
                        .as_ref()
                        .ok_or_else(|| Error::not_found("a candidate"))?
                        .teacher,
                )?;
                completed_shadow(&mut desk.registry, &reference)?;
                tried(&mut desk.registry, &reference)?;
                tested(desk, &artifact)?;
                Ok((reference, artifact))
            };
            let (v1, a1) = fit(&mut desk, 1)?;
            let (v2, a2) = fit(&mut desk, 2)?;
            let (v3, a3) = fit(&mut desk, 3)?;
            let minute = |n| at().saturating_add(qip_core::Duration::from_mins(n));
            platform.promote_model(&mut desk.registry, &a1, None, &[], minute(1))?;
            platform.promote_model(&mut desk.registry, &a2, None, &[], minute(2))?;
            // Older first, so the first displaced reference is not the
            // registry's choice.
            platform.promote_model(
                &mut desk.registry,
                &a3,
                None,
                &[v1.clone(), v2.clone()],
                minute(3),
            )?;
            assert_eq!(
                desk.registry
                    .get(&v3)
                    .and_then(|card| card.rollback_parent.as_deref()),
                Some(v2.as_str()),
                "premise: live, the parent is the more recently deployed card"
            );
            (v1, v2, v3)
        };
        let text =
            std::fs::read_to_string(&path).map_err(|e| Error::io(format!("read the log: {e}")))?;
        let lines: Vec<&str> = text.lines().collect();
        let record = lines
            .iter()
            .rposition(|line| line.contains(qip_kernel::model_serving::MODEL_PROMOTION_ORIGIN))
            .ok_or_else(|| Error::not_found("the third promotion's record"))?;
        std::fs::write(&path, lines[..=record].join("\n") + "\n")
            .map_err(|e| Error::io(format!("truncate the log: {e}")))?;

        let platform = file_platform()?;
        assert!(
            platform
                .registered_model_cards()
                .any(|card| card.reference() == v3 && card.rollback_parent.is_none()),
            "premise: v3's card on the log is the one written before the move"
        );
        let mut restarted = learning_desk();
        restarted.restore_registry(&platform);
        let restored = restarted
            .registry()
            .get(&v3)
            .ok_or_else(|| Error::not_found("v3"))?;
        assert_eq!(
            restored.rollback_parent.as_deref(),
            Some(v2.as_str()),
            "restored {v3} names {:?} as its parent; live it named {v2}, not {v1}",
            restored.rollback_parent
        );
        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    /// R12-MODEL-9003: a crash just after a rollback record. The reactivated
    /// predecessor's card on the log is the one written before the record:
    /// Retired, with its retirement instant. The restore puts it back in
    /// production from the promotion log, and with it clears the retirement,
    /// so the model the log says is in production is not read as retired.
    /// Mutation: keep `retired_at` when the log forces a card to Production —
    /// the card reads as retired and the assertion fails.
    #[test]
    fn a_crash_just_after_a_rollback_restores_the_reactivated_model_not_as_retired() -> Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "qip-deepbrain-rollback-crash-{}-{}",
            std::process::id(),
            at().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("events.jsonl");
        let file_platform = || -> Result<Platform> {
            let config = qip_kernel::PlatformConfig::default().with_event_log_file(&path);
            let (context, _clock) = qip_core::Context::deterministic(at(), config.seed);
            Platform::new_serving(
                config,
                context,
                qip_observability::Telemetry::silent(),
                qip_financial::universe::Universe::new(),
                qip_risk::limits::LimitSet::conservative_default(),
                Box::new(InTreeProvider),
            )
        };
        let (v1, v2) = {
            let mut platform = file_platform()?;
            let mut desk = learning_desk();
            desk.maybe_learn(
                &subject(),
                &super::tests_support::learnable(400),
                REGIME,
                1,
                at(),
            )?;
            // Each fit is driven through its shadow stage (R12-EXPAND-6070),
            // the second an hour after the first so its rounds are new ones.
            let first = through_shadow(
                &mut desk,
                &mut platform,
                &super::tests_support::learnable(400),
                1,
                at(),
            )?
            .ok_or_else(|| Error::not_found("a first candidate"))?;
            let second_start = at().saturating_add(qip_core::Duration::from_hours(1));
            desk.maybe_learn(
                &subject(),
                &super::tests_support::learnable(1_200),
                REGIME,
                10,
                second_start,
            )?;
            let second = through_shadow(
                &mut desk,
                &mut platform,
                &super::tests_support::learnable(1_200),
                10,
                second_start,
            )?
            .ok_or_else(|| Error::not_found("a second candidate"))?;
            let (
                PromotionOutcome::Promoted { reference: v1, .. },
                PromotionOutcome::Promoted { reference: v2, .. },
            ) = (&first, &second)
            else {
                return Err(Error::invalid(format!(
                    "premise: both fits were promoted: {} / {}",
                    first.describe(),
                    second.describe()
                )));
            };
            let later = second_start.saturating_add(qip_core::Duration::from_hours(1));
            // The fixture's second window drifted v1 against its own fit; a
            // rollback needs a known-good predecessor, so it reads as one.
            desk.registry_mut().record_drift(v1, 0.0)?;
            let reactivated = platform.rollback_model(desk.registry_mut(), v2, later)?;
            assert_eq!(&reactivated, v1, "premise: the rollback reactivates v1");
            (v1.clone(), v2.clone())
        };
        let text =
            std::fs::read_to_string(&path).map_err(|e| Error::io(format!("read the log: {e}")))?;
        let lines: Vec<&str> = text.lines().collect();
        let record = lines
            .iter()
            .rposition(|line| line.contains(qip_kernel::model_serving::MODEL_PROMOTION_ORIGIN))
            .ok_or_else(|| Error::not_found("the rollback record"))?;
        std::fs::write(&path, lines[..=record].join("\n") + "\n")
            .map_err(|e| Error::io(format!("truncate the log: {e}")))?;

        let platform = file_platform()?;
        assert!(
            platform.model_promotions().contains_key(&v1),
            "premise: the log says v1 is back in production"
        );
        assert!(
            platform
                .registered_model_cards()
                .any(|card| card.reference() == v1 && card.retired_at.is_some()),
            "premise: v1's card on the log is the retired one written before the record"
        );
        let mut restarted = learning_desk();
        restarted.restore_registry(&platform);
        assert_eq!(
            restarted.registry().get(&v1).map(|card| card.stage),
            Some(ModelStage::Production)
        );
        // Not read as retired. (Its drift is the value at its last kept
        // change, a recorded limit, so eligibility is checked for the
        // retirement alone.)
        let card = restarted
            .registry()
            .get(&v1)
            .ok_or_else(|| Error::not_found("v1"))?;
        assert_eq!(card.retired_at, None);
        if let Err(why) = card.decision_eligibility(at()) {
            assert!(!why.contains("retired"), "{why}");
        }
        // The degraded model's move off the alias carries the rollback's own
        // reading, bare, as the kernel wrote it live: a rollback is not a
        // displacement by a successor, and replayed as one it would say so.
        let rollback = platform
            .model_promotion_history()?
            .into_iter()
            .next_back()
            .ok_or_else(|| Error::not_found("the rollback record"))?;
        let degraded = restarted
            .registry()
            .get(&v2)
            .ok_or_else(|| Error::not_found("v2"))?;
        let moved = degraded
            .alias_moves
            .iter()
            .find(|m| !m.assigned && m.at == rollback.at)
            .ok_or_else(|| Error::not_found("v2's move off the alias at the rollback"))?;
        assert_eq!(Some(moved.evidence.as_str()), rollback.evidence.as_deref());
        // And the lifecycle the rollback set: the degraded model retired,
        // and the reactivated one deployed, at the rollback's own instant.
        assert_eq!(degraded.retired_at, Some(rollback.at), "v2's retirement");
        assert_eq!(card.deployed_at, Some(rollback.at), "v1's redeployment");
        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    /// R12-MODEL-6074, ADR 0149 decision 10: a candidate is not promoted on
    /// a claim about a stressed regime its baseline was never validated in.
    /// The incumbent is fitted and promoted in a calm regime; the candidate's
    /// round is judged in `crisis/high`, so beating the incumbent there is a
    /// win over a baseline nobody scored under stress. The control: the same
    /// candidate against an incumbent whose card lists `crisis/high` is not
    /// refused for it. Mutation: make `is_stressed_regime` return false — the
    /// first assertion fails.
    #[test]
    fn a_candidate_is_not_promoted_on_a_stressed_regime_claim_its_baseline_was_never_validated_in()
    -> Result<()> {
        const STRESSED: &str = "crisis/high";
        assert!(qip_ai::registry::is_stressed_regime(STRESSED));
        assert!(
            !qip_ai::registry::is_stressed_regime(REGIME),
            "premise: {REGIME} is calm"
        );
        let attempt = |incumbent_regimes: &[&str]| -> Result<PromotionOutcome> {
            let mut desk = learning_desk();
            let mut platform = serving_platform()?;
            let bars = super::tests_support::learnable(400);
            desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
            let incumbent = match through_shadow(&mut desk, &mut platform, &bars, 1, at())? {
                Some(PromotionOutcome::Promoted { reference, .. }) => reference,
                other => {
                    return Err(Error::invalid(format!(
                        "premise: the incumbent was promoted: {other:?}"
                    )));
                }
            };
            desk.registry.amend(&incumbent, |card| {
                for regime in incumbent_regimes {
                    card.validated_regimes.insert((*regime).to_string());
                }
                Ok(())
            })?;
            let later = at().saturating_add(qip_core::Duration::from_hours(2));
            desk.maybe_learn(
                &subject(),
                &super::tests_support::learnable(1_200),
                STRESSED,
                40,
                later,
            )?;
            desk.promote_candidate(&mut platform, later)?
                .ok_or_else(|| Error::not_found("a candidate in the stressed round"))
        };

        let refused = attempt(&[])?;
        let PromotionOutcome::NotPromoted { reason, .. } = &refused else {
            return Err(Error::invalid(format!(
                "a stressed-regime claim against an unvalidated baseline went ahead: {}",
                refused.describe()
            )));
        };
        assert!(
            reason.contains("in the stressed regime crisis/high, and ")
                && reason.contains(" was never validated in it"),
            "refused for another reason: {reason}"
        );

        // The control is a promotion going ahead, not merely the absence of
        // one refusal: until 2026-11-28 it asserted only that the reason did
        // not name a stressed regime, which a refusal for any other cause
        // also satisfies.
        let control = attempt(&[STRESSED])?;
        assert!(
            matches!(control, PromotionOutcome::Shadowed { rounds_won: 0, .. }),
            "a baseline validated in the stressed regime did not let the candidate into \
             shadow: {}",
            control.describe()
        );
        Ok(())
    }

    /// R12-MODEL-6074: the shadow round's copy of the stressed-claim rule.
    /// The candidate entered shadow on a `crisis/high` claim against an
    /// incumbent validated there; the incumbent's card then loses that
    /// regime before the round, so the round's comparison is the claim
    /// against a baseline nobody scored under stress, and the round is lost
    /// for it. The control is the same round with the incumbent's claim
    /// intact, and it is won. Each fit's window lies inside one regime of
    /// `learnable_regimes`, so the candidate beats the incumbent by sign, not
    /// by a draw.
    ///
    /// Mutation: delete the `stressed_claim_refusal` check in `shadow_round`
    /// — the round is won and the first assertion fires.
    #[test]
    fn a_shadow_round_on_a_stressed_claim_its_baseline_lost_validation_in_is_lost() -> Result<()> {
        const STRESSED: &str = "crisis/high";
        let attempt = |keep_incumbent_claim: bool| -> Result<PromotionOutcome> {
            let mut desk = learning_desk();
            let mut platform = serving_platform()?;
            let bars = super::tests_support::learnable_regimes(400);
            desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
            let incumbent = match through_shadow_on(
                &mut desk,
                &mut platform,
                |step| super::tests_support::learnable_regimes(400 + step)[step..].to_vec(),
                1,
                at(),
            )? {
                Some(PromotionOutcome::Promoted { reference, .. }) => reference,
                other => {
                    return Err(Error::invalid(format!(
                        "premise: the incumbent was promoted: {other:?}"
                    )));
                }
            };
            desk.registry.amend(&incumbent, |card| {
                card.validated_regimes.insert(STRESSED.to_string());
                Ok(())
            })?;
            let later = at().saturating_add(qip_core::Duration::from_hours(2));
            let window = |step: usize| {
                super::tests_support::learnable_regimes(1_000 + 1_200 + step)[1_000 + step..]
                    .to_vec()
            };
            desk.maybe_learn(&subject(), &window(0), STRESSED, 40, later)?;
            let entered = desk
                .promote_candidate(&mut platform, later)?
                .ok_or_else(|| Error::not_found("a candidate in the stressed round"))?;
            if !matches!(entered, PromotionOutcome::Shadowed { rounds_won: 0, .. }) {
                return Err(Error::invalid(format!(
                    "premise: the stressed candidate entered shadow: {}",
                    entered.describe()
                )));
            }
            if !keep_incumbent_claim {
                desk.registry.amend(&incumbent, |card| {
                    card.validated_regimes.remove(STRESSED);
                    Ok(())
                })?;
            }
            let round = later.saturating_add(qip_core::Duration::from_mins(1));
            desk.maybe_learn(&subject(), &window(SHADOW_STEP), REGIME, 41, round)?;
            desk.promote_candidate(&mut platform, round)?
                .ok_or_else(|| Error::not_found("the shadow round's candidate"))
        };

        let lost = attempt(false)?;
        let PromotionOutcome::NotPromoted { reason, .. } = &lost else {
            return Err(Error::invalid(format!(
                "a shadow round on a stressed claim against an unvalidated baseline was not \
                 lost: {}",
                lost.describe()
            )));
        };
        assert!(
            reason.starts_with("lost its shadow round and is retired: ")
                && reason.contains("in the stressed regime crisis/high, and ")
                && reason.contains(" was never validated in it"),
            "lost for another reason: {reason}"
        );

        let control = attempt(true)?;
        assert!(
            matches!(control, PromotionOutcome::Shadowed { rounds_won: 1, .. }),
            "with the incumbent validated under stress the round was not won: {}",
            control.describe()
        );
        Ok(())
    }

    /// R12-MODEL-6074: the stressed-coverage floor is derived, not chosen —
    /// the smallest row count whose one-sided 95% sampling tolerance is
    /// below the nominal miss rate itself. Mutation: set the floor to 24 —
    /// the first assertion fires.
    #[test]
    fn the_stressed_coverage_floor_is_the_smallest_row_count_whose_tolerance_is_below_alpha() {
        assert!(coverage_tolerance(MIN_STRESSED_COVERAGE_ROWS) < CONFORMAL_ALPHA);
        assert!(coverage_tolerance(MIN_STRESSED_COVERAGE_ROWS - 1) >= CONFORMAL_ALPHA);
        let predictions = [0.0; MIN_STRESSED_COVERAGE_ROWS];
        assert_eq!(
            StressedCoverage::measure(&predictions[1..], &predictions[1..], 1.0),
            None,
            "one row short of the floor is not measured"
        );
    }

    /// R12-MODEL-6074, the candidate's own side: a model fitted in a
    /// stressed regime whose stated uncertainty does not hold there is
    /// refused at entry, on an empty subject — no incumbent, so the
    /// baseline-claim rule has nothing to compare and only this can refuse.
    /// The fixture's shocks grow fivefold over the last 50 bars, the later
    /// half of the holdout, so an interval calibrated on the earlier half
    /// misses most of them. Two controls, each asserting an outcome: the
    /// same bars judged in a calm regime enter shadow (the check is the
    /// stressed regime's); and stationary bars judged in the stressed regime
    /// go through shadow to a promotion.
    ///
    /// Mutations: replace the `is_stressed_regime` call in
    /// `promote_candidate` with `false` (the check never runs) — the first
    /// assertion fires; make `StressedCoverage::miscalibrated` return `true` — the
    /// promotion control fires.
    #[test]
    fn a_first_candidate_miscalibrated_under_stress_is_refused_and_a_calibrated_one_is_promoted()
    -> Result<()> {
        const STRESSED: &str = "crisis/high";
        assert!(qip_ai::registry::is_stressed_regime(STRESSED));
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let shocked = super::tests_support::heteroskedastic(400, 350, 5.0);
        desk.maybe_learn(&subject(), &shocked, STRESSED, 1, at())?;
        assert!(
            desk.registry
                .iter()
                .all(|card| card.stage != ModelStage::Production),
            "premise: no incumbent stands on the subject"
        );
        let refused = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        let PromotionOutcome::NotPromoted { reason, .. } = &refused else {
            return Err(Error::invalid(format!(
                "a candidate miscalibrated under stress was not refused: {}",
                refused.describe()
            )));
        };
        assert!(
            reason.starts_with("it is miscalibrated in the stressed regime crisis/high: "),
            "refused for another reason: {reason}"
        );

        let mut calm = learning_desk();
        calm.maybe_learn(&subject(), &shocked, REGIME, 1, at())?;
        let entered = calm
            .promote_candidate(&mut serving_platform()?, at())?
            .ok_or_else(|| Error::not_found("a calm candidate"))?;
        assert!(
            matches!(entered, PromotionOutcome::Shadowed { rounds_won: 0, .. }),
            "the same bars judged in a calm regime did not enter shadow: {}",
            entered.describe()
        );

        let mut steady = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        steady.maybe_learn(&subject(), &bars, STRESSED, 1, at())?;
        let promoted = through_shadow(&mut steady, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a steady candidate"))?;
        assert!(
            matches!(promoted, PromotionOutcome::Promoted { .. }),
            "a candidate calibrated under stress was not promoted: {}",
            promoted.describe()
        );
        Ok(())
    }

    /// R12-MODEL-6074, the shadow round: rows judged in a stressed regime
    /// are scored against the interval the shadowed card recorded at its
    /// fit, rows that interval never saw. The model is fitted on stationary
    /// bars in a calm regime and enters shadow; the next window is judged in
    /// `crisis/high`. Where its new rows carry shocks five times larger the
    /// round is lost for miscalibration; the control, stationary rows judged
    /// in the same stressed regime, is a won round.
    ///
    /// Mutation: delete the `StressedCoverage::measure` check in
    /// `shadow_round` — the shocked round is lost on rmse instead, or won,
    /// and the first assertion fires.
    #[test]
    fn a_shadow_round_judged_under_stress_is_lost_when_the_shadowed_interval_misses() -> Result<()>
    {
        const STRESSED: &str = "crisis/high";
        let attempt = |window: Vec<Bar>| -> Result<PromotionOutcome> {
            let mut desk = learning_desk();
            let mut platform = serving_platform()?;
            let bars = super::tests_support::learnable(400);
            desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
            let entered = desk
                .promote_candidate(&mut platform, at())?
                .ok_or_else(|| Error::not_found("a candidate"))?;
            if !matches!(entered, PromotionOutcome::Shadowed { rounds_won: 0, .. }) {
                return Err(Error::invalid(format!(
                    "premise: the calm candidate entered shadow: {}",
                    entered.describe()
                )));
            }
            let round = at().saturating_add(qip_core::Duration::from_mins(1));
            desk.maybe_learn(&subject(), &window, STRESSED, 2, round)?;
            desk.promote_candidate(&mut platform, round)?
                .ok_or_else(|| Error::not_found("the shadow round's candidate"))
        };
        let shocked = super::tests_support::heteroskedastic(400 + SHADOW_STEP, 400, 5.0)
            [SHADOW_STEP..]
            .to_vec();
        let lost = attempt(shocked)?;
        let PromotionOutcome::NotPromoted { reason, .. } = &lost else {
            return Err(Error::invalid(format!(
                "a shadow round whose interval missed under stress was not lost: {}",
                lost.describe()
            )));
        };
        assert!(
            reason.starts_with(
                "lost its shadow round and is retired: it is miscalibrated in the stressed \
                 regime crisis/high: "
            ),
            "lost for another reason: {reason}"
        );

        let steady = super::tests_support::learnable(400 + SHADOW_STEP)[SHADOW_STEP..].to_vec();
        let control = attempt(steady)?;
        assert!(
            matches!(control, PromotionOutcome::Shadowed { rounds_won: 1, .. }),
            "a shadow round calibrated under stress was not won: {}",
            control.describe()
        );
        Ok(())
    }

    /// Enter shadow on stationary bars judged in [`REGIME`], then score one
    /// round on `window` judged in `regime`. For R12-MODEL-6074's shadow
    /// round tests.
    fn one_shadow_round(window: &[Bar], regime: &str) -> Result<(LearningDesk, PromotionOutcome)> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        let entered = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        if !matches!(entered, PromotionOutcome::Shadowed { rounds_won: 0, .. }) {
            return Err(Error::invalid(format!(
                "premise: the calm candidate entered shadow: {}",
                entered.describe()
            )));
        }
        let round = at().saturating_add(qip_core::Duration::from_mins(1));
        desk.maybe_learn(&subject(), window, regime, 2, round)?;
        let outcome = desk
            .promote_candidate(&mut platform, round)?
            .ok_or_else(|| Error::not_found("the shadow round's candidate"))?;
        Ok((desk, outcome))
    }

    /// The single shadowed reference on `desk`'s registry, and its stage.
    fn shadowed_stage(desk: &LearningDesk) -> Vec<ModelStage> {
        desk.registry
            .iter()
            .filter(|card| card.shadow.is_some())
            .map(|card| card.stage)
            .collect()
    }

    /// R12-MODEL-6074, owner decision 7: a stressed shadow round on 20 to 24
    /// fresh rows — enough for `MIN_FRESH_SHADOW_ROWS`, too few for
    /// `MIN_STRESSED_COVERAGE_ROWS` — is lost and the model retired, never
    /// scored. Before this, `StressedCoverage::measure` returned `None` on
    /// such a round, the check was skipped, and the round could be won on
    /// rmse alone. The control is the same 22 rows judged in the regime the
    /// model was fitted in: a won round, so what loses the stressed round is
    /// the floor and not the rows.
    ///
    /// Mutation: in `shadow_round`, make the `None` arm of the coverage
    /// match fall through instead of returning `lost` — the stressed round
    /// is won and the first assertion fires.
    #[test]
    fn a_stressed_shadow_round_on_too_few_rows_to_measure_is_lost_not_scored() -> Result<()> {
        const STRESSED: &str = "crisis/high";
        const STEP: usize = 22;
        assert!(qip_ai::registry::is_stressed_regime(STRESSED));
        assert!((MIN_FRESH_SHADOW_ROWS..MIN_STRESSED_COVERAGE_ROWS).contains(&STEP));
        let window = super::tests_support::learnable(400 + STEP)[STEP..].to_vec();

        let (desk, lost) = one_shadow_round(&window, STRESSED)?;
        let PromotionOutcome::NotPromoted { reason, .. } = &lost else {
            return Err(Error::invalid(format!(
                "a stressed round on {STEP} rows was not lost: {}",
                lost.describe()
            )));
        };
        assert!(
            reason.starts_with(
                "lost its shadow round and is retired: its calibration in the stressed regime \
                 crisis/high could not be measured: the round holds 22 new row(s)"
            ),
            "lost for another reason: {reason}"
        );
        assert_eq!(shadowed_stage(&desk), vec![ModelStage::Retired]);

        let (desk, control) = one_shadow_round(&window, REGIME)?;
        assert!(
            matches!(control, PromotionOutcome::Shadowed { rounds_won: 1, .. }),
            "premise: the same {STEP} rows judged in the fit's own regime win a round: {}",
            control.describe()
        );
        assert_eq!(shadowed_stage(&desk), vec![ModelStage::Shadow]);
        Ok(())
    }

    /// R12-MODEL-6074, owner decision 7: a regime shift is any regime other
    /// than the one the training window was judged in, labelled stressed or
    /// not, and it faces the same tolerance and floor. The model is fitted
    /// in `trending/calm`; the next window carries shocks five times larger
    /// and is judged in `ranging/calm`, which `is_stressed_regime` reads as
    /// calm. Its interval misses there, so the round is lost for
    /// miscalibration. Controls: the same shocked rows judged in the fit's
    /// own regime are a won round (no shift, so only rmse judges it); and a
    /// shifted round on 22 rows is lost under the floor, as a stressed one is.
    ///
    /// Mutation: in `shadow_round`, set `shifted` to `false` — the shifted
    /// round is won and the first assertion fires.
    #[test]
    fn a_shadow_round_in_a_shifted_regime_is_lost_when_the_shadowed_interval_misses() -> Result<()>
    {
        const SHIFTED: &str = "ranging/calm";
        assert!(!qip_ai::registry::is_stressed_regime(SHIFTED));
        assert!(!qip_ai::registry::is_stressed_regime(REGIME));
        assert_ne!(SHIFTED, REGIME);
        let shocked = super::tests_support::heteroskedastic(400 + SHADOW_STEP, 400, 5.0)
            [SHADOW_STEP..]
            .to_vec();

        let (desk, lost) = one_shadow_round(&shocked, SHIFTED)?;
        let PromotionOutcome::NotPromoted { reason, .. } = &lost else {
            return Err(Error::invalid(format!(
                "a shifted round whose interval missed was not lost: {}",
                lost.describe()
            )));
        };
        assert!(
            reason.starts_with(
                "lost its shadow round and is retired: it is miscalibrated in the regime \
                 ranging/calm (shifted from trending/calm, the regime its training window was \
                 judged in): "
            ),
            "lost for another reason: {reason}"
        );
        assert_eq!(shadowed_stage(&desk), vec![ModelStage::Retired]);

        let (_, unshifted) = one_shadow_round(&shocked, REGIME)?;
        assert!(
            matches!(unshifted, PromotionOutcome::Shadowed { rounds_won: 1, .. }),
            "premise: the same shocked rows in the fit's own regime win on rmse: {}",
            unshifted.describe()
        );

        let few = super::tests_support::learnable(400 + 22)[22..].to_vec();
        let (_, short) = one_shadow_round(&few, SHIFTED)?;
        assert!(
            matches!(&short, PromotionOutcome::NotPromoted { reason, .. }
            if reason.starts_with(
                "lost its shadow round and is retired: its calibration in the regime \
                 ranging/calm (shifted from trending/calm, the regime its training window \
                 was judged in) could not be measured: the round holds 22 new row(s)"
            )),
            "a shifted round on 22 rows was not lost under the floor: {}",
            short.describe()
        );
        Ok(())
    }

    /// R12-MODEL-6074, the requirement's first clause on the desk's own
    /// path: a candidate without a calibrated baseline on record is refused.
    /// A flat tape gives the baseline predictions that do not vary, so no
    /// calibration can be fitted to them; the baseline is put on record at
    /// the identity calibration every fit starts with and
    /// `require_calibrated_baseline` refuses the round: the card is retired,
    /// no challenger is registered, the refusal is reported on the round, and
    /// nothing reaches the promote stage. Until 2026-11-28 the `?` on
    /// `calibrated_on` aborted first and the check could never fire.
    ///
    /// Mutation: replace the `require_calibrated_baseline` call in `fit`
    /// with `Ok(())` — the baseline is not retired and the stage assertion
    /// fires.
    #[test]
    fn a_round_whose_baseline_could_not_be_calibrated_is_refused_and_nothing_is_promotable()
    -> Result<()> {
        let mut bars = super::tests_support::rising(400);
        for bar in &mut bars {
            bar.open = qip_core::Decimal::from(100);
            bar.high = qip_core::Decimal::from(100);
            bar.low = qip_core::Decimal::from(100);
            bar.close = qip_core::Decimal::from(100);
            bar.volume = qip_core::Decimal::from(1_000);
        }
        let mut desk = learning_desk();
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on 400 bars"))?;
        let cards: Vec<&ModelCard> = desk.registry.iter().collect();
        assert_eq!(cards.len(), 1, "only the baseline is on record");
        let baseline = cards[0].reference();
        assert_eq!(
            cards[0]
                .parameters
                .get("calibration_scale")
                .map(String::as_str),
            Some("1"),
            "premise: the baseline is on record at the identity calibration"
        );
        assert_eq!(
            cards[0].stage,
            ModelStage::Retired,
            "the uncalibrated baseline was not refused"
        );
        assert!(
            round.registration.is_none(),
            "the refused round registered a fit"
        );
        assert_eq!(round.ineligible.len(), 1, "{:?}", round.ineligible);
        assert!(
            round.ineligible[0].contains(&baseline),
            "the refusal does not name the baseline {baseline}: {}",
            round.ineligible[0]
        );
        assert!(
            desk.promote_candidate(&mut serving_platform()?, at())?
                .is_none(),
            "a refused round left a candidate to promote"
        );
        Ok(())
    }

    /// R12-MODEL-9003: a restarted desk restores every card the log holds,
    /// production ones included, and holds its restored incumbent to the
    /// same strictly-better gate as a desk that never restarted.
    ///
    /// The first cut restored the production card with no artifact to
    /// rescore it, which blocked promotion on the subject for good; the
    /// second left production cards out, which let any candidate in
    /// unopposed beside an incumbent it never displaced. Both were found by
    /// independent skeptics. Now: without its artifact the restored
    /// incumbent blocks promotion by name (fail closed); with it fetched by
    /// digest, an equal candidate is refused as not strictly better and a
    /// better one is promoted and displaces it, leaving one production card.
    ///
    /// Mutations: leave production cards out of `restore_registry` — the
    /// equal candidate is promoted unopposed; skip the promoted set in
    /// `restore_artifacts` — the better candidate is refused for want of an
    /// artifact.
    #[test]
    fn a_restarted_desk_holds_its_restored_incumbent_to_the_strictly_better_gate() -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        desk.maybe_learn(&subject(), &bars, REGIME, 1, at())?;
        let first = through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a first candidate"))?;
        let PromotionOutcome::Promoted {
            reference: incumbent,
            ..
        } = &first
        else {
            return Err(Error::invalid(format!(
                "premise: the first fit was promoted: {}",
                first.describe()
            )));
        };
        let incumbent = incumbent.clone();
        let published = first
            .published()
            .ok_or_else(|| Error::not_found("the promoted artifact"))?;
        let stored = ModelArtifact::from_json(&published.contents)?;
        // The promotion journaled the cards it moved in the same step.
        assert!(
            platform
                .registered_model_cards()
                .any(|card| card.reference() == incumbent && card.stage == ModelStage::Production),
            "premise: the promoted card is on the log"
        );
        let fetch = |digest: &str| -> Result<ModelArtifact> {
            if digest == stored.digest {
                Ok(stored.clone())
            } else {
                Err(Error::not_found(format!("{digest} is not stored")))
            }
        };

        // Without the artifact: the restored incumbent blocks by name.
        let mut blind = learning_desk();
        assert!(blind.restore_registry(&platform) > 0);
        assert_eq!(
            blind.registry().get(&incumbent).map(|card| card.stage),
            Some(ModelStage::Production),
            "the production card is restored"
        );
        blind.maybe_learn(&subject(), &bars, REGIME, 3, at())?;
        let refused = blind
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(&refused, PromotionOutcome::NotPromoted { reason, .. }
                if reason.contains("holds no artifact")),
            "{}",
            refused.describe()
        );

        // With it: an equal candidate is refused on the gate itself.
        let mut restarted = learning_desk();
        let (fetched, missing) = restarted.restore_artifacts(&platform, fetch)?;
        assert_eq!((fetched, missing.len()), (vec![incumbent.clone()], 0));
        restarted.restore_registry(&platform);
        restarted.maybe_learn(&subject(), &bars, REGIME, 3, at())?;
        let equal = restarted
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("an equal candidate"))?;
        assert!(
            matches!(&equal, PromotionOutcome::NotPromoted { reason, .. }
                if reason.contains("not strictly better")),
            "{}",
            equal.describe()
        );
        // And a better one is promoted and displaces the incumbent.
        let bigger = super::tests_support::learnable(1_200);
        restarted.maybe_learn(&subject(), &bigger, REGIME, 4, at())?;
        let better = through_shadow(&mut restarted, &mut platform, &bigger, 4, at())?
            .ok_or_else(|| Error::not_found("a better candidate"))?;
        assert!(
            matches!(&better, PromotionOutcome::Promoted { displaced, .. }
                if displaced.contains(&incumbent)),
            "{}",
            better.describe()
        );
        let production = restarted
            .registry()
            .iter()
            .filter(|card| card.stage == ModelStage::Production)
            .count();
        assert_eq!(production, 1, "one production card per subject");
        Ok(())
    }

    /// R12-EXPAND-6070: the desk's own fit runs in shadow before it may
    /// replace anything. Passing every holdout check enters shadow and
    /// promotes nothing; each later window it beats production on is one
    /// round won; the third promotes it, as `SelfFitted`, under a signed
    /// record whose first stage is the shadow period. A shadowed model that
    /// loses a round on a window it cannot predict is retired, never
    /// promoted.
    ///
    /// Mutations: promote at entry instead of entering shadow (the kernel
    /// refuses `SelfFitted` and the first outcome is `NotPromoted`, failing
    /// the `Shadowed` match); count a lost round as won in `shadow_round`
    /// (the unpredictable window promotes and the retirement assertion
    /// fails).
    #[test]
    fn a_self_fitted_candidate_runs_in_shadow_and_is_promoted_only_after_winning_its_rounds()
    -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        let entered = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(entered, PromotionOutcome::Shadowed { rounds_won: 0, .. }),
            "{}",
            entered.describe()
        );
        assert_eq!(
            desk.registry().get(&reference).map(|card| card.stage),
            Some(ModelStage::Shadow)
        );
        assert!(
            platform.model_promotions().is_empty(),
            "shadow promoted nothing"
        );

        // A round on the very same bars holds nothing after what the model
        // has read: it waits, and is neither won nor lost.
        let later = at().saturating_add(qip_core::Duration::from_mins(1));
        desk.maybe_learn(&subject(), &bars, REGIME, 2, later)?;
        let stale = desk
            .promote_candidate(&mut platform, later)?
            .ok_or_else(|| Error::not_found("a shadow round"))?;
        assert!(
            matches!(&stale, PromotionOutcome::Shadowed { rounds_won: 0, reason, .. }
                if reason.contains("waiting")),
            "a round on rows the model had read was scored: {}",
            stale.describe()
        );

        let mut outcomes = Vec::new();
        for round in 1..=u64::from(MIN_SHADOW_ROUNDS) {
            let later = at().saturating_add(qip_core::Duration::from_mins(10 + round as i64));
            let step = 150 * round as usize;
            let longer = super::tests_support::learnable(400 + step);
            desk.maybe_learn(&subject(), &longer[step..], REGIME, 2 + round, later)?;
            outcomes.push(
                desk.promote_candidate(&mut platform, later)?
                    .ok_or_else(|| Error::not_found("a shadow round"))?,
            );
            if round == 1 {
                // The window just won holds nothing new: re-running it waits,
                // and the round is not counted twice.
                let again = later.saturating_add(qip_core::Duration::from_secs(1));
                desk.maybe_learn(&subject(), &longer[step..], REGIME, 90, again)?;
                let repeat = desk
                    .promote_candidate(&mut platform, again)?
                    .ok_or_else(|| Error::not_found("a repeated round"))?;
                assert!(
                    matches!(&repeat, PromotionOutcome::Shadowed { rounds_won: 1, reason, .. }
                        if reason.contains("waiting")),
                    "a won window was scored again: {}",
                    repeat.describe()
                );
            }
        }
        for (index, outcome) in outcomes.iter().take(outcomes.len() - 1).enumerate() {
            assert!(
                matches!(outcome, PromotionOutcome::Shadowed { rounds_won, .. }
                    if *rounds_won == index as u32 + 1),
                "{}",
                outcome.describe()
            );
        }
        let last = outcomes
            .last()
            .ok_or_else(|| Error::not_found("a last round"))?;
        assert!(
            matches!(last, PromotionOutcome::Promoted { reference: promoted, .. }
                if promoted == &reference),
            "{}",
            last.describe()
        );
        let record = platform
            .model_promotions()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the promotion record"))?;
        assert_eq!(record.producer, ModelProducer::SelfFitted);
        assert!(
            record
                .stages
                .first()
                .is_some_and(|s| s.starts_with("shadow since"))
        );
        assert!(platform.promotion_verifies(record));
        // ADR 0392 (R12-MODEL-10202): the desk had the kernel run the four
        // promotion tests on the rows its last shadow round scored — this
        // subject's own later bars — and each is on the signed record.
        let tests = desk
            .registry()
            .get(&reference)
            .and_then(|card| card.promotion_tests.clone())
            .ok_or_else(|| Error::not_found("the promoted card's promotion tests"))?;
        assert_eq!(tests.gap(&record.artifact_digest), None);
        assert_eq!(tests.window, dataset_name(&subject()));
        for name in qip_ai::registry::PROMOTION_TESTS {
            assert!(
                record
                    .stages
                    .iter()
                    .any(|stage| stage.starts_with(&format!("{name}: "))),
                "the record must carry a {name} stage: {:?}",
                record.stages
            );
        }

        // A second subject's fit shadows, then meets a window it cannot
        // predict: the round is lost and the model retired.
        let other = ObjectId::from_string("OBJ0000000000000000000BBB");
        desk.maybe_learn(&other, &bars, REGIME, 10, at())?;
        let shadowed = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(shadowed, PromotionOutcome::Shadowed { .. }),
            "{}",
            shadowed.describe()
        );
        let doomed = shadowed.reference().to_string();
        let noise = super::tests_support::unlearnable(700);
        let later = at().saturating_add(qip_core::Duration::from_mins(30));
        desk.maybe_learn(&other, &noise, REGIME, 11, later)?;
        let lost = desk
            .promote_candidate(&mut platform, later)?
            .ok_or_else(|| Error::not_found("a shadow round"))?;
        assert!(
            matches!(&lost, PromotionOutcome::NotPromoted { reason, .. }
                if reason.contains("lost its shadow round")),
            "{}",
            lost.describe()
        );
        assert_eq!(
            desk.registry().get(&doomed).map(|card| card.stage),
            Some(ModelStage::Retired)
        );
        assert!(!platform.model_promotions().contains_key(&doomed));
        Ok(())
    }

    #[test]
    fn a_skilled_candidate_is_promoted_against_no_incumbent_and_an_equal_successor_is_not()
    -> Result<()> {
        // The promote stage had no caller: the desk registered at development
        // stage and said promotion was a governed act elsewhere. This drives
        // the rule end to end — a fit that clears the skill bar is promoted
        // through the platform's provider and journalled; a second fit of the
        // same series is the same function, ties the incumbent on the same
        // held-out rows and is refused by name; and a fit with no skill is
        // refused before the provider is asked.
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);

        let first_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let first_reference = first_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        assert!(
            first_round.registration.as_ref().is_some_and(|r| r.passed),
            "premise: the first fit cleared the skill bar"
        );
        assert_eq!(
            desk.registry().get(&first_reference).map(|card| card.stage),
            Some(ModelStage::Development),
            "premise: a registered card enters at development stage"
        );
        assert!(
            platform.model_promotions().is_empty(),
            "premise: nothing promoted yet"
        );
        assert_eq!(
            platform.model_desk(),
            None,
            "premise: nothing named the desk before it acted"
        );

        let first = through_shadow(&mut desk, &mut platform, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a candidate from the first round"))?;
        let PromotionOutcome::Promoted {
            reference,
            incumbent_rmse,
            distilled,
            displaced,
            baseline,
            benchmark,
            holdout_rows,
            ..
        } = &first
        else {
            return Err(Error::invalid(format!(
                "the first candidate was not promoted: {}",
                first.describe()
            )));
        };
        assert_eq!(reference, &first_reference);
        assert_eq!(*incumbent_rmse, None, "there was no incumbent to score");
        // EXPAND-055: the record itself says what was beaten and on what.
        // With no incumbent the baseline named is the one the final shadow
        // round beat (R12-EXPAND-6070): the zero-return predictor, because
        // the held-out mean would be computed from the targets it is scored
        // on. Not a blank.
        assert!(
            baseline.contains("zero-return predictor"),
            "the promotion does not name its baseline: {baseline}"
        );
        assert!(
            *holdout_rows > 0
                && benchmark.contains(&format!("{holdout_rows} held-out row(s)"))
                && benchmark.contains(subject().as_str()),
            "the promotion does not name its benchmark: {benchmark}"
        );
        assert!(
            first.describe().contains(baseline.as_str()),
            "the round line omits the baseline: {}",
            first.describe()
        );
        assert!(displaced.is_empty());
        assert_eq!(
            desk.registry().get(&first_reference).map(|card| card.stage),
            Some(ModelStage::Production)
        );
        assert_eq!(platform.model_promotions().len(), 1);
        assert_eq!(desk.stats().promoted, 1);
        // MODEL-057: the desk named itself before it moved the alias, and
        // the journalled record and the registry card both say who moved it
        // and on what evidence — the same evidence, read off the card's own
        // evaluation rather than asserted by the desk.
        assert_eq!(platform.model_desk(), Some(MODEL_DESK));
        let record = platform
            .model_promotions()
            .get(&first_reference)
            .ok_or_else(|| Error::not_found("the promotion record"))?;
        assert_eq!(record.moved_by.as_deref(), Some(MODEL_DESK));
        let moved = desk
            .registry()
            .get(&first_reference)
            .and_then(|card| card.alias_moves.last())
            .ok_or_else(|| Error::not_found("the alias move on the card"))?;
        assert!(moved.assigned);
        assert_eq!(moved.moved_by, MODEL_DESK);
        assert_eq!(record.evidence.as_deref(), Some(moved.evidence.as_str()));
        assert_eq!(
            desk.registry().aliases(&first_reference)?,
            vec![qip_ai::registry::PRODUCTION_ALIAS]
        );
        // What the cells are told agrees with what the fidelity policy
        // admitted, in both directions. On this fixture the linear student
        // of the linear teacher is *not* admitted — it reproduces 0.76 of
        // the teacher's variation against the 0.80 bar and disagrees on
        // 18.6% of decisions against the 5% tolerated, printed below so a
        // reader need not re-derive it — so the promotion is advisory-only
        // and the manifest refuses to produce; a fixture that admits one
        // must land the distillate's own digest in the manifest.
        let shortfalls = first_round
            .distillation
            .as_ref()
            .map(|distillation| FidelityPolicy::default().shortfalls(distillation.fidelity()));
        println!("fidelity shortfalls on this fixture: {shortfalls:?}");
        match distilled {
            Some(digest) => {
                let manifest = platform.model_manifest()?;
                assert_eq!(
                    manifest
                        .manifest()
                        .models
                        .values()
                        .next()
                        .map(String::as_str),
                    Some(digest.as_str()),
                    "the manifest does not name the promoted distillate by its own digest"
                );
                assert!(first.describe().contains("named to the cells"));
            }
            None => {
                let refusal = platform
                    .model_manifest()
                    .err()
                    .map(|error| error.message().to_string())
                    .unwrap_or_default();
                assert!(
                    refusal.contains("1 advisory-only"),
                    "an advisory-only promotion produced a manifest, or the refusal does not \
                     count it: {refusal} (fidelity shortfalls: {shortfalls:?})"
                );
                assert!(
                    first.describe().contains("nothing is named to the cells"),
                    "{}",
                    first.describe()
                );
            }
        }

        // The same series again: the same function under a new version.
        // Equal error on the same rows is not strictly better, so the
        // incumbent keeps its place and the refusal names it.
        let second_round = desk
            .maybe_learn(&subject(), &bars, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;
        let second_reference = second_round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a second registration"))?
            .reference
            .clone();
        assert_ne!(second_reference, first_reference, "premise: a new version");
        let second = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate from the second round"))?;
        let PromotionOutcome::NotPromoted { reason, .. } = &second else {
            return Err(Error::invalid(format!(
                "an equal successor was promoted: {}",
                second.describe()
            )));
        };
        assert!(
            reason.contains(&first_reference) && reason.contains("strictly better"),
            "the refusal does not name the incumbent it tied: {reason}"
        );
        assert_eq!(
            desk.registry().get(&first_reference).map(|card| card.stage),
            Some(ModelStage::Production),
            "the incumbent lost its place to a tie"
        );
        assert_eq!(
            desk.registry()
                .get(&second_reference)
                .map(|card| card.stage),
            Some(ModelStage::Development)
        );
        assert_eq!(
            platform.model_promotions().len(),
            1,
            "a refused promotion was recorded"
        );

        // A candidate fitted on a larger window is scored beside the
        // incumbent on its own held-out rows.
        let bigger = super::tests_support::learnable(1_200);
        desk.maybe_learn(&subject(), &bigger, REGIME, 3, at())?
            .ok_or_else(|| Error::not_found("the third round"))?;
        let third = through_shadow(&mut desk, &mut platform, &bigger, 3, at())?
            .ok_or_else(|| Error::not_found("a candidate from the third round"))?;
        let PromotionOutcome::Promoted {
            baseline,
            benchmark,
            incumbent_rmse,
            candidate_rmse,
            ..
        } = &third
        else {
            return Err(Error::invalid(format!(
                "a strictly better candidate was not promoted: {}",
                third.describe()
            )));
        };
        assert_eq!(
            baseline, &first_reference,
            "the record names a baseline other than the incumbent it beat"
        );
        assert!(
            benchmark.contains("held-out row(s)") && benchmark.contains(subject().as_str()),
            "{benchmark}"
        );
        assert!(
            incumbent_rmse.is_some_and(|held| *candidate_rmse < held),
            "premise: the candidate's error is strictly below the incumbent's"
        );
        // EXPAND-038: the promotion that displaced the incumbent recorded it
        // as the rollback parent, and the card carries the benchmark and
        // budget it was registered with; a rollback on a copy of the
        // registry returns the incumbent under the bytes it was promoted with.
        let third_reference = third.reference().to_string();
        let third_card = desk
            .registry()
            .get(&third_reference)
            .ok_or_else(|| Error::not_found("the third card"))?;
        assert_eq!(
            third_card.rollback_parent.as_deref(),
            Some(first_reference.as_str())
        );
        assert!(!third_card.benchmarks.is_empty() && third_card.resource_budget.is_some());
        let incumbent_digest = desk
            .registry()
            .get(&first_reference)
            .and_then(|card| card.artifact_digest.clone());
        assert!(
            incumbent_digest.is_some(),
            "premise: the incumbent holds a digest"
        );
        let mut scratch = desk.registry().clone();
        let restored = scratch.rollback(&third_reference, at())?;
        assert_eq!(restored.reference(), first_reference);
        assert_eq!(restored.artifact_digest, incumbent_digest);

        // And nothing without skill reaches the provider at all.
        let mut fresh = learning_desk();
        let mut unserved = serving_platform()?;
        let noise = super::tests_support::unlearnable(400);
        let round = fresh
            .maybe_learn(&subject(), &noise, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the noise round"))?;
        assert!(
            round.registration.as_ref().is_some_and(|r| !r.passed),
            "premise: the noise fit did not clear the skill bar"
        );
        let outcome = fresh
            .promote_candidate(&mut unserved, at())?
            .ok_or_else(|| Error::not_found("a candidate from the noise round"))?;
        assert!(
            matches!(&outcome, PromotionOutcome::NotPromoted { reason, .. } if reason.contains("skill bar")),
            "{}",
            outcome.describe()
        );
        assert!(unserved.model_promotions().is_empty());
        Ok(())
    }

    #[test]
    fn a_round_registers_a_model_carrying_its_own_out_of_sample_verdict() -> Result<()> {
        // Nothing in any running process had ever built a registry, fitted a
        // model, or called `register_fit`. The whole model-governance
        // subsystem -- skill verdicts, evaluations, drift, eligibility -- was
        // reachable only from its own tests.
        let mut desk = learning_desk();
        // The premise: nothing is registered before the round.
        assert_eq!(desk.registry().len(), 0);
        assert_eq!(desk.tracked(), 0);

        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;

        let registration = round.registration.ok_or_else(|| {
            Error::not_found(format!("a registration; got {:?}", round.ineligible))
        })?;
        assert_eq!(
            desk.registry().len(),
            1,
            "the registry did not receive the fit"
        );
        assert_eq!(
            desk.tracked(),
            1,
            "no reference sample was kept to measure drift against"
        );

        // The card's evaluation is the fit's own holdout result, not a claim
        // about it: `register_fit` takes no `passed` argument.
        let card = desk
            .registry()
            .get(&registration.reference)
            .ok_or_else(|| Error::not_found("the card just registered"))?;
        let evaluation = card
            .latest_evaluation()
            .ok_or_else(|| Error::not_found("the evaluation on the card"))?;
        assert_eq!(
            evaluation.passed, registration.passed,
            "the card's evaluation disagrees with the verdict the fit produced"
        );
        let holdout_r2 = evaluation
            .metrics
            .get("holdout_r2")
            .copied()
            .ok_or_else(|| Error::not_found("the out-of-sample figure on the evaluation"))?;

        // The verdict is the fit's own out-of-sample result and not a claim
        // about it: `register_fit` takes no `passed` argument. Asserted against
        // the policy's own bar in both directions, because a card that simply
        // agreed with itself would agree just as happily if the verdict were
        // inverted.
        let policy = SkillPolicy::default();
        assert_eq!(
            evaluation.passed,
            holdout_r2 >= policy.minimum_holdout_r2,
            "the card says passed={} on a holdout R-squared of {holdout_r2:.4} against a \
             {:.4} bar",
            evaluation.passed,
            policy.minimum_holdout_r2
        );

        // And the other direction, on a series with nothing to learn. Without
        // this, every assertion above holds for a registry that marks
        // everything as having skill.
        let mut fresh = learning_desk();
        let noise = super::tests_support::unlearnable(400);
        let refused = fresh
            .maybe_learn(&subject(), &noise, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration for the noise fit"))?;
        assert!(
            !refused.passed,
            "a model fitted on a series with no predictable structure was registered as \
             having cleared the skill bar"
        );
        let noise_card = fresh
            .registry()
            .get(&refused.reference)
            .ok_or_else(|| Error::not_found("the noise card"))?;
        assert!(
            noise_card
                .latest_evaluation()
                .is_some_and(|evaluation| !evaluation.passed),
            "the card disagrees with the registration about whether the fit had skill"
        );
        Ok(())
    }

    /// R12-EXPAND-6032: the retraining a drift triggers leaves a record
    /// naming the model it answered, the drift that justified it, the window
    /// the successor was fitted on and the lineage it inherits.
    ///
    /// The failure this prevents: `degraded_models` and the per-model drift
    /// score selected what to refit and the refit registered a model, and
    /// nothing joined the two, so "why does this model exist" was answered by
    /// a version number. Mutation: dropping the `open_training_campaigns`
    /// call in `learn` empties the list and the first assertion after the
    /// premise fails.
    #[test]
    fn a_drifted_model_opens_one_training_campaign_naming_its_drift_and_dataset() -> Result<()> {
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        let first = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let drifted = first
            .registration
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        assert!(
            first.training_campaigns.is_empty(),
            "premise: a first round has nothing standing to have drifted"
        );

        let shocked = super::tests_support::shocked(400);
        let second = desk
            .maybe_learn(&subject(), &shocked, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;
        let successor = second
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a second registration"))?
            .reference
            .clone();
        // Premise: the model did drift past its own threshold this round,
        // and its successor is a different reference.
        let observation = second
            .drift
            .iter()
            .find(|o| o.reference == drifted)
            .ok_or_else(|| Error::not_found("the drift measurement"))?;
        assert!(observation.above_threshold);
        assert_ne!(drifted, successor);

        let [campaign] = second.training_campaigns.as_slice() else {
            return Err(Error::invalid(format!(
                "expected exactly one training campaign; got {:?}",
                second.training_campaigns
            )));
        };
        assert_eq!(campaign.replaces(), drifted);
        assert_eq!(campaign.successor(), successor);
        assert_eq!(campaign.subject(), subject().as_str());
        assert!(
            (campaign.drift_score() - observation.population_stability_index).abs() < 1e-12,
            "the campaign carries the score the round measured"
        );
        assert_eq!(campaign.worst_feature(), observation.worst_feature);
        assert_eq!(
            campaign.dataset_digest(),
            crate::features::source_digest(&shocked),
            "the campaign names the window the successor was fitted on"
        );
        let standing = desk
            .registry()
            .get(&drifted)
            .ok_or_else(|| Error::not_found("the drifted card"))?;
        let fitted_on = standing
            .parameters
            .get("feature_source_digest")
            .ok_or_else(|| Error::not_found("the drifted card's source digest"))?;
        assert!(
            campaign
                .teacher_lineage()
                .contains(&format!("fitted-on:{fitted_on}")),
            "{:?}",
            campaign.teacher_lineage()
        );
        assert!(
            campaign
                .teacher_lineage()
                .contains(&format!("model:{drifted}"))
        );
        assert!(
            second.describe().contains("retrained"),
            "{}",
            second.describe()
        );
        Ok(())
    }

    #[test]
    fn a_model_whose_features_have_moved_records_drift_past_its_own_threshold() -> Result<()> {
        // The control that could not fire. `decision_eligibility` refuses a
        // card whose drift score has passed its threshold, and `drift_score`
        // was 0.0 on every card that could exist because nothing outside a
        // test ever called `record_drift`.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        let reference = round
            .registration
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;

        // The premise, in two parts: the model starts at zero drift, and the
        // first round measured nothing because there was nothing standing to
        // measure.
        assert!(
            round.drift.is_empty(),
            "the first round measured drift against itself"
        );
        let threshold = desk
            .registry()
            .get(&reference)
            .map(|card| card.drift_threshold)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(
            desk.registry().get(&reference).map(|card| card.drift_score),
            Some(0.0),
            "the card began with a drift score somebody had already written"
        );

        // A regime the model has never seen: the same instrument, now moving
        // in violent alternating jumps instead of a steady drift.
        let shocked = super::tests_support::shocked(400);
        let second = desk
            .maybe_learn(&subject(), &shocked, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;

        let observation = second
            .drift
            .iter()
            .find(|observation| observation.reference == reference)
            .ok_or_else(|| Error::not_found("drift measured against the standing model"))?;
        assert!(
            observation.population_stability_index > threshold,
            "a regime change produced a stability index of {:.3} against a {:.3} threshold; \
             the comparison is not sensitive enough to be a control",
            observation.population_stability_index,
            threshold
        );
        assert!(observation.above_threshold);
        assert!(
            FEATURES.contains(&observation.worst_feature.as_str()),
            "the drift names a feature the model does not read: {}",
            observation.worst_feature
        );

        // The reported index is the *largest* across features, not an average
        // and not the smallest. A model reading five features of which one has
        // moved outside its training range is extrapolating, and a statistic
        // that lets four calm features speak for the fifth reports a calm
        // number for exactly that case.
        let before = super::feature_columns(&calm);
        let after = super::feature_columns(&shocked);
        let mut indices: Vec<(String, f64)> = before
            .iter()
            .filter_map(|(name, sample)| {
                let live = after.get(name)?;
                Some((
                    name.clone(),
                    DriftReport::compare(sample, live, LearningConfig::default().drift_bins)
                        .population_stability_index,
                ))
            })
            .collect();
        indices.sort_by(|left, right| left.1.total_cmp(&right.1));
        // The premise: the features disagree. If every one moved by the same
        // amount, maximum and minimum would be the same number and this would
        // prove nothing about which was chosen.
        let (lowest, highest) = match indices.as_slice() {
            [first, .., last] => (first, last),
            other => {
                return Err(Error::not_found(format!(
                    "at least two features; got {}",
                    other.len()
                )));
            }
        };
        assert!(
            highest.1 - lowest.1 > 1e-6,
            "every feature drifted by the same amount ({:.6}), so this cannot tell a maximum \
             from a minimum",
            highest.1
        );
        // `>=` and not equality, and the difference is the wire added for
        // §21.1's degraded-model join. The index recorded is now the larger
        // of this per-model reading and the feature's own drift against the
        // estimators' reference, and the second can exceed the first —
        // deliberately, because a wire allowed to *lower* a drift score is a
        // control rewired to fire less than it did before. The property this
        // assertion exists for is untouched: with `highest > lowest` asserted
        // immediately above, a number at or beyond the maximum cannot be a
        // mean, and the mean is the failure it was written against.
        assert!(
            observation.population_stability_index >= highest.1 - 1e-9,
            "the reported index {:.6} is below the largest across features ({:.6} on {}), so \
             something averaged it away",
            observation.population_stability_index,
            highest.1,
            highest.0
        );

        // And the registry now holds that number, so the eligibility check has
        // something to refuse on.
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert!(
            card.drift_score > card.drift_threshold,
            "the measurement did not reach the card: {:.3} against {:.3}",
            card.drift_score,
            card.drift_threshold
        );
        Ok(())
    }

    #[test]
    fn a_feature_that_drifts_past_the_estimators_bound_degrades_every_model_that_reads_it()
    -> Result<()> {
        // §21.1's sentence, as the property rather than as the function:
        // "one that drifts past its bound marks *every* model depending on
        // it as degraded". The failure this guards is a join that returns
        // the first match, or the model the round happened to fit, and
        // leaves a second card reading the same moved feature reported as
        // calm. `degraded_models` was built, tested and called by nothing
        // until this wire, so nothing had ever asserted the "every" part
        // against a registry holding more than one card.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);

        let first = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;
        // Premise: a desk with no stream reference measures nothing, and
        // reports that by an empty map rather than by a zero index. Without
        // this the assertions below would pass on a desk that never compared
        // anything.
        assert!(
            first.degraded.is_empty(),
            "the first round degraded {} model(s) against no reference at all",
            first.degraded.len()
        );

        // A second fit on the same calm series, so the registry holds two
        // cards reading the same five features before anything moves.
        let second = desk
            .maybe_learn(&subject(), &calm, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;
        drop(second);
        assert!(
            desk.registry().len() >= 2,
            "the registry holds {} card(s); the 'every model' property cannot be tested \
             against one",
            desk.registry().len()
        );

        // Now a regime none of them was fitted on.
        let shocked = super::tests_support::shocked(400);
        let third = desk
            .maybe_learn(&subject(), &shocked, REGIME, 3, at())?
            .ok_or_else(|| Error::not_found("the third round"))?;

        // Premise: something actually drifted past the estimators' own
        // floor. An empty drifted set would make every assertion below
        // vacuously true, which is the shape of test this repository has
        // already been burnt by.
        let drifted = third.drifted_features();
        assert!(
            !drifted.is_empty(),
            "no feature moved past the estimators' floor, so this proves nothing about the \
             join; the shocked fixture is not a regime change"
        );

        // The property. Every card naming a drifted feature is in the map,
        // and nothing else is -- except this round's own fit, which joined
        // the registry *after* the comparison ran. Measuring a model against
        // a window that includes the rows it was fitted on is the question
        // the module refuses to ask, so its absence is the behaviour and not
        // a gap in the join.
        let fitted_this_round = third
            .registration
            .as_ref()
            .map(|registration| registration.reference.clone());
        for card in desk.registry().iter() {
            if fitted_this_round.as_deref() == Some(card.reference().as_str()) {
                continue;
            }
            let reads_a_drifted_feature = card
                .features
                .iter()
                .any(|feature| drifted.contains(feature.as_str()));
            assert_eq!(
                reads_a_drifted_feature,
                third.degraded.contains_key(&card.reference()),
                "{} reads {:?}; the drifted set is {:?} and the degraded map {} it",
                card.reference(),
                card.features,
                drifted,
                if third.degraded.contains_key(&card.reference()) {
                    "holds"
                } else {
                    "omits"
                }
            );
        }

        // And the join's own entries name only features the card declares,
        // so a model is never degraded by a feature it does not read.
        for (reference, features) in &third.degraded {
            let card = desk
                .registry()
                .get(reference)
                .ok_or_else(|| Error::not_found(format!("a card for {reference}")))?;
            assert!(
                features.iter().all(|f| card.features.contains(f)),
                "{reference} was degraded by {features:?}, which is not a subset of the {:?} \
                 it reads",
                card.features
            );
        }
        Ok(())
    }

    #[test]
    fn a_model_the_desk_kept_no_sample_for_is_still_degraded_by_a_feature_it_reads() -> Result<()> {
        // The half of §21.1 the per-model comparison structurally cannot
        // reach. A card the desk holds no fitted sample for is invisible to
        // `worst_drift`, so its `drift_score` stays at the 0.0 it was
        // created with for ever and `decision_eligibility`'s drift branch
        // can never refuse it -- the exact shape of `MaxExpectedShortfall`,
        // a control connected to a value nothing writes. The feature-level
        // join is the only thing in this desk that can write it.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        desk.maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;

        // A card from somewhere else entirely: same feature vocabulary, same
        // instrument, no fitted sample on this desk. The training dataset is
        // what says "same instrument" -- the desk will not join one
        // instrument's drifted features onto a card fitted on another, and a
        // card that names no instrument is reported unmeasurable rather than
        // measured against a guess.
        let stranger = qip_ai::registry::ModelCard::new(
            qip_core::ids::ModelId::from_string("MDL0000000000000000000BBB"),
            "stranger",
            "1.0.0",
            "another-desk",
            at(),
        )
        .with_features(FEATURES.iter().map(|f| (*f).to_string()).collect())
        .with_training_data(vec![dataset_name(&subject())]);
        let stranger_reference = stranger.reference();
        let tracked_before = desk.tracked();
        desk.registry_mut().register(stranger)?;

        // Premise, in three parts: the desk kept exactly one fitted sample,
        // the registry now holds two cards -- so one of them has no sample
        // and `worst_drift` cannot reach it -- and the stranger's drift
        // score is the zero nobody wrote.
        assert_eq!(
            tracked_before, 1,
            "the desk kept {tracked_before} fitted sample(s); this test needs exactly the one \
             it fitted so that the second card is provably unsampled"
        );
        assert_eq!(
            desk.registry().len(),
            2,
            "the registry holds {} card(s) against one fitted sample",
            desk.registry().len()
        );
        assert_eq!(
            desk.tracked(),
            tracked_before,
            "registering a card gave the desk a fitted sample for it"
        );
        assert_eq!(
            desk.registry()
                .get(&stranger_reference)
                .map(|card| card.drift_score),
            Some(0.0),
            "the stranger arrived with a drift score somebody had already written"
        );
        assert_eq!(
            desk.registry()
                .get(&stranger_reference)
                .and_then(card_subject),
            Some(subject().as_str()),
            "the stranger names no instrument, so the join below would be proving that an \
             unattributed card is measured rather than that an unsampled one is"
        );

        let shocked = super::tests_support::shocked(400);
        let round = desk
            .maybe_learn(&subject(), &shocked, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;

        assert!(
            round.degraded.contains_key(&stranger_reference),
            "a regime change left {stranger_reference} undegraded; the degraded map is {:?}",
            round.degraded.keys().collect::<Vec<_>>()
        );
        let score = desk
            .registry()
            .get(&stranger_reference)
            .map(|card| card.drift_score)
            .ok_or_else(|| Error::not_found("the stranger's card"))?;
        assert!(
            score > 0.0,
            "the join named {stranger_reference} as degraded and its card still reads \
             {score:.6}; the measurement did not reach the value the eligibility check reads"
        );
        Ok(())
    }

    #[test]
    fn a_drifted_model_in_production_may_no_longer_inform_a_decision() -> Result<()> {
        // The half that matters to an operator. A development-stage card is
        // refused for its stage before drift is ever read, so only a promoted
        // model can demonstrate that drift is what disqualifies it.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        let reference = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;

        // Promote it. Refused unless the fit actually cleared the skill bar,
        // which is the point: this cannot be staged for a model with no signal.
        completed_shadow(desk.registry_mut(), &reference)?;
        if desk
            .registry_mut()
            .promote_cleared(&reference, at())
            .is_err()
        {
            return Err(Error::invalid(
                "the fit did not clear the skill bar, so this test cannot reach the drift \
                 branch; the fixture must produce a learnable series",
            ));
        }
        // The premise: with no drift, this model is decision-eligible. Without
        // asserting it, the refusal below could be about anything.
        desk.registry()
            .require_for_decision(&reference, at())
            .map_err(|error| {
                Error::invalid(format!(
                    "the premise failed: an undrifted, promoted model was already ineligible: {}",
                    error.message()
                ))
            })?;

        let shocked = super::tests_support::shocked(400);
        desk.maybe_learn(&subject(), &shocked, REGIME, 2, at())?;

        let refusal = desk
            .registry()
            .require_for_decision(&reference, at())
            .err()
            .ok_or_else(|| Error::invalid("a drifted model was still allowed to decide"))?;
        assert!(
            refusal.message().contains("drift"),
            "the model was refused for some other reason: {}",
            refusal.message()
        );
        Ok(())
    }

    /// R12-MODEL-4020, R12-RISK-4099. A card the desk registers records the
    /// regime it was judged in and the range each feature took in its fitting
    /// rows, and a round in another regime lists the promoted model as
    /// ineligible there while the regime it was validated in does not.
    ///
    /// Mutation: dropping the `record_validation_scope` call after
    /// `lineage.record_on` for the baseline leaves the card with no recorded
    /// regime, so the stressed round lists nothing and the last assertion
    /// fails.
    #[test]
    fn a_model_fitted_in_one_regime_is_listed_ineligible_in_another() -> Result<()> {
        const STRESSED: &str = "reversal/stressed";
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(400);
        let reference = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        completed_shadow(desk.registry_mut(), &reference)?;
        if desk
            .registry_mut()
            .promote_cleared(&reference, at())
            .is_err()
        {
            return Err(Error::invalid(
                "the fit did not clear the skill bar, so this test cannot reach a promoted card",
            ));
        }
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the registered card"))?;
        assert_eq!(
            card.validated_regimes
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            vec![REGIME]
        );
        // R12-MODEL-10096: the card names the one subject it was fitted on,
        // so the structural-break critic reads that subject's crossings and
        // not every watched subject's. Mutation: drop `record_subject` from
        // `maybe_learn`'s registration, and this is `None`.
        assert_eq!(
            qip_kernel::central::models::subject_of(card),
            Some(subject().as_str())
        );
        assert_eq!(
            card.training_bounds.keys().cloned().collect::<Vec<_>>(),
            card.features
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>(),
            "every feature the card consumes has a recorded range"
        );
        assert!(card.training_bounds.values().all(|(low, high)| low <= high));

        // Premise: the same window in the regime it was validated in leaves
        // the promoted model eligible, so the stressed listing is the regime.
        let same = desk
            .maybe_learn(&subject(), &bars, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("a round"))?;
        assert!(
            !same
                .ineligible
                .iter()
                .any(|line| line.starts_with(&reference)),
            "premise: {:?}",
            same.ineligible
        );
        let stressed = desk
            .maybe_learn(&subject(), &bars, STRESSED, 3, at())?
            .ok_or_else(|| Error::not_found("a round"))?;
        let line = stressed
            .ineligible
            .iter()
            .find(|line| line.starts_with(&reference))
            .ok_or_else(|| Error::invalid(format!("not listed: {:?}", stressed.ineligible)))?;
        assert!(line.contains("never scored in reversal/stressed"), "{line}");
        Ok(())
    }

    /// R12-MODEL-4016. A registered card names, per feature, its derivation,
    /// the digests of its source and code, the instant it reads through and
    /// the rows the as-of audit examined; and a card whose lineage was
    /// removed is not promoted by the desk.
    ///
    /// Mutation: drop `lineage.record_on` for the baseline — the card has no
    /// lineage and the first assertion fails. Mutation: delete the
    /// `features_without_lineage` refusal in `promote_candidate` — the
    /// stripped card is promoted and the `NotPromoted` match fails.
    #[test]
    fn a_registered_card_records_per_feature_lineage_and_one_without_it_is_not_promoted()
    -> Result<()> {
        let mut desk = learning_desk();
        let mut platform = serving_platform()?;
        let bars = super::tests_support::learnable(400);
        let reference = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(card.features.len(), FEATURES.len());
        assert!(card.features_without_lineage().is_empty());
        let through = bars[bars.len() - 2].close_time();
        for (feature, origin) in &card.feature_lineage {
            assert!(!origin.derivation.is_empty(), "{feature}");
            assert_eq!(origin.code_digest, crate::features::code_digest());
            assert_eq!(origin.source_digest, crate::features::source_digest(&bars));
            assert_eq!(origin.source_through, through, "{feature}");
            assert_eq!(origin.decision_at, through, "{feature}");
            assert!(origin.audited_rows > 0, "{feature} was not audited");
        }
        assert!(card.lineage_findings().is_empty());

        // Strip the lineage and the desk refuses to promote the candidate.
        let mut stripped = desk
            .registry()
            .get(&reference)
            .cloned()
            .ok_or_else(|| Error::not_found("the card"))?;
        stripped.feature_lineage.clear();
        desk.registry_mut().register(stripped)?;
        let outcome = desk
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        let PromotionOutcome::NotPromoted { reason, .. } = outcome else {
            return Err(Error::invalid(
                "a card with no feature lineage was promoted".to_string(),
            ));
        };
        assert!(
            reason.contains("records no lineage for return_1"),
            "{reason}"
        );
        Ok(())
    }

    /// R12-EXPAND-6076. A desk that requires provenance does not promote a
    /// card fitted with none, and promotes the same fit once the campaign and
    /// build are noted.
    ///
    /// Mutation: delete the `provenance_gap` refusal in `promote_candidate` —
    /// the unattributed fit is promoted and the `NotPromoted` match fails.
    #[test]
    fn a_desk_requiring_provenance_refuses_a_fit_with_no_campaign_or_code_version() -> Result<()> {
        let bars = super::tests_support::learnable(400);
        let mut platform = serving_platform()?;

        let mut bare = learning_desk().requiring_provenance();
        bare.maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round"))?;
        let outcome = bare
            .promote_candidate(&mut platform, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        let PromotionOutcome::NotPromoted { reason, .. } = outcome else {
            return Err(Error::invalid(
                "an unattributed fit was promoted".to_string(),
            ));
        };
        assert!(
            reason.contains("neither a research campaign nor a code version"),
            "{reason}"
        );

        let mut noted = learning_desk().requiring_provenance();
        noted.note_provenance("CMP-1", "qip-kernel 0.1.0 (test)");
        let reference = noted
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        let card = noted
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(card.campaign_id.as_deref(), Some("CMP-1"));
        assert_eq!(
            card.code_version.as_deref(),
            Some("qip-kernel 0.1.0 (test)")
        );
        let mut serving = serving_platform()?;
        let outcome = through_shadow(&mut noted, &mut serving, &bars, 1, at())?
            .ok_or_else(|| Error::not_found("a candidate"))?;
        assert!(
            matches!(outcome, PromotionOutcome::Promoted { .. }),
            "the attributed fit was not promoted: {}",
            outcome.describe()
        );
        Ok(())
    }

    /// R12-MODEL-4006. The card a round registers records a conformal
    /// prediction interval calibrated on the holdout tail: the miscoverage,
    /// a positive finite half-width, and the number of rows behind it.
    ///
    /// Mutation: delete the `ConformalInterval::calibrate` block after the
    /// registration — the card records no half-width and the first assertion
    /// fails.
    #[test]
    fn a_registered_card_records_a_calibrated_prediction_interval() -> Result<()> {
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(400);
        let reference = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;
        let half_width: f64 = card
            .parameters
            .get("conformal_half_width")
            .ok_or_else(|| Error::not_found("a conformal half-width on the card"))?
            .parse()
            .map_err(|_| Error::invalid("the half-width is not a number".to_string()))?;
        assert!(half_width.is_finite() && half_width > 0.0, "{half_width}");
        assert_eq!(
            card.parameters.get("conformal_alpha").map(String::as_str),
            Some("0.1")
        );
        let rows: usize = card
            .parameters
            .get("conformal_calibration_rows")
            .and_then(|rows| rows.parse().ok())
            .ok_or_else(|| Error::not_found("a calibration row count"))?;
        assert!(
            rows >= 9,
            "a 90% interval needs at least nine rows, got {rows}"
        );
        assert!(
            card.limitations
                .iter()
                .all(|l| !l.contains("prediction interval"))
        );
        Ok(())
    }

    #[test]
    fn a_disabled_desk_never_learns() {
        // `every_cycles = 0` is a deployment saying it does not want this loop,
        // and it must be distinguishable from a loop that ran and found
        // nothing.
        let desk = LearningDesk::new(
            LearningConfig {
                every_cycles: 0,
                ..LearningConfig::default()
            },
            7,
        );
        assert!(!desk.enabled());
        assert_eq!(desk.tracked(), 0);
        assert_eq!(desk.stats().rounds, 0);
    }

    /// A second regime key, for the property that a precedent earned in one
    /// regime decides nothing in another.
    const OTHER_REGIME: &str = "quiet/calm";

    #[test]
    fn a_round_fits_the_baseline_and_the_challenger_and_scores_each_class_in_the_regime()
    -> Result<()> {
        // §5.4's meta-learning domain — "which model class works in which
        // regime" — had one class to choose from, so the board it needed
        // could never hold a comparison. A round now fits both and tells the
        // board about both, under the regime the platform classified.
        let mut desk = learning_desk();
        // The premise: nothing has been scored before the round.
        assert!(desk.class_board().is_empty());

        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice on a round that registered"))?;

        let baseline = desk
            .class_board()
            .score(BASELINE_CLASS.as_str(), REGIME)
            .ok_or_else(|| Error::not_found("the baseline's score in the regime"))?;
        let challenger = desk
            .class_board()
            .score(CHALLENGER_CLASS.as_str(), REGIME)
            .ok_or_else(|| Error::not_found("the challenger's score in the regime"))?;
        assert_eq!(baseline.observations(), 1);
        assert_eq!(challenger.observations(), 1);
        assert_eq!(
            desk.class_board()
                .score(BASELINE_CLASS.as_str(), OTHER_REGIME),
            None,
            "a round in one regime scored a class in another"
        );
        // What the board was told is what the choice reports, and the
        // challenger was actually fitted rather than refused.
        assert!(
            choice.challenger_skilled.is_some(),
            "the challenger was not fitted on a learnable series"
        );
        let told = if choice.baseline_skilled { 1.0 } else { 0.0 };
        assert!(
            (baseline.observed() - told).abs() < 1e-12,
            "the board was told {} and the choice reports {told}",
            baseline.observed()
        );
        // With no precedent the readable class is registered.
        assert_eq!(choice.registered, BASELINE_CLASS.as_str());
        assert_eq!(choice.reason, ClassReason::NoEstablishedPrecedent);
        assert_eq!(choice.regime, REGIME);
        assert!(
            round.describe().contains("no established precedent"),
            "the round line does not say why the class was chosen: {}",
            round.describe()
        );
        Ok(())
    }

    #[test]
    fn a_challenger_ahead_in_one_regime_and_behind_in_another_is_reported_split_on_the_round_line()
    -> Result<()> {
        let mut desk = learning_desk();
        for _ in 0..60 {
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, false);
            desk.observe_class(&CHALLENGER_CLASS, OTHER_REGIME, false);
            desk.observe_class(&BASELINE_CLASS, OTHER_REGIME, true);
        }
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice"))?;
        // Premise: both regimes carry a scorecard for each class.
        for regime in [REGIME, OTHER_REGIME] {
            for class in [BASELINE_CLASS, CHALLENGER_CLASS] {
                assert!(desk.class_board().score(class.as_str(), regime).is_some());
            }
        }
        assert!(
            choice.standing.starts_with("split; "),
            "{}",
            choice.standing
        );
        assert!(
            choice.standing.contains(&format!("{REGIME}: challenger"))
                && choice
                    .standing
                    .contains(&format!("{OTHER_REGIME}: challenger")),
            "{}",
            choice.standing
        );
        assert!(round.describe().contains("standing by regime: split; "));
        Ok(())
    }

    /// R12-MODEL-4006. The ensemble's members and shares are the regime's.
    /// Where the board holds an established record for both classes the round
    /// registers a blend whose shares follow each class's score *in that
    /// regime*, with a conformal interval calibrated on the blend's own
    /// holdout errors; a switch to a regime where the standings are reversed
    /// reverses the shares; and a switch to a regime the board has never
    /// seen selects the baseline alone and registers no ensemble.
    ///
    /// The failure this prevents: one blend carried across regimes. A share
    /// earned where stumps kept clearing the bar says nothing about a regime
    /// where they never have, and an interval for that blend would be a
    /// calibrated statement about the wrong function.
    ///
    /// Mutation: have `select_members` return both classes at weight one
    /// whatever the board says — the shares assertion fails in the first
    /// regime (0.5 against 0.5). Mutation: read the board under a fixed
    /// regime key instead of the round's — the reversed-regime assertion
    /// fails. Mutation: delete `self.registry.register(card)?` in
    /// `register_ensemble` — the card is not found.
    #[test]
    fn a_regime_switch_changes_which_classes_the_ensemble_blends_and_at_what_share() -> Result<()> {
        const REVERSED: &str = "trend/turbulent";
        let mut desk = learning_desk();
        for round in 0..60 {
            // In REGIME the challenger always cleared the bar and the
            // baseline half the time; in REVERSED the other way round.
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, round % 2 == 0);
            desk.observe_class(&BASELINE_CLASS, REVERSED, true);
            desk.observe_class(&CHALLENGER_CLASS, REVERSED, round % 2 == 0);
        }
        // Premise: the third regime is one the board has never scored.
        assert_eq!(
            desk.class_board()
                .score(BASELINE_CLASS.as_str(), OTHER_REGIME),
            None
        );
        let bars = super::tests_support::learnable(400);
        let both = vec![BASELINE_CLASS.as_str(), CHALLENGER_CLASS.as_str()];
        let shares = |desk: &LearningDesk, reference: &str| -> Result<(f64, f64)> {
            let card = desk
                .registry()
                .get(reference)
                .ok_or_else(|| Error::not_found("the ensemble's card"))?;
            let share_of = |class: &ModelFamily| -> Result<f64> {
                let prefix = format!("ensemble_share:bar-{}-", class.as_str());
                card.parameters
                    .iter()
                    .find(|(key, _)| key.starts_with(&prefix))
                    .and_then(|(_, value)| value.parse().ok())
                    .ok_or_else(|| Error::not_found("a member's share on the card"))
            };
            Ok((share_of(&BASELINE_CLASS)?, share_of(&CHALLENGER_CLASS)?))
        };

        // The first regime: both classes blend, the challenger the larger.
        let first = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .and_then(|round| round.class_choice)
            .ok_or_else(|| Error::not_found("a class choice"))?
            .ensemble;
        assert_eq!(first.members, both);
        let reference = first
            .registered
            .ok_or_else(|| Error::not_found("a registered ensemble"))?;
        let (baseline_share, challenger_share) = shares(&desk, &reference)?;
        assert!((baseline_share + challenger_share - 1.0).abs() < 1e-9);
        assert!(
            challenger_share > baseline_share && baseline_share > 0.0,
            "in {REGIME} the challenger's record is the stronger: {baseline_share} against \
             {challenger_share}"
        );
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the ensemble's card"))?;
        assert_eq!(card.stage, ModelStage::Development);
        assert_eq!(
            card.parameters.get("ensemble_regime").map(String::as_str),
            Some(REGIME)
        );
        assert!(card.validated_regimes.contains(REGIME));
        let half_width: f64 = card
            .parameters
            .get("conformal_half_width")
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| Error::not_found("the blend's conformal half-width"))?;
        assert!(half_width.is_finite() && half_width > 0.0, "{half_width}");
        assert_eq!(
            card.parameters.get("conformal_alpha").map(String::as_str),
            Some("0.1")
        );
        assert_eq!(card.evaluations.len(), 1, "the blend's own evaluation");

        // The switch to the reversed regime reverses the shares.
        let second = desk
            .maybe_learn(&subject(), &bars, REVERSED, 2, at())?
            .and_then(|round| round.class_choice)
            .ok_or_else(|| Error::not_found("a class choice"))?
            .ensemble;
        assert_eq!(second.members, both);
        let reversed = second
            .registered
            .ok_or_else(|| Error::not_found("a registered ensemble"))?;
        assert_ne!(reversed, reference, "each round's blend is its own version");
        let (baseline_share, challenger_share) = shares(&desk, &reversed)?;
        assert!(
            baseline_share > challenger_share && challenger_share > 0.0,
            "in {REVERSED} the baseline's record is the stronger: {baseline_share} against \
             {challenger_share}"
        );

        // The switch to an unseen regime selects the baseline alone.
        let cards_before = desk.registry().len();
        let third = desk
            .maybe_learn(&subject(), &bars, OTHER_REGIME, 3, at())?
            .and_then(|round| round.class_choice)
            .ok_or_else(|| Error::not_found("a class choice"))?
            .ensemble;
        assert_eq!(third.members, vec![BASELINE_CLASS.as_str()]);
        assert_eq!(third.registered, None);
        assert!(
            third
                .unregistered
                .as_deref()
                .is_some_and(|reason| reason.contains(OTHER_REGIME)),
            "{:?}",
            third.unregistered
        );
        assert!(
            desk.registry()
                .iter()
                .all(|card| !card.name.starts_with("bar-ensemble-")
                    || !card.validated_regimes.contains(OTHER_REGIME)),
            "an ensemble was registered in a regime that selects one class"
        );
        assert!(
            desk.registry().len() > cards_before,
            "premise: the round still registered"
        );
        Ok(())
    }

    #[test]
    fn a_round_that_registers_the_challenger_still_leaves_a_calibrated_baseline_on_record()
    -> Result<()> {
        let mut desk = learning_desk();
        for _ in 0..60 {
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, false);
        }
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        // Premise: the challenger is the class this round registered, so the
        // baseline's card cannot be the registered one by accident.
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice"))?;
        assert_eq!(choice.registered, CHALLENGER_CLASS.as_str());

        let baseline_name = format!("bar-{}-{}", BASELINE_CLASS.as_str(), subject().as_str());
        let baseline = desk
            .registry()
            .get(&format!("{baseline_name}@0.1.0"))
            .ok_or_else(|| Error::not_found("the baseline's card"))?;
        let scale: f64 = baseline
            .parameters
            .get("calibration_scale")
            .ok_or_else(|| Error::not_found("a recorded calibration scale"))?
            .parse()
            .map_err(|_| Error::invalid("the recorded scale is not a number"))?;
        let offset: f64 = baseline
            .parameters
            .get("calibration_offset")
            .ok_or_else(|| Error::not_found("a recorded calibration offset"))?
            .parse()
            .map_err(|_| Error::invalid("the recorded offset is not a number"))?;
        assert!(
            (scale - 1.0).abs() > f64::EPSILON || offset.abs() > f64::EPSILON,
            "the baseline's calibration is the identity every fit starts with"
        );
        Ok(())
    }

    #[test]
    fn an_established_precedent_for_the_challenger_registers_it_in_that_regime_and_nowhere_else()
    -> Result<()> {
        // The control this board exists to drive: the class that is
        // registered and distilled. Without this, the board would be a
        // record nothing reads — the `MaxExpectedShortfall` shape.
        let mut desk = learning_desk();
        for _ in 0..60 {
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, false);
        }
        // The premise: the precedent is established by the board's own band
        // and prefers the challenger, in this regime only.
        let precedent = desk
            .class_board()
            .score(CHALLENGER_CLASS.as_str(), REGIME)
            .ok_or_else(|| Error::not_found("the seeded precedent"))?;
        assert!(
            precedent.is_confident(),
            "sixty observations are not established"
        );
        assert_eq!(
            desk.class_board()
                .score(CHALLENGER_CLASS.as_str(), OTHER_REGIME),
            None
        );

        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice on a round that registered"))?;
        assert_eq!(choice.reason, ClassReason::PrecedentPrefersChallenger);
        assert_eq!(choice.registered, CHALLENGER_CLASS.as_str());
        // The card in the registry is the challenger's, not a relabelled
        // baseline: the class is in the name the card was registered under,
        // because nothing else on a card records it.
        let reference = &round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference;
        let card = desk
            .registry()
            .get(reference)
            .ok_or_else(|| Error::not_found("the registered card"))?;
        assert_eq!(
            card.name,
            format!("bar-{}-{}", CHALLENGER_CLASS.as_str(), subject().as_str())
        );

        // The same desk, a regime with no precedent: the baseline again.
        let round = desk
            .maybe_learn(&subject(), &bars, OTHER_REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("a second round"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice on the second round"))?;
        assert_eq!(choice.reason, ClassReason::NoEstablishedPrecedent);
        assert_eq!(choice.registered, BASELINE_CLASS.as_str());
        Ok(())
    }

    #[test]
    fn an_established_precedent_that_does_not_beat_the_baseline_keeps_the_baseline() -> Result<()> {
        // A tie is not a preference. The readable class is registered unless
        // the other one has actually done better in this regime; a board
        // that flipped on equal evidence would be choosing on noise.
        let mut desk = learning_desk();
        for _ in 0..60 {
            desk.observe_class(&CHALLENGER_CLASS, REGIME, true);
            desk.observe_class(&BASELINE_CLASS, REGIME, true);
        }
        let challenger = desk
            .class_board()
            .score(CHALLENGER_CLASS.as_str(), REGIME)
            .ok_or_else(|| Error::not_found("the seeded challenger precedent"))?;
        let baseline = desk
            .class_board()
            .score(BASELINE_CLASS.as_str(), REGIME)
            .ok_or_else(|| Error::not_found("the seeded baseline precedent"))?;
        // The premise: established, and equal.
        assert!(challenger.is_confident());
        assert!((challenger.score() - baseline.score()).abs() < 1e-12);

        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        let choice = round
            .class_choice
            .as_ref()
            .ok_or_else(|| Error::not_found("a class choice on a round that registered"))?;
        assert_eq!(choice.reason, ClassReason::PrecedentBelowBaseline);
        assert_eq!(choice.registered, BASELINE_CLASS.as_str());
        Ok(())
    }

    #[test]
    fn a_round_with_no_regime_key_is_refused_rather_than_scored_under_one_context() {
        // An empty key would fold every regime into one cell and the board
        // would learn which class works in no regime at all.
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(400);
        let refused = desk.learn_window(&subject(), &bars, "  ", at());
        assert!(refused.is_err(), "an empty regime key was accepted");
        assert!(
            desk.class_board().is_empty(),
            "a refused round still scored"
        );
    }

    #[test]
    fn a_round_that_registers_a_teacher_also_carries_a_student_distilled_on_its_holdout_tail()
    -> Result<()> {
        // `qip_training::distill::distil` was fully implemented, tested in
        // its own crate, and reachable from no running process: nothing ever
        // turned a registered teacher into the `DistilledModel` the
        // execution path is allowed to run. This proves the wiring reaches
        // it, and that the probe set it is scored on is genuinely the same
        // holdout tail the teacher's own diagnostics were scored against
        // rather than a second, disconnected split.
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;

        let registration = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration to distil from"))?;

        // The premise: a teacher was actually registered this round, so a
        // `None` distillation below would mean nothing was attempted rather
        // than something failed.
        assert!(
            !registration.reference.is_empty(),
            "the registration carries no reference to distil against"
        );

        let distillation = round.distillation.as_ref().ok_or_else(|| {
            Error::not_found(format!(
                "a distillation; refused because: {:?}",
                round.distillation_refusal
            ))
        })?;
        assert!(
            round.distillation_refusal.is_none(),
            "a distillation is present and a refusal reason is too -- at most one of the two \
             should ever be set"
        );
        assert_eq!(
            distillation.teacher_reference(),
            registration.reference,
            "the student was distilled from a teacher other than the one this round registered"
        );
        assert_eq!(
            distillation.form(),
            StudentForm::Linear { ridge: 1e-3 },
            "the student's form does not match what the desk asked to distil"
        );

        // The probe set actually used must be the same size as the holdout
        // tail `TrainingDataset::split_at_fraction` would carve from this
        // subject's dataset with the desk's configured fraction -- not the
        // full dataset, and not the fit set.
        let rows = bars.len() - LOOKBACK - 1;
        let expected_holdout =
            ((rows as f64) * LearningConfig::default().holdout_fraction).round() as usize;
        let expected_holdout = expected_holdout.clamp(1, rows - 1);
        assert_eq!(
            distillation.fidelity().probe_samples,
            expected_holdout,
            "the student was probed on {} row(s), not the {} the fit's own holdout tail holds",
            distillation.fidelity().probe_samples,
            expected_holdout
        );
        Ok(())
    }

    #[test]
    fn a_holdout_tail_too_small_to_fit_a_student_reports_why_rather_than_a_silent_none()
    -> Result<()> {
        // `distillation: None` alone cannot distinguish "no teacher this
        // round" from "distillation was attempted and refused". Forcing a
        // holdout so small the linear student cannot be determined proves
        // the refusal reason reaches the round rather than being swallowed.
        let mut desk = LearningDesk::new(
            LearningConfig {
                every_cycles: 1,
                minimum_bars: 64,
                // Five percent of ~53 fitted rows rounds to a probe of a
                // handful of observations -- fewer than the five features
                // plus an intercept a linear student needs to be determined,
                // while the teacher's own diagnostics (which impose no
                // minimum) still fit without complaint.
                holdout_fraction: 0.05,
                ..LearningConfig::default()
            },
            7,
        );
        let bars = super::tests_support::learnable(64);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;

        // The premise: a teacher was still registered this round, so the
        // refusal below is about the student and not about the fit never
        // having happened at all.
        assert!(
            round.registration.is_some(),
            "the fixture must still produce a teacher for this to test the distillation path \
             and not just an unfit round"
        );

        assert!(
            round.distillation.is_none(),
            "a student was distilled from a probe set too small to determine its coefficients"
        );
        let reason = round.distillation_refusal.ok_or_else(|| {
            Error::not_found(
                "a reason distillation produced nothing, distinguishing a refusal from a round \
                 that never attempted one",
            )
        })?;
        assert!(
            reason.contains("coefficient"),
            "the refusal reason does not name why the fit could not be determined: {reason}"
        );
        Ok(())
    }

    #[test]
    fn a_drifted_feature_degrades_only_the_models_fitted_on_the_instrument_it_drifted_on()
    -> Result<()> {
        // The feature-level join, which is the second of the two routes a
        // drift score can reach a card by and the one a per-model reference
        // cannot fix. `return_1` moving on one instrument says nothing about
        // `return_1` on another, so joining this round's drifted feature set
        // onto every card in the registry marks models degraded on evidence
        // from a series they have never seen -- and `decision_eligibility`
        // refuses on the score that join writes.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        let first = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration on the first subject"))?
            .reference;
        let second = desk
            .maybe_learn(&other_subject(), &calm, REGIME, 2, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration on the second subject"))?
            .reference;

        // The premise, in three parts: two distinct cards are standing, they
        // are attributed to different instruments, and they read the same
        // features -- so the join below has something to reach them both by
        // and nothing but the subject can tell them apart.
        assert_ne!(
            first, second,
            "both rounds registered the same card, so there is only one model here"
        );
        assert_eq!(
            desk.registry().get(&first).and_then(card_subject),
            Some(subject().as_str())
        );
        assert_eq!(
            desk.registry().get(&second).and_then(card_subject),
            Some(other_subject().as_str())
        );
        assert_eq!(
            desk.registry()
                .get(&first)
                .map(|card| card.features.clone()),
            desk.registry()
                .get(&second)
                .map(|card| card.features.clone()),
            "the two cards read different features, so the join could separate them without \
             ever consulting the instrument"
        );

        // The second instrument, and only the second, changes regime.
        let shocked = super::tests_support::shocked(400);
        let round = desk
            .maybe_learn(&other_subject(), &shocked, REGIME, 3, at())?
            .ok_or_else(|| Error::not_found("a round on the second subject"))?;

        // The premise for the exclusion: the join did fire, on the card fitted
        // where the features actually moved.
        assert!(
            round.degraded.contains_key(&second),
            "the join degraded nothing on the instrument that moved, so the exclusion below \
             proves nothing; degraded is {:?}",
            round.degraded.keys().collect::<Vec<_>>()
        );
        assert!(
            !round.degraded.contains_key(&first),
            "a model fitted on {} was degraded by features that drifted on {}",
            subject().as_str(),
            other_subject().as_str()
        );
        assert_eq!(
            desk.registry().get(&first).map(|card| card.drift_score),
            Some(0.0),
            "the join wrote a drift score onto a card fitted on an instrument this round \
             never looked at"
        );
        Ok(())
    }

    #[test]
    fn a_card_naming_no_instrument_is_reported_unmeasurable_rather_than_measured_against_a_guess()
    -> Result<()> {
        // The other half of the subject fix, and the half that could have
        // become a silent gap. A card the desk cannot attribute to an
        // instrument is measured by neither route, so its drift score stays
        // the zero nobody wrote and `decision_eligibility` reads it as
        // undrifted forever. That is the `MaxExpectedShortfall` shape, so the
        // desk names the card on the round rather than letting it disappear.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        desk.maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the first round"))?;

        // Same features, same everything -- except it says nothing about what
        // it was fitted on.
        let orphan = qip_ai::registry::ModelCard::new(
            qip_core::ids::ModelId::from_string("MDL0000000000000000000CCC"),
            "orphan",
            "1.0.0",
            "another-desk",
            at(),
        )
        .with_features(FEATURES.iter().map(|f| (*f).to_string()).collect());
        let orphan_reference = orphan.reference();
        desk.registry_mut().register(orphan)?;

        // The premise: the card really does name no instrument, and really is
        // in the registry the round walks.
        assert_eq!(
            desk.registry()
                .get(&orphan_reference)
                .and_then(card_subject),
            None,
            "the fixture card names an instrument, so it is not the case under test"
        );
        assert_eq!(
            desk.registry().len(),
            2,
            "the registry holds {} card(s); the orphan is not in the set the round walks",
            desk.registry().len()
        );

        let shocked = super::tests_support::shocked(400);
        let round = desk
            .maybe_learn(&subject(), &shocked, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("the second round"))?;

        // Premise for the absence: the round's drift pass did fire, on the
        // card it could attribute.
        assert!(
            !round.degraded.is_empty(),
            "no model was degraded at all, so the orphan's absence proves nothing"
        );
        assert!(
            !round.degraded.contains_key(&orphan_reference),
            "a card naming no instrument was degraded by this instrument's drifted features"
        );
        assert_eq!(
            desk.registry()
                .get(&orphan_reference)
                .map(|card| card.drift_score),
            Some(0.0),
            "an unattributable card was given a drift score anyway"
        );
        assert!(
            round.unattributed.contains(&orphan_reference),
            "the round measured nothing for {orphan_reference} and said nothing about it \
             either; the round names {:?}",
            round.unattributed
        );
        assert!(
            round
                .describe()
                .contains("measurable against no instrument"),
            "the round's own line hides the unmeasurable card: {}",
            round.describe()
        );
        Ok(())
    }

    #[test]
    fn a_model_is_never_measured_for_drift_against_bars_of_a_subject_it_was_not_fitted_on()
    -> Result<()> {
        // The deep brain rotates subjects: `EvolutionEngine::maybe_learn`
        // picks whichever subject currently carries the greatest notional
        // depth, and re-takes that choice every round. This desk held one
        // reference sample per model and compared every one of them against
        // whatever window the round brought, so a model fitted on one
        // instrument was scored for drift against another instrument's bars.
        // `ModelCard::decision_eligibility` refuses on that score, so a model
        // could be ruled out of decisions by a number that was about a
        // different instrument entirely -- which is worse than no number,
        // because it reads as a measurement.
        let mut desk = learning_desk();
        let calm = super::tests_support::learnable(400);
        let reference = desk
            .maybe_learn(&subject(), &calm, REGIME, 1, at())?
            .and_then(|round| round.registration)
            .ok_or_else(|| Error::not_found("a registration on the first subject"))?
            .reference;

        // The premise, in two parts: the model is standing and the desk holds
        // its sample, and its drift score is the zero nobody wrote.
        assert_eq!(
            desk.tracked(),
            1,
            "the desk kept no fitted sample, so nothing below could be measured either way"
        );
        assert_eq!(
            desk.registry().get(&reference).map(|card| card.drift_score),
            Some(0.0),
            "the card began with a drift score somebody had already written"
        );

        // A different instrument, in a regime the first one never visited.
        let shocked = super::tests_support::shocked(400);
        let second = desk
            .maybe_learn(&other_subject(), &shocked, REGIME, 2, at())?
            .ok_or_else(|| Error::not_found("a round on the second subject"))?;

        // The premise that makes the absence below mean something: the round
        // really ran its drift pass and really fitted, so a missing
        // observation is a refusal to measure rather than a round that did
        // nothing at all.
        assert!(
            second.registration.is_some(),
            "the second round fitted nothing: {:?}",
            second.ineligible
        );
        assert!(
            !second
                .drift
                .iter()
                .any(|observation| { observation.reference == reference }),
            "a model fitted on {} was scored for drift against {}'s bars: {:?}",
            subject().as_str(),
            other_subject().as_str(),
            second
                .drift
                .iter()
                .map(|observation| (
                    observation.reference.clone(),
                    observation.population_stability_index
                ))
                .collect::<Vec<_>>()
        );
        assert!(
            !second.degraded.contains_key(&reference),
            "the feature-level join degraded a model using another instrument's drifted \
             features: {:?}",
            second.degraded.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            desk.registry().get(&reference).map(|card| card.drift_score),
            Some(0.0),
            "the card's drift score moved on a round that never saw its instrument"
        );

        // The complement, without which the assertions above would also pass
        // if drift measurement had simply been switched off: the same shock
        // on the model's *own* subject is measured, and past its threshold.
        let third = desk
            .maybe_learn(&subject(), &shocked, REGIME, 3, at())?
            .ok_or_else(|| Error::not_found("a round back on the first subject"))?;
        let observation = third
            .drift
            .iter()
            .find(|observation| observation.reference == reference)
            .ok_or_else(|| {
                Error::not_found("drift measured against the model's own subject's bars")
            })?;
        assert!(
            observation.above_threshold,
            "a regime change on the model's own instrument produced a stability index of \
             {:.3}, which did not pass its threshold",
            observation.population_stability_index
        );
        // And the stream-level reference is per subject too. Round two shocked
        // a different instrument; had that replaced this one's reference
        // distribution -- as a single global reference did -- the third round
        // would compare shocked bars against shocked estimators and the
        // feature-level join would find nothing to degrade.
        assert!(
            third.degraded.contains_key(&reference),
            "the round on the model's own instrument degraded nothing: a round on another \
             instrument moved this one's stream reference; degraded is {:?}",
            third.degraded.keys().collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn a_registered_model_names_the_source_window_and_the_code_its_features_came_from() -> Result<()>
    {
        let mut desk = learning_desk();
        let bars = super::tests_support::learnable(300);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("a round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        let card = desk
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the card"))?;

        // The code digest is the SHA-256 of the feature source as it is on
        // disk, not a label.
        let on_disk = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/src/features.rs"))
            .map_err(|error| Error::invalid(error.to_string()))?;
        assert_eq!(
            card.parameters.get("feature_code_digest"),
            Some(&qip_core::hash::sha256_hex(&on_disk))
        );
        // The source digest resolves to the window the fit was given...
        let source = card
            .parameters
            .get("feature_source_digest")
            .ok_or_else(|| Error::not_found("a source digest"))?;
        assert_eq!(source, &crate::features::source_digest(&bars));
        // ...and a window with one bar changed is a different source.
        let mut edited = bars.clone();
        edited[100].close += qip_core::Decimal::ONE;
        assert_ne!(source, &crate::features::source_digest(&edited));
        assert!(card.parameters.contains_key("feature_computed_at"));

        // Recomputing the features from the recorded lineage reproduces what
        // the fit stored, bit for bit.
        let stored = &desk
            .reference
            .get(&reference)
            .ok_or_else(|| Error::not_found("the stored sample"))?
            .columns;
        let recomputed = feature_columns(&bars);
        assert!(!stored.is_empty(), "premise: the fit stored columns");
        for (name, column) in stored {
            let again = recomputed
                .get(name)
                .ok_or_else(|| Error::not_found("a recomputed column"))?;
            assert_eq!(
                column.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                again.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "{name} does not reproduce from its lineage"
            );
        }
        Ok(())
    }

    #[test]
    fn features_recomputed_as_of_each_decision_instant_match_what_the_fit_stored() -> Result<()> {
        // Generated series of several lengths and both shapes: the stored
        // value of every sampled row is what the bars up to its decision
        // instant give, bit for bit.
        for count in [70, 130, 400] {
            for bars in [
                super::tests_support::learnable(count),
                super::tests_support::unlearnable(count),
            ] {
                let columns = feature_columns(&bars);
                let audited = audit_features_as_of(&bars, &columns)?;
                // Premise: the audit examined rows, so a pass is not an empty one.
                assert!(audited >= 2, "{count} bars audited {audited} row(s)");
            }
        }
        assert!(audit_features_as_of(&[], &BTreeMap::new()).is_err());
        Ok(())
    }

    #[test]
    fn a_feature_that_carries_the_next_bars_return_is_refused_as_look_ahead() -> Result<()> {
        let bars = super::tests_support::learnable(200);
        let mut columns = feature_columns(&bars);
        // Premise: the undoctored columns pass, so the refusal is the doctoring.
        audit_features_as_of(&bars, &columns)?;
        // `return_1` replaced by the return the row's own target spans: the
        // future, labelled as the present.
        columns.insert("return_1".to_string(), next_bar_returns(&bars));
        let refused = audit_features_as_of(&bars, &columns).unwrap_err();
        assert!(
            refused.message().contains("return_1") && refused.message().contains("look-ahead"),
            "{refused}"
        );
        Ok(())
    }

    #[test]
    fn a_feature_row_never_reads_the_bar_its_target_spans() {
        // Point-in-time. Row `i` is computed from bars up to `LOOKBACK + i`,
        // and its target is the return from that bar to the next -- so the
        // label always sits on the far side of everything used to predict it.
        // A dataset without this property produces a backtest nobody should
        // trust and there is no way to recover it afterwards.
        let bars = super::tests_support::rising(40);
        let columns = feature_columns(&bars);
        let targets = next_bar_returns(&bars);
        // The premise: rows were produced at all.
        let returns = columns.get("return_1").expect("the return column exists");
        assert!(!returns.is_empty(), "no feature row was produced");
        assert_eq!(
            returns.len(),
            targets.len(),
            "the feature rows and targets describe different numbers of instants"
        );

        // Row 0 reads bars[LOOKBACK] and its target spans LOOKBACK -> +1.
        let expected = ratio(
            bars[LOOKBACK].close.to_f64(),
            bars[LOOKBACK - 1].close.to_f64(),
        );
        assert!(
            (returns[0] - expected).abs() < 1e-12,
            "the first row's return is not the one ending at its own bar"
        );
        let target = ratio(
            bars[LOOKBACK + 1].close.to_f64(),
            bars[LOOKBACK].close.to_f64(),
        );
        assert!(
            (targets[0] - target).abs() < 1e-12,
            "the first target is not the return into the next bar"
        );
    }

    #[test]
    fn a_learning_round_fits_through_the_research_queue_on_spot_at_standard_priority() -> Result<()>
    {
        // The failure this guards (R12-FINOPS-10139): the desk called the
        // trainer directly, so the queue quota the provider port enforces
        // bounded no fit any running process made, and no fit stated the
        // capacity it may be placed on.
        let mut desk = learning_desk();
        assert!(desk.training_jobs().is_empty(), "premise: no round has run");
        let bars = super::tests_support::learnable(400);
        let round = desk
            .maybe_learn(&subject(), &bars, REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the round"))?;
        assert!(round.registration.is_some(), "premise: the round fitted");

        let jobs = desk.training_jobs();
        assert_eq!(
            jobs.len(),
            2,
            "the baseline and the challenger are each a job"
        );
        let families: Vec<&str> = jobs.iter().map(|job| job.spec.family.as_str()).collect();
        assert_eq!(
            families,
            vec![BASELINE_CLASS.as_str(), CHALLENGER_CLASS.as_str()]
        );
        for job in jobs {
            assert_eq!(job.spec.scheduling.queue, "central-research");
            assert_eq!(job.spec.scheduling.capacity, Capacity::Spot);
            assert_eq!(job.spec.scheduling.priority, JobPriority::Standard);
            assert_eq!(job.state, qip_training::job::JobState::Succeeded);
            assert_eq!(job.provider, "local-trainer");
        }
        Ok(())
    }

    #[test]
    fn the_research_queue_refuses_a_second_unfinished_fit_and_admits_one_once_the_first_ends()
    -> Result<()> {
        // The bound a round runs under: one fit at a time, and a second
        // refused before it runs rather than charged as unbudgeted compute.
        assert_eq!(RESEARCH_QUEUE_CONCURRENCY, 1);
        let rows: Vec<Vec<f64>> = (0..40).map(|i| vec![f64::from(i)]).collect();
        let targets: Vec<f64> = (0..40).map(|i| f64::from(i) * 0.5).collect();
        let times: Vec<Timestamp> = (0..40)
            .map(|i| at().saturating_add(qip_core::Duration::from_mins(i)))
            .collect();
        let data = TrainingDataset::new("queue", vec!["x".to_string()], rows, targets, times)?;
        let spec = |version: &str| {
            TrainingSpec::new(
                "bar-q",
                version,
                "central-research",
                "queue",
                BASELINE_CLASS,
            )
            .with_scheduling(research_scheduling())
        };
        let mut provider = research_training_provider(3);
        let first = provider.submit(spec("0.1.0"), &data, at())?;
        let Err(error) = provider.submit(spec("0.2.0"), &data, at()) else {
            panic!("a second unfinished fit in the research queue was admitted");
        };
        assert_eq!(error.code(), "denied");
        assert!(
            error.message().contains("against a quota of 1"),
            "refused for the wrong reason: {}",
            error.message()
        );
        provider.poll(&first.id, at())?;
        let finished = provider.poll(&first.id, at())?;
        assert!(finished.state.is_terminal(), "premise: the first fit ended");
        provider.submit(spec("0.2.0"), &data, at())?;
        Ok(())
    }

    #[test]
    fn a_critical_fit_on_the_research_placement_is_refused_before_it_runs() -> Result<()> {
        // Spot only where safe: a fit something live waits on is never put
        // on capacity that can be reclaimed mid-run.
        let rows: Vec<Vec<f64>> = (0..40).map(|i| vec![f64::from(i)]).collect();
        let targets: Vec<f64> = (0..40).map(|i| f64::from(i) * 0.5).collect();
        let times: Vec<Timestamp> = (0..40)
            .map(|i| at().saturating_add(qip_core::Duration::from_mins(i)))
            .collect();
        let data = TrainingDataset::new("queue", vec!["x".to_string()], rows, targets, times)?;
        let mut provider = research_training_provider(3);
        let standard = TrainingSpec::new(
            "bar-q",
            "0.1.0",
            "central-research",
            "queue",
            BASELINE_CLASS,
        )
        .with_scheduling(research_scheduling());
        // Premise: the same spec at standard priority is admitted.
        research_training_provider(4).submit(standard.clone(), &data, at())?;
        let critical = standard.with_scheduling(JobScheduling {
            priority: JobPriority::Critical,
            ..research_scheduling()
        });
        let Err(error) = provider.submit(critical, &data, at()) else {
            panic!("a critical fit was admitted onto Spot capacity");
        };
        assert!(error.message().contains("may not run on Spot capacity"));
        Ok(())
    }
}

#[cfg(test)]
mod tests_support {
    use qip_core::rng::{Rng, Xoshiro256};
    use qip_core::{Decimal, ObjectId, Timestamp};
    use qip_financial::quality::DataQuality;
    use qip_market::bar::{Bar, Interval};

    /// A series whose next return is genuinely predictable from its last.
    ///
    /// Returns follow `r(t+1) = 0.6 * r(t) + noise`, so a linear fit on
    /// `return_1` explains a real share of out-of-sample variance and the skill
    /// bar can be cleared honestly. A constant ramp cannot: its returns have no
    /// variance, so there is nothing for a holdout R-squared to be a share of,
    /// and a model that "passed" on it would have passed on nothing.
    pub(super) fn learnable(count: usize) -> Vec<Bar> {
        autoregressive(count, |_| 0.6)
    }

    /// [`learnable`] in three regimes: `r(t+1) = 0.6 * r(t) + noise` to bar
    /// 1000, `-0.6 * r(t) + noise` to bar 2700, and `0.9 * r(t) + noise`
    /// after. The shocks are the same draws, so the first 1000 bars are
    /// byte-identical to `learnable`'s.
    ///
    /// For a test whose premise is that a later fit displaces an earlier one.
    /// On the stationary series two fits are the same model to within
    /// sampling error, and under fresh-row shadow scoring (R12-EXPAND-6070)
    /// which of them wins a round is decided by the draw: the crash tests'
    /// "promotable after the restart" once lost by an rmse of 0.002230
    /// against 0.002220 on 150 rows, a coin flip reading as a recovery
    /// verdict. A fit that straddles a change is no better: it lost 0.003383
    /// to 0.003365. So each fit's window here lies wholly inside one regime
    /// (`through_shadow_on` takes the window's offset), and a model from the
    /// regime before is actively wrong on the rows after, not merely less
    /// precise: the sign of what it predicts is wrong. The regime borders
    /// leave each fit's three rounds (`SHADOW_STEP` bars each) inside its own
    /// regime: a 400-bar fit at offset 0 scores on bars 400 to 850, a
    /// 1200-bar fit at offset 1000 on bars 2200 to 2650.
    pub(super) fn learnable_regimes(count: usize) -> Vec<Bar> {
        autoregressive(count, |i| match i {
            0..1000 => 0.6,
            1000..2700 => -0.6,
            _ => 0.9,
        })
    }

    /// A series whose next return is a fixed 0.002 in the direction of the
    /// last one, plus the same uniform shocks `learnable` draws. The last
    /// return is densest at zero, so a tree fitted on it splits in the middle
    /// of its own data: the fixture for a one-dominant-split candidate
    /// (R12-MODEL-4021).
    pub(super) fn split_driven(count: usize) -> Vec<Bar> {
        let mut rng = Xoshiro256::seeded(0x1EA2);
        let mut bars = rising(count);
        let mut level = 100.0_f64;
        let mut previous = 0.0_f64;
        for bar in &mut bars {
            let shock = rng.uniform(-0.004, 0.004);
            let push = if previous > 0.0 {
                0.002
            } else if previous < 0.0 {
                -0.002
            } else {
                0.0
            };
            let ret = push + shock;
            previous = ret;
            level *= 1.0 + ret;
            bar.close = Decimal::from_f64(level).unwrap_or(Decimal::ONE);
            bar.open = Decimal::from_f64(level * (1.0 - ret / 2.0)).unwrap_or(Decimal::ONE);
            bar.high = Decimal::from_f64(level * 1.001).unwrap_or(Decimal::ONE);
            bar.low = Decimal::from_f64(level * 0.999).unwrap_or(Decimal::ONE);
            bar.volume =
                Decimal::from_f64(1_000.0 * (1.0 + rng.uniform(-0.2, 0.2))).unwrap_or(Decimal::ONE);
        }
        bars
    }

    /// `rising(count)` re-priced as an AR(1) return series with the given
    /// per-bar coefficient and a fixed seed, so every caller reads the same
    /// shocks in the same order.
    fn autoregressive(count: usize, coefficient: impl Fn(usize) -> f64) -> Vec<Bar> {
        let mut rng = Xoshiro256::seeded(0x1EA2);
        let mut bars = rising(count);
        let mut level = 100.0_f64;
        let mut previous = 0.0_f64;
        for (i, bar) in bars.iter_mut().enumerate() {
            let shock = rng.uniform(-0.004, 0.004);
            let ret = coefficient(i) * previous + shock;
            previous = ret;
            level *= 1.0 + ret;
            bar.close = Decimal::from_f64(level).unwrap_or(Decimal::ONE);
            bar.open = Decimal::from_f64(level * (1.0 - ret / 2.0)).unwrap_or(Decimal::ONE);
            bar.high = Decimal::from_f64(level * 1.001).unwrap_or(Decimal::ONE);
            bar.low = Decimal::from_f64(level * 0.999).unwrap_or(Decimal::ONE);
            // Stationary volume. `rising`'s `1000 + i` makes `volume_share` a
            // deterministic ratio that shrinks with the index, so any later
            // window of the same series read as drifted by construction, and
            // a shadow round (R12-EXPAND-6070), which is a later window by
            // definition, was refuted for a property of the fixture.
            bar.volume =
                Decimal::from_f64(1_000.0 * (1.0 + rng.uniform(-0.2, 0.2))).unwrap_or(Decimal::ONE);
        }
        bars
    }

    /// A series whose next return is independent of everything before it.
    ///
    /// The other half of the skill bar: a fit here has nothing to find, so its
    /// out-of-sample R-squared sits at or below zero and the verdict must say
    /// so. Written as fresh draws rather than a shuffle, because a shuffle of a
    /// predictable series preserves its marginal distribution and can leave
    /// enough structure to score above a low bar by luck.
    pub(super) fn unlearnable(count: usize) -> Vec<Bar> {
        unlearnable_inner(count)
    }

    /// [`learnable`] whose shocks are `scale` times larger from bar `from`
    /// on: the same predictable structure, with a noise level the rows
    /// before `from` never showed. For R12-MODEL-6074, an interval
    /// calibrated before `from` and measured after it.
    pub(super) fn heteroskedastic(count: usize, from: usize, scale: f64) -> Vec<Bar> {
        let mut rng = Xoshiro256::seeded(0x1EA2);
        let mut bars = rising(count);
        let mut level = 100.0_f64;
        let mut previous = 0.0_f64;
        for (i, bar) in bars.iter_mut().enumerate() {
            let draw = rng.uniform(-0.004, 0.004);
            let shock = if i >= from { draw * scale } else { draw };
            let ret = 0.6 * previous + shock;
            previous = ret;
            level *= 1.0 + ret;
            bar.close = Decimal::from_f64(level).unwrap_or(Decimal::ONE);
            bar.open = Decimal::from_f64(level * (1.0 - ret / 2.0)).unwrap_or(Decimal::ONE);
            bar.high = Decimal::from_f64(level * 1.001).unwrap_or(Decimal::ONE);
            bar.low = Decimal::from_f64(level * 0.999).unwrap_or(Decimal::ONE);
            bar.volume =
                Decimal::from_f64(1_000.0 * (1.0 + rng.uniform(-0.2, 0.2))).unwrap_or(Decimal::ONE);
        }
        bars
    }

    fn unlearnable_inner(count: usize) -> Vec<Bar> {
        let mut rng = Xoshiro256::seeded(0x0B5C_0DE5);
        let mut bars = rising(count);
        let mut level = 100.0_f64;
        for bar in bars.iter_mut() {
            let ret = rng.uniform(-0.01, 0.01);
            level *= 1.0 + ret;
            bar.close = Decimal::from_f64(level).unwrap_or(Decimal::ONE);
            bar.open = Decimal::from_f64(level * (1.0 - ret / 2.0)).unwrap_or(Decimal::ONE);
            bar.high = Decimal::from_f64(level * 1.002).unwrap_or(Decimal::ONE);
            bar.low = Decimal::from_f64(level * 0.998).unwrap_or(Decimal::ONE);
        }
        bars
    }

    /// A series in a regime the calm one never visits: violent alternating
    /// jumps instead of a steady drift, so every return-based feature lands in
    /// a distribution the reference sample has no mass in.
    pub(super) fn shocked(count: usize) -> Vec<Bar> {
        let mut bars = rising(count);
        let mut level = 100.0_f64;
        for (i, bar) in bars.iter_mut().enumerate() {
            level *= if i % 2 == 0 { 1.06 } else { 0.945 };
            bar.close = Decimal::from_f64(level).unwrap_or(Decimal::ONE);
            bar.open = Decimal::from_f64(level * 0.99).unwrap_or(Decimal::ONE);
            bar.high = Decimal::from_f64(level * 1.05).unwrap_or(Decimal::ONE);
            bar.low = Decimal::from_f64(level * 0.95).unwrap_or(Decimal::ONE);
            bar.volume = Decimal::from_f64(if i % 2 == 0 { 40_000.0 } else { 120.0 })
                .unwrap_or(Decimal::ONE);
        }
        bars
    }

    /// A steadily rising series with real volume, enough to build features on.
    pub(super) fn rising(count: usize) -> Vec<Bar> {
        (0..count)
            .map(|i| {
                let close = 100.0 + i as f64 * 0.5;
                Bar {
                    object_id: ObjectId::from_string("OBJ0000000000000000000AAA"),
                    venue: "XNYS".to_string(),
                    interval: Interval::Minute,
                    open_time: Timestamp::from_secs(1_760_000_000 + i as i64 * 60),
                    open: Decimal::from_f64(close * 0.999).unwrap_or(Decimal::ONE),
                    high: Decimal::from_f64(close * 1.002).unwrap_or(Decimal::ONE),
                    low: Decimal::from_f64(close * 0.998).unwrap_or(Decimal::ONE),
                    close: Decimal::from_f64(close).unwrap_or(Decimal::ONE),
                    volume: Decimal::from_f64(1_000.0 + i as f64).unwrap_or(Decimal::ONE),
                    trade_count: 100,
                    vwap: Decimal::from_f64(close),
                    quality: DataQuality::default(),
                }
            })
            .collect()
    }
}
