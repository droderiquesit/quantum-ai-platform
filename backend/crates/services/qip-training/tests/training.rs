//! Tests for model training, distillation and the managed-training port.
//!
//! The assertions worth having here are not the ones that re-state what the
//! code does. They are the ones that would catch a fit reporting its training
//! error as skill, a fast update quietly replacing a model's structure, a
//! student secretly fitted to the observed labels rather than to its teacher,
//! and a provider that cannot reach Vertex AI reporting that it trained
//! something anyway.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]

use qip_core::error::Result;
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::testing::{Property, approx_eq};
use qip_core::time::{Duration, Timestamp};
use qip_quant::signal::Horizon;
use qip_strategy::model::ModelForm;
use qip_training::cadence::{TrainingCadence, UpdatePayload, UpdateScope};
use qip_training::dataset::TrainingDataset;
use qip_training::distill::{Distillation, FidelityPolicy, StudentForm, distil};
use qip_training::job::{
    Capacity, JobPriority, JobScheduling, JobState, LocalTrainingProvider, QueueQuotas,
    TrainingProvider, TrainingSpec, run_to_completion,
};
use qip_training::local::{
    Calibration, LocalTrainer, ModelFamily, SkillPolicy, TeacherForm, TrainedTeacher,
};
use qip_training::vertex::{
    VertexAiConfig, VertexAiProvider, VertexWorkload, WorkloadIdentityBinding,
};
use std::collections::BTreeMap;

// --- fixtures ---------------------------------------------------------------

/// Whole days, so a timestamp survives every serialization in these tests and
/// the assertion measures the record rather than the encoding.
fn day(n: i64) -> Timestamp {
    Timestamp::from_civil(2025, 1, 1).saturating_add(Duration::from_days(n))
}

/// The instant every fit in these tests is stamped with. Passed in everywhere;
/// nothing in the crate is allowed to read a clock of its own.
fn fitted_at() -> Timestamp {
    day(100)
}

fn names(arity: usize) -> Vec<String> {
    (0..arity).map(|i| format!("feature_{i}")).collect()
}

/// A dataset whose target is whatever `label` computes from the row, ordered in
/// time, one observation a day.
fn dataset_of(
    name: &str,
    rows_wanted: usize,
    arity: usize,
    seed: u64,
    mut label: impl FnMut(&[f64], &mut Xoshiro256) -> f64,
) -> Result<TrainingDataset> {
    let mut rng = Xoshiro256::seeded(seed);
    let mut rows = Vec::with_capacity(rows_wanted);
    let mut targets = Vec::with_capacity(rows_wanted);
    let mut times = Vec::with_capacity(rows_wanted);
    for index in 0..rows_wanted {
        let row: Vec<f64> = (0..arity).map(|_| rng.uniform(-1.0, 1.0)).collect();
        targets.push(label(&row, &mut rng));
        rows.push(row);
        times.push(day(index as i64));
    }
    TrainingDataset::new(name, names(arity), rows, targets, times)
}

/// `intercept + Σ cᵢxᵢ`, exactly. Used where the point is that a fit recovers
/// something known.
fn linear_dataset(
    name: &str,
    rows: usize,
    intercept: f64,
    coefficients: &[f64],
    noise: f64,
    seed: u64,
) -> Result<TrainingDataset> {
    let coefficients = coefficients.to_vec();
    dataset_of(name, rows, coefficients.len(), seed, move |row, rng| {
        let mut total = intercept;
        for (c, x) in coefficients.iter().zip(row) {
            total += c * x;
        }
        if noise > 0.0 {
            total += rng.normal_with(0.0, noise);
        }
        total
    })
}

/// A target no linear model can represent: high in the middle, low at both
/// ends. A single coefficient on `x₀` explains none of it.
fn humped_dataset(name: &str, rows: usize, seed: u64) -> Result<TrainingDataset> {
    dataset_of(name, rows, 2, seed, |row, rng| {
        let core = if row[0].abs() < 0.5 { 1.0 } else { -1.0 };
        core + rng.normal_with(0.0, 0.05)
    })
}

/// A target with no relationship to the features at all.
fn noise_dataset(name: &str, rows: usize, arity: usize, seed: u64) -> Result<TrainingDataset> {
    dataset_of(name, rows, arity, seed, |_, rng| rng.normal_with(0.0, 1.0))
}

fn spec(name: &str, family: ModelFamily) -> TrainingSpec {
    TrainingSpec::new(name, "v1", "the-model-owner", "fixture", family)
}

fn fit(family: ModelFamily, data: &TrainingDataset) -> Result<TrainedTeacher> {
    LocalTrainer::new().fit(&spec("fixture-model", family), data, fitted_at())
}

const ALL_SCOPES: [UpdateScope; 6] = [
    UpdateScope::Weights,
    UpdateScope::CalibrationConstants,
    UpdateScope::OnlineStatistics,
    UpdateScope::Hyperparameters,
    UpdateScope::FeatureSet,
    UpdateScope::Structure,
];

const ALL_CADENCES: [TrainingCadence; 4] = [
    TrainingCadence::Millisecond,
    TrainingCadence::SecondsToMinutes,
    TrainingCadence::Hourly,
    TrainingCadence::DailyToWeekly,
];

/// A payload of each scope, sized for a one-feature linear model.
fn payload_of(scope: UpdateScope) -> UpdatePayload {
    match scope {
        UpdateScope::Weights => UpdatePayload::Weights(vec![1.0]),
        UpdateScope::CalibrationConstants => UpdatePayload::Calibration {
            scale: 1.0,
            offset: 0.0,
        },
        UpdateScope::OnlineStatistics => UpdatePayload::OnlineStatistics(BTreeMap::new()),
        UpdateScope::Hyperparameters => UpdatePayload::Hyperparameters(BTreeMap::new()),
        UpdateScope::FeatureSet => UpdatePayload::FeatureSet(vec!["feature_0".to_string()]),
        UpdateScope::Structure => UpdatePayload::Structure(TeacherForm::Linear {
            intercept: 0.0,
            coefficients: vec![1.0],
        }),
    }
}

fn vertex_config() -> VertexAiConfig {
    VertexAiConfig {
        project_id: "qip-research".to_string(),
        region: "europe-west4".to_string(),
        staging_bucket: "gs://qip-research-training".to_string(),
        workload: VertexWorkload::CustomContainer {
            image_uri: "europe-west4-docker.pkg.dev/qip-research/trainers/teacher:2025-08".into(),
            machine_type: "n1-standard-8".to_string(),
            accelerator: None,
        },
        workload_identity: WorkloadIdentityBinding {
            kubernetes_service_account: "qip-training".to_string(),
            google_service_account: "qip-training@qip-research.iam.gserviceaccount.com".to_string(),
            roles: vec!["roles/aiplatform.user".to_string()],
        },
    }
}

// --- the dataset boundary ---------------------------------------------------

#[test]
fn a_non_finite_feature_never_reaches_a_fit() {
    let bad = TrainingDataset::new(
        "with-a-nan",
        names(2),
        vec![vec![1.0, 2.0], vec![f64::NAN, 0.5]],
        vec![0.1, 0.2],
        vec![day(0), day(1)],
    );
    let error = bad.expect_err("a NaN feature must be refused at the boundary");
    assert_eq!(error.code(), "numeric");
    // The message has to name the column, because "invalid input" sends the
    // reader back to the data with nothing to look for.
    assert!(
        error.message().contains("feature_0"),
        "the refusal should name the offending feature: {}",
        error.message()
    );
}

#[test]
fn observations_out_of_time_order_are_refused() {
    let scrambled = TrainingDataset::new(
        "out-of-order",
        names(1),
        vec![vec![0.0], vec![1.0], vec![2.0]],
        vec![0.0, 1.0, 2.0],
        vec![day(0), day(9), day(4)],
    );
    assert!(
        scrambled.is_err(),
        "a series whose rows are not in time order cannot be purged or embargoed"
    );
}

#[test]
fn a_selection_that_reorders_time_is_refused() -> Result<()> {
    let data = linear_dataset("ordered", 40, 0.0, &[1.0], 0.0, 11)?;
    // A fold is a set of indices. Handing them over shuffled would build a
    // dataset whose timestamps run backwards, and every leakage control
    // downstream assumes they do not.
    assert!(data.select(&[5, 2, 9]).is_err());
    assert!(data.select(&[2, 5, 9]).is_ok());
    Ok(())
}

#[test]
fn ragged_rows_and_mismatched_columns_are_refused() {
    assert!(
        TrainingDataset::new(
            "ragged",
            names(2),
            vec![vec![1.0, 2.0], vec![3.0]],
            vec![0.0, 0.0],
            vec![day(0), day(1)],
        )
        .is_err()
    );
    assert!(
        TrainingDataset::new(
            "short-targets",
            names(1),
            vec![vec![1.0], vec![2.0]],
            vec![0.0],
            vec![day(0), day(1)],
        )
        .is_err()
    );
}

#[test]
fn every_split_is_a_partition_of_the_tail_from_the_head() {
    // The property, over many lengths and fractions at once: the two sides are
    // non-empty, they add up to the whole, and the holdout is the *tail* —
    // never a random subset, whose neighbours the fit has already seen.
    Property::new("split_at_fraction partitions by time")
        .cases(400)
        .for_all(
            |rng| {
                let rows = 2 + rng.below(60) as usize;
                let fraction = rng.uniform(0.0, 1.0);
                (rows, fraction)
            },
            |(rows, fraction)| {
                let data = linear_dataset("split", *rows, 0.0, &[1.0], 0.0, 7)
                    .map_err(|e| e.message().to_string())?;
                let (head, tail) = data
                    .split_at_fraction(*fraction)
                    .map_err(|e| format!("refused a legal fraction: {}", e.message()))?;
                if head.is_empty() || tail.is_empty() {
                    return Err("a split left one side empty".to_string());
                }
                if head.len() + tail.len() != data.len() {
                    return Err(format!(
                        "{} + {} rows is not the {} the dataset holds",
                        head.len(),
                        tail.len(),
                        data.len()
                    ));
                }
                if head.times().last() > tail.times().first() {
                    return Err("the holdout is not strictly after the fit set".to_string());
                }
                if tail.times() != &data.times()[head.len()..] {
                    return Err("the holdout is not the tail of the series".to_string());
                }
                Ok(())
            },
        );
}

#[test]
fn a_single_observation_cannot_be_split_and_says_so() -> Result<()> {
    let one_row = linear_dataset("lonely", 1, 0.0, &[1.0], 0.0, 3)?;
    // Both sides of a split have to be non-empty. The interesting part is that
    // this is an error rather than a panic: a fit is reachable from a training
    // job, and a job that aborts the process is not a job that failed.
    let error = one_row
        .split_at_fraction(0.25)
        .expect_err("one observation cannot be split");
    assert_eq!(error.code(), "invalid");
    assert!(fit(ModelFamily::Linear { ridge: 0.0 }, &one_row).is_err());
    Ok(())
}

#[test]
fn relabelling_keeps_the_inputs_and_only_moves_the_targets() -> Result<()> {
    let data = linear_dataset("original", 30, 0.5, &[1.0, -1.0], 0.0, 5)?;
    let relabelled = data.with_targets(vec![7.0; data.len()])?;
    assert_eq!(relabelled.rows(), data.rows());
    assert_eq!(relabelled.times(), data.times());
    assert_eq!(relabelled.feature_names(), data.feature_names());
    assert!(relabelled.targets().iter().all(|t| approx_eq(*t, 7.0, 0.0)));
    // A relabelled set is not the original set, and the name says so — a model
    // card naming the source data when it was fitted on soft targets is a
    // model card that misdescribes the fit.
    assert_ne!(relabelled.name(), data.name());
    Ok(())
}

// --- the fit ----------------------------------------------------------------

#[test]
fn least_squares_recovers_coefficients_it_was_generated_from() -> Result<()> {
    let truth = [1.5, -2.0, 0.25];
    let data = linear_dataset("noiseless", 200, 0.75, &truth, 0.0, 21)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;

    let TeacherForm::Linear {
        intercept,
        coefficients,
    } = teacher.form()
    else {
        panic!("a linear family must produce a linear form");
    };
    assert!(approx_eq(*intercept, 0.75, 1e-8), "intercept {intercept}");
    for (recovered, expected) in coefficients.iter().zip(truth) {
        assert!(
            approx_eq(*recovered, expected, 1e-8),
            "recovered {recovered} for a true coefficient of {expected}"
        );
    }

    // And the holdout agrees, which is the part that says the fit generalises
    // rather than that it memorised.
    let diagnostics = teacher.fit().expect("a fresh fit carries its diagnostics");
    assert!(
        diagnostics.holdout_r2 > 0.999,
        "{}",
        diagnostics.summarise()
    );
    Ok(())
}

#[test]
fn a_stronger_ridge_shrinks_the_coefficients_and_never_the_intercept() -> Result<()> {
    let data = linear_dataset("shrinkable", 200, 5.0, &[2.0, -3.0], 0.1, 33)?;

    let norm_at = |ridge: f64| -> Result<(f64, f64)> {
        let teacher = fit(ModelFamily::Linear { ridge }, &data)?;
        let TeacherForm::Linear {
            intercept,
            coefficients,
        } = teacher.form()
        else {
            panic!("a linear family must produce a linear form");
        };
        let norm = coefficients.iter().map(|c| c * c).sum::<f64>().sqrt();
        Ok((*intercept, norm))
    };

    let (_, none) = norm_at(0.0)?;
    let (_, some) = norm_at(1.0)?;
    let (heavy_intercept, heavy) = norm_at(1e6)?;
    assert!(
        none > some && some > heavy,
        "an L2 penalty must shrink the coefficients monotonically: {none} {some} {heavy}"
    );
    assert!(heavy < 0.01, "a huge penalty should flatten the slopes");

    // The intercept is deliberately outside the penalty. Were it inside,
    // a large ridge would drag every prediction towards zero instead of
    // towards the mean, and this assertion is what notices.
    assert!(
        approx_eq(heavy_intercept, 5.0, 0.05),
        "the intercept was shrunk to {heavy_intercept}; it must stay near the target's mean"
    );
    Ok(())
}

#[test]
fn boosted_stumps_learn_a_shape_a_line_cannot() -> Result<()> {
    let data = humped_dataset("humped", 500, 41)?;

    let linear = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    let boosted = fit(ModelFamily::boosted(), &data)?;

    let straight = linear.fit().expect("diagnostics").holdout_r2;
    let stumps = boosted.fit().expect("diagnostics").holdout_r2;
    assert!(
        straight < 0.10,
        "a line should explain almost none of a non-monotone target, got {straight}"
    );
    assert!(
        stumps > 0.60,
        "an ensemble of stumps should recover it, got {stumps}"
    );
    assert!(
        boosted
            .fit()
            .expect("diagnostics")
            .claims_skill(&SkillPolicy::default())
    );
    Ok(())
}

#[test]
fn a_fit_on_pure_noise_is_not_allowed_to_claim_skill() -> Result<()> {
    let data = noise_dataset("no-signal", 400, 4, 77)?;
    // Deliberately over-parameterised: enough rounds and enough freedom per
    // split to memorise its own training set. This is the failure mode the
    // holdout exists for, so the test has to actually produce it.
    let greedy = ModelFamily::BoostedStumps {
        rounds: 400,
        learning_rate: 0.5,
        min_samples_leaf: 1,
        candidate_splits: 32,
    };
    let teacher = fit(greedy, &data)?;
    let diagnostics = *teacher.fit().expect("diagnostics");

    // The sharp version of the claim: the in-sample R2 clears the very bar the
    // policy sets, so a verdict read off the training error would call this a
    // discovery. It is pure noise.
    let policy = SkillPolicy::default();
    assert!(
        diagnostics.in_sample_r2 > policy.minimum_holdout_r2,
        "the ensemble should have fitted its own training set past the bar: {}",
        diagnostics.summarise()
    );
    assert!(
        diagnostics.holdout_r2 < 0.0,
        "none of a fit on noise should survive out of sample: {}",
        diagnostics.summarise()
    );
    assert!(
        !diagnostics.claims_skill(&SkillPolicy::default()),
        "there is no signal in this data: {}",
        diagnostics.summarise()
    );
    let reason = diagnostics
        .skill_verdict(&SkillPolicy::default())
        .expect_err("a noise fit must be refused");
    assert!(
        reason.contains("holdout"),
        "the refusal must point at the holdout, not the training error: {reason}"
    );
    assert!(
        diagnostics.retention() < 0.5,
        "almost none of the in-sample fit should survive: {}",
        diagnostics.summarise()
    );

    // The bar is a bar and not a blanket refusal: the same policy passes a fit
    // on data that does carry a signal.
    let real = humped_dataset("has-signal", 400, 78)?;
    assert!(
        fit(greedy, &real)?
            .fit()
            .expect("diagnostics")
            .claims_skill(&SkillPolicy::default())
    );
    Ok(())
}

#[test]
fn a_fit_is_a_function_of_its_inputs_and_of_nothing_else() -> Result<()> {
    let data = linear_dataset("repeatable", 120, 1.0, &[0.5, 0.5], 0.2, 91)?;
    let family = ModelFamily::boosted();
    let first = fit(family, &data)?;
    let second = fit(family, &data)?;
    // No clock, no ambient randomness: the same specification over the same
    // data is the same model, or a model card records nothing reproducible.
    assert_eq!(first, second);
    assert_eq!(first.fitted_at(), fitted_at());
    assert_eq!(first.updated_at(), fitted_at());
    Ok(())
}

#[test]
fn a_fit_refuses_data_that_cannot_determine_it() -> Result<()> {
    let data = linear_dataset("underdetermined", 8, 0.0, &[1.0; 8], 0.0, 13)?;
    let error = fit(ModelFamily::Linear { ridge: 0.0 }, &data)
        .expect_err("eight features cannot be fitted from six rows");
    assert_eq!(error.code(), "invalid");
    Ok(())
}

#[test]
fn a_boosted_fit_refuses_a_zero_minimum_leaf_or_zero_candidate_splits_rather_than_defaulting_them()
-> Result<()> {
    // Zero is not "use the default"; it is a caller error. A boosted spec
    // built from something upstream that computed zero by mistake must not
    // silently fit as if it had asked for one leaf or two candidates — that
    // is exactly the "value silently corrected is a caller bug that
    // survives" failure the house style names.
    let data = humped_dataset("zero-leaf", 400, 211)?;

    let zero_leaf = ModelFamily::BoostedStumps {
        rounds: 20,
        learning_rate: 0.2,
        min_samples_leaf: 0,
        candidate_splits: 16,
    };
    let error =
        fit(zero_leaf, &data).expect_err("a minimum leaf size of zero must be refused, not 1");
    assert_eq!(error.code(), "invalid");
    assert!(
        error.message().contains("leaf"),
        "the refusal must name what was wrong: {}",
        error.message()
    );

    let zero_splits = ModelFamily::BoostedStumps {
        rounds: 20,
        learning_rate: 0.2,
        min_samples_leaf: 12,
        candidate_splits: 0,
    };
    let error = fit(zero_splits, &data)
        .expect_err("zero candidate splits must be refused, not silently raised to two");
    assert_eq!(error.code(), "invalid");
    assert!(
        error.message().contains("candidate"),
        "the refusal must name what was wrong: {}",
        error.message()
    );

    // The bar is a bar, not a blanket refusal: the same shape with a genuine
    // one-candidate configuration is accepted rather than being folded into
    // the same refusal.
    let one_split = ModelFamily::BoostedStumps {
        rounds: 20,
        learning_rate: 0.2,
        min_samples_leaf: 12,
        candidate_splits: 1,
    };
    assert!(fit(one_split, &data).is_ok());
    Ok(())
}

#[test]
fn a_teacher_refuses_inputs_it_cannot_read() -> Result<()> {
    let data = linear_dataset("arity", 60, 0.0, &[1.0, 2.0], 0.0, 17)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    assert!(teacher.predict(&[1.0]).is_err(), "too few inputs");
    assert!(
        teacher.predict(&[1.0, 2.0, 3.0]).is_err(),
        "too many inputs"
    );
    let nan = teacher
        .predict(&[f64::NAN, 0.0])
        .expect_err("a NaN input must be refused");
    // A NaN score compares false against every threshold, so it reads as a
    // quiet decision not to trade rather than as a failure.
    assert_eq!(nan.code(), "numeric");
    assert!(teacher.predict(&[0.25, -0.25]).is_ok());
    Ok(())
}

#[test]
fn a_teacher_survives_serialization_with_its_predictions_intact() -> Result<()> {
    let data = humped_dataset("round-trip", 300, 55)?;
    let teacher = fit(ModelFamily::boosted(), &data)?;
    let encoded = serde_json::to_string(&teacher).expect("a teacher must serialise");
    let decoded: TrainedTeacher = serde_json::from_str(&encoded).expect("and deserialise");

    // Everything discrete comes back identical, so no field is silently
    // dropped by the encoding.
    assert_eq!(decoded.reference(), teacher.reference());
    assert_eq!(decoded.dataset(), teacher.dataset());
    assert_eq!(decoded.feature_names(), teacher.feature_names());
    assert_eq!(decoded.hyperparameters(), teacher.hyperparameters());
    assert_eq!(decoded.fitted_at(), teacher.fitted_at());
    assert_eq!(decoded.updated_at(), teacher.updated_at());
    assert_eq!(
        decoded.form().weights().len(),
        teacher.form().weights().len()
    );

    // The floats come back to within an ulp rather than bit-for-bit: this
    // workspace takes `serde_json` without its `float_roundtrip` feature, so
    // parsing is the fast approximate path and the last bit of a
    // seventeen-digit literal is not preserved. Two consequences, both
    // deliberate here. Predictions are asserted with a tolerance rather than
    // with `assert_eq!`, which is harmless for a model whose output is
    // compared against a threshold. And `structure_digest` — which is
    // bit-exact by design, so that two different models never collide — is a
    // within-process identity and is *not* asserted across the wire.
    for row in data.rows() {
        let (there, back) = (teacher.predict(row)?, decoded.predict(row)?);
        assert!(
            approx_eq(back, there, 1e-12),
            "a round trip moved a prediction from {there} to {back}"
        );
    }
    let (before, after) = (
        teacher.fit().expect("diagnostics"),
        decoded.fit().expect("diagnostics"),
    );
    assert_eq!(after.observations, before.observations);
    assert_eq!(after.holdout_observations, before.holdout_observations);
    assert!(approx_eq(after.holdout_r2, before.holdout_r2, 1e-12));
    Ok(())
}

// --- cadence: what an update at a given rate may change ---------------------

#[test]
fn a_cadence_permits_exactly_the_scopes_at_or_below_its_own_review() {
    // Three functions have to agree, and this is what ties them together:
    // `permits`, the ordering on cadences, and the floor each scope names.
    for cadence in ALL_CADENCES {
        for scope in ALL_SCOPES {
            let permitted = cadence.permits(scope);
            assert_eq!(
                permitted,
                cadence >= scope.required_cadence(),
                "{} vs {}: permission and the required floor disagree",
                cadence.as_str(),
                scope.as_str()
            );
            let authorised = cadence.authorise(
                payload_of(scope),
                day(1),
                None,
                "a test of the permission matrix",
            );
            assert_eq!(
                authorised.is_ok(),
                permitted,
                "{} authorising {} did not match its own permission list",
                cadence.as_str(),
                scope.as_str()
            );
        }
    }
}

#[test]
fn permitted_and_forbidden_scopes_partition_every_scope() {
    for cadence in ALL_CADENCES {
        let permitted = cadence.permitted_scopes();
        let forbidden = cadence.forbidden_scopes();
        assert_eq!(permitted.len() + forbidden.len(), ALL_SCOPES.len());
        for scope in ALL_SCOPES {
            assert_ne!(
                permitted.contains(&scope),
                forbidden.contains(&scope),
                "{} is on both lists or on neither for {}",
                scope.as_str(),
                cadence.as_str()
            );
        }
        // The description an operator reads has to name both halves, because a
        // permission list alone makes them work out the important one.
        let described = cadence.describe();
        for scope in permitted {
            assert!(described.contains(scope.as_str()));
        }
    }
}

#[test]
fn the_fastest_cadence_cannot_replace_a_model_and_the_slowest_can() -> Result<()> {
    let data = linear_dataset("governed", 80, 0.0, &[1.0, -1.0], 0.05, 23)?;
    let mut teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    let replacement = TeacherForm::Linear {
        intercept: 99.0,
        coefficients: vec![0.0, 0.0],
    };

    let refused = TrainingCadence::Millisecond.authorise(
        UpdatePayload::Structure(replacement.clone()),
        day(101),
        None,
        "a fast loop trying to replace the model",
    );
    let error = refused.expect_err("a millisecond update must not carry a structure");
    assert_eq!(error.code(), "denied");
    assert!(
        error.message().contains("daily_to_weekly"),
        "the refusal must name the cadence that could do it: {}",
        error.message()
    );

    let before = teacher.structure_digest();
    let allowed = TrainingCadence::DailyToWeekly.authorise(
        UpdatePayload::Structure(replacement),
        day(101),
        None,
        "the weekly retrain",
    )?;
    teacher.apply(&allowed)?;
    assert_ne!(teacher.structure_digest(), before);
    assert_eq!(teacher.updated_at(), day(101));
    Ok(())
}

#[test]
fn replacing_a_structure_discards_the_evaluation_it_did_not_earn() -> Result<()> {
    let data = linear_dataset("evaluated", 80, 0.0, &[1.0, -1.0], 0.0, 29)?;
    let mut teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    assert!(teacher.fit().is_some());

    let update = TrainingCadence::DailyToWeekly.authorise(
        UpdatePayload::Structure(TeacherForm::Linear {
            intercept: 0.0,
            coefficients: vec![3.0, 3.0],
        }),
        day(101),
        None,
        "a new functional form",
    )?;
    teacher.apply(&update)?;
    // A new function has not been measured. Inheriting the old diagnostics is
    // how an unreviewed model acquires an evaluation.
    assert!(
        teacher.fit().is_none(),
        "a replaced structure must not keep the previous fit's diagnostics"
    );
    Ok(())
}

#[test]
fn no_non_structural_update_can_change_what_the_model_is() -> Result<()> {
    let data = linear_dataset("stable", 80, 0.0, &[1.0, -1.0], 0.05, 31)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    let digest = teacher.structure_digest();
    let probe = [0.4, -0.6];
    let baseline = teacher.predict(&probe)?;

    for scope in ALL_SCOPES.into_iter().filter(|s| !s.changes_structure()) {
        let mut copy = teacher.clone();
        let payload = match scope {
            // Sized for this model rather than for the one-feature fixture.
            UpdateScope::Weights => UpdatePayload::Weights(vec![9.0, 9.0]),
            other => payload_of(other),
        };
        let update = scope.required_cadence().authorise(
            payload,
            day(101),
            None,
            "a non-structural update",
        )?;
        copy.apply(&update)?;
        assert_eq!(
            copy.structure_digest(),
            digest,
            "{} changed the model's shape",
            scope.as_str()
        );
    }

    // Weights are still allowed to change what it *says*, which is the whole
    // point of separating the two.
    let mut retuned = teacher.clone();
    let update = TrainingCadence::Millisecond.authorise(
        UpdatePayload::Weights(vec![9.0, 9.0]),
        day(101),
        None,
        "a fast retune",
    )?;
    retuned.apply(&update)?;
    assert!(!approx_eq(retuned.predict(&probe)?, baseline, 1e-9));
    Ok(())
}

#[test]
fn a_weights_update_of_the_wrong_width_is_refused_at_every_cadence() -> Result<()> {
    let data = linear_dataset("two-wide", 80, 0.0, &[1.0, -1.0], 0.05, 37)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;

    for cadence in ALL_CADENCES {
        let mut copy = teacher.clone();
        // The cadence check passes — this *is* a weights update — and the
        // second, independent guard is what catches it. Changing how many
        // coefficients a model has is a structural change wearing a weights
        // update's clothes, and the slowest cadence does not excuse it either.
        let update = cadence.authorise(
            UpdatePayload::Weights(vec![1.0, 2.0, 3.0]),
            day(101),
            None,
            "three weights for a two-coefficient model",
        )?;
        let error = copy
            .apply(&update)
            .expect_err("a mis-sized weights update must be refused");
        assert_eq!(error.code(), "invalid");
        assert_eq!(copy, teacher, "a refused update must leave the model alone");
    }
    Ok(())
}

#[test]
fn an_update_arriving_faster_than_its_cadence_is_refused() {
    for cadence in ALL_CADENCES {
        let previous = day(200);
        let floor = cadence.minimum_interval();

        let on_time = cadence.authorise(
            UpdatePayload::Weights(vec![1.0]),
            previous.saturating_add(floor),
            Some(previous),
            "exactly at the floor",
        );
        assert!(
            on_time.is_ok(),
            "{} should accept an update exactly one interval later",
            cadence.as_str()
        );

        let too_soon = cadence.authorise(
            UpdatePayload::Weights(vec![1.0]),
            previous
                .saturating_add(floor)
                .saturating_sub(Duration::from_nanos(1)),
            Some(previous),
            "one nanosecond early",
        );
        let error = too_soon.expect_err("an update faster than its cadence is not at that cadence");
        assert_eq!(error.code(), "denied");

        let backdated = cadence.authorise(
            UpdatePayload::Weights(vec![1.0]),
            previous.saturating_sub(Duration::from_nanos(1)),
            Some(previous),
            "dated before the update it follows",
        );
        assert!(
            backdated.is_err(),
            "{} accepted an update dated before the previous one",
            cadence.as_str()
        );
    }
}

#[test]
fn a_cadence_is_overdue_only_past_its_own_ceiling() {
    for cadence in ALL_CADENCES {
        let last = day(200);
        let ceiling = cadence.maximum_interval();
        assert!(
            !cadence.is_overdue(last, last.saturating_add(ceiling)),
            "{} is not overdue at exactly its ceiling",
            cadence.as_str()
        );
        assert!(
            cadence.is_overdue(
                last,
                last.saturating_add(ceiling)
                    .saturating_add(Duration::from_nanos(1))
            ),
            "{} should be overdue one nanosecond past its ceiling",
            cadence.as_str()
        );
        // Being early is not being late. A backdated update is a different
        // complaint, and `authorise` is where it is made.
        assert!(!cadence.is_overdue(last, last.saturating_sub(ceiling)));
        // The floor is never above the ceiling, or no update could ever be
        // both timely and on time.
        assert!(cadence.minimum_interval() <= ceiling);
    }
}

#[test]
fn a_calibration_moves_the_output_without_touching_the_function() -> Result<()> {
    let data = linear_dataset("calibrated", 80, 0.0, &[1.0, -1.0], 0.0, 43)?;
    let mut teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    let probe = [0.4, -0.6];
    let raw = teacher.predict(&probe)?;
    assert!(teacher.calibration().is_identity());

    let update = TrainingCadence::SecondsToMinutes.authorise(
        UpdatePayload::Calibration {
            scale: 2.0,
            offset: 0.5,
        },
        day(101),
        None,
        "recalibrating onto the decision layer's scale",
    )?;
    teacher.apply(&update)?;
    assert!(approx_eq(teacher.predict(&probe)?, 2.0 * raw + 0.5, 1e-12));
    assert_eq!(
        teacher.calibration(),
        Calibration {
            scale: 2.0,
            offset: 0.5
        }
    );
    // Calibration is not refitting: the diagnostics still describe the same
    // function, so they are still the diagnostics of this model.
    assert!(teacher.fit().is_some());

    let non_finite = TrainingCadence::SecondsToMinutes.authorise(
        UpdatePayload::Calibration {
            scale: f64::NAN,
            offset: 0.0,
        },
        day(102),
        None,
        "a broken calibration",
    )?;
    assert!(teacher.apply(&non_finite).is_err());
    Ok(())
}

// --- distillation -----------------------------------------------------------

#[test]
fn a_student_is_fitted_to_its_teacher_and_never_to_the_labels() -> Result<()> {
    let training = humped_dataset("teacher-training", 400, 61)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;

    // Two probe sets with identical features and times, and targets that could
    // not be more different. If the student were fitted to the observed labels
    // rather than to the teacher's outputs, these two would not agree.
    let honest = humped_dataset("probe", 300, 67)?;
    let inverted = honest.with_targets(honest.targets().iter().map(|t| -100.0 * t).collect())?;

    let from_honest = distil(&teacher, &honest, StudentForm::shallow_tree(), 0.0)?;
    let from_inverted = distil(&teacher, &inverted, StudentForm::shallow_tree(), 0.0)?;

    assert_eq!(
        from_honest.student().digest(),
        from_inverted.student().digest(),
        "the student depends on the probe's labels, so it was not distilled"
    );
    assert!(approx_eq(
        from_honest.fidelity().agreement_r2,
        from_inverted.fidelity().agreement_r2,
        0.0
    ));
    Ok(())
}

#[test]
fn a_linear_teacher_distils_into_a_faithful_linear_student() -> Result<()> {
    let training = linear_dataset("linear-teacher", 300, 0.25, &[1.5, -0.75], 0.05, 71)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let probe = linear_dataset("linear-probe", 200, 0.25, &[1.5, -0.75], 0.05, 73)?;

    let distillation = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;
    let report = distillation.fidelity();
    assert_eq!(report.probe_samples, probe.len());
    assert!(report.agreement_r2 > 0.9999, "{}", report.summarise());
    assert!(report.rank_correlation > 0.999, "{}", report.summarise());
    assert!(report.decision_agreement > 0.98, "{}", report.summarise());
    assert!(report.maximum_absolute_gap < 1e-6, "{}", report.summarise());

    let student = distillation.approved_student(&FidelityPolicy::default())?;
    assert_eq!(student.arity(), teacher.arity());
    assert!(matches!(student.form(), ModelForm::Linear { .. }));
    // The cost is a property of the value, which is what makes it admissible
    // inside a latency budget at all.
    assert_eq!(student.cost(), report.student_cost);
    Ok(())
}

/// ADR 0149 decision 17. The cell applies a model's calibration after its raw
/// score, so a student that fitted the teacher's *calibrated* outputs and also
/// shipped the calibration would apply it twice, and one that dropped it would
/// ship a teacher's raw scale. The student of a calibrated teacher fits the raw
/// scores and carries the calibration; the student of an uncalibrated one
/// carries none, so its digest is the one it had before the field existed.
/// Mutation: drop the `with_calibration` call in `distil` (the carried
/// calibration is lost) or fit the calibrated outputs (it is applied twice).
#[test]
fn a_student_of_a_calibrated_teacher_carries_its_calibration_and_one_of_an_uncalibrated_teacher_carries_none()
-> Result<()> {
    let data = linear_dataset("calibrated-teacher", 300, 0.25, &[1.5, -0.75], 0.05, 91)?;
    let probe = linear_dataset("calibrated-probe", 200, 0.25, &[1.5, -0.75], 0.05, 93)?;
    let mut teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &data)?;
    assert!(teacher.calibration().is_identity(), "premise: uncalibrated");

    let plain = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;
    assert_eq!(plain.student().calibration(), None);

    let update = TrainingCadence::SecondsToMinutes.authorise(
        UpdatePayload::Calibration {
            scale: 2.0,
            offset: 0.5,
        },
        day(101),
        None,
        "recalibrating onto the decision layer's scale",
    )?;
    teacher.apply(&update)?;
    assert!(!teacher.calibration().is_identity(), "premise: calibrated");

    let distillation = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;
    let student = distillation.student();
    let carried = student.calibration().expect("the calibration is carried");
    assert!(approx_eq(carried.scale, 2.0, 1e-12) && approx_eq(carried.offset, 0.5, 1e-12));
    assert_ne!(student.digest(), plain.student().digest());
    // Applied once: the student evaluates to the teacher's calibrated output.
    for row in probe.rows().iter().take(20) {
        let want = teacher.predict(row)?;
        let got = student.evaluate(row)?;
        assert!(approx_eq(got, want, 1e-6), "{got} != {want}");
    }
    assert!(distillation.fidelity().maximum_absolute_gap < 1e-6);
    Ok(())
}

#[test]
fn decision_agreement_is_measured_at_the_threshold_it_was_given() -> Result<()> {
    let training = linear_dataset("threshold", 300, 0.0, &[1.0, 0.0], 0.02, 79)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let probe = linear_dataset("threshold-probe", 200, 0.0, &[1.0, 0.0], 0.02, 83)?;

    let outputs = teacher.predict_all(&probe)?;
    let far_above = outputs.iter().cloned().fold(f64::NEG_INFINITY, f64::max) + 10.0;

    let at_zero = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;
    let above_everything = distil(
        &teacher,
        &probe,
        StudentForm::Linear { ridge: 0.0 },
        far_above,
    )?;

    // Every probe row sits below a threshold nothing reaches, so teacher and
    // student agree on all of them — a different number from the same models
    // at zero, which is the point: agreement is only meaningful at the
    // threshold the strategy will actually use.
    assert!(above_everything.fidelity().decision_agreement >= 1.0);
    assert!(approx_eq(
        above_everything.fidelity().decision_threshold,
        far_above,
        0.0
    ));
    assert!(at_zero.fidelity().decision_agreement <= 1.0);
    // The student is the same either way; only the measurement moved.
    assert_eq!(
        at_zero.student().digest(),
        above_everything.student().digest()
    );
    Ok(())
}

#[test]
fn a_student_too_expensive_for_the_hot_path_is_refused_by_name() -> Result<()> {
    let training = humped_dataset("costly", 400, 89)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("costly-probe", 300, 97)?;
    let distillation = distil(&teacher, &probe, StudentForm::shallow_tree(), 0.0)?;

    let budget = FidelityPolicy {
        maximum_student_cost: 1,
        ..FidelityPolicy::default()
    };
    assert!(!distillation.is_promotable(&budget));
    let error = distillation
        .approved_student(&budget)
        .expect_err("a student over budget must not be handed out");
    assert_eq!(error.code(), "denied");
    assert!(
        error.message().contains("step(s)"),
        "the refusal must name the budget it broke: {}",
        error.message()
    );

    // The same student under a policy it meets is handed over, so the refusal
    // above is the policy talking and not a broken distillation.
    let generous = FidelityPolicy {
        minimum_agreement_r2: -1.0,
        minimum_rank_correlation: -1.0,
        minimum_decision_agreement: 0.0,
        minimum_probe_samples: 1,
        ..FidelityPolicy::default()
    };
    assert!(distillation.approved_student(&generous).is_ok());
    Ok(())
}

#[test]
fn a_fidelity_measured_on_too_little_data_is_not_a_measurement() -> Result<()> {
    let training = linear_dataset("small-probe", 200, 0.0, &[1.0, 1.0], 0.01, 101)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let probe = linear_dataset("tiny", 20, 0.0, &[1.0, 1.0], 0.01, 103)?;
    let distillation = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;

    // The student is a near-perfect copy, and it still may not stand in: the
    // gap was measured on twenty rows.
    assert!(distillation.fidelity().agreement_r2 > 0.999);
    assert!(!distillation.is_promotable(&FidelityPolicy::default()));
    let error = distillation
        .approved_student(&FidelityPolicy::default())
        .expect_err("twenty rows do not measure a fidelity");
    assert!(error.message().contains("20 row(s)"), "{}", error.message());
    Ok(())
}

#[test]
fn a_faithful_copy_of_an_unevaluated_teacher_is_still_unevaluated() -> Result<()> {
    let training = linear_dataset("swapped", 300, 0.0, &[1.0, -1.0], 0.01, 107)?;
    let mut teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let probe = linear_dataset("swapped-probe", 200, 0.0, &[1.0, -1.0], 0.01, 109)?;

    let update = TrainingCadence::DailyToWeekly.authorise(
        UpdatePayload::Structure(TeacherForm::Linear {
            intercept: 0.0,
            coefficients: vec![4.0, 4.0],
        }),
        day(101),
        None,
        "a form nobody has measured",
    )?;
    teacher.apply(&update)?;

    let distillation = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;
    // The distillation itself is perfect — the student copies the teacher
    // exactly — and that is precisely the trap. Fidelity to an unevaluated
    // function is not evidence about the function.
    assert!(distillation.fidelity().agreement_r2 > 0.9999);
    assert!(!distillation.teacher_was_evaluated());
    let error = distillation
        .approved_student(&FidelityPolicy::default())
        .expect_err("a copy of an unevaluated model must not be promotable");
    assert_eq!(error.code(), "denied");
    assert!(
        error.message().contains("no measured fit"),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn a_probe_set_of_the_wrong_shape_is_refused() -> Result<()> {
    let training = linear_dataset("shape", 200, 0.0, &[1.0, -1.0], 0.01, 113)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let wrong_arity = linear_dataset("three-wide", 200, 0.0, &[1.0, -1.0, 0.5], 0.01, 127)?;

    let error = distil(
        &teacher,
        &wrong_arity,
        StudentForm::Linear { ridge: 0.0 },
        0.0,
    )
    .expect_err("a probe set of a different width is not a probe set");
    assert_eq!(error.code(), "invalid");

    let probe = linear_dataset("right-width", 200, 0.0, &[1.0, -1.0], 0.01, 131)?;
    assert!(
        distil(
            &teacher,
            &probe,
            StudentForm::Linear { ridge: 0.0 },
            f64::NAN
        )
        .is_err(),
        "a non-finite decision threshold measures nothing"
    );
    Ok(())
}

#[test]
fn a_distilled_tree_is_bounded_and_evaluable_everywhere() -> Result<()> {
    let training = humped_dataset("tree-teacher", 500, 137)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("tree-probe", 400, 139)?;
    let distillation = distil(
        &teacher,
        &probe,
        StudentForm::Tree {
            max_depth: 3,
            min_samples_leaf: 20,
            candidate_splits: 24,
        },
        0.0,
    )?;
    let student = distillation.student();

    // A depth-three tree has at most fifteen nodes, and the cost is the node
    // count — that bound is what a latency budget is charged against.
    assert!(student.cost() <= 15, "cost {}", student.cost());
    assert!(matches!(student.form(), ModelForm::Tree { .. }));

    // Every descent terminates. The `DistilledModel::tree` constructor only
    // accepts forward-pointing branches, so this is really a check that the
    // grower produced a tree that constructor would accept — it did, or
    // `distil` would have failed above.
    for row in probe.rows() {
        let value = student.evaluate(row)?;
        assert!(value.is_finite());
    }
    // The distillation is a real fit, not a constant.
    assert!(distillation.fidelity().agreement_r2 > 0.5);
    Ok(())
}

/// The depth a tree student is asked for bounds its worst-case cost on data
/// that would grow well past it (R12-MODEL-9009): the cost a reflex latency
/// budget is charged is the node count, and a depth-three tree has at most
/// fifteen nodes whatever the teacher looks like.
///
/// `a_distilled_tree_is_bounded_and_evaluable_everywhere` above asserts the
/// same fifteen and does not prove it. Its teacher is one hump, which a tree
/// fits in a handful of splits and then stops on its own, so removing the
/// depth test from the grower left that test green (mutation run
/// 2026-12-04). This one asserts its premise first: the same teacher and
/// probe distilled at depth six grow past fifteen nodes, so at depth three
/// it is the bound that stops the tree and not the data.
///
/// Mutation: drop `depth >= max_depth ||` from `grow` in `distill.rs`. The
/// depth-three student is the deep one and the cost assertion fails.
#[test]
fn a_tree_students_depth_bounds_its_cost_on_data_that_would_grow_past_it() -> Result<()> {
    let training = linear_dataset("slope-teacher", 800, 0.0, &[1.0, -0.5], 0.01, 331)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = linear_dataset("slope-probe", 800, 0.0, &[1.0, -0.5], 0.01, 337)?;
    let tree = |max_depth: usize| {
        distil(
            &teacher,
            &probe,
            StudentForm::Tree {
                max_depth,
                min_samples_leaf: 5,
                candidate_splits: 24,
            },
            0.0,
        )
    };
    let deep = tree(6)?;
    assert!(
        deep.student().cost() > 15,
        "premise: allowed six levels this teacher grows past fifteen nodes, so depth three is \
         a bound and not a description: cost {}",
        deep.student().cost()
    );
    let shallow = tree(3)?;
    assert!(
        shallow.student().cost() <= 15,
        "a depth-three tree costs at most fifteen nodes: cost {}",
        shallow.student().cost()
    );
    assert!(
        shallow.student().cost() < deep.student().cost(),
        "the bound cut the tree it was given"
    );
    Ok(())
}

#[test]
fn a_tree_student_refuses_a_zero_minimum_leaf_or_zero_candidate_splits_rather_than_defaulting_them()
-> Result<()> {
    // The same defect as on the boosted teacher, on the distillation side: a
    // caller who names zero for either field must be told so, not handed a
    // student fitted as though it had asked for one leaf or two candidates.
    let training = humped_dataset("tree-zero-teacher", 500, 223)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("tree-zero-probe", 400, 227)?;

    let error = distil(
        &teacher,
        &probe,
        StudentForm::Tree {
            max_depth: 3,
            min_samples_leaf: 0,
            candidate_splits: 24,
        },
        0.0,
    )
    .expect_err("a minimum leaf size of zero must be refused, not 1");
    assert_eq!(error.code(), "invalid");
    assert!(
        error.message().contains("leaf"),
        "the refusal must name what was wrong: {}",
        error.message()
    );

    let error = distil(
        &teacher,
        &probe,
        StudentForm::Tree {
            max_depth: 3,
            min_samples_leaf: 20,
            candidate_splits: 0,
        },
        0.0,
    )
    .expect_err("zero candidate splits must be refused, not silently raised to two");
    assert_eq!(error.code(), "invalid");
    assert!(
        error.message().contains("candidate"),
        "the refusal must name what was wrong: {}",
        error.message()
    );

    // A genuine one-candidate tree is accepted, not folded into the same
    // refusal as zero.
    assert!(
        distil(
            &teacher,
            &probe,
            StudentForm::Tree {
                max_depth: 3,
                min_samples_leaf: 20,
                candidate_splits: 1,
            },
            0.0,
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn a_distillation_carries_the_provenance_of_both_ends() -> Result<()> {
    let training = linear_dataset("provenance", 200, 0.0, &[1.0, 1.0], 0.01, 149)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let probe = linear_dataset("provenance-probe", 200, 0.0, &[1.0, 1.0], 0.01, 151)?;
    let distillation = distil(&teacher, &probe, StudentForm::Linear { ridge: 0.0 }, 0.0)?;

    assert_eq!(distillation.teacher_reference(), teacher.reference());
    assert_eq!(distillation.teacher_dataset(), training.name());
    assert_eq!(distillation.probe_dataset(), probe.name());
    assert!(distillation.student().name().contains(&teacher.reference()));

    // A distillation serialises, so the record of what was measured outlives
    // the process that measured it.
    let encoded = serde_json::to_string(&distillation).expect("a distillation must serialise");
    let seen: serde_json::Value = serde_json::from_str(&encoded).expect("valid json");
    assert!(seen.get("fidelity").is_some());
    Ok(())
}

// --- the provider port ------------------------------------------------------

#[test]
fn a_job_produces_no_artifact_until_it_has_actually_run() -> Result<()> {
    let data = humped_dataset("job-data", 300, 157)?;
    let mut provider = LocalTrainingProvider::new(0xA11CE);
    let submitted = provider.submit(spec("queued-model", ModelFamily::boosted()), &data, day(1))?;

    assert_eq!(submitted.state, JobState::Queued);
    assert_eq!(submitted.rows, data.len());
    assert_eq!(submitted.provider, "local-trainer");
    // Nothing has run. A caller written against a queueing provider must not
    // be able to read a model out of a job that has not started.
    assert!(provider.artifact(&submitted.id).is_err());

    let running = provider.poll(&submitted.id, day(2))?;
    assert_eq!(running.state, JobState::Running);
    assert!(provider.artifact(&submitted.id).is_err());

    let done = provider.poll(&submitted.id, day(3))?;
    assert_eq!(done.state, JobState::Succeeded);
    let artifact = provider.artifact(&submitted.id)?;
    assert_eq!(artifact.job, submitted.id);
    assert_eq!(artifact.rows, data.len());
    assert_eq!(artifact.dataset, data.name());
    // Every timestamp is one the caller passed in.
    assert_eq!(artifact.produced_at, day(3));
    assert_eq!(done.submitted_at, day(1));
    assert_eq!(done.updated_at, day(3));
    Ok(())
}

#[test]
fn a_terminal_job_stops_moving() -> Result<()> {
    let data = humped_dataset("terminal", 300, 163)?;
    let mut provider = LocalTrainingProvider::new(7);
    let job = provider.submit(
        spec("terminal-model", ModelFamily::boosted()),
        &data,
        day(1),
    )?;
    provider.poll(&job.id, day(2))?;
    let finished = provider.poll(&job.id, day(3))?;
    assert!(finished.state.is_terminal());

    let again = provider.poll(&job.id, day(9))?;
    assert_eq!(again.state, JobState::Succeeded);
    assert_eq!(
        again.updated_at,
        day(3),
        "polling a finished job must not restamp it"
    );
    let error = provider
        .cancel(&job.id, day(9))
        .expect_err("a finished job cannot be cancelled");
    assert_eq!(error.code(), "denied");
    Ok(())
}

#[test]
fn a_cancelled_job_yields_no_model() -> Result<()> {
    let data = humped_dataset("cancelled", 300, 167)?;
    let mut provider = LocalTrainingProvider::new(11);
    let job = provider.submit(
        spec("cancelled-model", ModelFamily::boosted()),
        &data,
        day(1),
    )?;
    let cancelled = provider.cancel(&job.id, day(2))?;
    assert!(matches!(cancelled.state, JobState::Cancelled(_)));

    // And polling does not quietly restart it.
    let polled = provider.poll(&job.id, day(3))?;
    assert!(matches!(polled.state, JobState::Cancelled(_)));
    assert!(provider.artifact(&job.id).is_err());
    Ok(())
}

#[test]
fn a_failed_fit_is_reported_as_a_failure_and_not_as_a_model() -> Result<()> {
    // Eight features and eight rows: after the holdout, six observations for
    // eight coefficients. The fit cannot be determined, and the job has to say
    // so rather than produce something.
    let data = linear_dataset("undetermined", 8, 0.0, &[1.0; 8], 0.0, 173)?;
    let mut provider = LocalTrainingProvider::new(13);
    let job = provider.submit(
        spec("doomed", ModelFamily::Linear { ridge: 0.0 }),
        &data,
        day(1),
    )?;
    provider.poll(&job.id, day(2))?;
    let failed = provider.poll(&job.id, day(3))?;
    assert!(matches!(failed.state, JobState::Failed(_)));
    assert!(!failed.state.produced_an_artifact());
    assert!(provider.artifact(&job.id).is_err());

    let error = run_to_completion(
        &mut provider,
        spec("doomed-again", ModelFamily::Linear { ridge: 0.0 }),
        &data,
        day(1),
        8,
    )
    .expect_err("a failing fit must not return an artifact");
    assert!(error.message().contains("failed"), "{}", error.message());
    // The trainer's own reason reaches the caller, rather than "failed" with
    // nothing to act on (R12-FINOPS-10139, where the deep brain's fits now
    // come through this call).
    let JobState::Failed(reason) = &failed.state else {
        panic!("premise: the job failed");
    };
    assert!(!reason.is_empty(), "premise: the trainer gave a reason");
    assert!(
        error.message().ends_with(&format!(": {reason}")),
        "{}",
        error.message()
    );
    Ok(())
}

#[test]
fn running_to_completion_is_bounded() -> Result<()> {
    let data = humped_dataset("bounded", 300, 179)?;
    let mut provider = LocalTrainingProvider::new(17);

    let timed_out = run_to_completion(
        &mut provider,
        spec("impatient", ModelFamily::boosted()),
        &data,
        day(1),
        1,
    )
    .expect_err("one poll is not enough for a provider that queues");
    assert_eq!(timed_out.code(), "timeout");

    let artifact = run_to_completion(
        &mut provider,
        spec("patient", ModelFamily::boosted()),
        &data,
        day(1),
        8,
    )?;
    assert_eq!(artifact.rows, data.len());
    assert!(artifact.teacher.fit().is_some());
    assert_eq!(provider.job_count(), 2);
    Ok(())
}

#[test]
fn job_identifiers_come_from_the_seed_and_not_from_the_environment() -> Result<()> {
    let data = humped_dataset("ids", 200, 181)?;
    let ids_for = |seed: u64| -> Result<Vec<String>> {
        let mut provider = LocalTrainingProvider::new(seed);
        let mut out = Vec::new();
        for index in 0..3 {
            let job = provider.submit(
                spec("identified", ModelFamily::boosted()),
                &data,
                day(index),
            )?;
            out.push(job.id.as_str().to_string());
        }
        Ok(out)
    };

    assert_eq!(ids_for(0x5EED)?, ids_for(0x5EED)?);
    assert_ne!(ids_for(0x5EED)?, ids_for(0x5EEE)?);
    Ok(())
}

#[test]
fn a_job_specification_is_validated_before_anything_is_queued() -> Result<()> {
    let data = humped_dataset("validated", 200, 191)?;
    let mut provider = LocalTrainingProvider::new(19);

    let unowned = TrainingSpec::new("nameless", "v1", "  ", "fixture", ModelFamily::boosted());
    let error = provider
        .submit(unowned, &data, day(1))
        .expect_err("a model nobody owns cannot be retired by anyone either");
    assert!(error.message().contains("owner"), "{}", error.message());
    assert_eq!(provider.job_count(), 0, "a refused job must not be queued");

    let bad_holdout = spec("odd-holdout", ModelFamily::boosted()).with_holdout(1.5);
    assert!(provider.submit(bad_holdout, &data, day(1)).is_err());
    assert_eq!(provider.job_count(), 0);
    Ok(())
}

#[test]
fn the_label_horizon_is_never_zero() {
    for horizon in [
        Horizon::Intraday,
        Horizon::ShortTerm,
        Horizon::MediumTerm,
        Horizon::LongTerm,
    ] {
        let configured = spec("horizoned", ModelFamily::boosted()).with_horizon(horizon);
        // A label spanning no time at all is a label computed from data the
        // decision could not have had, so the purge width a caller derives
        // from this can never be nothing.
        assert!(configured.label_horizon() >= 1);
        assert!(configured.label_horizon() as f64 >= horizon.typical_holding_days());
    }
}

#[test]
fn a_job_record_survives_serialization() -> Result<()> {
    let data = humped_dataset("serialised", 200, 193)?;
    let mut provider = LocalTrainingProvider::new(23);
    let job = provider.submit(
        spec("serialised-model", ModelFamily::boosted())
            .with_cadence(TrainingCadence::Hourly)
            .with_purpose("a record of what was asked for"),
        &data,
        day(1),
    )?;
    let encoded = serde_json::to_string(&job).expect("a job must serialise");
    let decoded: qip_training::job::TrainingJob =
        serde_json::from_str(&encoded).expect("and deserialise");
    assert_eq!(decoded, job);
    Ok(())
}

// --- the Vertex AI port -----------------------------------------------------

#[test]
fn vertex_is_unavailable_even_when_everything_configurable_is_configured() {
    let provider = VertexAiProvider::with_credentials(vertex_config(), true);
    // The config is complete and the credentials are asserted present. The
    // transport still does not exist in this build, and the port says so
    // rather than answering as though it might work.
    assert!(!provider.is_available());
    let missing = provider.missing();
    assert_eq!(
        missing.len(),
        1,
        "only the transport should be outstanding: {missing:?}"
    );
    assert!(missing[0].contains("HTTPS transport"), "{}", missing[0]);
}

#[test]
fn an_unconfigured_vertex_deployment_is_told_every_missing_piece() {
    let empty = VertexAiConfig {
        project_id: String::new(),
        region: String::new(),
        staging_bucket: "s3://wrong-cloud".to_string(),
        workload: VertexWorkload::AutoMl {
            objective: String::new(),
            target_column: String::new(),
            budget_node_hours: 0,
        },
        workload_identity: WorkloadIdentityBinding {
            kubernetes_service_account: String::new(),
            google_service_account: String::new(),
            roles: Vec::new(),
        },
    };
    let provider = VertexAiProvider::new(empty);
    let missing = provider.missing();
    // A deployment holding four of the seven is still not a deployment that
    // can train a model, so the list is itemised rather than summarised.
    assert_eq!(missing.len(), 7, "{missing:?}");
    let text = provider.requirement();
    for fragment in [
        "project id",
        "region",
        "gs://",
        "workload",
        "workload-identity",
        "Application Default Credentials",
        "HTTPS transport",
    ] {
        assert!(
            text.contains(fragment),
            "requirement omits {fragment}: {text}"
        );
    }
    // And it says what happens instead, without dressing it up as equivalent.
    assert!(text.contains("not a substitute"), "{text}");
}

#[test]
fn vertex_refuses_every_call_rather_than_pretending_to_train() -> Result<()> {
    let data = humped_dataset("vertex-data", 200, 197)?;
    let mut provider = VertexAiProvider::with_credentials(vertex_config(), true);
    let job_id = LocalTrainingProvider::new(29)
        .submit(spec("borrowed-id", ModelFamily::boosted()), &data, day(1))?
        .id;

    for error in [
        provider
            .submit(spec("would-be", ModelFamily::boosted()), &data, day(1))
            .expect_err("submit"),
        provider.poll(&job_id, day(2)).expect_err("poll"),
        provider.artifact(&job_id).expect_err("artifact"),
        provider.cancel(&job_id, day(2)).expect_err("cancel"),
    ] {
        assert_eq!(
            error.code(),
            "unavailable",
            "a missing dependency is not an invalid request"
        );
        assert!(
            error.message().contains("HTTPS transport"),
            "the refusal must name the missing prerequisite: {}",
            error.message()
        );
    }
    Ok(())
}

#[test]
fn a_caller_written_against_the_port_gets_the_same_refusal() -> Result<()> {
    let data = humped_dataset("port", 200, 199)?;
    let mut vertex = VertexAiProvider::with_credentials(vertex_config(), true);

    // Through the trait object, which is how everything downstream holds it.
    // `requirement` is reachable both as an inherent method and through the
    // trait's default, and the trait impl must reach the real text rather
    // than an empty string or itself.
    let as_port: &dyn TrainingProvider = &vertex;
    assert_eq!(as_port.name(), "vertex-ai");
    assert!(!as_port.is_available());
    assert!(as_port.requirement().contains("HTTPS transport"));

    let error = run_to_completion(
        &mut vertex,
        spec("never-ran", ModelFamily::boosted()),
        &data,
        day(1),
        8,
    )
    .expect_err("an unavailable provider must not fall back to a local fit");
    assert_eq!(error.code(), "unavailable");

    // A provider that *is* available answers the identical call. The port is
    // the only thing the caller knows about either of them.
    let mut local = LocalTrainingProvider::new(31);
    let available: &dyn TrainingProvider = &local;
    assert!(available.is_available());
    assert!(available.requirement().is_empty());
    let artifact = run_to_completion(
        &mut local,
        spec("did-run", ModelFamily::boosted()),
        &data,
        day(1),
        8,
    )?;
    assert_eq!(artifact.rows, data.len());
    Ok(())
}

#[test]
fn a_vertex_request_describes_itself_completely_enough_to_be_reviewed() {
    let config = vertex_config();
    let described = config.workload.describe();
    assert!(described.contains("n1-standard-8"), "{described}");
    assert!(
        described.contains("trainers/teacher:2025-08"),
        "{described}"
    );

    let automl = VertexWorkload::AutoMl {
        objective: "regression".to_string(),
        target_column: "forward_return_5d".to_string(),
        budget_node_hours: 12,
    };
    let described = automl.describe();
    for fragment in ["regression", "forward_return_5d", "12 node-hour"] {
        assert!(described.contains(fragment), "{described}");
    }

    // The request round-trips, so a review can be held over the exact bytes a
    // deployment would send if the transport existed.
    let encoded = serde_json::to_string(&config).expect("a request must serialise");
    let decoded: VertexAiConfig = serde_json::from_str(&encoded).expect("and deserialise");
    assert_eq!(decoded, config);
}

// --- the shape of the crate's own guarantees --------------------------------

#[test]
fn a_distillation_only_exists_with_its_fidelity_already_measured() -> Result<()> {
    // There is no constructor but `distil`, and `distil` measures before it
    // returns. The runtime half of that claim is that every `Distillation`
    // reachable in this test suite carries a report over the probe it names.
    let training = humped_dataset("measured", 400, 211)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("measured-probe", 250, 223)?;

    for form in [
        StudentForm::Linear { ridge: 0.0 },
        StudentForm::Linear { ridge: 1.0 },
        StudentForm::shallow_tree(),
    ] {
        let distillation: Distillation = distil(&teacher, &probe, form, 0.0)?;
        let report = distillation.fidelity();
        assert_eq!(report.probe_samples, probe.len());
        assert_eq!(distillation.form(), form);
        assert!(report.mean_absolute_gap >= 0.0);
        assert!(report.maximum_absolute_gap >= report.mean_absolute_gap);
        assert!(report.decision_agreement >= 0.0 && report.decision_agreement <= 1.0);
        assert!(report.student_cost > 0);
    }
    Ok(())
}

/// R12-FINOPS-9188: every job spec carries its queue, capacity and priority;
/// a critical retraining on Spot capacity is refused by the spec itself (so
/// by the in-tree trainer as well as by any provider), and a provider holding
/// queue quotas refuses the submit that would exceed one.
///
/// Mutation: drop the Spot-and-critical arm of `JobScheduling::validate` — the
/// trainer fits the critical Spot job and the first refusal assertion fails.
/// Mutation: count only `Running` jobs against the quota in
/// `LocalTrainingProvider::submit` — the second queued job is admitted.
#[test]
fn a_job_spec_carries_its_queue_and_capacity_and_a_critical_spot_job_or_a_full_queue_is_refused()
-> Result<()> {
    let data = noise_dataset("fixture", 40, 2, 11)?;
    let default = spec("fixture-model", ModelFamily::Linear { ridge: 1e-6 });
    // Premise: the default placement is stated, not absent, and fits.
    assert_eq!(default.scheduling.queue, "research");
    assert_eq!(default.scheduling.capacity, Capacity::OnDemand);
    assert!(
        LocalTrainer::new()
            .fit(&default, &data, fitted_at())
            .is_ok()
    );

    let interruptible = default.clone().with_scheduling(JobScheduling {
        queue: "research".to_string(),
        capacity: Capacity::Spot,
        priority: JobPriority::Standard,
    });
    assert!(
        LocalTrainer::new()
            .fit(&interruptible, &data, fitted_at())
            .is_ok(),
        "a standard job may run on Spot"
    );
    let critical_spot = default.clone().with_scheduling(JobScheduling {
        priority: JobPriority::Critical,
        ..interruptible.scheduling.clone()
    });
    let refused = LocalTrainer::new()
        .fit(&critical_spot, &data, fitted_at())
        .expect_err("a critical retraining was fitted on Spot capacity");
    assert_eq!(refused.code(), "invalid", "{}", refused.message());

    let mut provider =
        LocalTrainingProvider::new(7).with_quotas(QueueQuotas::new().with("research", 1));
    let first = provider.submit(default.clone(), &data, fitted_at())?;
    assert_eq!(
        first.state,
        JobState::Queued,
        "premise: one job fits a quota of one"
    );
    let full = provider
        .submit(default.clone(), &data, fitted_at())
        .expect_err("a second unfinished job was admitted to a queue of one");
    assert_eq!(full.code(), "denied", "{}", full.message());
    Ok(())
}

/// Two features that move together on every probe row (the second is the
/// first plus a little noise) and a target that is their small difference.
/// On the data, the difference stays inside a narrow band; at the edge of
/// the box the features span, pulled apart, it does not.
fn collinear_dataset(name: &str, rows_wanted: usize, seed: u64) -> Result<TrainingDataset> {
    let mut rng = Xoshiro256::seeded(seed);
    let mut rows = Vec::with_capacity(rows_wanted);
    let mut targets = Vec::with_capacity(rows_wanted);
    let mut times = Vec::with_capacity(rows_wanted);
    for index in 0..rows_wanted {
        let first = rng.uniform(-10.0, 10.0);
        let second = first + rng.uniform(-0.1, 0.1);
        targets.push(first - second);
        rows.push(vec![first, second]);
        times.push(day(index as i64));
    }
    TrainingDataset::new(name, names(2), rows, targets, times)
}

/// R12-REFLEX-6075: beside the step budget, a student is held to a
/// parameter-bytes budget and a failure-mode budget, and refused by name over
/// either.
///
/// Mutation: make `failure_modes` in `distill.rs` return 0 — the
/// extrapolating student is handed out and the first refusal fails.
/// Mutation: drop the `parameter_bytes` shortfall in
/// `FidelityPolicy::shortfalls` — the byte-budget refusal fails.
#[test]
fn a_student_over_its_memory_or_failure_mode_budget_is_refused_by_name() -> Result<()> {
    let relaxed = FidelityPolicy {
        minimum_agreement_r2: -1.0,
        minimum_rank_correlation: -1.0,
        minimum_decision_agreement: 0.0,
        minimum_probe_samples: 1,
        ..FidelityPolicy::default()
    };

    // Premise: an ordinary linear student passes every budget at defaults.
    let plain = linear_dataset("plain", 200, 0.5, &[1.0, -2.0], 0.05, 3)?;
    let plain_teacher = fit(ModelFamily::Linear { ridge: 1e-6 }, &plain)?;
    let plain_probe = linear_dataset("plain-probe", 120, 0.5, &[1.0, -2.0], 0.05, 5)?;
    let ordinary = distil(
        &plain_teacher,
        &plain_probe,
        StudentForm::Linear { ridge: 1e-9 },
        0.0,
    )?;
    assert_eq!(
        ordinary.fidelity().failure_modes,
        0,
        "{}",
        ordinary.fidelity().summarise()
    );
    assert!(ordinary.fidelity().parameter_bytes > 0);
    assert!(ordinary.approved_student(&relaxed).is_ok());

    // A student fitted where its inputs always move together extrapolates
    // off that line at the edge of the box: a failure mode, refused.
    let together = collinear_dataset("together", 300, 7)?;
    let teacher = fit(ModelFamily::Linear { ridge: 1e-9 }, &together)?;
    let probe = collinear_dataset("together-probe", 200, 9)?;
    let wild = distil(&teacher, &probe, StudentForm::Linear { ridge: 1e-9 }, 0.0)?;
    assert!(
        wild.fidelity().failure_modes > 0,
        "{}",
        wild.fidelity().summarise()
    );
    let refused = wild
        .approved_student(&relaxed)
        .expect_err("a student that fails at the edge of its inputs was handed out");
    assert!(
        refused.message().contains("bound input(s)"),
        "{}",
        refused.message()
    );

    // The byte budget, on the ordinary student.
    let tight = FidelityPolicy {
        maximum_parameter_bytes: 8,
        ..relaxed
    };
    let over = ordinary
        .approved_student(&tight)
        .expect_err("a student over its memory budget was handed out");
    assert!(
        over.message().contains("parameter byte(s)"),
        "{}",
        over.message()
    );
    Ok(())
}

// --- R12-MODEL-4006: a predictive interval with a coverage guarantee ---------

/// A fitted linear teacher's conformal interval, calibrated on one noisy draw,
/// covers about nine in ten realised values on a fresh draw from the same
/// process, and is not the trivial interval that covers everything.
///
/// Mutation: take the median calibration error instead of the
/// `⌈(n+1)(1−α)⌉`-th in `ConformalInterval::calibrate` — coverage falls to
/// about one half and the lower-bound assertion fails. Mutation: take the
/// largest error — the interval is far wider than the noise and the width
/// assertion fails.
#[test]
fn a_conformal_interval_covers_the_requested_share_of_fresh_outcomes() -> Result<()> {
    use qip_training::ConformalInterval;
    let sigma = 0.3;
    let training = linear_dataset("train", 400, 0.1, &[1.5, -0.75], sigma, 301)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let calibration = linear_dataset("calibration", 500, 0.1, &[1.5, -0.75], sigma, 302)?;
    let fresh = linear_dataset("fresh", 4_000, 0.1, &[1.5, -0.75], sigma, 303)?;

    let interval = ConformalInterval::calibrate(&teacher, &calibration, 0.1)?;
    assert_eq!(interval.calibration_rows(), 500);
    let predictions = teacher.predict_all(&fresh)?;
    let covered = predictions
        .iter()
        .zip(fresh.targets())
        .filter(|(prediction, target)| {
            let (low, high) = interval.around(**prediction);
            low <= **target && **target <= high
        })
        .count();
    let coverage = covered as f64 / fresh.len() as f64;
    assert!(
        coverage >= 0.87,
        "a 90% interval covered {coverage:.3} of fresh outcomes"
    );
    // Noise of sigma gives a 90% two-sided half-width near 1.645 sigma; an
    // interval several times that is covering by being useless.
    assert!(
        interval.half_width() < 2.2 * sigma,
        "the interval is {} wide either side for noise of {sigma}",
        interval.half_width()
    );
    assert!(interval.half_width() > 1.2 * sigma);
    Ok(())
}

#[test]
fn a_conformal_interval_is_refused_for_an_alpha_out_of_range_or_too_few_calibration_rows()
-> Result<()> {
    use qip_training::ConformalInterval;
    let training = linear_dataset("train", 200, 0.0, &[1.0, 0.0], 0.1, 311)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let calibration = linear_dataset("calibration", 30, 0.0, &[1.0, 0.0], 0.1, 312)?;
    assert!(
        ConformalInterval::calibrate(&teacher, &calibration, 0.1).is_ok(),
        "premise: 30 rows support a 90% interval (rank 28)"
    );
    for alpha in [0.0, 1.0, -0.1, 1.5, f64::NAN] {
        assert!(ConformalInterval::calibrate(&teacher, &calibration, alpha).is_err());
    }
    // 30 rows cannot support 99%: ceil(31 * 0.99) = 31 > 30.
    let refusal = ConformalInterval::calibrate(&teacher, &calibration, 0.01)
        .expect_err("30 rows cannot bound a 99% interval");
    assert!(
        refusal.message().contains("unbounded"),
        "{}",
        refusal.message()
    );
    Ok(())
}

/// Spearman correlation computed here from first principles, independent of
/// `qip_numerics::stats`, so the fidelity report is checked against an
/// arithmetic it did not share. A boosted teacher's outputs are piecewise
/// constant, so ties are the norm and share the mean of their positions.
fn independent_rank_correlation(x: &[f64], y: &[f64]) -> f64 {
    fn ranks(values: &[f64]) -> Vec<f64> {
        values
            .iter()
            .map(|v| {
                let below = values.iter().filter(|w| *w < v).count() as f64;
                let equal = values.iter().filter(|w| w.total_cmp(v).is_eq()).count() as f64;
                below + (equal + 1.0) / 2.0
            })
            .collect()
    }
    let (rx, ry) = (ranks(x), ranks(y));
    let n = rx.len() as f64;
    let (mx, my) = (rx.iter().sum::<f64>() / n, ry.iter().sum::<f64>() / n);
    let (mut cov, mut vx, mut vy) = (0.0, 0.0, 0.0);
    for (a, b) in rx.iter().zip(&ry) {
        cov += (a - mx) * (b - my);
        vx += (a - mx) * (a - mx);
        vy += (b - my) * (b - my);
    }
    cov / (vx * vy).sqrt()
}

/// R12-MODEL-4005: the fidelity a distillation reports is the gap that was
/// actually there, on every axis, for a student that is measurably imperfect.
///
/// The test this replaces only asserted properties a report of zeros also has
/// (gaps non-negative, agreement in [0, 1]), and AUDIT-4 overwrote
/// `measure_fidelity`'s result with a perfect report without any test in the
/// crate failing. A linear student cannot reproduce a boosted teacher of a
/// humped target, so its gap is real and nonzero; the test recomputes each
/// axis from the two models' own outputs and requires the report to match.
/// Mutations that fire: replace the report with a perfect one; drop the
/// absolute value from the gap; count disagreements instead of agreements;
/// compute R2 against zero instead of the teacher's mean.
#[test]
fn a_distillation_reports_the_gap_its_student_actually_has_on_every_axis() -> Result<()> {
    let training = humped_dataset("known-gap", 400, 131)?;
    let teacher = fit(ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("known-gap-probe", 300, 137)?;
    let threshold = 0.0;
    let distillation = distil(
        &teacher,
        &probe,
        StudentForm::Linear { ridge: 0.0 },
        threshold,
    )?;
    let report = distillation.fidelity();

    let teacher_out = teacher.predict_all(&probe)?;
    let student_out: Vec<f64> = probe
        .rows()
        .iter()
        .map(|row| distillation.student().evaluate(row))
        .collect::<Result<Vec<f64>>>()?;
    let n = teacher_out.len();
    assert_eq!(n, probe.len());
    assert_eq!(report.probe_samples, n);

    let gaps: Vec<f64> = teacher_out
        .iter()
        .zip(&student_out)
        .map(|(t, s)| (t - s).abs())
        .collect();
    let mean_gap = gaps.iter().sum::<f64>() / n as f64;
    let max_gap = gaps.iter().cloned().fold(0.0_f64, f64::max);
    let teacher_mean = teacher_out.iter().sum::<f64>() / n as f64;
    let residual: f64 = teacher_out
        .iter()
        .zip(&student_out)
        .map(|(t, s)| (t - s) * (t - s))
        .sum();
    let total: f64 = teacher_out
        .iter()
        .map(|t| (t - teacher_mean) * (t - teacher_mean))
        .sum();
    let r2 = 1.0 - residual / total;
    let agreement = teacher_out
        .iter()
        .zip(&student_out)
        .filter(|(t, s)| (**t >= threshold) == (**s >= threshold))
        .count() as f64
        / n as f64;
    let rank = independent_rank_correlation(&teacher_out, &student_out);

    // Premise: the student is measurably imperfect on every axis, so a report
    // of a perfect copy cannot satisfy the equalities below by coincidence.
    assert!(mean_gap > 0.05, "premise: a real mean gap, got {mean_gap}");
    assert!(
        max_gap > mean_gap,
        "premise: the worst case exceeds the mean"
    );
    assert!(r2 < 0.95, "premise: R2 short of a copy, got {r2}");
    assert!(rank < 0.99, "premise: ranking short of a copy, got {rank}");
    assert!(
        agreement < 1.0,
        "premise: some decisions disagree, got {agreement}"
    );

    let summary = report.summarise();
    assert!(
        approx_eq(report.mean_absolute_gap, mean_gap, 1e-12),
        "{summary}"
    );
    assert!(
        approx_eq(report.maximum_absolute_gap, max_gap, 1e-12),
        "{summary}"
    );
    assert!(approx_eq(report.agreement_r2, r2, 1e-9), "{summary}");
    assert!(approx_eq(report.rank_correlation, rank, 1e-9), "{summary}");
    assert!(
        approx_eq(report.decision_agreement, agreement, 0.0),
        "{summary}"
    );
    Ok(())
}

/// R12-MODEL-4005: each of the four fidelity bars refuses a student on its own.
///
/// Every report below meets the default policy on every axis but one, so a
/// shortfall list of exactly one entry naming that axis is the bar firing and
/// nothing else. Mutations that fire: `false &&` on any of the R2, rank,
/// decision-agreement or mean-gap comparisons in `FidelityPolicy::shortfalls`.
#[test]
fn each_fidelity_bar_alone_refuses_a_student_that_misses_only_it() {
    let passing = qip_training::distill::FidelityReport {
        probe_samples: 200,
        mean_absolute_gap: 0.01,
        maximum_absolute_gap: 0.05,
        agreement_r2: 0.99,
        rank_correlation: 0.99,
        decision_agreement: 0.99,
        decision_threshold: 0.0,
        student_cost: 4,
        parameter_bytes: 128,
        failure_modes: 0,
    };
    let policy = FidelityPolicy {
        maximum_mean_gap: 0.02,
        ..FidelityPolicy::default()
    };
    assert!(
        policy.shortfalls(&passing).is_empty(),
        "premise: the baseline report passes: {:?}",
        policy.shortfalls(&passing)
    );

    let cases: [(&str, qip_training::distill::FidelityReport, &str); 4] = [
        (
            "R2",
            qip_training::distill::FidelityReport {
                agreement_r2: 0.79,
                ..passing
            },
            "of the teacher's variation",
        ),
        (
            "rank",
            qip_training::distill::FidelityReport {
                rank_correlation: 0.84,
                ..passing
            },
            "rank correlation",
        ),
        (
            "decision agreement",
            qip_training::distill::FidelityReport {
                decision_agreement: 0.94,
                ..passing
            },
            "of decisions",
        ),
        (
            "mean gap",
            qip_training::distill::FidelityReport {
                mean_absolute_gap: 0.03,
                ..passing
            },
            "mean gap",
        ),
    ];
    for (axis, report, phrase) in cases {
        let shortfalls = policy.shortfalls(&report);
        assert_eq!(
            shortfalls.len(),
            1,
            "{axis}: exactly one bar should fire: {shortfalls:?}"
        );
        assert!(
            shortfalls[0].contains(phrase),
            "{axis}: the refusal names its bar: {shortfalls:?}"
        );
    }
}

/// R12-MODEL-4005: the bar a deep brain round sets on its student is the
/// teacher's own mean absolute error on the same holdout, measured from the
/// teacher's outputs against the holdout labels, and a student is refused
/// when its mean gap exceeds that measured figure even if every other bar
/// passes.
///
/// Mutation: return `0.0` from `teacher_mean_absolute_error` or ignore the
/// bound in `FidelityPolicy::with_maximum_mean_gap`; the equality and the
/// just-over-the-bar refusal below fail.
#[test]
fn the_teacher_error_bar_is_measured_from_the_teacher_on_the_same_holdout() -> Result<()> {
    let training = linear_dataset("teacher-error-training", 300, 0.25, &[1.5, -0.75], 0.05, 71)?;
    let teacher = fit(ModelFamily::Linear { ridge: 0.0 }, &training)?;
    let holdout = linear_dataset("teacher-error-holdout", 200, 0.25, &[1.5, -0.75], 0.05, 73)?;
    let predicted = teacher.predict_all(&holdout)?;
    let independent: f64 = predicted
        .iter()
        .zip(holdout.targets())
        .map(|(prediction, target)| (prediction - target).abs())
        .sum::<f64>()
        / predicted.len() as f64;
    assert!(
        independent.is_finite() && independent > 0.0,
        "premise: a noisy holdout gives the teacher a positive error, got {independent}"
    );
    let measured = qip_training::distill::teacher_mean_absolute_error(&teacher, &holdout)?;
    assert!(
        approx_eq(measured, independent, 1e-12),
        "{measured} vs {independent}"
    );

    let policy = FidelityPolicy::default().with_maximum_mean_gap(measured)?;
    // Bit equality on purpose: the policy stores the measured bar, it does not recompute it.
    assert_eq!(policy.maximum_mean_gap.to_bits(), measured.to_bits());
    let passing = qip_training::distill::FidelityReport {
        probe_samples: 200,
        mean_absolute_gap: measured,
        maximum_absolute_gap: measured,
        agreement_r2: 0.99,
        rank_correlation: 0.99,
        decision_agreement: 0.99,
        decision_threshold: 0.0,
        student_cost: 4,
        parameter_bytes: 128,
        failure_modes: 0,
    };
    assert!(
        policy.shortfalls(&passing).is_empty(),
        "premise: a report at the measured bar passes: {:?}",
        policy.shortfalls(&passing)
    );
    let over = qip_training::distill::FidelityReport {
        mean_absolute_gap: measured + 1e-6,
        maximum_absolute_gap: measured + 1e-6,
        ..passing
    };
    let shortfalls = policy.shortfalls(&over);
    assert_eq!(shortfalls.len(), 1, "{shortfalls:?}");
    assert!(shortfalls[0].contains("mean gap"), "{shortfalls:?}");

    assert!(
        FidelityPolicy::default()
            .with_maximum_mean_gap(f64::INFINITY)
            .is_err()
    );
    assert!(
        FidelityPolicy::default()
            .with_maximum_mean_gap(-0.1)
            .is_err()
    );
    Ok(())
}

fn member(name: &str, family: ModelFamily, data: &TrainingDataset) -> Result<TrainedTeacher> {
    LocalTrainer::new().fit(&spec(name, family), data, fitted_at())
}

/// R12-MODEL-4006. A blend of a linear and a boosted teacher predicts the
/// share-weighted mean of its members, and an interval calibrated on the
/// blend's own errors covers about nine in ten fresh outcomes. A blend whose
/// prediction ignored its weights, or whose interval was a member's, would
/// report an uncertainty for a function nobody evaluates.
///
/// Mutation: drop `share *` from the sum in `Ensemble::predict_all` — the
/// blend is the members' total, and the weighted-mean assertion fails on the
/// first row. Mutation: return the unnormalised weights from
/// `Ensemble::weighted` — the shares are 3 and 1 and the share assertion
/// fails.
#[test]
fn an_ensemble_predicts_the_share_weighted_mean_of_its_members_and_its_interval_covers_fresh_outcomes()
-> Result<()> {
    use qip_training::{ConformalInterval, Ensemble};
    let sigma = 0.3;
    let training = linear_dataset("train", 400, 0.1, &[1.5, -0.75], sigma, 401)?;
    let linear = member(
        "ridge-member",
        ModelFamily::Linear { ridge: 0.0 },
        &training,
    )?;
    let boosted = member("stump-member", ModelFamily::boosted(), &training)?;
    let calibration = linear_dataset("calibration", 500, 0.1, &[1.5, -0.75], sigma, 402)?;
    let fresh = linear_dataset("fresh", 4_000, 0.1, &[1.5, -0.75], sigma, 403)?;

    let ensemble = Ensemble::weighted(vec![(linear.clone(), 3.0), (boosted.clone(), 1.0)])?;
    let shares = ensemble.shares();
    assert_eq!(shares.len(), 2);
    assert!(approx_eq(shares[0].1, 0.75, 1e-12), "{shares:?}");
    assert!(approx_eq(shares[1].1, 0.25, 1e-12), "{shares:?}");

    let blended = ensemble.predict_all(&fresh)?;
    let from_linear = linear.predict_all(&fresh)?;
    let from_boosted = boosted.predict_all(&fresh)?;
    // Premise: the members disagree, so a blend that returned either one
    // alone would not pass the weighted-mean assertion by accident.
    assert!(
        from_linear
            .iter()
            .zip(&from_boosted)
            .any(|(a, b)| (a - b).abs() > 1e-3),
        "premise: the two classes predict differently somewhere"
    );
    for ((blend, a), b) in blended.iter().zip(&from_linear).zip(&from_boosted) {
        assert!(approx_eq(*blend, 0.75 * a + 0.25 * b, 1e-9));
    }

    let interval = ConformalInterval::of_predictions(
        &ensemble.predict_all(&calibration)?,
        calibration.targets(),
        0.1,
    )?;
    assert_eq!(interval.calibration_rows(), 500);
    let covered = blended
        .iter()
        .zip(fresh.targets())
        .filter(|(prediction, target)| {
            let (low, high) = interval.around(**prediction);
            low <= **target && **target <= high
        })
        .count();
    let coverage = covered as f64 / fresh.len() as f64;
    assert!(
        coverage >= 0.87,
        "a 90% interval covered {coverage:.3} of the blend's fresh outcomes"
    );
    assert!(interval.half_width() < 2.2 * sigma);
    Ok(())
}

/// The members' disagreement is zero for one member and above zero for two
/// that predict differently: it is the reading that says whether the blend
/// holds any diversity at all.
///
/// Mutation: measure each member against its own prediction instead of the
/// blend in `Ensemble::disagreement` — two differing members read zero and
/// the second assertion fails.
#[test]
fn an_ensembles_disagreement_is_zero_for_one_member_and_positive_for_two_that_differ() -> Result<()>
{
    use qip_training::Ensemble;
    let training = humped_dataset("train", 400, 411)?;
    let linear = member(
        "ridge-member",
        ModelFamily::Linear { ridge: 0.0 },
        &training,
    )?;
    let boosted = member("stump-member", ModelFamily::boosted(), &training)?;
    let probe = humped_dataset("probe", 200, 412)?;

    let alone = Ensemble::weighted(vec![(linear.clone(), 1.0)])?;
    assert!(approx_eq(alone.disagreement(&probe)?, 0.0, 1e-12));
    let both = Ensemble::weighted(vec![(linear, 1.0), (boosted, 1.0)])?;
    // A hump no line fits: the two classes are far apart on it.
    assert!(
        both.disagreement(&probe)? > 0.1,
        "two classes a hump separates read as agreeing: {}",
        both.disagreement(&probe)?
    );
    Ok(())
}

/// An ensemble is refused, each for its own reason, when it has no member,
/// a weight that is not above zero or not finite, one model twice, or
/// members fitted on different features. Each would otherwise yield a blend
/// that reads as diversity and is not.
///
/// Mutation: remove the repeated-reference check in `Ensemble::weighted` —
/// the model blended with itself is admitted and that case's assertion
/// fails. Mutation: remove the weight check — a zero weight is admitted.
#[test]
fn an_ensemble_refuses_no_member_a_weight_not_above_zero_a_repeated_member_and_other_features()
-> Result<()> {
    use qip_training::Ensemble;
    let training = linear_dataset("train", 200, 0.0, &[1.0, 0.5], 0.1, 421)?;
    let linear = member(
        "ridge-member",
        ModelFamily::Linear { ridge: 0.0 },
        &training,
    )?;
    let boosted = member("stump-member", ModelFamily::boosted(), &training)?;
    // Premise: the pair itself is admissible, so each refusal below is about
    // the one thing changed.
    assert!(Ensemble::weighted(vec![(linear.clone(), 1.0), (boosted.clone(), 2.0)]).is_ok());

    let refused = Ensemble::weighted(Vec::new()).expect_err("an empty ensemble");
    assert!(refused.message().contains("at least one member"));
    for weight in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let refused = Ensemble::weighted(vec![(linear.clone(), 1.0), (boosted.clone(), weight)])
            .expect_err("a weight not above zero");
        assert!(refused.message().contains("above zero"), "{weight}");
    }
    let refused = Ensemble::weighted(vec![(linear.clone(), 1.0), (linear.clone(), 1.0)])
        .expect_err("one model twice");
    assert!(refused.message().contains("member twice"));
    let wider = linear_dataset("wider", 200, 0.0, &[1.0, 0.5, 0.25], 0.1, 422)?;
    let other = member("wide-member", ModelFamily::Linear { ridge: 0.0 }, &wider)?;
    let refused =
        Ensemble::weighted(vec![(linear, 1.0), (other, 1.0)]).expect_err("different features");
    assert!(refused.message().contains("different features"));
    Ok(())
}

/// R12-MODEL-4006. The ensemble a caller reads is the one registered for the
/// regime handed in: a switch of regime changes the members, shares and
/// interval of the reading, a regime with none is refused, and an ensemble
/// over the cap is refused. Without the regime key a calm-regime interval
/// would be reported for a stressed market.
///
/// Mutation: look up a fixed regime key in `RegimeEnsembles::predict` — the
/// reversed-regime assertions fail.
#[test]
fn a_regime_switch_changes_the_ensemble_a_reading_comes_from_and_an_unregistered_regime_is_refused()
-> Result<()> {
    use qip_training::{ConformalInterval, Ensemble, RegimeEnsembles};
    let training = linear_dataset("train", 400, 0.1, &[1.5, -0.75], 0.3, 501)?;
    let calibration = linear_dataset("calibration", 500, 0.1, &[1.5, -0.75], 0.3, 502)?;
    let linear = member(
        "ridge-member",
        ModelFamily::Linear { ridge: 0.0 },
        &training,
    )?;
    let boosted = member("stump-member", ModelFamily::boosted(), &training)?;
    let calm = Ensemble::weighted(vec![(linear.clone(), 3.0), (boosted.clone(), 1.0)])?;
    let stressed = Ensemble::weighted(vec![(boosted.clone(), 1.0)])?;
    let calm_interval = ConformalInterval::of_predictions(
        &calm.predict_all(&calibration)?,
        calibration.targets(),
        0.1,
    )?;
    let stressed_interval = ConformalInterval::of_predictions(
        &stressed.predict_all(&calibration)?,
        calibration.targets(),
        0.1,
    )?;
    let mut set = RegimeEnsembles::new(2)?;
    set.register("calm/low", calm, calm_interval)?;
    set.register("stressed/high", stressed, stressed_interval)?;

    let row = [0.8, -0.4];
    let a = set.predict("calm/low", &row)?;
    let b = set.predict("stressed/high", &row)?;
    assert_eq!(a.members.len(), 2);
    assert_eq!(b.members.len(), 1);
    // Premise: the two regimes differ in what they say, so a lookup that
    // ignored the key could not satisfy both assertions below.
    assert!((a.point - b.point).abs() > 1e-6, "{a:?} {b:?}");
    assert!(approx_eq(
        a.high - a.low,
        2.0 * calm_interval.half_width(),
        1e-12
    ));
    assert!(approx_eq(
        b.high - b.low,
        2.0 * stressed_interval.half_width(),
        1e-12
    ));
    assert_eq!(a.calibration_rows, 500);

    assert!(set.predict("quiet/mid", &row).is_err());
    let over = Ensemble::weighted(vec![(linear, 1.0), (boosted, 1.0)])?;
    let mut tight = RegimeEnsembles::new(1)?;
    assert!(tight.register("calm/low", over, calm_interval).is_err());
    assert!(RegimeEnsembles::new(0).is_err());
    Ok(())
}

/// R12-MODEL-4021. A model the trainer really fitted that hangs on one split
/// inside its data is refused by the perturbation suite, and a really fitted
/// smooth model is admitted. The unit test in `adversarial.rs` attacks a
/// hand-written closure; this one attacks what `LocalTrainer` produces, so a
/// fitted stump whose threshold sits mid-data cannot pass because the
/// closure was easier than the product.
///
/// Mutation: drop the single-feature check in `PerturbationReport::refusal`
/// — the stump is admitted and the first assertion fails.
#[test]
fn a_really_fitted_one_split_model_is_refused_by_the_perturbation_suite_and_a_smooth_one_is_not()
-> Result<()> {
    use qip_training::adversarial::{PerturbationPolicy, attack};
    let step = dataset_of(
        "step",
        400,
        2,
        601,
        |row, _| {
            if row[0] > 0.0 { 1.0 } else { 0.0 }
        },
    )?;
    let stump = member(
        "one-split",
        ModelFamily::BoostedStumps {
            rounds: 1,
            learning_rate: 1.0,
            min_samples_leaf: 12,
            candidate_splits: 16,
        },
        &step,
    )?;
    let policy = PerturbationPolicy::default();
    let report = attack(|r| stump.predict(r), step.rows(), &policy)?;
    assert!(
        report.fragile_by_feature[0] > 0,
        "premise: the fitted split sits inside the data: {report:?}"
    );
    assert!(
        report
            .refusal(&policy)
            .is_some_and(|why| why.contains("feature 0 alone")),
        "{report:?}"
    );

    let smooth_data = linear_dataset("smooth", 400, 0.0, &[1.0, 0.5], 0.05, 602)?;
    let smooth = member("smooth", ModelFamily::Linear { ridge: 0.0 }, &smooth_data)?;
    let ok = attack(|r| smooth.predict(r), smooth_data.rows(), &policy)?;
    assert!(ok.refusal(&policy).is_none(), "{ok:?}");
    Ok(())
}
