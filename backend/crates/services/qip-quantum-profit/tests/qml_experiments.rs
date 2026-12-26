//! R13-QUANT-11029: QML experiments benchmark against equal-capacity
//! classical models and promote only as ensemble features after independent
//! evaluation.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_core::error::Result;
use qip_quantum_profit::qml::{
    ClassicalComparison, IndependentEvaluation, Promotion, QmlExperiment, QmlMethod, promote,
};

fn comparison(equal_capacity: bool, capacity: u32) -> ClassicalComparison {
    ClassicalComparison {
        model_capacity: capacity,
        equal_capacity,
        classical_score: Decimal::from_int(70),
        quantum_score: Decimal::from_int(74),
    }
}

fn evaluation(independent: bool, passed: bool) -> IndependentEvaluation {
    IndependentEvaluation {
        evaluator: "independent-evaluation-brain".into(),
        independent_of_author: independent,
        passed,
    }
}

fn experiment() -> QmlExperiment {
    QmlExperiment {
        id: "qml-kernel-001".into(),
        method: QmlMethod::KernelMethod,
        data_encoding: "angle encoding over 8 features".into(),
        circuit: "depth-2 kernel circuit".into(),
        noise: "depolarising noise, 0.5% two-qubit gate error".into(),
        equal_capacity_classical: Some(comparison(true, 16)),
        independent_evaluation: None,
        promoted: false,
    }
}

#[test]
fn a_qml_experiment_without_an_equal_capacity_classical_comparison_cannot_be_promoted() -> Result<()>
{
    let good_evaluation = evaluation(true, true);

    let mut missing = experiment();
    missing.equal_capacity_classical = None;
    assert!(
        promote(&mut missing, &good_evaluation).is_err(),
        "a QML experiment with no recorded classical comparison cannot be promoted"
    );
    assert!(!missing.promoted);

    let mut unequal = experiment();
    unequal.equal_capacity_classical = Some(comparison(false, 16));
    assert!(
        promote(&mut unequal, &good_evaluation).is_err(),
        "a comparison that is not equal-capacity proves nothing and must be refused"
    );
    assert!(!unequal.promoted);

    let mut zero_capacity = experiment();
    zero_capacity.equal_capacity_classical = Some(comparison(true, 0));
    assert!(promote(&mut zero_capacity, &good_evaluation).is_err());

    let mut no_circuit = experiment();
    no_circuit.circuit = "  ".into();
    assert!(
        promote(&mut no_circuit, &good_evaluation).is_err(),
        "an experiment must record its circuit"
    );

    let mut no_noise = experiment();
    no_noise.noise = String::new();
    assert!(promote(&mut no_noise, &good_evaluation).is_err());

    let mut no_encoding = experiment();
    no_encoding.data_encoding = String::new();
    assert!(promote(&mut no_encoding, &good_evaluation).is_err());

    // Premise: a complete experiment is promotable.
    let mut complete = experiment();
    assert!(promote(&mut complete, &good_evaluation).is_ok());
    Ok(())
}

#[test]
fn a_qml_experiment_promotes_only_as_an_ensemble_feature_after_independent_evaluation() -> Result<()>
{
    let mut not_independent = experiment();
    assert!(
        promote(&mut not_independent, &evaluation(false, true)).is_err(),
        "the experiment author cannot be its own independent evaluator"
    );
    assert!(!not_independent.promoted);

    let mut failed = experiment();
    assert!(
        promote(&mut failed, &evaluation(true, false)).is_err(),
        "a failed independent evaluation must block promotion"
    );
    assert!(!failed.promoted);

    let mut unnamed = experiment();
    let mut blank = evaluation(true, true);
    blank.evaluator = "   ".into();
    assert!(promote(&mut unnamed, &blank).is_err());

    let mut ready = experiment();
    let target = promote(&mut ready, &evaluation(true, true))?;
    assert_eq!(
        target,
        Promotion::EnsembleFeatureOnly,
        "a promoted QML experiment can enter only as an ensemble feature, never as direct authority"
    );
    assert!(ready.promoted);
    assert!(
        ready.independent_evaluation.is_some(),
        "the independent evaluation record must be kept with the experiment"
    );
    // The method still identifies which experimental track it came from.
    assert_eq!(ready.method, QmlMethod::KernelMethod);
    assert!(!QmlMethod::VariationalClassifier.label().is_empty());
    Ok(())
}
