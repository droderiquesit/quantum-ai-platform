//! R12-COVERAGE-7184: ambient cognition cannot starve the reflex, risk, ledger
//! or custody paths, and the check that says so is a committed, repeatable one.
//!
//! The ambient-storm game day (`scripts/game-day/ambient-storm.mjs`) reads a
//! deployed deep brain, node and ledger through their `/metrics` and fails when
//! a bound is exceeded. Its bounds live in one file,
//! `scripts/game-day/ambient-storm-bounds.json`. A bound that a person could
//! loosen in that file while the platform's own objective stayed put would make
//! the drill pass a breach, so this suite holds each bound equal to the
//! critical-path objective `qip-observability` already commits
//! (`critical_paths.rs`), and holds the series the driver reads to series the
//! binaries record. The driver's behaviour (a breach, an unreachable target, a
//! missing series, a window with no storm) is `ambient-storm.spec.mjs`, run by
//! the scripts job.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;

fn read(relative: &str) -> String {
    let path = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn bounds() -> serde_json::Value {
    serde_json::from_str(&read("scripts/game-day/ambient-storm-bounds.json"))
        .expect("the bounds are JSON")
}

/// `(quantile, bound_ms)` of the `Slo::latency` the library commits under `name`.
fn committed_objective(name: &str) -> (f64, f64) {
    let text = read("backend/crates/libs/qip-observability/src/critical_paths.rs");
    let at = text
        .find(&format!("\"{name}\","))
        .unwrap_or_else(|| panic!("premise: critical_paths.rs commits {name}"));
    // Slo::latency(name, service, quantile, bound_ms, window)
    let call = &text[at..at
        + text[at..]
            .find("SloWindow")
            .expect("the call names its window")];
    let numbers: Vec<f64> = call
        .split(',')
        .filter_map(|token| token.trim().parse::<f64>().ok())
        .collect();
    assert_eq!(
        numbers.len(),
        2,
        "premise: {name}'s quantile and bound were read from {call:?}"
    );
    (numbers[0], numbers[1])
}

#[test]
fn bounds_are_committed_and_driver_refuses_a_breach() {
    let b = bounds();
    for (key, slo) in [("reflex", "decision-latency"), ("ledger", "ledger-commit")] {
        let (quantile, bound_ms) = committed_objective(slo);
        assert_eq!(
            b[key]["slo"], slo,
            "{key} names the objective it is held to"
        );
        assert_eq!(
            b[key]["quantile"].as_f64(),
            Some(quantile),
            "{key}: the drill's quantile differs from the committed {slo} objective"
        );
        assert_eq!(
            b[key]["bound_ms"].as_f64(),
            Some(bound_ms),
            "{key}: the drill's bound differs from the committed {slo} objective"
        );
    }

    // The driver reads the file rather than restating the numbers, and judges a
    // window rather than a total: the two ways a drill could be made to pass.
    let driver = read("scripts/game-day/ambient-storm.mjs");
    assert!(
        driver.contains("ambient-storm-bounds.json"),
        "the driver does not read the committed bounds"
    );
    assert!(
        driver.contains("b.count - a.count"),
        "the driver does not judge the window's observations"
    );
    assert!(
        driver.contains("within >= spec.quantile"),
        "the driver does not compare against the objective's quantile"
    );
    assert!(
        driver.contains("an ambient storm ran"),
        "the driver does not require that the storm happened"
    );
}

#[test]
fn every_series_the_driver_reads_is_one_a_binary_records() {
    let b = bounds();
    let metrics = read("backend/crates/libs/qip-observability/src/metrics.rs");
    for series in [
        b["storm"]["series"].as_str().unwrap(),
        b["reflex"]["series"].as_str().unwrap(),
        b["reflex"]["halted_series"].as_str().unwrap(),
        b["ledger"]["series"].as_str().unwrap(),
    ] {
        assert!(
            metrics.contains(&format!("= \"{series}\";")),
            "{series} is not a metric name the observability library defines, so the drill reads nothing"
        );
    }
    // And each is recorded, not merely named: the service that must emit it.
    for (file, constant) in [
        (
            "backend/crates/apps/qip-deepbrain/src/research.rs",
            "names::AMBIENT_ATTENTION",
        ),
        (
            "backend/crates/apps/qip-ledgerd/src/telemetry.rs",
            "names::LEDGER_COMMIT_LATENCY_MS",
        ),
    ] {
        assert!(
            read(file).contains(constant),
            "{file} no longer records {constant}"
        );
    }
}

#[test]
fn the_storm_bounds_cover_the_reflex_and_the_ledger_and_not_only_one_of_them() {
    let b = bounds();
    assert!(
        b["storm"]["min_delta"].as_f64().unwrap() >= 1.0,
        "a storm of zero events proves nothing"
    );
    let (reflex_q, _) = committed_objective("decision-latency");
    let (ledger_q, _) = committed_objective("ledger-commit");
    assert!(
        ledger_q > reflex_q,
        "premise: the ledger's objective is the stricter quantile, which the boundary test in the driver spec relies on"
    );
}
