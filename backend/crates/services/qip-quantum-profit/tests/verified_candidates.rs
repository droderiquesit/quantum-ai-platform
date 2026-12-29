//! R13-QUANT-11028: quantum results enter decisions only as classically
//! verified candidates or ensemble features, never as direct authority.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_core::error::Result;
use qip_quantum_profit::benchmark::Substrate;
use qip_quantum_profit::portfolio::{Workload, WorkloadPortfolio};
use qip_quantum_profit::routing::{DecisionInput, RawCandidate, verify_candidate};

#[test]
fn a_quantum_candidate_without_a_classical_baseline_or_failed_check_is_refused() -> Result<()> {
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let workload = Workload::ArbitragePathSearch;

    let without_baseline = RawCandidate {
        substrate: Substrate::Hardware,
        value: Some(Decimal::from_int(140)),
        classical_baseline: None,
        classical_check_passed: true,
    };
    assert!(
        verify_candidate(workload, &portfolio, &without_baseline).is_err(),
        "a quantum candidate with no same-instance classical baseline must be refused"
    );

    let failed_check = RawCandidate {
        substrate: Substrate::Hardware,
        value: Some(Decimal::from_int(140)),
        classical_baseline: Some(Decimal::from_int(120)),
        classical_check_passed: false,
    };
    assert!(
        verify_candidate(workload, &portfolio, &failed_check).is_err(),
        "a candidate that bypasses or fails the classical check must be refused"
    );

    let no_value = RawCandidate {
        substrate: Substrate::QuantumInspired,
        value: None,
        classical_baseline: Some(Decimal::from_int(120)),
        classical_check_passed: true,
    };
    assert!(verify_candidate(workload, &portfolio, &no_value).is_err());

    // A workload with no registered classical check refuses every candidate.
    let empty = WorkloadPortfolio::new();
    let winner = RawCandidate {
        substrate: Substrate::Hardware,
        value: Some(Decimal::from_int(140)),
        classical_baseline: Some(Decimal::from_int(120)),
        classical_check_passed: true,
    };
    assert!(
        verify_candidate(workload, &empty, &winner).is_err(),
        "a workload with no classical verifier cannot verify anything"
    );

    // A classical run offered as a candidate is refused: it is the baseline.
    let classical_claim = RawCandidate {
        substrate: Substrate::Classical,
        ..winner
    };
    assert!(verify_candidate(workload, &portfolio, &classical_claim).is_err());
    Ok(())
}

#[test]
fn a_quantum_candidate_that_ties_the_classical_baseline_selects_the_classical_solver() -> Result<()>
{
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let workload = Workload::ComputeCrawlScheduling;

    let tie = RawCandidate {
        substrate: Substrate::Hardware,
        value: Some(Decimal::from_int(250)),
        classical_baseline: Some(Decimal::from_int(250)),
        classical_check_passed: true,
    };
    match verify_candidate(workload, &portfolio, &tie)? {
        DecisionInput::ClassicalBaseline { value, verifier_id } => {
            assert_eq!(value, Decimal::from_int(250));
            assert_eq!(verifier_id, "classical-scheduling-makespan-cost");
        }
        other => panic!("a tie must select the classical baseline, got {other:?}"),
    }

    let worse = RawCandidate {
        substrate: Substrate::QuantumInspired,
        value: Some(Decimal::from_int(240)),
        classical_baseline: Some(Decimal::from_int(250)),
        classical_check_passed: true,
    };
    match verify_candidate(workload, &portfolio, &worse)? {
        DecisionInput::ClassicalBaseline { value, .. } => assert_eq!(value, Decimal::from_int(250)),
        other => panic!("a worse candidate must select the classical baseline, got {other:?}"),
    }
    Ok(())
}

#[test]
fn a_verified_candidate_enters_only_as_an_ensemble_feature_and_never_as_direct_authority()
-> Result<()> {
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let workload = Workload::HedgeBasketSelection;
    let winner = RawCandidate {
        substrate: Substrate::QuantumInspired,
        value: Some(Decimal::from_int(140)),
        classical_baseline: Some(Decimal::from_int(120)),
        classical_check_passed: true,
    };
    match verify_candidate(workload, &portfolio, &winner)? {
        DecisionInput::EnsembleFeature(candidate) => {
            assert_eq!(candidate.substrate(), Substrate::QuantumInspired);
            assert_eq!(candidate.value(), Decimal::from_int(140));
            assert_eq!(candidate.classical_baseline(), Decimal::from_int(120));
            assert_eq!(candidate.improvement(), Decimal::from_int(20));
            assert_eq!(candidate.verifier_id(), "classical-hedge-basket-cost");
        }
        other => panic!("a winning verified candidate must be an ensemble feature, got {other:?}"),
    }
    Ok(())
}
