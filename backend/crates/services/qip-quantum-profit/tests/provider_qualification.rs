//! R13-QUANT-11026: hardware provider qualification by the measured benchmark
//! protocol, with classical winning ties and rolling degradation removing a
//! provider.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_core::error::Result;
use qip_quantum_profit::benchmark::{
    BenchmarkRecord, CostModel, InstanceRun, ProviderRegistry, QualificationRecord, Substrate,
};
use qip_quantum_profit::portfolio::{Workload, WorkloadPortfolio};
use qip_quantum_profit::routing::ComputeRouter;

const PROVIDER: &str = "qpu-provider-a";
const WORKLOAD: &str = "arbitrage-path-search";

fn cost_model() -> CostModel {
    CostModel {
        latency_cost_per_ms: Decimal::from_int(1),
        queue_cost_per_ms: Decimal::from_int(1),
        failure_penalty: Decimal::from_int(50),
    }
}

fn run(
    instance: &str,
    substrate: Substrate,
    quality: i64,
    cost: i64,
    latency_ms: u64,
    queue_delay_ms: u64,
) -> InstanceRun {
    InstanceRun {
        instance_id: instance.into(),
        substrate,
        solution_quality: Decimal::from_int(quality),
        job_cost: Decimal::from_int(cost),
        latency_ms,
        queue_delay_ms,
        failed: false,
    }
}

/// A complete benchmark over three identical instances. Classical, simulator
/// and quantum-inspired score 100; hardware scores `hardware_quality`.
fn benchmark_with_hardware(hardware_quality: i64) -> BenchmarkRecord {
    let mut runs = Vec::new();
    for instance in ["inst-1", "inst-2", "inst-3"] {
        runs.push(run(instance, Substrate::Classical, 100, 1, 1, 1));
        runs.push(run(instance, Substrate::Simulator, 100, 2, 1, 1));
        runs.push(run(instance, Substrate::QuantumInspired, 100, 2, 1, 1));
        runs.push(run(
            instance,
            Substrate::Hardware,
            hardware_quality,
            3,
            1,
            1,
        ));
    }
    BenchmarkRecord {
        provider: PROVIDER.into(),
        workload_id: WORKLOAD.into(),
        runs,
        cost_model: cost_model(),
    }
}

#[test]
fn a_provider_is_qualified_only_by_a_recorded_benchmark_on_identical_instances_across_all_four_substrates()
-> Result<()> {
    // Premise: the complete record validates and has four scores.
    let record = benchmark_with_hardware(130);
    record.validate_identical_instances()?;
    let qualification = QualificationRecord::evaluate(&record)?;
    assert_eq!(
        qualification.scores.len(),
        4,
        "all four substrates must be scored"
    );
    assert!(qualification.statistically_significant);
    assert_eq!(qualification.selected, Substrate::Hardware);
    assert!(
        qualification.qualified,
        "hardware beating the classical baseline on identical instances must qualify"
    );
    assert!(
        qualification.margin.is_positive(),
        "margin must be positive: {}",
        qualification.margin
    );

    // Missing the hardware substrate is refused.
    let mut missing = record.clone();
    missing
        .runs
        .retain(|item| item.substrate != Substrate::Hardware);
    assert!(
        missing.validate_identical_instances().is_err(),
        "a benchmark without hardware runs cannot qualify a hardware provider"
    );
    assert!(QualificationRecord::evaluate(&missing).is_err());

    // A different instance set on hardware is refused: the problems were not
    // identical, so the comparison proves nothing.
    let mut mismatched = record.clone();
    for item in &mut mismatched.runs {
        if item.substrate == Substrate::Hardware && item.instance_id == "inst-2" {
            item.instance_id = "inst-99".into();
        }
    }
    assert!(
        mismatched.validate_identical_instances().is_err(),
        "a benchmark whose hardware ran a different instance set must be refused"
    );

    // A missing classical baseline is refused.
    let mut no_classical = record.clone();
    no_classical
        .runs
        .retain(|item| item.substrate != Substrate::Classical);
    assert!(no_classical.validate_identical_instances().is_err());

    // A failed run is charged the failure penalty and cannot qualify on one.
    let mut failed = record;
    for item in &mut failed.runs {
        if item.substrate == Substrate::Hardware {
            item.failed = true;
        }
    }
    let failed_qualification = QualificationRecord::evaluate(&failed)?;
    assert!(
        !failed_qualification.qualified,
        "a hardware run charged the failure penalty must not qualify"
    );
    Ok(())
}

#[test]
fn a_benchmark_tie_selects_the_classical_solver_and_routes_no_hardware() -> Result<()> {
    // Hardware quality 102 with job cost 3 ties the classical net score:
    // 102 - 3 - 1 - 1 = 97 = 100 - 1 - 1 - 1.
    let record = benchmark_with_hardware(102);
    let qualification = QualificationRecord::evaluate(&record)?;
    assert_eq!(
        qualification.margin,
        qip_core::Decimal::ZERO,
        "premise: the two substrates tie on net economic value"
    );
    assert_eq!(
        qualification.selected,
        Substrate::Classical,
        "a tie must go to the classical solver"
    );
    assert!(!qualification.qualified, "a tie cannot qualify hardware");
    assert!(
        !qualification.statistically_significant,
        "a zero margin is not a significant advantage"
    );

    let mut registry = ProviderRegistry::new();
    let stored = registry.record_benchmark(&record)?;
    assert!(!stored.qualified);
    assert!(registry.route_to_hardware(PROVIDER, WORKLOAD).is_err());
    Ok(())
}

#[test]
fn routing_to_hardware_without_a_qualification_record_is_refused() -> Result<()> {
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let mut registry = ProviderRegistry::new();
    assert!(
        registry.route_to_hardware(PROVIDER, WORKLOAD).is_err(),
        "a provider with no qualification record cannot receive a hardware job"
    );
    assert!(
        ComputeRouter::route(
            &portfolio,
            &registry,
            PROVIDER,
            Workload::ArbitragePathSearch,
            true
        )
        .is_err(),
        "the router must refuse hardware routing without a qualification"
    );

    // A classical route is available and still requires the baseline.
    let classical = ComputeRouter::route(
        &portfolio,
        &registry,
        PROVIDER,
        Workload::ArbitragePathSearch,
        false,
    )?;
    assert_eq!(classical.substrate, Substrate::Classical);
    assert!(classical.classical_baseline_required);

    // Once qualified, hardware routing is allowed, and the classical baseline
    // is still required.
    registry.record_benchmark(&benchmark_with_hardware(130))?;
    assert_eq!(
        registry.route_to_hardware(PROVIDER, WORKLOAD)?,
        Substrate::Hardware
    );
    let routed = ComputeRouter::route(
        &portfolio,
        &registry,
        PROVIDER,
        Workload::ArbitragePathSearch,
        true,
    )?;
    assert_eq!(routed.substrate, Substrate::Hardware);
    assert!(
        routed.classical_baseline_required,
        "hardware routing never removes the classical baseline"
    );
    assert_eq!(routed.verifier.id, "classical-arbitrage-executable-edge");
    Ok(())
}

#[test]
fn statistical_significance_is_required_before_hardware_can_be_qualified() -> Result<()> {
    // One instance cannot establish significance.
    let mut single = benchmark_with_hardware(130);
    let keep: Vec<InstanceRun> = single
        .runs
        .iter()
        .filter(|item| item.instance_id == "inst-1")
        .cloned()
        .collect();
    single.runs = keep;
    single.validate_identical_instances()?;
    let qualification = QualificationRecord::evaluate(&single)?;
    assert!(
        !qualification.statistically_significant,
        "one paired instance cannot establish statistical significance"
    );
    assert!(!qualification.qualified);

    // A noisy positive mean with a wide spread is not significant.
    let mut noisy = benchmark_with_hardware(130);
    let mut hardware_qualities = [130, 100, 111].into_iter();
    for item in &mut noisy.runs {
        if item.substrate == Substrate::Hardware {
            // Differences against the classical net score of 97 are +28, -2
            // and +9: a positive mean with a spread too wide for 1.96 SE.
            let quality = hardware_qualities.next().unwrap_or(100);
            item.solution_quality = Decimal::from_int(quality);
        }
    }
    noisy.validate_identical_instances()?;
    let qualification = QualificationRecord::evaluate(&noisy)?;
    assert!(
        qualification.margin.is_positive(),
        "premise: the noisy benchmark still has a positive mean margin"
    );
    assert!(
        !qualification.statistically_significant,
        "a wide spread with three samples must not be called significant"
    );
    assert!(!qualification.qualified);
    Ok(())
}

#[test]
fn a_failed_rebenchmark_removes_the_provider_and_rolling_degradation_dequalifies() -> Result<()> {
    let mut registry = ProviderRegistry::new();
    let first = registry.record_benchmark(&benchmark_with_hardware(130))?;
    assert!(first.qualified, "premise: the provider qualifies first");
    assert!(registry.is_qualified(PROVIDER, WORKLOAD));

    // A degraded re-benchmark that loses its advantage removes the provider.
    let degraded = registry.record_benchmark(&benchmark_with_hardware(100))?;
    assert!(!degraded.qualified);
    assert!(
        !registry.is_qualified(PROVIDER, WORKLOAD),
        "a failed re-benchmark must remove the provider"
    );
    assert!(registry.route_to_hardware(PROVIDER, WORKLOAD).is_err());

    // Rolling degradation: every rerun still shows a positive significant
    // margin of 2 over the classical baseline, but the rolling mean falls to
    // the floor and de-qualifies the provider.
    let mut rolling = ProviderRegistry::with_policy(3, Decimal::from_int(2))?;
    let high = rolling.record_benchmark(&benchmark_with_hardware(130))?;
    assert!(high.qualified);
    let low = benchmark_with_hardware(104); // net 99 vs classical 97, margin 2
    for round in 0..3 {
        let result = rolling.record_benchmark(&low)?;
        assert!(
            result.statistically_significant,
            "round {round}: a margin of 2 with no spread is a significant advantage"
        );
        if round < 2 {
            assert!(
                result.qualified,
                "round {round}: rolling mean is still above the floor"
            );
        } else {
            assert!(
                !result.qualified,
                "round {round}: the rolling mean has reached the floor and must de-qualify"
            );
        }
    }
    assert!(
        !rolling.is_qualified(PROVIDER, WORKLOAD),
        "rolling degradation must remove the provider"
    );
    assert!(rolling.route_to_hardware(PROVIDER, WORKLOAD).is_err());
    Ok(())
}
