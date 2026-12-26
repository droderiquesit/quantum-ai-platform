//! R13-QUANT-11025: the registered workload portfolio with mandatory classical
//! checks. A workload without a classical verifier cannot be dispatched.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::error::Result;
use qip_quantum_profit::portfolio::{
    ClassicalVerifier, ProblemForm, Workload, WorkloadPortfolio, WorkloadRegistration,
};

#[test]
fn every_listed_workload_is_registered_with_its_form_and_a_classical_verifier() -> Result<()> {
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    assert_eq!(
        Workload::ALL.len(),
        7,
        "premise: the v13.0 §36.2 table has seven eligible workloads"
    );
    assert_eq!(
        portfolio.registered().len(),
        7,
        "the standard portfolio must register every listed workload"
    );
    for workload in Workload::ALL {
        let registration = portfolio.registration(workload)?;
        assert_eq!(registration.workload, workload);
        assert!(
            !registration.classical_verifier.id.trim().is_empty(),
            "{} has no classical verifier id",
            workload.id()
        );
        assert!(
            !registration
                .classical_verifier
                .description
                .trim()
                .is_empty(),
            "{} has no classical verifier description",
            workload.id()
        );
        assert!(
            !registration.classical_verifier.check.trim().is_empty(),
            "{} has no classical check",
            workload.id()
        );
        assert!(
            registration.quantum_inspired_first_class,
            "{} must allow quantum-inspired solvers as first-class candidates",
            workload.id()
        );
    }
    // Spot checks against the blueprint's forms.
    assert_eq!(
        portfolio.registration(Workload::PortfolioSelection)?.form,
        ProblemForm::QuboIsingQaoa
    );
    assert_eq!(
        portfolio.registration(Workload::ArbitragePathSearch)?.form,
        ProblemForm::QuboTwoToTwentyLegGraphSearch
    );
    assert_eq!(
        portfolio
            .registration(Workload::ComputeCrawlScheduling)?
            .form,
        ProblemForm::QuboScheduling
    );
    assert!(
        ProblemForm::QuboTwoToTwentyLegGraphSearch
            .label()
            .contains("2-20")
    );
    Ok(())
}

#[test]
fn a_workload_without_a_registered_classical_check_cannot_be_dispatched() -> Result<()> {
    // Premise: the standard portfolio dispatches a known workload.
    let standard = WorkloadPortfolio::with_standard_workloads();
    let verifier = standard.dispatch(Workload::PortfolioSelection)?;
    assert_eq!(verifier.id, "classical-portfolio-full-score");

    // A workload with no registration at all is refused.
    let empty = WorkloadPortfolio::new();
    let refused = empty.dispatch(Workload::PortfolioSelection);
    assert!(
        refused.is_err(),
        "an unregistered workload must not be dispatchable"
    );

    // A registration whose classical check is blank is refused at registration
    // time, so a verifier cannot be bypassed with an empty string.
    let mut broken = WorkloadPortfolio::new();
    let bad = broken.register(WorkloadRegistration {
        workload: Workload::PortfolioSelection,
        form: ProblemForm::QuboIsingQaoa,
        classical_verifier: ClassicalVerifier {
            id: "classical-portfolio".into(),
            description: "full constraint score".into(),
            check: "   ".into(),
        },
        quantum_inspired_first_class: true,
    });
    assert!(
        bad.is_err(),
        "a workload whose classical check is blank must be refused"
    );
    assert!(
        broken.dispatch(Workload::PortfolioSelection).is_err(),
        "the refused registration must not have been stored"
    );

    // Withdrawing a verifier makes the workload undispatchable again.
    let mut portfolio = WorkloadPortfolio::with_standard_workloads();
    assert!(portfolio.withdraw(Workload::PortfolioSelection).is_some());
    assert!(
        portfolio.dispatch(Workload::PortfolioSelection).is_err(),
        "a withdrawn classical verifier must stop dispatch"
    );
    Ok(())
}
