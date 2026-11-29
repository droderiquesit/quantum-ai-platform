//! The problem compiler (R12-QUANT-4048, 4049, 4050).

#![allow(clippy::panic_in_result_fn)]

use qip_core::error::Result;
use qip_core::time::Duration;
use qip_optimization_engine::{
    DeclinedFormulation, Formulation, QuantumForm, TaskClass, TaskSpec, TaskStructure,
};

/// Removes one declared property from a spec.
type Strip = fn(&mut TaskSpec);

fn complete(class: TaskClass, discrete: bool) -> TaskSpec {
    TaskSpec {
        class: Some(class),
        structure: None,
        variables: Some(12),
        constraints: Some(vec!["budget".to_string()]),
        objective: Some("mean-variance".to_string()),
        tolerance: Some(1e-6),
        deadline: Some(Duration::from_secs(60)),
        verification: Some(vec!["re-scored on the real problem".to_string()]),
        classical: Some(Formulation::SimulatedAnnealing),
        discrete,
    }
}

#[test]
fn a_task_missing_any_declared_property_is_refused_by_name_rather_than_defaulted() -> Result<()> {
    // Premise: the complete spec compiles, so each refusal below is the one
    // field taken away.
    complete(TaskClass::CombinatorialOptimisation, true).compile()?;

    let cases: [(&str, Strip); 8] = [
        ("a task class", |s| s.class = None),
        ("a variable count", |s| s.variables = None),
        ("its constraints", |s| s.constraints = None),
        ("an objective", |s| s.objective = None),
        ("a tolerance", |s| s.tolerance = None),
        ("a deadline", |s| s.deadline = None),
        ("its verification properties", |s| s.verification = None),
        ("a classical formulation", |s| s.classical = None),
    ];
    for (name, strip) in cases {
        let mut spec = complete(TaskClass::CombinatorialOptimisation, true);
        strip(&mut spec);
        let refusal = spec
            .compile()
            .expect_err("a task with a missing property compiled");
        assert!(
            refusal.message().contains(&format!("without {name};")),
            "removing {name} gave: {}",
            refusal.message()
        );
    }
    Ok(())
}

/// The forms a compiled task declined, in the order the compiler records
/// them, each with the family it names.
fn declined(forms: &[DeclinedFormulation]) -> Vec<(QuantumForm, &str)> {
    forms
        .iter()
        .map(|declined| (declined.form, declined.family.as_str()))
        .collect()
}

/// R12-QUANT-4050, owner decision 14 of 2026-11-29: "eligible" excludes any
/// formulation whose Foundry family is `NotBuilt`. Only a discrete
/// combinatorial task, whose family (portfolio allocation) is registered,
/// is offered a QUBO. Until 2026-11-29 a discrete graph search was offered
/// one too although its family is `NotBuilt`, and this test asserted it
/// eligible; its arm is now the declined one.
///
/// A discrete symbolic task's QUBO is declined too: its encoder exists
/// in-tree, but `SymbolicCombinatorialSearch` is `NotBuilt`. Until the
/// regrade readers found it, the compiler gave symbolic solving no QUBO
/// form at all, so the omission was silent and this test pinned it.
///
/// Mutations, each fails this test: offer the QUBO whatever the family's
/// status (drop the `Registered` check in `TaskSpec::compile`); stop
/// recording the kernel and variational forms as declined; map
/// `SymbolicSolving` back to `None` in `TaskClass::qubo_family`.
#[test]
fn a_compiled_task_always_has_a_classical_formulation_and_a_quantum_one_only_where_eligible()
-> Result<()> {
    // Every class compiles, and each one names a variant: eight, none of them
    // a catch-all.
    assert_eq!(TaskClass::ALL.len(), 8);
    for class in TaskClass::ALL {
        let task = complete(class, true).compile()?;
        assert!(!task.classical.is_quantum());
        let eligible = class == TaskClass::CombinatorialOptimisation;
        assert_eq!(task.quantum.is_some(), eligible, "{class:?}");
        // Kernel and variational formulations are declined on every task,
        // each naming the family that is not built.
        let mut expected = Vec::new();
        if class == TaskClass::GraphSearch {
            expected.push((QuantumForm::Qubo, "GraphSearch"));
        }
        if class == TaskClass::SymbolicSolving {
            expected.push((QuantumForm::Qubo, "SymbolicCombinatorialSearch"));
        }
        expected.push((QuantumForm::Kernel, "KernelsAndVariationalModels"));
        expected.push((
            QuantumForm::VariationalCircuit,
            "KernelsAndVariationalModels",
        ));
        assert_eq!(declined(&task.declined), expected, "{class:?}");
        for refusal in &task.declined {
            assert!(
                refusal.reason.starts_with(&format!(
                    "{} is NotBuilt in the Quantum Foundry: ",
                    refusal.family
                )),
                "{class:?}: {refusal:?} does not cite its family's NotBuilt status"
            );
        }
    }
    // A continuous instance of an eligible class has no quantum formulation.
    let continuous = complete(TaskClass::CombinatorialOptimisation, false).compile()?;
    assert!(continuous.quantum.is_none());
    // And has no QUBO form to decline: only the kernel and variational ones.
    assert_eq!(
        declined(&continuous.declined),
        vec![
            (QuantumForm::Kernel, "KernelsAndVariationalModels"),
            (
                QuantumForm::VariationalCircuit,
                "KernelsAndVariationalModels"
            ),
        ]
    );

    // And a quantum form offered as the baseline is refused (ADR 0006).
    let mut spec = complete(TaskClass::CombinatorialOptimisation, true);
    spec.classical = Some(Formulation::Qubo);
    assert!(spec.compile().is_err());
    Ok(())
}

#[test]
fn a_tolerance_or_deadline_that_cannot_mean_anything_is_refused() {
    for tolerance in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        let mut spec = complete(TaskClass::Sampling, false);
        spec.tolerance = Some(tolerance);
        assert!(spec.compile().is_err(), "tolerance {tolerance} compiled");
    }
    let mut spec = complete(TaskClass::Sampling, false);
    spec.deadline = Some(Duration::ZERO);
    assert!(spec.compile().is_err(), "a zero deadline compiled");
    let mut spec = complete(TaskClass::Sampling, false);
    spec.verification = Some(Vec::new());
    assert!(
        spec.compile().is_err(),
        "a task with nothing to verify compiled"
    );
}

/// The answer shape that describes each class, one flag apiece.
fn shaped(class: TaskClass) -> TaskStructure {
    let mut structure = TaskStructure::default();
    match class {
        TaskClass::CombinatorialOptimisation => structure.minimises_objective = true,
        TaskClass::GraphSearch => structure.graph_structured = true,
        TaskClass::Forecasting => structure.predicts_ahead = true,
        TaskClass::Sampling => structure.draws_samples = true,
        TaskClass::KernelMethod => structure.compares_pairs = true,
        TaskClass::Simulation => structure.steps_dynamics = true,
        TaskClass::SymbolicSolving => structure.rewrites_expressions = true,
        TaskClass::ModelTraining => structure.fits_parameters = true,
    }
    structure
}

/// R12-QUANT-4048: the compiler classifies each task. Before this the router
/// wrote `CombinatorialOptimisation` into every spec it compiled, so the class
/// on the record was a constant rather than a classification.
///
/// Mutations, in `TaskStructure::classify`: map `graph_structured` to
/// `CombinatorialOptimisation` — the inferred-class assertion fires for
/// graph search; widen `[class] => Ok(*class)` to `[class, ..]` — the
/// contradiction assertion fires; in `TaskSpec::compile`, drop the
/// declared-versus-inferred comparison — the disagreement assertion fires.
#[test]
fn the_compiler_infers_each_class_from_the_answers_structure_and_refuses_a_contradiction()
-> Result<()> {
    // Premise: eight classes, each reached by its own shape and no other.
    assert_eq!(TaskClass::ALL.len(), 8);
    for class in TaskClass::ALL {
        let mut spec = complete(class, true);
        spec.class = None;
        spec.structure = Some(shaped(class));
        assert_eq!(spec.compile()?.class, class, "{class:?}");
    }

    // An objective beside a graph or a fit is compatible, not contradictory:
    // a shortest path and a loss are both minimised.
    let path = TaskStructure {
        minimises_objective: true,
        ..shaped(TaskClass::GraphSearch)
    };
    assert_eq!(path.classify()?, TaskClass::GraphSearch);

    // Two answer shapes at once are refused, naming both.
    let contradictory = TaskStructure {
        steps_dynamics: true,
        ..shaped(TaskClass::Sampling)
    };
    let refusal = contradictory
        .classify()
        .expect_err("a structure with two answer shapes was classified");
    assert!(
        refusal
            .message()
            .contains(" sampling and simulation at once;"),
        "{}",
        refusal.message()
    );

    // No shape at all is an unclassified task, and is refused.
    let mut spec = complete(TaskClass::Sampling, false);
    spec.class = None;
    spec.structure = Some(TaskStructure::default());
    let refusal = spec.compile().expect_err("a shapeless task compiled");
    assert!(
        refusal
            .message()
            .contains("declares no shape for its answer"),
        "{}",
        refusal.message()
    );

    // A declared class the structure contradicts is refused, not overridden.
    let mut spec = complete(TaskClass::Forecasting, false);
    spec.structure = Some(shaped(TaskClass::Sampling));
    let refusal = spec
        .compile()
        .expect_err("a class contradicting its structure compiled");
    assert!(
        refusal
            .message()
            .contains("declared as forecasting has the structure of sampling;"),
        "{}",
        refusal.message()
    );
    Ok(())
}
