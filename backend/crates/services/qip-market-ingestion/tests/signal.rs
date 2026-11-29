//! The synthetic world's stated signal (decision 9 of
//! `docs/blueprint/owner-decisions-2026-11-28.md`): what the strength adds to
//! each spot path, and that it draws nothing from any stream.
//!
//! Two failures this file exists to stop. A signal knob whose zero still
//! drew from a stream would move every seeded path the platform's tests and
//! replayed demos depend on, while reading as "off". And a strength that did
//! not reach the price process would let a measurement of "the smallest
//! strength at which the cycle acts" sweep a number that changed nothing.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Duration, Timestamp};
use qip_market_ingestion::SyntheticEnvironment;
use qip_market_ingestion::synthetic::{EnvironmentConfig, signal_direction};

const STEPS: usize = 500;

fn world(strength: f64) -> SyntheticEnvironment {
    let config = EnvironmentConfig {
        step: Duration::from_secs(60),
        signal_strength: strength,
        ..EnvironmentConfig::default()
    };
    let mut world = SyntheticEnvironment::demo(Timestamp::from_secs(1_764_403_200), config);
    for _ in 0..STEPS {
        world.step();
    }
    world
}

/// Every spot instrument the strength is exactly additive on: no dated
/// contract (marked from its underlying, not stepped) and no anchor (a
/// reversion term reads the price the signal moved, so the two are not
/// separable).
fn separable(world: &SyntheticEnvironment) -> Vec<String> {
    world
        .instruments()
        .iter()
        .filter(|i| i.contract.is_none() && i.process.price_reversion == 0.0)
        .map(|i| i.symbol.clone())
        .collect()
}

/// At strength `s`, each separable instrument's log price after `STEPS`
/// steps sits exactly `STEPS × s × direction × √long_run_variance × √step`
/// above the same world at zero: the signal is a drift of `s` per-step
/// volatilities and nothing else, and it changes no draw: a signal that
/// drew from any stream would move the noise too, and the gap would miss
/// the drift by far more than the tolerance.
///
/// Mutation: deleting `+ signal` from `step_process`'s log return leaves
/// every gap at zero, and the first instrument's equality fails.
#[test]
fn the_stated_strength_shifts_each_spot_path_by_exactly_its_drift_and_nothing_else() {
    let strength = 0.5;
    let off = world(0.0);
    let on = world(strength);
    let names = separable(&off);
    assert!(
        names.len() >= 4,
        "premise: the demo world has spot instruments to measure, found {names:?}"
    );
    let directions: Vec<f64> = names
        .iter()
        .map(|n| signal_direction(EnvironmentConfig::default().seed, n))
        .collect();
    assert!(
        directions.contains(&1.0) && directions.contains(&-1.0),
        "premise: the signal pushes some instruments up and some down at the committed seed, \
         or a sign error could pass unseen: {directions:?}"
    );
    let step_years = Duration::from_secs(60).as_years_f64();
    for (name, direction) in names.iter().zip(&directions) {
        let process = &off
            .instruments()
            .iter()
            .find(|i| &i.symbol == name)
            .expect("the instrument is listed")
            .process;
        let expected = STEPS as f64
            * strength
            * direction
            * process.long_run_variance.sqrt()
            * step_years.sqrt();
        let gap = (on.price_of(name).unwrap() / off.price_of(name).unwrap()).ln();
        assert!(
            expected.abs() > 1e-3,
            "premise: the expected drift on {name} is measurable, {expected}"
        );
        assert!(
            (gap - expected).abs() < 1e-9,
            "{name}: the signal moved the log price by {gap}, the stated drift is {expected}"
        );
    }
}
