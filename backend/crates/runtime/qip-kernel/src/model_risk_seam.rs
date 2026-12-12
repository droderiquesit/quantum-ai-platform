//! The model-risk domain at the one seam that consults a card at decision
//! time (R12-RISK-4099; the 2026-11-29 design decision, revised).
//!
//! §14's risk-domain table lists model risk as six exposures: drift,
//! calibration, regime mismatch, uncertainty, feature failure and adversarial
//! inputs. Before this module, `ModelCard::decision_eligibility` refused some
//! of them inside one undifferentiated sentence, and the forecasts it gated
//! carried no feature row, so nothing could say *which* exposure refused a
//! card, and the input-shaped three could not be checked at all.
//!
//! [`judge`] measures each exposure on a card and the forecast it offers and
//! returns the first that refuses, as a [`ModelRiskRefusal`] whose
//! [`ModelRiskClass`] is one of the six. `Platform::stage_card_forecasts`
//! files the refusal as the round's finding — the learning round reports it on
//! its `withheld` line — and leaves the card out of the tournament.
//!
//! # Every threshold is a recorded one
//!
//! | Class | Measurement | Refused when |
//! |---|---|---|
//! | drift | the card's `drift_score` | above its `drift_threshold` |
//! | calibration | the card's latest evaluation and the forecast's held-out rows | never evaluated, failed, stale, or fewer than [`CALIBRATION_ROW_FLOOR`] rows (2026-11-28 decision 7) |
//! | regime mismatch | the decision's regime against `validated_regimes` | a named regime the card was never validated in |
//! | feature failure | each bounded feature of the live row | missing or not a finite number |
//! | adversarial input | each bounded feature of the live row | outside the `training_bounds` the fit saw |
//! | uncertainty | `p_up = (ups + 1) / (rows + 2)` | within [`UNCERTAINTY_Z`] standard errors of a coin, `sqrt(0.25 / (rows + 2))` |
//!
//! The three input-shaped classes need the decision's regime and live feature
//! row, a [`DecisionContext`]. A caller that has none — the learning round
//! before it passes one — still gets the other three judged, and the absence
//! is stated, never read as a pass.
//!
//! # Advice to a tournament, never an admission
//!
//! A refusal here only keeps a card out. Nothing in this module can admit an
//! order or a card that `decision_eligibility` refuses: the platform runs that
//! check after this one, unchanged.

use crate::model_tournament::CardForecast;
use qip_ai::registry::ModelCard;
use qip_core::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The fewest held-out rows a forecast's calibration may be judged on: the
/// 2026-11-28 decision 7 row floor, the smallest `n` at which the one-sided
/// 95% sampling tolerance falls below the nominal miss rate of 0.1.
pub const CALIBRATION_ROW_FLOOR: u32 = 25;

/// The two-sided 95% normal quantile the uncertainty band is drawn with
/// (wave1129 decision for R12-RISK-4099, revised by its verifier: a one-sided
/// 1.645 on a two-sided band refuses less).
pub const UNCERTAINTY_Z: f64 = 1.96;

/// The six model-risk exposures §14 names. A closed set, so a label or a
/// finding keyed on it is bounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRiskClass {
    Drift,
    Calibration,
    RegimeMismatch,
    FeatureFailure,
    AdversarialInput,
    Uncertainty,
}

impl ModelRiskClass {
    pub const ALL: [Self; 6] = [
        Self::Drift,
        Self::Calibration,
        Self::RegimeMismatch,
        Self::FeatureFailure,
        Self::AdversarialInput,
        Self::Uncertainty,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Drift => "drift",
            Self::Calibration => "calibration",
            Self::RegimeMismatch => "regime_mismatch",
            Self::FeatureFailure => "feature_failure",
            Self::AdversarialInput => "adversarial_input",
            Self::Uncertainty => "uncertainty",
        }
    }
}

/// One card refused for one model-risk exposure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelRiskRefusal {
    pub class: ModelRiskClass,
    pub reference: String,
    pub reason: String,
}

impl ModelRiskRefusal {
    /// The finding as the learning round's `withheld` line carries it. The
    /// class leads, delimited, so a reader can count findings by class.
    pub fn sentence(&self) -> String {
        format!(
            "{}: model risk [{}]: {}",
            self.reference,
            self.class.as_str(),
            self.reason
        )
    }
}

/// What the decision a card would inform is taken in: the regime the round
/// read, and the live feature row the card's prediction was scored on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecisionContext {
    pub regime: String,
    pub inputs: BTreeMap<String, f64>,
}

/// Judge `card` and the forecast it offers against the six exposures, in the
/// order of the module table. `context` is `None` when the caller has no
/// regime or feature row; the three classes that need one are then not
/// judged, and the caller says so.
pub fn judge(
    card: &ModelCard,
    forecast: &CardForecast,
    context: Option<&DecisionContext>,
    now: Timestamp,
) -> std::result::Result<(), ModelRiskRefusal> {
    let refuse = |class: ModelRiskClass, reason: String| ModelRiskRefusal {
        class,
        reference: forecast.reference.clone(),
        reason,
    };
    // Drift: the measured distance from the training distribution.
    if card.drift_score.is_nan() || card.drift_score > card.drift_threshold {
        return Err(refuse(
            ModelRiskClass::Drift,
            format!(
                "drift {:.3} exceeds the threshold {:.3}",
                card.drift_score, card.drift_threshold
            ),
        ));
    }
    // Calibration: a passing, current evaluation, on enough held-out rows to
    // measure anything.
    let Some(evaluation) = card.latest_evaluation() else {
        return Err(refuse(
            ModelRiskClass::Calibration,
            "the model has never been evaluated, so its calibration is unmeasured".to_string(),
        ));
    };
    if !evaluation.passed {
        return Err(refuse(
            ModelRiskClass::Calibration,
            format!(
                "the latest evaluation on {} did not pass",
                evaluation.dataset
            ),
        ));
    }
    let age = now.since(evaluation.evaluated_at);
    if age > card.evaluation_validity {
        return Err(refuse(
            ModelRiskClass::Calibration,
            format!(
                "the last evaluation is {age:?} old, beyond the {:?} validity window",
                card.evaluation_validity
            ),
        ));
    }
    if forecast.holdout_rows < CALIBRATION_ROW_FLOOR {
        return Err(refuse(
            ModelRiskClass::Calibration,
            format!(
                "{} held-out rows is below the {CALIBRATION_ROW_FLOOR}-row floor a calibration \
                 is judged on",
                forecast.holdout_rows
            ),
        ));
    }
    if let Some(context) = context {
        // Regime mismatch: a card that names its regimes is refused outside
        // them; one that names none has made no regime claim to break.
        if !card.validated_regimes.is_empty() && !card.validated_regimes.contains(&context.regime) {
            return Err(refuse(
                ModelRiskClass::RegimeMismatch,
                format!(
                    "validated only in {}, never scored in {}",
                    card.validated_regimes
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                    context.regime
                ),
            ));
        }
        // Feature failure first, over every bounded feature, so a row that is
        // both broken and out of range is named for the break.
        for name in card.training_bounds.keys() {
            match context.inputs.get(name) {
                None => {
                    return Err(refuse(
                        ModelRiskClass::FeatureFailure,
                        format!("feature {name} has a recorded training range and no input"),
                    ));
                }
                Some(value) if !value.is_finite() => {
                    return Err(refuse(
                        ModelRiskClass::FeatureFailure,
                        format!("feature {name} is {value}, not a finite number"),
                    ));
                }
                Some(_) => {}
            }
        }
        for (name, (low, high)) in &card.training_bounds {
            let value = context.inputs.get(name).copied().unwrap_or(f64::NAN);
            if value < *low || value > *high {
                return Err(refuse(
                    ModelRiskClass::AdversarialInput,
                    format!(
                        "feature {name} is {value}, outside the [{low}, {high}] the model was \
                         fitted on; an input there is extrapolation, and a crafted one lands \
                         exactly there"
                    ),
                ));
            }
        }
    }
    // Uncertainty: a forecast no further from a coin than sampling noise.
    let rows = f64::from(forecast.holdout_rows);
    let band = UNCERTAINTY_Z * (0.25 / (rows + 2.0)).sqrt();
    let p_up = forecast.p_up();
    if (p_up - 0.5).abs() < band {
        return Err(refuse(
            ModelRiskClass::Uncertainty,
            format!(
                "p_up {p_up:.4} on {} held-out rows is within {band:.4} of 0.5, inside the \
                 {UNCERTAINTY_Z} standard-error band of a coin",
                forecast.holdout_rows
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_ai::registry::EvaluationRecord;
    use qip_core::{Duration, ModelId};

    fn at() -> Timestamp {
        Timestamp::from_secs(1_800_000_000)
    }

    /// A card that every class admits: evaluated and passing today, no drift,
    /// validated in `calm`, one bounded feature.
    fn card() -> ModelCard {
        let mut card = ModelCard::new(ModelId::from_string("m-seam"), "seam", "1", "risk", at())
            .with_validated_regime("calm")
            .with_features(vec!["momentum".to_string()])
            .with_training_bounds(BTreeMap::from([("momentum".to_string(), (-1.0, 1.0))]))
            .expect("bounds");
        card.evaluations.push(EvaluationRecord {
            evaluated_at: at(),
            dataset: "holdout".to_string(),
            metrics: BTreeMap::new(),
            passed: true,
        });
        card
    }

    /// Forty rows, thirty up: p_up = 31/42 ≈ 0.738, band ≈ 0.151 — decisive.
    fn forecast() -> CardForecast {
        CardForecast {
            reference: "seam@1".to_string(),
            subject: "obj-AAA".to_string(),
            holdout_ups: 30,
            holdout_rows: 40,
            from_close: 100.0,
            from_close_time: at(),
            bar: Duration::from_secs(86_400),
        }
    }

    fn context() -> DecisionContext {
        DecisionContext {
            regime: "calm".to_string(),
            inputs: BTreeMap::from([("momentum".to_string(), 0.2)]),
        }
    }

    fn class_of(
        card: &ModelCard,
        forecast: &CardForecast,
        context: &DecisionContext,
    ) -> ModelRiskClass {
        judge(card, forecast, Some(context), at())
            .expect_err("refused")
            .class
    }

    /// Each boundary below is admitted on the line, so a comparison turned
    /// from strict to inclusive (or the reverse) is caught where it changes
    /// an answer (reader, 2026-12-12).
    ///
    /// Mutation: `card.validated_regimes.is_empty()` dropped from the regime
    /// arm (a card that made no regime claim is refused in any regime).
    #[test]
    fn a_card_naming_no_regime_is_admitted_in_any_regime() {
        let mut open = card();
        open.validated_regimes.clear();
        let crisis = DecisionContext {
            regime: "crisis/extreme".to_string(),
            ..context()
        };
        assert_eq!(judge(&open, &forecast(), Some(&crisis), at()), Ok(()));
        // Premise: the same context refuses the card that names `calm`.
        assert_eq!(
            class_of(&card(), &forecast(), &crisis),
            ModelRiskClass::RegimeMismatch
        );
    }

    /// Mutation: `holdout_rows < CALIBRATION_ROW_FLOOR` to `<=` (the floor
    /// itself is refused).
    #[test]
    fn a_forecast_on_exactly_the_row_floor_is_admitted() {
        let on_floor = CardForecast {
            holdout_ups: CALIBRATION_ROW_FLOOR,
            holdout_rows: CALIBRATION_ROW_FLOOR,
            ..forecast()
        };
        assert_eq!(judge(&card(), &on_floor, Some(&context()), at()), Ok(()));
        let below = CardForecast {
            holdout_ups: CALIBRATION_ROW_FLOOR - 1,
            holdout_rows: CALIBRATION_ROW_FLOOR - 1,
            ..forecast()
        };
        assert_eq!(
            class_of(&card(), &below, &context()),
            ModelRiskClass::Calibration,
            "premise: one row under the floor is refused"
        );
    }

    /// Mutation: `drift_score > drift_threshold` to `>=` (a drift on the
    /// threshold is refused).
    #[test]
    fn a_drift_equal_to_its_threshold_is_admitted() {
        let mut level = card();
        level.drift_score = level.drift_threshold;
        assert!(
            level.drift_threshold > 0.0,
            "premise: a threshold to sit on"
        );
        assert_eq!(judge(&level, &forecast(), Some(&context()), at()), Ok(()));
    }

    /// Mutation: `age > card.evaluation_validity` to `>=` (an evaluation
    /// exactly as old as its window is refused).
    #[test]
    fn an_evaluation_exactly_at_its_validity_age_is_admitted() {
        let edge = card();
        let now = at().saturating_add(edge.evaluation_validity);
        assert_eq!(
            now.since(at()),
            edge.evaluation_validity,
            "premise: exactly the window"
        );
        assert_eq!(judge(&edge, &forecast(), Some(&context()), now), Ok(()));
        let past = now.saturating_add(Duration::from_secs(1));
        assert_eq!(
            judge(&edge, &forecast(), Some(&context()), past)
                .expect_err("one second past the window")
                .class,
            ModelRiskClass::Calibration
        );
    }

    /// A row that is both broken and out of range is named for the break:
    /// `a` is out of its range and `b` is missing, and `a` sorts first, so a
    /// single loop checking each feature in turn would name `a`'s range.
    ///
    /// Mutation: merge the two loops into one that checks presence and range
    /// per feature (the refusal becomes adversarial_input).
    #[test]
    fn a_missing_bound_feature_is_feature_failure_even_beside_one_out_of_range() {
        let mut two = card();
        two.training_bounds = BTreeMap::from([
            ("a".to_string(), (-1.0, 1.0)),
            ("b".to_string(), (-1.0, 1.0)),
        ]);
        let row = DecisionContext {
            regime: "calm".to_string(),
            inputs: BTreeMap::from([("a".to_string(), 5.0)]),
        };
        let refused = judge(&two, &forecast(), Some(&row), at()).expect_err("refused");
        assert_eq!(refused.class, ModelRiskClass::FeatureFailure, "{refused:?}");
        assert!(refused.reason.contains("feature b"), "{}", refused.reason);
    }

    /// The premise every class test leans on: the healthy card, forecast and
    /// context pass, so each refusal below is the one change that test makes.
    #[test]
    fn a_healthy_card_in_its_regime_with_a_decisive_forecast_is_admitted() {
        assert_eq!(judge(&card(), &forecast(), Some(&context()), at()), Ok(()));
        assert_eq!(judge(&card(), &forecast(), None, at()), Ok(()));
    }

    /// Mutation: drop the `is_nan()` half of the drift arm, and a NaN drift
    /// compares false and is admitted.
    #[test]
    fn a_drifted_card_is_refused_as_drift() {
        let mut drifted = card();
        drifted.drift_score = 0.5;
        assert_eq!(
            class_of(&drifted, &forecast(), &context()),
            ModelRiskClass::Drift
        );
        drifted.drift_score = f64::NAN;
        assert_eq!(
            class_of(&drifted, &forecast(), &context()),
            ModelRiskClass::Drift,
            "an unmeasurable drift is not a small one"
        );
    }

    /// Mutation: lower the floor to 20, and twenty-four rows pass.
    #[test]
    fn a_forecast_on_too_few_rows_or_a_failed_evaluation_is_refused_as_calibration() {
        let mut few = forecast();
        few.holdout_rows = 24;
        few.holdout_ups = 24;
        assert_eq!(
            class_of(&card(), &few, &context()),
            ModelRiskClass::Calibration
        );
        let mut failed = card();
        failed.evaluations[0].passed = false;
        assert_eq!(
            class_of(&failed, &forecast(), &context()),
            ModelRiskClass::Calibration
        );
        let mut stale = card();
        stale.evaluations[0].evaluated_at = at().saturating_sub(Duration::from_days(365));
        assert_eq!(
            class_of(&stale, &forecast(), &context()),
            ModelRiskClass::Calibration
        );
    }

    /// Mutation: skip the regime arm, and a calm-only card is admitted in a
    /// crisis.
    #[test]
    fn a_card_validated_only_in_calm_is_refused_in_a_crisis_as_regime_mismatch() {
        let mut crisis = context();
        crisis.regime = "crisis/high".to_string();
        assert_eq!(
            class_of(&card(), &forecast(), &crisis),
            ModelRiskClass::RegimeMismatch
        );
    }

    /// Mutation: test the non-finite arm with `is_infinite`, and NaN reaches
    /// the bounds check, where it compares false both ways and is admitted.
    #[test]
    fn a_missing_or_non_finite_feature_is_refused_as_feature_failure() {
        let mut missing = context();
        missing.inputs.clear();
        assert_eq!(
            class_of(&card(), &forecast(), &missing),
            ModelRiskClass::FeatureFailure
        );
        let mut nan = context();
        nan.inputs.insert("momentum".to_string(), f64::NAN);
        assert_eq!(
            class_of(&card(), &forecast(), &nan),
            ModelRiskClass::FeatureFailure
        );
    }

    /// Mutation: test only the upper bound, and an input below the range
    /// passes.
    #[test]
    fn an_input_outside_the_fitted_range_is_refused_as_adversarial_input() {
        for value in [1.5, -7.0] {
            let mut shifted = context();
            shifted.inputs.insert("momentum".to_string(), value);
            assert_eq!(
                class_of(&card(), &forecast(), &shifted),
                ModelRiskClass::AdversarialInput,
                "{value}"
            );
        }
    }

    /// Forty rows, twenty-two up: p_up = 23/42 ≈ 0.548, inside the ≈ 0.151
    /// band. Mutation: use 1.645 for 1.96 and the band shrinks to ≈ 0.127,
    /// still refusing this one — so the test also holds the edge: 27 up gives
    /// p_up = 28/42 ≈ 0.667, outside 0.151 and refused under neither; 26 up
    /// gives 27/42 ≈ 0.643, inside 0.151 and outside 0.127, refused only at
    /// 1.96.
    #[test]
    fn a_forecast_no_further_from_a_coin_than_noise_is_refused_as_uncertainty() {
        let mut coin = forecast();
        coin.holdout_ups = 22;
        assert_eq!(
            class_of(&card(), &coin, &context()),
            ModelRiskClass::Uncertainty
        );
        let mut edge = forecast();
        edge.holdout_ups = 26;
        assert_eq!(
            class_of(&card(), &edge, &context()),
            ModelRiskClass::Uncertainty
        );
        let mut clear = forecast();
        clear.holdout_ups = 27;
        assert_eq!(judge(&card(), &clear, Some(&context()), at()), Ok(()));
        // And without a context the input-free classes still judge it.
        assert_eq!(
            judge(&card(), &coin, None, at())
                .expect_err("refused")
                .class,
            ModelRiskClass::Uncertainty
        );
    }
}
