//! `qip quantum-benchmark`: the outside-production quantum/classical lane
//! (R12-OBS-9164, owner decisions 33.209 and 33.210).
//!
//! The failure these tests prevent: a delta objective that reads measured
//! before any benchmark lane ran, or a lane that records only non-negative
//! deltas as good outcomes. The committed instance set is fixed in-repo; the
//! lane runs it against the simulated provider, reports every signed delta,
//! and the ratio-1.00 objective reads unmeasured until the lane runs.

#![allow(clippy::panic_in_result_fn)]

use qip_cli::quantum_benchmark::{
    self, INSTANCE_SET_JSON, MISSING_BASELINE, WITH_BASELINE, committed_instances, delta_status,
    record_quantum_classical_check, run_committed,
};
use qip_core::error::Result;
use qip_observability::metrics::{Metrics, labels, names};

#[test]
fn the_committed_instance_set_is_fixed_valid_and_nonempty() -> Result<()> {
    let instances = committed_instances()?;
    let names: Vec<&str> = instances.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "three-bit-all-on",
            "four-bit-balanced",
            "four-bit-portfolio-tilt"
        ],
        "the fixed committed instance set moved"
    );
    assert!(instances.iter().all(|i| i.qubo.n > 0 && i.qubo.n <= 8));
    assert!(
        INSTANCE_SET_JSON.contains("Fixed committed QUBO instance set"),
        "the committed JSON does not declare itself the fixed set"
    );
    Ok(())
}

#[test]
fn the_lane_is_unmeasured_until_it_runs_and_records_every_signed_delta() -> Result<()> {
    let metrics = Metrics::new("quantum-benchmark-test");
    let before = delta_status(&metrics)?;
    assert!(
        !before.is_observed(),
        "the delta objective read measured before the benchmark lane ran"
    );
    assert!(
        (before.slo.target - 1.0).abs() < 1e-12,
        "{}",
        before.slo.target
    );

    let instances = committed_instances()?;
    let report = run_committed(&metrics)?;
    assert_eq!(
        report.rows.len(),
        instances.len(),
        "the lane skipped a fixed instance"
    );
    let snapshot = metrics.snapshot();
    for row in &report.rows {
        assert_eq!(
            row.outcome, WITH_BASELINE,
            "a fixed simulated instance was harvested without its baseline: {}",
            row.name
        );
        assert!(row.classical_objective.is_finite(), "{}", row.name);
        assert!(row.quantum_objective.is_finite(), "{}", row.name);
        assert!(row.delta.is_finite(), "{}", row.name);
        assert_eq!(
            snapshot.gauge(
                names::QUANTUM_CLASSICAL_DELTA,
                &labels([("instance", row.name.as_str())])
            ),
            Some(row.delta),
            "the signed delta of {} was not reported",
            row.name
        );
    }
    let after = delta_status(&metrics)?;
    assert!(after.is_observed(), "the lane did not record its checks");
    assert_eq!(after.observations, instances.len() as u64);
    assert!(
        (after.achieved - 1.0).abs() < 1e-12,
        "every fixed instance carried its baseline: {}",
        after.achieved
    );
    assert!(after.is_met, "ratio 1.00 was not met: {after:?}");
    assert_eq!(
        snapshot.counter(
            names::QUANTUM_CLASSICAL_CHECKS,
            &labels([("outcome", WITH_BASELINE)])
        ),
        instances.len() as u64
    );
    assert_eq!(
        snapshot.counter_total(names::QUANTUM_CLASSICAL_CHECKS),
        instances.len() as u64,
        "the lane recorded an unexpected outcome label"
    );
    Ok(())
}

#[test]
fn a_negative_delta_is_reported_as_baselined_and_a_missing_baseline_misses_ratio_one() -> Result<()>
{
    let negative = Metrics::new("negative-delta");
    let outcome = record_quantum_classical_check(&negative, "fixed-negative", Some(-0.25))?;
    assert_eq!(
        outcome, WITH_BASELINE,
        "a negative delta was treated as a missing baseline"
    );
    let snapshot = negative.snapshot();
    assert_eq!(
        snapshot.gauge(
            names::QUANTUM_CLASSICAL_DELTA,
            &labels([("instance", "fixed-negative")])
        ),
        Some(-0.25),
        "the negative delta was not reported"
    );
    let status = delta_status(&negative)?;
    assert_eq!(status.observations, 1);
    assert!((status.achieved - 1.0).abs() < 1e-12);
    assert!(
        status.is_met,
        "the delta is reported, not required to be positive"
    );

    let missing = Metrics::new("missing-baseline");
    let outcome = record_quantum_classical_check(&missing, "fixed-missing", None)?;
    assert_eq!(outcome, MISSING_BASELINE);
    let snapshot = missing.snapshot();
    assert_eq!(
        snapshot.gauge(
            names::QUANTUM_CLASSICAL_DELTA,
            &labels([("instance", "fixed-missing")])
        ),
        None,
        "a missing baseline reported a delta"
    );
    assert_eq!(
        snapshot.counter(
            names::QUANTUM_CLASSICAL_CHECKS,
            &labels([("outcome", MISSING_BASELINE)])
        ),
        1
    );
    let status = delta_status(&missing)?;
    assert_eq!(status.observations, 1);
    assert!((status.achieved - 0.0).abs() < 1e-12);
    assert!(
        !status.is_met,
        "one harvested result without a baseline met ratio 1.00"
    );
    Ok(())
}

#[test]
fn the_run_entry_runs_the_lane_and_names_each_signed_delta() -> Result<()> {
    let (lines, code) = quantum_benchmark::run(&[])?;
    assert_eq!(code, 0, "{lines:?}");
    assert!(
        lines
            .first()
            .is_some_and(|line| line.contains("committed instance(s)")),
        "{lines:?}"
    );
    for name in [
        "three-bit-all-on",
        "four-bit-balanced",
        "four-bit-portfolio-tilt",
    ] {
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with(name) && line.contains("delta")),
            "the command omitted {name}: {lines:?}"
        );
    }
    assert!(
        lines.last().is_some_and(
            |line| line.contains("quantum-classical-delta: observations=3")
                && line.contains("met=true")
        ),
        "{lines:?}"
    );
    let refusal = quantum_benchmark::run(&["extra".to_string()]);
    assert!(
        matches!(refusal, Err(ref error) if error.code() == "invalid"),
        "the command accepted an unexpected argument"
    );
    Ok(())
}

#[test]
fn the_qip_binary_runs_the_quantum_benchmark_command() -> Result<()> {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_qip"))
        .arg("quantum-benchmark")
        .output()
        .expect("the qip binary runs");
    assert!(
        output.status.success(),
        "qip quantum-benchmark failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("quantum/classical benchmark lane on 3 committed instance(s)"),
        "{stdout}"
    );
    for name in [
        "three-bit-all-on",
        "four-bit-balanced",
        "four-bit-portfolio-tilt",
    ] {
        assert!(
            stdout
                .lines()
                .any(|line| line.starts_with(name) && line.contains("delta")),
            "the binary omitted {name}: {stdout}"
        );
    }
    assert!(
        stdout.contains("quantum-classical-delta: observations=3") && stdout.contains("met=true"),
        "{stdout}"
    );

    let refused = std::process::Command::new(env!("CARGO_BIN_EXE_qip"))
        .args(["quantum-benchmark", "extra"])
        .output()
        .expect("the qip binary runs");
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("unexpected argument extra"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    Ok(())
}
