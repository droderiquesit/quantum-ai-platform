//! Continuous independent evaluation, red-teaming, drift monitoring and
//! retirement.
//!
//! A model admitted once and never attacked or re-scored decays without notice.
//! The evaluation brain measures calibration (Brier and log loss), tail
//! accuracy, regime robustness, out-of-distribution behaviour and drift;
//! schedules adversarial red-teaming; keeps champion/challenger disagreement as
//! a research signal; retires a model whose calibration or drift degrades or
//! whose measured value falls below its cost; and blocks promotion while a
//! red-team finding is open.

use crate::model_registry::{ModelRegistry, ModelRole};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Champion or challenger in a head-to-head evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStage {
    Champion,
    Challenger,
}

/// Market regimes a model is evaluated across.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regime {
    Calm,
    Stress,
    HighVolatility,
    LowLiquidity,
}

/// One probabilistic prediction with its resolved outcome.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    pub probability: f64,
    pub outcome: bool,
}

impl Prediction {
    fn validate(&self) -> Result<()> {
        if !self.probability.is_finite() || self.probability < 0.0 || self.probability > 1.0 {
            return Err(Error::invalid(
                "a prediction probability must be a finite number in [0, 1]",
            ));
        }
        Ok(())
    }
}

fn validate_predictions(predictions: &[Prediction]) -> Result<()> {
    if predictions.is_empty() {
        return Err(Error::invalid(
            "evaluation needs at least one resolved prediction",
        ));
    }
    for prediction in predictions {
        prediction.validate()?;
    }
    Ok(())
}

/// Mean squared error of probabilistic predictions. Lower is better.
pub fn brier_score(predictions: &[Prediction]) -> Result<f64> {
    validate_predictions(predictions)?;
    let mut total = 0.0;
    for prediction in predictions {
        let outcome = if prediction.outcome { 1.0 } else { 0.0 };
        let difference = prediction.probability - outcome;
        total += difference * difference;
    }
    Ok(total / predictions.len() as f64)
}

/// Mean negative log likelihood. Probabilities at exactly 0 or 1 are clipped
/// only for this computation so a correct certain prediction does not become
/// an infinity; a wrong certain prediction still pays the maximum finite loss.
pub fn log_loss(predictions: &[Prediction]) -> Result<f64> {
    validate_predictions(predictions)?;
    const EPSILON: f64 = 1e-15;
    let mut total = 0.0;
    for prediction in predictions {
        let probability = prediction.probability.clamp(EPSILON, 1.0 - EPSILON);
        let outcome = if prediction.outcome { 1.0 } else { 0.0 };
        total -= outcome * probability.ln() + (1.0 - outcome) * (1.0 - probability).ln();
    }
    Ok(total / predictions.len() as f64)
}

/// Accuracy on confident predictions: those with probability at or above
/// `threshold` or at or below `1 - threshold`.
pub fn tail_accuracy(predictions: &[Prediction], threshold: f64) -> Result<f64> {
    validate_predictions(predictions)?;
    if !threshold.is_finite() || threshold <= 0.5 || threshold >= 1.0 {
        return Err(Error::invalid(
            "tail threshold must be a finite number strictly between 0.5 and 1.0",
        ));
    }
    let mut tail = 0usize;
    let mut correct = 0usize;
    for prediction in predictions {
        let in_tail =
            prediction.probability >= threshold || prediction.probability <= 1.0 - threshold;
        if !in_tail {
            continue;
        }
        tail += 1;
        let says_true = prediction.probability >= 0.5;
        if says_true == prediction.outcome {
            correct += 1;
        }
    }
    if tail == 0 {
        return Err(Error::invalid(
            "no predictions fall in the tail; tail accuracy is unmeasured, not one",
        ));
    }
    Ok(correct as f64 / tail as f64)
}

/// Drift measured between a reference distribution and the current one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriftReport {
    pub score: f64,
    pub threshold: f64,
    pub drifted: bool,
}

/// Whether a red-team finding is still open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    Open,
    Closed,
}

/// One adversarial red-team finding against a model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedTeamFinding {
    pub id: String,
    pub description: String,
    pub status: FindingStatus,
}

/// The scheduled adversarial red-team record for a model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RedTeamSchedule {
    pub last_run: Timestamp,
    pub cadence_days: u32,
    pub findings: Vec<RedTeamFinding>,
}

impl RedTeamSchedule {
    /// Whether a red-team run is due at `now`.
    pub fn is_due(&self, now: Timestamp) -> bool {
        if self.cadence_days == 0 {
            return true;
        }
        let interval = Duration::from_hours(i64::from(self.cadence_days).saturating_mul(24));
        now.since(self.last_run) >= interval
    }
}

/// Thresholds and minimum economic value that judge an evaluation record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluationPolicy {
    pub max_brier: f64,
    pub max_log_loss: f64,
    pub min_tail_accuracy: f64,
    pub min_regime_score: f64,
    pub drift_threshold: f64,
    pub tail_threshold: f64,
}

/// One model's measured evaluation over its domain tasks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluationRecord {
    pub model_id: String,
    pub role: ModelRole,
    pub stage: ModelStage,
    pub predictions: Vec<Prediction>,
    /// Score per regime; an empty map is unmeasured, never green.
    pub regime_scores: BTreeMap<Regime, f64>,
    pub ood_passed: bool,
    pub drift: DriftReport,
    pub red_team: RedTeamSchedule,
    /// Measured value the model added in the paper book.
    pub measured_value: Decimal,
    /// Measured cost of running the model over the same window.
    pub cost: Decimal,
}

/// What the evaluation brain decided about a model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// No degradation and no open finding: promotion may proceed.
    Ready,
    /// The model is retired, with every reason recorded.
    Retired(Vec<String>),
    /// Not retired, but promotion is blocked until the named findings close.
    Blocked(Vec<String>),
}

/// The evaluation outcome, with the computed metrics and every flag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvaluationOutcome {
    pub model_id: String,
    pub role: ModelRole,
    pub stage: ModelStage,
    pub verdict: Verdict,
    pub flags: Vec<String>,
    pub brier: f64,
    pub log_loss: f64,
    pub tail_accuracy: f64,
    pub drift_score: f64,
}

impl EvaluationOutcome {
    /// True only when the verdict is [`Verdict::Ready`].
    pub fn promotion_allowed(&self) -> bool {
        matches!(self.verdict, Verdict::Ready)
    }
}

/// Evaluate a record against the policy and return a verdict.
///
/// Retirement takes precedence over a red-team block: a model whose calibration
/// or drift degraded, whose out-of-distribution test failed, whose regime
/// robustness is unmeasured or weak, or whose value fell below its cost is
/// retired. Otherwise an open red-team finding blocks promotion until fixed.
pub fn evaluate(record: &EvaluationRecord, policy: &EvaluationPolicy) -> Result<EvaluationOutcome> {
    if record.model_id.trim().is_empty() {
        return Err(Error::invalid("an evaluation record must name its model"));
    }
    if !policy.max_brier.is_finite()
        || !policy.max_log_loss.is_finite()
        || !policy.min_tail_accuracy.is_finite()
        || !policy.min_regime_score.is_finite()
        || !policy.drift_threshold.is_finite()
    {
        return Err(Error::invalid(
            "evaluation policy thresholds must be finite numbers",
        ));
    }
    let brier = brier_score(&record.predictions)?;
    let loss = log_loss(&record.predictions)?;
    let tail = tail_accuracy(&record.predictions, policy.tail_threshold)?;

    let mut retirement: Vec<String> = Vec::new();
    if brier > policy.max_brier {
        retirement.push("calibration_brier_degraded".into());
    }
    if loss > policy.max_log_loss {
        retirement.push("calibration_log_loss_degraded".into());
    }
    if tail < policy.min_tail_accuracy {
        retirement.push("tail_accuracy_degraded".into());
    }
    if record.regime_scores.is_empty() {
        retirement.push("regime_robustness_unmeasured".into());
    } else if record
        .regime_scores
        .values()
        .any(|score| !score.is_finite() || *score < policy.min_regime_score)
    {
        retirement.push("regime_robustness_degraded".into());
    }
    if !record.ood_passed {
        retirement.push("out_of_distribution_failed".into());
    }
    let drifted = record.drift.score > policy.drift_threshold;
    if drifted {
        retirement.push("drift_detected".into());
    }
    if record.measured_value < record.cost {
        retirement.push("measured_value_below_cost".into());
    }

    let open_findings: Vec<String> = record
        .red_team
        .findings
        .iter()
        .filter(|finding| finding.status == FindingStatus::Open)
        .map(|finding| finding.id.clone())
        .collect();

    let mut flags = retirement.clone();
    if !open_findings.is_empty() {
        flags.push("red_team_finding_open".into());
    }
    if record.red_team.cadence_days == 0 {
        flags.push("red_team_schedule_missing".into());
    }

    let verdict = if !retirement.is_empty() {
        Verdict::Retired(retirement)
    } else if !open_findings.is_empty() {
        Verdict::Blocked(open_findings)
    } else {
        Verdict::Ready
    };
    Ok(EvaluationOutcome {
        model_id: record.model_id.clone(),
        role: record.role,
        stage: record.stage,
        verdict,
        flags,
        brier,
        log_loss: loss,
        tail_accuracy: tail,
        drift_score: record.drift.score,
    })
}

/// Evaluate a model and retire its registry entry when the verdict is retired.
pub fn apply_evaluation(
    registry: &mut ModelRegistry,
    record: &EvaluationRecord,
    policy: &EvaluationPolicy,
    now: Timestamp,
) -> Result<EvaluationOutcome> {
    let outcome = evaluate(record, policy)?;
    if let Verdict::Retired(reasons) = &outcome.verdict {
        registry.retire(&record.model_id, &reasons.join("; "), now)?;
    }
    Ok(outcome)
}

/// Champion/challenger comparison result, including the disagreement signal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChampionChallengerResult {
    pub champion_brier: f64,
    pub challenger_brier: f64,
    pub preferred: ModelStage,
    pub disagreement_count: usize,
    pub compared: usize,
    pub research_signal: Option<String>,
}

/// Compare a champion and a challenger on the same outcomes.
///
/// Disagreement is kept as a research signal rather than discarded. A
/// challenger is preferred only when it is ready (no retirement, no open
/// red-team finding) and has a strictly lower Brier score; a tie keeps the
/// champion.
pub fn champion_challenger(
    champion: &EvaluationRecord,
    challenger: &EvaluationRecord,
    policy: &EvaluationPolicy,
) -> Result<ChampionChallengerResult> {
    if champion.model_id.trim().is_empty() || challenger.model_id.trim().is_empty() {
        return Err(Error::invalid(
            "champion and challenger evaluations must name their models",
        ));
    }
    let champion_outcome = evaluate(champion, policy)?;
    let challenger_outcome = evaluate(challenger, policy)?;
    let compared = champion.predictions.len().min(challenger.predictions.len());
    let mut disagreement_count = 0usize;
    for (left, right) in champion
        .predictions
        .iter()
        .zip(challenger.predictions.iter())
    {
        let left_label = left.probability >= 0.5;
        let right_label = right.probability >= 0.5;
        if left_label != right_label {
            disagreement_count += 1;
        }
    }
    let preferred = if challenger_outcome.promotion_allowed()
        && challenger_outcome.brier < champion_outcome.brier
    {
        ModelStage::Challenger
    } else {
        ModelStage::Champion
    };
    let research_signal = if disagreement_count > 0 {
        Some(format!(
            "champion and challenger disagree on {disagreement_count} of {compared} outcomes; \
             kept as a research signal"
        ))
    } else {
        None
    };
    Ok(ChampionChallengerResult {
        champion_brier: champion_outcome.brier,
        challenger_brier: challenger_outcome.brier,
        preferred,
        disagreement_count,
        compared,
        research_signal,
    })
}
