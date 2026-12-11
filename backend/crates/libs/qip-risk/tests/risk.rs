//! Risk metrics, factor decomposition and the limit engine.

// Exact comparison is deliberate where a degenerate input must yield exactly
// zero rather than something close to it.
#![allow(clippy::float_cmp)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::Decimal;
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::testing::approx_eq;
use qip_numerics::matrix::Matrix;
use qip_risk::factor::FactorRisk;
use qip_risk::limits::{
    EXPECTED_SHORTFALL_FIGURE, Limit, LimitKind, LimitSet, MAX_SANE_CRITICAL_MULTIPLE, RiskState,
    Severity, VALUE_AT_RISK_FIGURE, VOLATILITY_FIGURE,
};
use qip_risk::metrics::{
    self, DrawdownProfile, RiskMetrics, TailRisk, drawdown_profile, expected_shortfall,
    historical_var, parametric_var,
};
use std::collections::BTreeMap;

fn normal_returns(seed: u64, n: usize, mean: f64, sd: f64) -> Vec<f64> {
    let mut rng = Xoshiro256::seeded(seed);
    (0..n).map(|_| rng.normal_with(mean, sd)).collect()
}

// --- value at risk ----------------------------------------------------------

#[test]
fn historical_var_is_the_empirical_quantile() {
    // A hand-checkable series: returns from -0.10 to 0.09 in steps of 0.01.
    let returns: Vec<f64> = (0..20).map(|i| (i as f64 - 10.0) / 100.0).collect();
    let var_95 = historical_var(&returns, 0.95);
    // The 5th percentile of twenty ordered points sits near the worst.
    assert!((0.08..=0.10).contains(&var_95), "var {var_95}");
    // VaR is reported as a positive loss.
    assert!(var_95 > 0.0);
    // A higher confidence reaches further into the tail.
    assert!(historical_var(&returns, 0.99) >= var_95);
}

#[test]
fn expected_shortfall_always_exceeds_value_at_risk() {
    // The mean of the tail cannot be closer to zero than the tail's boundary.
    let returns = normal_returns(1, 2000, 0.0004, 0.012);
    for confidence in [0.90, 0.95, 0.99] {
        let var = historical_var(&returns, confidence);
        let shortfall = expected_shortfall(&returns, confidence);
        assert!(
            shortfall >= var - 1e-12,
            "at {confidence}: shortfall {shortfall} below var {var}"
        );
    }
}

#[test]
fn a_normal_model_understates_a_fat_tail() {
    // The reason both are computed and compared rather than one being chosen.
    // The tail has to be heavy *throughout*, not merely contaminated by rare
    // extremes: contamination that rare inflates the variance more than it
    // moves the 99% quantile, and a normal fit then overstates the loss.
    let mut rng = Xoshiro256::seeded(9);
    let fat_tailed: Vec<f64> = (0..6000).map(|_| rng.student_t(5.0) * 0.008).collect();

    let historical = historical_var(&fat_tailed, 0.99);
    let parametric = parametric_var(&fat_tailed, 0.99);
    assert!(
        historical > parametric,
        "historical {historical} should exceed parametric {parametric} on a fat tail"
    );

    let tail = TailRisk::compute(&fat_tailed);
    assert!(tail.tail_fatness > 1.0, "fatness {}", tail.tail_fatness);
    assert!(tail.understated_by_normal_model());
    assert!(
        tail.excess_kurtosis > 1.0,
        "kurtosis {}",
        tail.excess_kurtosis
    );
}

#[test]
fn rare_extreme_contamination_is_not_the_same_as_a_fat_tail() {
    // Worth pinning down, because it is a natural but wrong way to construct a
    // fat-tailed series: 1% of observations at ten times the volatility raises
    // the variance sharply while barely moving the 99% quantile, so the normal
    // fit ends up *over*stating the loss at that confidence.
    let mut rng = Xoshiro256::seeded(29);
    let contaminated: Vec<f64> = (0..6000)
        .map(|i| {
            if i % 100 == 0 {
                rng.normal_with(0.0, 0.08)
            } else {
                rng.normal_with(0.0, 0.008)
            }
        })
        .collect();
    assert!(
        parametric_var(&contaminated, 0.99) > historical_var(&contaminated, 0.99),
        "the normal fit is inflated by the rare extremes"
    );
    // The excess kurtosis still detects the non-normality, which is why the
    // tail assessment looks at both.
    assert!(TailRisk::compute(&contaminated).excess_kurtosis > 2.0);
}

#[test]
fn a_gaussian_series_is_not_flagged_as_fat_tailed() {
    let returns = normal_returns(21, 6000, 0.0, 0.01);
    let tail = TailRisk::compute(&returns);
    assert!(
        !tail.understated_by_normal_model(),
        "fatness {} kurtosis {}",
        tail.tail_fatness,
        tail.excess_kurtosis
    );
}

#[test]
fn degenerate_series_produce_zero_rather_than_nonsense() {
    assert_eq!(historical_var(&[], 0.95), 0.0);
    assert_eq!(parametric_var(&[0.01], 0.95), 0.0);
    assert_eq!(expected_shortfall(&[], 0.95), 0.0);
    assert_eq!(TailRisk::compute(&[]).var_99, 0.0);
}

// --- drawdown ---------------------------------------------------------------

#[test]
fn the_drawdown_profile_locates_the_peak_the_trough_and_the_recovery() {
    // Up to 120, down to 90, back to 130.
    let equity = vec![100.0, 110.0, 120.0, 105.0, 90.0, 100.0, 125.0, 130.0];
    let profile = drawdown_profile(&equity);

    assert!(
        approx_eq(profile.max_drawdown, 0.25, 1e-12),
        "dd {}",
        profile.max_drawdown
    );
    assert_eq!(profile.peak_index, 2);
    assert_eq!(profile.trough_index, 4);
    assert_eq!(profile.decline_periods, 2);
    assert_eq!(
        profile.recovery_periods,
        Some(2),
        "regained 120 two periods after the trough"
    );
    assert_eq!(
        profile.current_drawdown, 0.0,
        "the series ends at a new high"
    );
}

#[test]
fn an_unrecovered_drawdown_reports_no_recovery() {
    let equity = vec![100.0, 120.0, 80.0, 85.0, 90.0];
    let profile = drawdown_profile(&equity);
    assert!(approx_eq(profile.max_drawdown, 1.0 / 3.0, 1e-12));
    assert_eq!(profile.recovery_periods, None);
    assert!(approx_eq(profile.current_drawdown, 0.25, 1e-12));
}

#[test]
fn the_longest_underwater_period_is_tracked_separately_from_depth() {
    // A shallow but very long drawdown is harder to hold than a deep short one,
    // and depth alone cannot distinguish them.
    let mut shallow_long = vec![100.0];
    shallow_long.extend((0..50).map(|_| 95.0));
    shallow_long.push(105.0);
    let long = drawdown_profile(&shallow_long);

    let deep_short = vec![100.0, 60.0, 105.0];
    let short = drawdown_profile(&deep_short);

    assert!(
        short.max_drawdown > long.max_drawdown,
        "the deep one is deeper"
    );
    assert!(
        long.longest_underwater > short.longest_underwater,
        "the long one is longer: {} vs {}",
        long.longest_underwater,
        short.longest_underwater
    );
}

#[test]
fn a_monotonically_rising_curve_has_no_drawdown() {
    let equity: Vec<f64> = (0..50).map(|i| 100.0 + f64::from(i)).collect();
    let profile = drawdown_profile(&equity);
    assert_eq!(profile.max_drawdown, 0.0);
    assert_eq!(profile.longest_underwater, 0);
    assert_eq!(
        profile,
        DrawdownProfile {
            max_drawdown: 0.0,
            ..profile.clone()
        }
    );
}

// --- performance metrics ----------------------------------------------------

#[test]
fn sharpe_matches_a_hand_computed_value() {
    // Constant 0.1% daily return with no variation: the ratio is undefined,
    // and reporting zero is better than reporting infinity.
    let flat = vec![0.001; 100];
    let metrics = RiskMetrics::daily(&flat, 0.0);
    assert_eq!(metrics.sharpe_ratio, 0.0, "no variation means no ratio");
    assert!(
        metrics.annualised_return > 0.2,
        "0.1% daily compounds substantially"
    );

    // A series with known mean and standard deviation.
    let alternating: Vec<f64> = (0..252)
        .map(|i| if i % 2 == 0 { 0.02 } else { -0.01 })
        .collect();
    let metrics = RiskMetrics::daily(&alternating, 0.0);
    let mean = 0.005;
    let sd = 0.015;
    let expected = mean / sd * metrics::TRADING_DAYS.sqrt();
    assert!(
        approx_eq(metrics.sharpe_ratio, expected, 0.02),
        "sharpe {}",
        metrics.sharpe_ratio
    );
}

#[test]
fn sortino_exceeds_sharpe_when_the_downside_is_mild() {
    // Big upside moves and small downside ones: penalising only the downside
    // gives a higher ratio, which is the whole point of the measure.
    let returns: Vec<f64> = (0..252)
        .map(|i| if i % 3 == 0 { 0.03 } else { -0.005 })
        .collect();
    let metrics = RiskMetrics::daily(&returns, 0.0);
    assert!(
        metrics.sortino_ratio > metrics.sharpe_ratio,
        "sortino {} should exceed sharpe {}",
        metrics.sortino_ratio,
        metrics.sharpe_ratio
    );
}

#[test]
fn the_risk_free_rate_reduces_the_sharpe_ratio() {
    let returns = normal_returns(5, 1000, 0.0006, 0.01);
    let without = RiskMetrics::daily(&returns, 0.0);
    let with = RiskMetrics::daily(&returns, 0.05);
    assert!(with.sharpe_ratio < without.sharpe_ratio);
}

#[test]
fn a_short_record_is_flagged_as_statistically_meaningless() {
    // A Sharpe from thirty observations has a standard error near 0.2;
    // quoting it to two decimals is false precision.
    let short = RiskMetrics::daily(&normal_returns(7, 30, 0.001, 0.01), 0.0);
    assert!(!short.is_statistically_meaningful());
    assert!(
        short.sharpe_standard_error() > 2.0,
        "se {}",
        short.sharpe_standard_error()
    );

    let long = RiskMetrics::daily(&normal_returns(7, 2000, 0.001, 0.01), 0.0);
    assert!(long.is_statistically_meaningful());
    assert!(long.sharpe_standard_error() < short.sharpe_standard_error());
}

#[test]
fn a_noise_series_does_not_produce_a_significant_sharpe() {
    let noise = normal_returns(11, 1500, 0.0, 0.01);
    let metrics = RiskMetrics::daily(&noise, 0.0);
    assert!(
        !metrics.sharpe_is_significant(),
        "zero-mean noise gave a significant sharpe of {} with standard error {}",
        metrics.sharpe_ratio,
        metrics.sharpe_standard_error()
    );
    // Six years of daily data leaves roughly 0.4 of annualised Sharpe as noise.
    assert!(
        approx_eq(metrics.sharpe_standard_error(), 0.41, 0.05),
        "standard error {}",
        metrics.sharpe_standard_error()
    );

    let real = normal_returns(11, 1500, 0.0015, 0.01);
    assert!(RiskMetrics::daily(&real, 0.0).sharpe_is_significant());
}

#[test]
fn calmar_relates_return_to_the_worst_drawdown() {
    let returns: Vec<f64> = (0..504)
        .map(|i| if i == 100 { -0.15 } else { 0.0008 })
        .collect();
    let metrics = RiskMetrics::daily(&returns, 0.0);
    assert!(metrics.drawdown.max_drawdown > 0.10);
    assert!(metrics.calmar_ratio > 0.0);
    assert!(approx_eq(
        metrics.calmar_ratio,
        metrics.annualised_return / metrics.drawdown.max_drawdown,
        1e-9
    ));
}

#[test]
fn hit_rate_and_gain_to_pain_describe_the_shape_of_returns() {
    // Rarely right but large when it is: the classic trend-following shape.
    let returns: Vec<f64> = (0..100)
        .map(|i| if i % 5 == 0 { 0.06 } else { -0.01 })
        .collect();
    let metrics = RiskMetrics::daily(&returns, 0.0);
    assert!(approx_eq(metrics.hit_rate, 0.2, 1e-12));
    assert!(approx_eq(metrics.gain_to_pain, 6.0, 1e-9));
}

#[test]
fn benchmark_relative_measures_behave() {
    let benchmark = normal_returns(13, 800, 0.0004, 0.010);
    // A portfolio that is 1.5x the benchmark plus noise.
    let mut rng = Xoshiro256::seeded(17);
    let portfolio: Vec<f64> = benchmark
        .iter()
        .map(|b| 1.5 * b + rng.normal_with(0.0002, 0.003))
        .collect();

    let beta = metrics::beta(&portfolio, &benchmark);
    assert!(approx_eq(beta, 1.5, 0.1), "beta {beta}");

    let alpha = metrics::alpha(&portfolio, &benchmark, metrics::TRADING_DAYS);
    assert!(alpha > 0.0, "alpha {alpha}");

    let tracking = metrics::tracking_error(&portfolio, &benchmark, metrics::TRADING_DAYS);
    assert!(tracking > 0.0);
    assert!(metrics::information_ratio(&portfolio, &benchmark, metrics::TRADING_DAYS).is_finite());

    // A portfolio identical to the benchmark has zero tracking error and beta 1.
    assert!(approx_eq(metrics::beta(&benchmark, &benchmark), 1.0, 1e-9));
    assert!(approx_eq(
        metrics::tracking_error(&benchmark, &benchmark, metrics::TRADING_DAYS),
        0.0,
        1e-12
    ));
    assert_eq!(
        metrics::information_ratio(&benchmark, &benchmark, metrics::TRADING_DAYS),
        0.0
    );
}

// --- factor risk ------------------------------------------------------------

fn two_factor_model() -> FactorRisk {
    // Three assets on two factors. The first two load heavily on factor one.
    let exposures = Matrix::from_rows(&[vec![1.2, 0.1], vec![1.1, 0.0], vec![0.2, 0.9]]).unwrap();
    let factor_covariance =
        Matrix::from_rows(&[vec![0.0400, 0.0020], vec![0.0020, 0.0225]]).unwrap();
    FactorRisk::new(
        vec!["A".into(), "B".into(), "C".into()],
        vec!["market".into(), "rates".into()],
        exposures,
        factor_covariance,
        vec![0.0100, 0.0090, 0.0150],
    )
    .unwrap()
}

#[test]
fn factor_decomposition_splits_systematic_from_specific_risk() {
    let model = two_factor_model();
    let decomposition = model.decompose(&[0.4, 0.4, 0.2]).unwrap();

    assert!(decomposition.total_volatility > 0.0);
    // Variance adds, so the two components combine in quadrature.
    let recombined = (decomposition.factor_volatility.powi(2)
        + decomposition.specific_volatility.powi(2))
    .sqrt();
    assert!(approx_eq(recombined, decomposition.total_volatility, 1e-12));
    assert!((0.0..=1.0).contains(&decomposition.factor_share));
    assert!(decomposition.factor_share > 0.5, "a factor-driven book");
}

#[test]
fn asset_risk_contributions_sum_to_total_variance() {
    let model = two_factor_model();
    let weights = [0.5, 0.3, 0.2];
    let decomposition = model.decompose(&weights).unwrap();
    let sum: f64 = decomposition.asset_contributions.values().sum();
    assert!(
        approx_eq(sum, decomposition.total_volatility.powi(2), 1e-12),
        "contributions {sum} against variance {}",
        decomposition.total_volatility.powi(2)
    );
}

#[test]
fn factor_concentration_is_detected_despite_many_holdings() {
    // The failure this catches: a book of many names that is really one bet.
    let model = two_factor_model();
    let concentrated = model.decompose(&[0.5, 0.5, 0.0]).unwrap();
    assert!(
        concentrated.is_factor_concentrated(0.8),
        "{:?}",
        concentrated.factor_contributions
    );
    assert_eq!(concentrated.dominant_factor().unwrap().0, "market");

    // Effective bets is far below the position count when everything co-moves.
    assert!(
        concentrated.effective_bets() < 2.5,
        "effective bets {}",
        concentrated.effective_bets()
    );
}

#[test]
fn the_model_reconstructs_an_asset_covariance_matrix() {
    let model = two_factor_model();
    let covariance = model.asset_covariance().unwrap();
    assert!(covariance.is_symmetric(1e-12));
    assert!(covariance.is_positive_semidefinite(1e-9));
    // The diagonal is each asset's total variance and exceeds its specific part.
    for index in 0..3 {
        assert!(covariance.get(index, index) > model.specific_variance[index]);
    }
}

#[test]
fn the_model_is_estimated_from_return_histories() {
    let mut rng = Xoshiro256::seeded(23);
    let periods = 500;
    let mut factor_rows = Vec::with_capacity(periods);
    let mut asset_rows = Vec::with_capacity(periods);
    for _ in 0..periods {
        let market = rng.normal_with(0.0, 0.012);
        let rates = rng.normal_with(0.0, 0.006);
        factor_rows.push(vec![market, rates]);
        asset_rows.push(vec![
            1.3 * market + 0.1 * rates + rng.normal_with(0.0, 0.004),
            0.4 * market + 0.8 * rates + rng.normal_with(0.0, 0.003),
        ]);
    }

    let model = FactorRisk::estimate(
        vec!["A".into(), "B".into()],
        &Matrix::from_rows(&asset_rows).unwrap(),
        vec!["market".into(), "rates".into()],
        &Matrix::from_rows(&factor_rows).unwrap(),
    )
    .unwrap();

    assert!(
        approx_eq(model.exposures.get(0, 0), 1.3, 0.06),
        "beta {}",
        model.exposures.get(0, 0)
    );
    assert!(approx_eq(model.exposures.get(1, 1), 0.8, 0.06));
    assert!(model.specific_variance.iter().all(|v| *v > 0.0));
}

#[test]
fn a_mismatched_model_is_rejected_at_construction() {
    let exposures = Matrix::from_rows(&[vec![1.0, 0.0]]).unwrap();
    let covariance = Matrix::identity(2);
    assert!(
        FactorRisk::new(
            vec!["A".into(), "B".into()],
            vec!["f1".into(), "f2".into()],
            exposures.clone(),
            covariance.clone(),
            vec![0.01, 0.01],
        )
        .is_err(),
        "one exposure row for two assets"
    );
    assert!(
        FactorRisk::new(
            vec!["A".into()],
            vec!["f1".into(), "f2".into()],
            exposures,
            covariance,
            vec![-0.01],
        )
        .is_err(),
        "negative specific variance"
    );
}

// --- the limit engine -------------------------------------------------------

fn state() -> RiskState {
    RiskState {
        equity: Decimal::from_int(1_000_000),
        cash: Decimal::from_int(100_000),
        gross_exposure: Decimal::from_int(900_000),
        net_exposure: Decimal::from_int(700_000),
        position_notionals: BTreeMap::from([
            ("AAPL".to_string(), Decimal::from_int(80_000)),
            ("MSFT".to_string(), Decimal::from_int(60_000)),
        ]),
        axis_exposures: BTreeMap::from([(
            "sector".to_string(),
            BTreeMap::from([
                (
                    "information_technology".to_string(),
                    Decimal::from_int(300_000),
                ),
                ("financials".to_string(), Decimal::from_int(300_000)),
                ("energy".to_string(), Decimal::from_int(300_000)),
            ]),
        )]),
        volatility: 0.18,
        value_at_risk: BTreeMap::from([("0.99".to_string(), 0.03)]),
        expected_shortfall: BTreeMap::from([("0.97".to_string(), 0.05)]),
        drawdown: 0.05,
        daily_loss: 0.01,
        days_to_liquidate: BTreeMap::from([("AAPL".to_string(), 1.0)]),
        liquidatable_within: BTreeMap::from([("5".to_string(), 0.95)]),
        order_notional: None,
        order_subject: None,
        // Every figure above was computed, so nothing is filed as
        // unevaluated. A fixture with an entry here is a state no order may
        // pass, which is the property `pretrade.rs` tests separately.
        unevaluated: BTreeMap::new(),
        // No venue limit is exercised in this file; venue rules have their
        // pass and veto fixtures in limit_fixtures.rs.
        venue_exposures: BTreeMap::new(),
        // Nor is the survival ceiling; its fixtures are there too.
        survival_gross_ceiling: None,
        gross_before_order: None,
        margin_utilisation: None,
        margin_basis: None,
        funding_buffer: None,
        // No convexity limit is exercised here; its fixtures are in
        // limit_fixtures.rs.
        convexity: BTreeMap::new(),
        convexity_before_order: None,
    }
}

#[test]
fn a_compliant_state_passes_every_limit() {
    let limits = LimitSet::conservative_default();
    let check = limits.check(&state());
    assert!(!check.is_blocked(), "{}", check.reason());
    assert_eq!(check.evaluated, limits.len());
    assert_eq!(check.reason(), "within all limits");
}

#[test]
fn a_leverage_breach_blocks_and_forces_reduction() {
    let mut state = state();
    state.gross_exposure = Decimal::from_int(2_500_000);

    let check = LimitSet::conservative_default().check(&state);
    assert!(check.is_blocked());
    assert!(
        check.requires_reduction(),
        "excess leverage must force an unwind, not just a halt"
    );
    let blocking = check.blocking();
    assert!(blocking.iter().any(|b| b.limit_kind == "max_leverage"));
    assert!(check.reason().contains("leverage"), "{}", check.reason());
}

#[test]
fn an_axis_weight_breach_names_the_offending_bucket() {
    let mut state = state();
    state.axis_exposures.insert(
        "sector".to_string(),
        BTreeMap::from([
            (
                "information_technology".to_string(),
                Decimal::from_int(850_000),
            ),
            ("financials".to_string(), Decimal::from_int(50_000)),
        ]),
    );

    let check = LimitSet::conservative_default().check(&state);
    let breach = check
        .blocking()
        .into_iter()
        .find(|b| b.limit_kind == "max_axis_weight")
        .expect("a sector-weight breach");
    assert_eq!(breach.subject.as_deref(), Some("information_technology"));
    // 850k of a million in equity. The exact value, not `> 0.9`: the old
    // assertion held only because the denominator was the axis total (900k),
    // and a loose inequality would have survived the denominator changing
    // under it without anyone noticing which number was being read.
    assert!((breach.observed - 0.85).abs() < 1e-9, "{}", breach.observed);
    assert!(breach.detail.contains("sector"));
}

#[test]
fn no_limit_in_the_default_set_divides_by_a_number_the_order_itself_moves() {
    let limits = LimitSet::conservative_default();
    // Premise: the set is not empty, so an empty filter below would not be
    // mistaken for a set that satisfies the property.
    assert!(limits.len() >= 12);
    let offenders: Vec<&str> = limits
        .limits
        .iter()
        .filter(|limit| limit.kind.denominator_moves_with_the_order())
        .map(|limit| limit.name.as_str())
        .collect();
    // `sector-concentration` and `country-concentration` were share-of-gross
    // caps here until ADR 0027, and a share of gross is 100% for the first
    // position in an empty book — so the shipped set refused the first order
    // of every deployment that fed it a catalogue. This is the assertion that
    // would have caught it before a deployment did.
    assert!(
        offenders.is_empty(),
        "the shipped set holds a pre-trade veto whose answer does not depend on \
         the order's size: {offenders:?}"
    );
}

#[test]
fn a_severe_breach_is_escalated_to_critical() {
    let mut state = state();
    // Well beyond the 1.5x leverage limit.
    state.gross_exposure = Decimal::from_int(10_000_000);
    let check = LimitSet::conservative_default().check(&state);
    let worst = check.blocking()[0];
    assert_eq!(worst.severity, Severity::Critical);
    assert!(worst.utilisation > 4.0);
}

#[test]
fn approaching_a_limit_warns_without_blocking() {
    let mut state = state();
    // 1.4x against a 1.5x limit is inside but close.
    state.gross_exposure = Decimal::from_int(1_400_000);
    let check = LimitSet::conservative_default().check(&state);
    assert!(!check.is_blocked(), "a warning must not block");
    assert!(
        check
            .warnings()
            .iter()
            .any(|w| w.limit_kind == "max_leverage"),
        "expected a leverage warning"
    );
}

#[test]
fn a_minimum_limit_binds_from_below() {
    let mut state = state();
    state.cash = Decimal::from_int(5_000); // 0.5% against a 2% floor
    let check = LimitSet::conservative_default().check(&state);
    let breach = check
        .blocking()
        .into_iter()
        .find(|b| b.limit_kind == "min_cash_buffer")
        .expect("the cash floor should bind");
    assert!(breach.observed < breach.bound);

    let mut illiquid = state.clone();
    illiquid.cash = Decimal::from_int(100_000);
    illiquid.liquidatable_within.insert("5".to_string(), 0.30);
    let check = LimitSet::conservative_default().check(&illiquid);
    assert!(
        check
            .blocking()
            .iter()
            .any(|b| b.limit_kind == "min_liquidity"),
        "a book that cannot be exited must be blocked"
    );
}

#[test]
fn an_order_limit_is_only_evaluated_when_an_order_is_present() {
    let limits = LimitSet::new("orders").with(Limit::new(
        "order-size",
        LimitKind::MaxOrderNotional {
            limit: Decimal::from_int(100_000),
        },
    ));

    assert!(
        !limits.check(&state()).is_blocked(),
        "no order, nothing to check"
    );

    let mut with_order = state();
    with_order.order_notional = Some(Decimal::from_int(500_000));
    with_order.order_subject = Some("AAPL".to_string());
    let check = limits.check(&with_order);
    assert!(check.is_blocked());
    assert_eq!(check.blocking()[0].subject.as_deref(), Some("AAPL"));
}

#[test]
fn limit_checks_are_deterministic() {
    let limits = LimitSet::conservative_default();
    let state = state();
    let first = limits.check(&state);
    let second = limits.check(&state);
    assert_eq!(
        first, second,
        "the same inputs must give the same answer, always"
    );
}

#[test]
fn a_zero_equity_book_is_blocked_rather_than_dividing_by_zero() {
    let mut state = state();
    state.equity = Decimal::ZERO;
    let check = LimitSet::conservative_default().check(&state);
    assert!(
        check.is_blocked(),
        "an insolvent book cannot pass a ratio limit"
    );
    assert!(
        check
            .blocking()
            .iter()
            .all(|b| b.observed.is_infinite() || b.observed >= 0.0)
    );
}

#[test]
fn an_empty_limit_set_blocks_nothing_but_says_so() {
    let check = LimitSet::new("empty").check(&state());
    assert!(!check.is_blocked());
    assert_eq!(
        check.evaluated, 0,
        "an unconfigured limit set must be visible as such"
    );
}

#[test]
fn every_shipped_limit_explains_why_it_exists() {
    for limit in &LimitSet::conservative_default().limits {
        assert!(
            !limit.rationale.is_empty(),
            "{} must state why it exists so a breach explains itself",
            limit.name
        );
    }
}

// --- the tail limits --------------------------------------------------------
//
// `.claude/rules/domains/risk-and-execution.md` named `MaxExpectedShortfall`
// as the template of a control that cannot fire: `RiskState::expected_shortfall`
// was always empty, so the limit took its `None` arm on every book. These
// fixtures pin the lib-side derivation that fills the maps from a return
// series, keyed the way the limit reads them.

/// Mostly small gains, then a run of losses far outside them: the shape
/// expected shortfall exists to price and a volatility figure reports as
/// merely elevated.
fn returns_with_a_tail() -> Vec<f64> {
    vec![
        0.004, 0.005, 0.003, 0.003, -0.004, 0.005, 0.004, -0.002, 0.005, -0.09, -0.11, -0.13,
    ]
}

fn quiet_returns() -> Vec<f64> {
    (0..12)
        .map(|step| 0.001 + f64::from(step) * 0.0001)
        .collect()
}

/// The shared fixture with its tail maps emptied, so that a figure found
/// under a key can only have been put there by the derivation under test.
/// The first draft of these fixtures inherited the seeded `0.05` and its
/// "computed, not skipped" premise held with the derivation deleted.
fn state_with_no_tail_figures() -> RiskState {
    let mut state = state();
    state.expected_shortfall.clear();
    state.value_at_risk.clear();
    state
}

/// The shared fixture with `volatility` reset to zero, so a nonzero figure
/// found after `with_tail_risk` can only have come from the derivation under
/// test rather than the `0.18` the fixture otherwise carries.
fn state_with_no_volatility_figure() -> RiskState {
    let mut state = state();
    state.volatility = 0.0;
    state
}

#[test]
fn a_book_whose_expected_shortfall_breaches_the_limit_is_refused() {
    let limits = LimitSet::conservative_default();
    let state = state_with_no_tail_figures().with_tail_risk(&limits, &returns_with_a_tail());

    // Premise: the figure exists under the key the default limit reads. If
    // the map is empty the breach assertion measures nothing — which is the
    // state this fixture exists to end.
    let shortfall = state
        .expected_shortfall
        .get("0.97")
        .copied()
        .unwrap_or_else(|| {
            panic!(
                "no expected shortfall under the default limit's key; the map holds {:?}",
                state.expected_shortfall.keys().collect::<Vec<_>>()
            )
        });
    assert!(
        shortfall > 0.0,
        "a book with a tail has a shortfall of {shortfall}"
    );
    // And it is expected shortfall, not value at risk under another name: the
    // mean beyond the threshold is strictly worse than the threshold on this
    // series. A mutation swapping the two metrics passed until this held.
    let var = metrics::historical_var(&returns_with_a_tail(), 0.975);
    assert!(
        shortfall > var,
        "shortfall {shortfall} is not beyond value at risk {var}"
    );

    let check = limits.check(&state);
    let breach = check
        .blocking()
        .into_iter()
        .find(|b| b.limit_kind == "max_expected_shortfall")
        .unwrap_or_else(|| panic!("expected shortfall did not bind: {}", check.reason()));
    assert!(breach.observed > breach.bound);
    assert!(check.is_blocked());
}

#[test]
fn a_book_whose_expected_shortfall_sits_below_the_limit_passes() {
    let limits = LimitSet::conservative_default();
    let state = state_with_no_tail_figures().with_tail_risk(&limits, &quiet_returns());

    // Premise: computed, not skipped. A quiet book has a shortfall of zero
    // under a key the limit finds — the limit evaluated and found nothing.
    assert!(
        state.expected_shortfall.contains_key("0.97"),
        "nothing was computed, so nothing can be said about passing"
    );
    let check = limits.check(&state);
    assert!(
        !check
            .breaches
            .iter()
            .any(|b| b.limit_kind == "max_expected_shortfall"),
        "a book that only gained breached the tail limit: {}",
        check.reason()
    );
}

#[test]
fn value_at_risk_is_keyed_and_bound_the_same_way() {
    // The same defect, the other limit. VaR shared the empty map.
    let limits = LimitSet::conservative_default();
    let state = state_with_no_tail_figures().with_tail_risk(&limits, &returns_with_a_tail());
    let var = state
        .value_at_risk
        .get("0.99")
        .copied()
        .unwrap_or_else(|| panic!("no value at risk under the default limit's key"));
    assert!(
        var > 0.05,
        "premise: the tail exceeds the 5% bound, got {var}"
    );
    let check = limits.check(&state);
    assert!(
        check
            .blocking()
            .iter()
            .any(|b| b.limit_kind == "max_value_at_risk"),
        "{}",
        check.reason()
    );
}

#[test]
fn a_series_too_short_to_measure_leaves_the_maps_empty_rather_than_recording_zero() {
    // A zero nobody computed would pass the limit and read as evidence the
    // book has no tail.
    let limits = LimitSet::conservative_default();
    // Premise: the derivation does fill these maps on a series it can
    // measure, so an empty map below is a decision and not a no-op.
    let measurable = state_with_no_tail_figures().with_tail_risk(&limits, &[0.01, -0.02]);
    assert!(!measurable.expected_shortfall.is_empty());
    let bare = state_with_no_tail_figures().with_tail_risk(&limits, &[0.01]);
    assert!(bare.expected_shortfall.is_empty());
    assert!(bare.value_at_risk.is_empty());
}

/// R12-RISK-4095: a book with fewer than two returns cannot be measured, so
/// each tail figure the shipped set asks for is filed unevaluated (which
/// `PreTradeChecker::check` refuses while it stands), rather than `volatility` staying at the `0.0` the state
/// was built with and `MaxVolatility` passing on it. The boundary is held on
/// both sides: one return refuses, two measure and file nothing.
///
/// The failure this prevents: lane B15's callers reader found the early
/// return left `volatility` at its default on a book with fewer than two
/// returns, so the shipped volatility limit compared an invented zero.
///
/// Mutation: restore the early `return self` for a short series — the
/// unevaluated assertions fail.
#[test]
fn a_series_too_short_to_measure_files_every_tail_figure_unevaluated() {
    let limits = LimitSet::conservative_default();
    let fresh = state_with_no_tail_figures();
    // Premise: nothing is filed before, and the shipped set carries all
    // three tail limits.
    assert!(
        fresh.unevaluated.is_empty(),
        "premise: nothing filed before"
    );
    for kind in [
        "max_volatility",
        "max_value_at_risk",
        "max_expected_shortfall",
    ] {
        assert!(
            limits.limits.iter().any(|l| l.kind.label() == kind),
            "premise: the shipped set carries {kind}"
        );
    }
    for short in [&[][..], &[0.01][..]] {
        let state = state_with_no_tail_figures().with_tail_risk(&limits, short);
        for figure in [
            VOLATILITY_FIGURE,
            VALUE_AT_RISK_FIGURE,
            EXPECTED_SHORTFALL_FIGURE,
        ] {
            assert!(
                state.unevaluated.contains_key(figure),
                "{} return(s): {figure} is not filed unevaluated: {:?}",
                short.len(),
                state.unevaluated
            );
        }
    }
    let measured = state_with_no_tail_figures().with_tail_risk(&limits, &[0.01, -0.02]);
    assert!(
        measured.unevaluated.is_empty(),
        "two returns are measurable and file nothing: {:?}",
        measured.unevaluated
    );
    assert!(
        measured.volatility > 0.0,
        "two returns measure a volatility"
    );
}

// --- liquidity horizons: this crate does not derive them ---------------------
//
// `LimitKind::MinLiquidity` reads `liquidatable_within`, keyed by horizon,
// exactly the way `MaxExpectedShortfall` read `expected_shortfall` before
// `RiskState::with_tail_risk` existed. `with_tail_risk` closed that gap here
// because the tail *is* derivable here: a return series in, a quantile out.
//
// The liquidity figure is not. It needs average daily volume and market
// depth, which this crate has none of, so `RiskState::with_liquidity_horizons`
// derived it by refiltering day counts a caller had supplied — and handed a
// book with holdings and no counts it returned the state untouched. An
// untouched state is the same state a passing floor produces: empty map, empty
// `unevaluated`, `reason()` of "within all limits". It was the same fail-open
// that shipped once already, in the derivation `qip-kernel` uses, and closing
// it there cost sixty-one mutations.
//
// It is not repaired here, it is gone, and the reason it is gone rather than
// repaired matters: filing `RiskState::unevaluated` from inside that method
// would have meant inventing the reason. "Nobody ran a liquidity model" and
// "the liquidity model ran and refused" are facts about the caller, and
// `with_unevaluated`'s whole contract is that the producer states its own.
// The producer is `qip-kernel`'s `Platform::liquidatable_within`, over a
// ladder whose construction proved its own monotonicity, and it does file the
// refusal.
//
// The test below is the guard against the second derivation coming back.

#[test]
fn nothing_in_this_crate_fills_the_figure_the_liquidity_floor_reads() {
    // Every producer `qip-risk` offers, composed the way `qip-kernel`'s
    // `Platform::risk_state_from` composes them, over a book that holds
    // positions and has been marked with exit times inside the floor's own
    // horizon. If a liquidity derivation is ever re-added here, this is the
    // fixture that would fill the map, and this test fires.
    let limits = LimitSet::conservative_default();
    let mut state = state();
    state.value_at_risk.clear();
    state.expected_shortfall.clear();
    state.liquidatable_within.clear();
    state.days_to_liquidate =
        BTreeMap::from([("AAPL".to_string(), 1.0), ("MSFT".to_string(), 2.0)]);

    // Premise, in three parts, because an absence proves nothing on its own.
    // The book holds something to be illiquid; the floor is in the set and
    // would read the key `5`; and the composition below does fill the other
    // keyed figures, so an empty liquidity map is a decision and not a
    // no-op that emptied everything.
    assert!(
        !state.position_notionals.is_empty(),
        "premise: the book holds positions"
    );
    assert!(
        limits.limits.iter().any(|limit| matches!(
            limit.kind,
            LimitKind::MinLiquidity { days, .. } if (days - 5.0).abs() < 1e-12
        )),
        "premise: the shipped set carries a five-day liquidity floor"
    );
    let derived = state.with_tail_risk(&limits, &[0.01, -0.02, 0.015, -0.03]);
    assert!(
        !derived.value_at_risk.is_empty() && !derived.expected_shortfall.is_empty(),
        "premise: the crate's own producers did run and did fill what they can derive"
    );

    assert!(
        derived.liquidatable_within.is_empty(),
        "something in qip-risk derived the liquidity figure: {:?}. There is one producer of \
         it — qip-kernel's ladder — and it is the one that can file a refusal when it cannot \
         compute. A second writer here abstains silently, and MinLiquidity reads an abstention \
         and a pass as the same event.",
        derived.liquidatable_within
    );
    // And the floor therefore records nothing, which is only safe because the
    // real producer files `unevaluated` and `PreTradeChecker::check` refuses
    // on it. Asserted so that a future reader meets the whole bargain here
    // rather than half of it.
    assert!(
        !limits
            .check(&derived)
            .breaches
            .iter()
            .any(|b| b.limit_kind == "min_liquidity"),
        "the floor bound on a figure nobody in this crate computed"
    );
    assert!(
        derived.unevaluated.is_empty(),
        "this crate filed a refusal on someone else's behalf: {:?}",
        derived.unevaluated
    );
}

// --- volatility --------------------------------------------------------
//
// `RiskState::volatility` had exactly the defect
// `RiskState::expected_shortfall` once had, just without a map to make the
// absence visible: `RiskState::from_figures` never touches it and
// `PreTradeChecker::project` says outright that it leaves volatility as it
// stands, so `MaxVolatility` shipped in `LimitSet::conservative_default` and
// took the seeded default on every book that never happened to set the
// field by hand. `RiskState::with_tail_risk` now derives it from the same
// return series it already uses for value at risk and expected shortfall.

#[test]
fn a_book_whose_volatility_breaches_the_limit_is_refused() {
    let limits = LimitSet::conservative_default();
    let state = state_with_no_volatility_figure().with_tail_risk(&limits, &returns_with_a_tail());

    // Premise: the derivation actually computed something, and it is well
    // past the default 25% annualised bound — not a value the fixture's
    // zeroed starting point could have produced by accident.
    assert!(
        state.volatility > 0.25,
        "a tail this sharp should annualise well past the default bound, got {}",
        state.volatility
    );

    let check = limits.check(&state);
    let breach = check
        .blocking()
        .into_iter()
        .find(|b| b.limit_kind == "max_volatility")
        .unwrap_or_else(|| panic!("volatility did not bind: {}", check.reason()));
    assert!(breach.observed > breach.bound);
    assert!(check.is_blocked());
}

#[test]
fn a_book_whose_volatility_sits_below_the_limit_passes() {
    let limits = LimitSet::conservative_default();
    let state = state_with_no_volatility_figure().with_tail_risk(&limits, &quiet_returns());

    // Premise: computed, not left at the zero the fixture was reset to, and
    // still comfortably under the bound.
    assert!(
        state.volatility > 0.0,
        "nothing was computed, so nothing can be said about passing"
    );
    assert!(state.volatility < 0.25);

    let check = limits.check(&state);
    assert!(
        !check
            .breaches
            .iter()
            .any(|b| b.limit_kind == "max_volatility"),
        "a quiet book breached the volatility limit: {}",
        check.reason()
    );
}

#[test]
fn a_volatility_series_too_short_to_measure_leaves_the_field_untouched() {
    // A zero nobody computed would pass the limit and read as evidence the
    // book is calm, the same failure a recorded-zero tail figure would be.
    let limits = LimitSet::conservative_default();
    let seeded = state_with_no_volatility_figure();
    assert_eq!(
        seeded.volatility, 0.0,
        "premise: the fixture starts at zero"
    );

    let measurable = seeded
        .clone()
        .with_tail_risk(&limits, &returns_with_a_tail());
    assert!(measurable.volatility > 0.0);

    let bare = seeded.with_tail_risk(&limits, &[0.01]);
    assert_eq!(
        bare.volatility, 0.0,
        "a series too short to measure must leave the field alone, not record zero"
    );
}

// --- a figure that is not a number -------------------------------------------
//
// `Limit::assess` decided every breach with bare `<` and `>` on `f64`, and the
// file held no finiteness check at all. IEEE-754 makes both comparisons false
// against a `NaN`, so a poisoned figure came back as "no breach" while the
// limit went on counting in `LimitCheck::evaluated` — an evaluated, passing
// control that could not fire. This crate has shipped that shape twice
// already: `MaxExpectedShortfall` over an always-empty map, and the
// `daily-loss` cap over a field no producer wrote. A `NaN` is worse than
// either, because it arrives from arithmetic rather than from a missing
// writer, so it disarms whichever limit reads it on a book that is otherwise
// fully populated and looks healthy.

/// One poisoning of the shared fixture: the `limit_kind` label of the rule
/// that reads the figure, and the mutation that makes the figure unreadable.
type StatePoisoning = (&'static str, fn(&mut RiskState));

/// One poisoning of a limit's own configuration: the field name, for the
/// failure message, and the mutation.
type LimitPoisoning = (&'static str, fn(&mut Limit));

#[test]
fn a_shipped_limit_refuses_a_figure_that_is_not_a_number_instead_of_passing_it() {
    let limits = LimitSet::conservative_default();

    // Premise: the fixture passes the whole shipped set, so anything that
    // blocks below is the poisoned figure and not the fixture.
    let clean = limits.check(&state());
    assert!(
        !clean.is_blocked(),
        "premise: the clean fixture must pass, got {}",
        clean.reason()
    );

    let poisonings: [StatePoisoning; 6] = [
        ("max_volatility", |s| s.volatility = f64::NAN),
        ("max_drawdown", |s| s.drawdown = f64::NAN),
        ("max_daily_loss", |s| s.daily_loss = f64::NAN),
        ("max_value_at_risk", |s| {
            s.value_at_risk.insert("0.99".to_string(), f64::NAN);
        }),
        ("max_expected_shortfall", |s| {
            s.expected_shortfall.insert("0.97".to_string(), f64::NAN);
        }),
        ("min_liquidity", |s| {
            s.liquidatable_within.insert("5".to_string(), f64::NAN);
        }),
    ];

    for (limit_kind, poison) in poisonings {
        let mut poisoned = state();
        poison(&mut poisoned);
        let check = limits.check(&poisoned);
        assert!(
            check.is_blocked(),
            "a {limit_kind} figure of NaN read as a passing check: {}",
            check.reason()
        );
        let breach = check
            .blocking()
            .into_iter()
            .find(|b| b.limit_kind == limit_kind)
            .unwrap_or_else(|| {
                panic!("{limit_kind} did not refuse its own poisoned figure: {check:?}")
            });
        assert_eq!(
            breach.severity,
            Severity::Critical,
            "{limit_kind}: a figure nobody could compute is not fixed by sending less, which \
             is what Breach means and Critical does not"
        );
        assert!(
            breach.detail.contains("is not a comparison"),
            "{limit_kind} reported an ordinary breach rather than a refusal: {}",
            breach.detail
        );
        assert!(
            breach.observed.is_nan(),
            "{limit_kind} substituted {} for the figure it could not read; a substituted \
             number reads downstream as a measurement",
            breach.observed
        );
    }
}

#[test]
fn a_limit_whose_own_threshold_is_not_a_number_refuses_rather_than_going_quiet() {
    // The two thresholds are read by the same comparisons and fail the same
    // way: `bound * NaN` is `NaN` and `observed > NaN` is false, so a warning
    // threshold nobody validated silences the warning arm, and `ratio >= NaN`
    // is false, so a critical multiple of `NaN` downgrades every critical
    // breach to an ordinary one. Neither reads as wrong anywhere.
    let poisonings: [LimitPoisoning; 2] = [
        ("warning_threshold", |l| l.warning_threshold = f64::NAN),
        ("critical_multiple", |l| l.critical_multiple = f64::NAN),
    ];

    for (field, poison) in poisonings {
        let mut limit =
            Limit::new("leverage", LimitKind::MaxLeverage { limit: 1.5 }).with_rationale("fixture");

        // Premise: with both thresholds finite the fixture book (900k gross
        // on 1m of equity) is inside this limit, so the block below is the
        // threshold and not the book.
        let premise = LimitSet::new("fixture").with(limit.clone()).check(&state());
        assert_eq!(premise.evaluated, 1);
        assert!(
            !premise.is_blocked(),
            "premise for {field}: {}",
            premise.reason()
        );

        poison(&mut limit);
        let check = LimitSet::new("fixture").with(limit).check(&state());
        assert!(
            check.is_blocked(),
            "a limit whose {field} is NaN evaluated anyway and passed"
        );
    }
}

#[test]
fn an_insolvent_book_no_longer_passes_the_cash_buffer_floor() {
    // `RiskState::ratio` answers infinity when there is no equity to divide
    // by. On a ceiling that breached by ordinary arithmetic, which is what
    // the sentinel was for; on a floor it passed in silence, because `inf` is
    // not less than a cash bound of 0.02. So the one limit that exists to
    // notice a book has run out of money reported it inside its buffer.
    // `a_zero_equity_book_is_blocked_rather_than_dividing_by_zero` above could
    // not see this: the ceilings blocked, and the floor's abstention was
    // invisible behind them.
    let limits = LimitSet::conservative_default();

    // Premise: a solvent book passes the floor, so the breach below is the
    // insolvency and not a floor that refuses every book.
    let solvent = limits.check(&state());
    assert!(
        !solvent
            .breaches
            .iter()
            .any(|b| b.limit_kind == "min_cash_buffer"),
        "premise: {}",
        solvent.reason()
    );

    let mut insolvent = state();
    insolvent.equity = Decimal::ZERO;
    let check = limits.check(&insolvent);
    assert!(
        check
            .blocking()
            .iter()
            .any(|b| b.limit_kind == "min_cash_buffer"),
        "the cash floor abstained on a book with no equity: {}",
        check.reason()
    );
}

#[test]
fn a_return_series_carrying_a_value_that_is_not_a_number_refuses_the_tail_figures() {
    let limits = LimitSet::conservative_default();
    let bare = || {
        let mut state = state();
        state.value_at_risk.clear();
        state.expected_shortfall.clear();
        state.volatility = 0.0;
        state
    };
    let clean = [0.004, -0.09, 0.005, -0.11, 0.003, -0.13];

    // Premise: on a series it can measure the derivation fills all three
    // figures and files nothing, so an empty map below is a decision.
    let measured = bare().with_tail_risk(&limits, &clean);
    assert!(!measured.value_at_risk.is_empty());
    assert!(!measured.expected_shortfall.is_empty());
    assert!(measured.volatility > 0.0);
    assert!(measured.unevaluated.is_empty());

    let mut poisoned = clean.to_vec();
    poisoned[2] = f64::NAN;
    let refused = bare().with_tail_risk(&limits, &poisoned);

    // The hazard this catches and `Limit::assess` cannot see:
    // `qip_numerics::stats::quantile` *filters* non-finite values before it
    // sorts, so a value at risk derived from this series comes back finite and
    // plausible — a measurement of a book that does not exist — while
    // `stats::stddev` propagates, so volatility comes back NaN. One poisoned
    // series, two figures disagreeing about whether it could be measured at
    // all, and only the second visible to any comparison downstream.
    assert!(
        refused.value_at_risk.is_empty() && refused.expected_shortfall.is_empty(),
        "a tail figure was derived from a series that cannot be measured: {:?} / {:?}",
        refused.value_at_risk,
        refused.expected_shortfall
    );
    assert_eq!(
        refused.volatility, 0.0,
        "volatility was written from an unmeasurable series"
    );

    let named: Vec<&str> = refused.unevaluated.keys().map(String::as_str).collect();
    assert_eq!(
        named,
        vec![
            EXPECTED_SHORTFALL_FIGURE,
            VALUE_AT_RISK_FIGURE,
            VOLATILITY_FIGURE
        ],
        "the refusal must name every figure the limit set asked this producer for; an \
         unnamed one is a control whose silence nothing explains"
    );
    for (figure, refusal) in &refused.unevaluated {
        assert!(
            refusal.contains("return 2 of 6"),
            "{figure} does not say which return it could not use: {refusal}"
        );
    }
}

// --- the market factor (ADR 0058) --------------------------------------------

use qip_risk::market_factor::{MARKET_FACTOR, MINIMUM_OVERLAP, MarketFactor};

/// A close series that rises by `step` each period from `start`.
fn ramp(start: f64, step: f64, periods: usize) -> Vec<f64> {
    (0..periods).map(|i| start + step * i as f64).collect()
}

/// A close series whose *returns* vary, scaled by `amplitude`.
///
/// A constant growth rate is the trap here: every return is then identical,
/// the factor's variance is nil, and `beta` divides by nothing and answers
/// zero. Two of these tests were written that way first and reported a
/// confident beta of 0 for an instrument that was the entire factor, which is
/// what sent the module its variance floor.
fn wobble(start: f64, periods: usize, amplitude: f64) -> Vec<f64> {
    let mut closes = Vec::with_capacity(periods);
    let mut price = start;
    for i in 0..periods {
        closes.push(price);
        let swing = ((i as f64) * 0.7).sin() * 0.01 * amplitude;
        price *= 1.0 + swing;
    }
    closes
}

#[test]
fn an_instrument_with_too_short_an_overlap_carries_no_beta_rather_than_a_zero() {
    // The distinction the whole module is arranged around. A position nobody
    // could model and a position genuinely insensitive to a shock are
    // different facts, and reporting the first as zero understates a stressed
    // book by exactly the positions nobody measured.
    let mut tape = BTreeMap::new();
    tape.insert("LONG".to_string(), ramp(100.0, 1.0, MINIMUM_OVERLAP + 40));
    tape.insert("SHORT".to_string(), ramp(50.0, 0.5, 4));
    let factor = MarketFactor::estimate(&tape);

    // Premise: the factor was estimated at all, and the long instrument does
    // carry a beta — without that this test passes over a factor that models
    // nothing and proves only that nothing was modelled.
    assert!(!factor.is_empty(), "the factor was estimated from nothing");
    assert!(
        factor.beta_of("LONG").is_some(),
        "the instrument with a full history carries no beta, so the absence \
         below is not about the overlap"
    );

    assert_eq!(
        factor.beta_of("SHORT"),
        None,
        "an instrument with 3 return observations was given a beta; below \
         {MINIMUM_OVERLAP} the estimate swings on a single point and must be \
         absent rather than small"
    );
    assert_eq!(
        factor.modelled_count(),
        1,
        "modelled() must hold only what was actually modelled"
    );
}

#[test]
fn an_instrument_that_is_the_whole_factor_has_a_beta_of_one() {
    // With one instrument the equal-weighted mean of returns *is* that
    // instrument's return, so its beta against the factor is exactly one. The
    // arithmetic has a known answer here, which is what makes it a check
    // rather than a snapshot of whatever the code happened to produce.
    let mut tape = BTreeMap::new();
    tape.insert("ONLY".to_string(), wobble(100.0, MINIMUM_OVERLAP + 10, 1.0));
    let factor = MarketFactor::estimate(&tape);

    let beta = factor
        .beta_of("ONLY")
        .expect("the only instrument has a full overlap");
    assert!(
        (beta - 1.0).abs() < 1e-9,
        "an instrument that constitutes the entire factor has beta 1, not {beta}"
    );
}

#[test]
fn an_instrument_that_moves_twice_as_hard_as_the_factor_has_the_higher_beta() {
    // Two instruments, one twice as volatile as the other in the same
    // direction. Their betas must straddle one, and the leveraged one must be
    // the larger — a sign error or a swapped argument to `beta` inverts this.
    let periods = MINIMUM_OVERLAP + 60;
    let mut tape = BTreeMap::new();
    tape.insert("CALM".to_string(), wobble(100.0, periods, 0.5));
    tape.insert("WILD".to_string(), wobble(100.0, periods, 2.0));
    let factor = MarketFactor::estimate(&tape);

    let calm = factor.beta_of("CALM").expect("CALM has a full overlap");
    let wild = factor.beta_of("WILD").expect("WILD has a full overlap");
    assert!(
        wild > calm,
        "the instrument moving twice as hard has the lower beta ({wild} against {calm}); \
         the estimate's arguments are the wrong way round"
    );
    assert!(
        calm < 1.0 && wild > 1.0,
        "two instruments either side of their own mean must straddle a beta of one; \
         got {calm} and {wild}"
    );
}

#[test]
fn an_empty_tape_yields_a_factor_that_models_nothing_and_says_so() {
    let factor = MarketFactor::estimate(&BTreeMap::new());
    assert!(factor.is_empty());
    assert_eq!(factor.latest_return(), None);
    assert_eq!(factor.modelled_count(), 0);
    assert_eq!(factor.beta_of("ANYTHING"), None);
    // The name is the contract with the scenario library's shocks: a factor
    // published under another name is a factor no shock finds.
    assert_eq!(MARKET_FACTOR, "market");
}

#[test]
fn a_factor_that_never_moved_models_nothing_rather_than_reporting_zero_betas() {
    // `metrics::beta` divides by the benchmark's variance and answers 0.0
    // rather than dividing by zero, and 0.0 is indistinguishable downstream
    // from a genuine zero beta — a position reported immune to a market that
    // simply never moved. Every instrument stays unmodelled instead.
    let mut tape = BTreeMap::new();
    // A constant growth rate: every return identical, so the factor is flat.
    let flat: Vec<f64> = (0..MINIMUM_OVERLAP + 30)
        .map(|i| 100.0 * 1.01_f64.powi(i as i32))
        .collect();
    tape.insert("A".to_string(), flat.clone());
    tape.insert("B".to_string(), flat);
    let factor = MarketFactor::estimate(&tape);

    // Premise: the factor has a return series — it is flat, not absent, and
    // this test is about a factor that moved uniformly rather than one that
    // was never estimated.
    assert!(
        !factor.is_empty(),
        "the factor has no returns at all, so this proves nothing about variance"
    );
    assert_eq!(
        factor.modelled_count(),
        0,
        "a factor with no variance produced betas; every one of them is the \
         `0.0` that `beta` returns when it cannot divide, and downstream that \
         reads as immunity"
    );
}

#[test]
fn a_residual_variance_is_reported_exactly_where_a_beta_is_and_never_otherwise() {
    // The two halves of the single-factor model must arrive together. A caller
    // building a `FactorRisk` needs one exposure and one specific variance per
    // asset, and an instrument that carried a beta but no residual — or a
    // residual but no beta — would produce a model whose rows do not line up
    // with its assets. `FactorRisk::new` refuses a length mismatch; it cannot
    // see a *misalignment*, which would attribute one name's risk to another.
    let mut tape = BTreeMap::new();
    tape.insert("LONG".to_string(), wobble(100.0, MINIMUM_OVERLAP + 40, 1.0));
    tape.insert("ALSO".to_string(), wobble(100.0, MINIMUM_OVERLAP + 40, 2.3));
    // Too short to estimate anything from: this is what a newly listed name
    // looks like, and it is the reason the two maps could ever disagree.
    tape.insert("SHORT".to_string(), wobble(100.0, 4, 1.0));
    let factor = MarketFactor::estimate(&tape);

    // Premise: something was modelled, or the agreement below is vacuous.
    assert_eq!(
        factor.modelled_count(),
        2,
        "the two long series must both carry a beta for this to prove anything"
    );
    for instrument in ["LONG", "ALSO", "SHORT"] {
        assert_eq!(
            factor.beta_of(instrument).is_some(),
            factor.specific_variance_of(instrument).is_some(),
            "{instrument} has a beta and a residual that disagree about whether \
             it was modelled"
        );
    }
    // And the residual is a variance: never negative, whatever the sampling
    // noise in the subtraction did.
    for instrument in ["LONG", "ALSO"] {
        let residual = factor
            .specific_variance_of(instrument)
            .expect("modelled above");
        assert!(
            residual >= 0.0,
            "{instrument} has a negative residual variance ({residual}), which \
             `FactorRisk::new` refuses outright"
        );
    }
}

#[test]
fn the_factors_variance_is_the_variance_of_the_series_it_reports() {
    // `variance` is what a caller hands to a one-by-one factor covariance
    // matrix. If it were computed over anything but the series `returns`
    // exposes, the decomposition would be measured against a benchmark the
    // betas were not estimated against, and every contribution would be off by
    // a ratio nobody could see.
    let mut tape = BTreeMap::new();
    tape.insert("A".to_string(), wobble(100.0, MINIMUM_OVERLAP + 20, 1.0));
    tape.insert("B".to_string(), wobble(100.0, MINIMUM_OVERLAP + 20, 1.7));
    let factor = MarketFactor::estimate(&tape);

    // Premise: a factor that never moved would satisfy any claim about its
    // variance being some number, including zero.
    assert!(
        factor.returns().len() > MINIMUM_OVERLAP,
        "the factor must have a series for its variance to be a claim about one"
    );
    assert!(
        factor.variance() > 0.0,
        "a factor estimated from two wobbling series has variance"
    );
    let expected = qip_numerics::stats::variance(factor.returns());
    assert!(
        (factor.variance() - expected).abs() < 1e-18,
        "the reported variance {} is not the variance of the reported series {expected}",
        factor.variance()
    );
}

// --- the limits file --------------------------------------------------------

#[test]
fn a_limits_file_may_move_a_bound_but_not_remove_a_control() {
    // ADR 0061's rule for the file a signed recalibration produces. The
    // governed path loosens one bound at a time on evidence; a file that
    // dropped a limit would be a control removed by omission — the defect
    // this crate records under `MaxExpectedShortfall`, arriving by a
    // reviewed-looking route.
    let shipped = LimitSet::conservative_default();
    assert!(
        shipped
            .limits
            .iter()
            .any(|limit| limit.name == "expected-shortfall"),
        "the premise failed: the shipped set no longer carries expected-shortfall"
    );

    // The admitting half first, or every refusal below could be a parser
    // that refuses everything: the shipped set round-trips, and the same set
    // with one bound moved is admitted with the moved bound intact.
    let text = serde_json::to_string(&shipped).expect("the shipped set serialises");
    let read_back = LimitSet::from_document(&text, "shipped.json")
        .expect("the shipped set's own document is a valid limits file");
    assert_eq!(read_back, shipped);
    let moved = shipped
        .rebound("order-notional", 300_000.0)
        .expect("a known limit rebounds");
    let moved_text = serde_json::to_string(&moved).expect("serialises");
    let moved_back = LimitSet::from_document(&moved_text, "moved.json")
        .expect("a file that moves one bound is admitted");
    assert_eq!(
        moved_back
            .limits
            .iter()
            .find(|limit| limit.name == "order-notional")
            .map(|limit| limit.kind.bound()),
        Some(300_000.0),
        "the moved bound did not survive the round trip"
    );

    // A file that removes a control is refused, and the refusal names it.
    let mut without = shipped.clone();
    without
        .limits
        .retain(|limit| limit.name != "expected-shortfall");
    assert_eq!(without.len(), shipped.len() - 1);
    let refused = LimitSet::from_document(
        &serde_json::to_string(&without).expect("serialises"),
        "without.json",
    )
    .expect_err("a file that dropped expected-shortfall was admitted");
    assert!(
        refused.message().contains("expected-shortfall")
            && refused.message().contains("never remove a control"),
        "the refusal does not name the missing control: {}",
        refused.message()
    );
    assert!(
        refused.message().starts_with("configuration: without.json"),
        "the refusal does not name the file: {}",
        refused.message()
    );

    // And the other shapes a file must not take: a duplicated name, a bound
    // that is not positive, a threshold outside its range, a missing
    // rationale, an empty set.
    let mut duplicated = shipped.clone();
    duplicated.limits.push(shipped.limits[0].clone());
    assert!(
        duplicated
            .validate(&shipped)
            .expect_err("a duplicated name was admitted")
            .message()
            .contains("two limits named"),
    );
    let negative = shipped
        .rebound("leverage", -1.0)
        .expect_err("a negative bound was rebound");
    assert!(
        negative.message().contains("finite positive"),
        "{}",
        negative.message()
    );
    let mut threshold = shipped.clone();
    threshold.limits[0].warning_threshold = 1.5;
    assert!(
        threshold
            .validate(&shipped)
            .expect_err("a warning threshold above one was admitted")
            .message()
            .contains("warning threshold")
    );
    let mut unexplained = shipped.clone();
    unexplained.limits[0].rationale = String::new();
    assert!(
        unexplained
            .validate(&shipped)
            .expect_err("a limit with no rationale was admitted")
            .message()
            .contains("no rationale")
    );
    assert!(
        LimitSet::new("empty")
            .validate(&shipped)
            .expect_err("an empty set was admitted")
            .message()
            .contains("no limits")
    );
}

#[test]
fn a_file_that_keeps_every_shipped_name_but_swaps_order_notionals_kind_is_refused() {
    // Security review HIGH-1: the coverage loop used to check only
    // `names.contains(name)`, so a file that kept `order-notional`'s name but
    // replaced its kind with `MaxLeverage` — a per-order notional cap
    // becoming a leverage cap — passed. A reviewer checking "are all twelve
    // names present" would find them all; the control behind the name would
    // be gone.
    let shipped = LimitSet::conservative_default();
    let mut kind_swapped = shipped.clone();
    let order_notional = kind_swapped
        .limits
        .iter_mut()
        .find(|limit| limit.name == "order-notional")
        .expect("premise: the shipped set carries order-notional");
    // Premise: the replacement kind really is a different one, so a check
    // that could not tell the two apart would still pass by accident.
    assert_ne!(order_notional.kind.label(), "max_leverage");
    order_notional.kind = LimitKind::MaxLeverage { limit: 1000.0 };

    let text = serde_json::to_string(&kind_swapped).expect("serialises");
    let refused = LimitSet::from_document(&text, "kind-swapped.json")
        .expect_err("a file that swapped a limit's kind under its own name was admitted");
    assert!(
        refused.message().contains("order-notional") && refused.message().contains("kind"),
        "the refusal does not name the swapped kind: {}",
        refused.message()
    );
}

#[test]
fn a_file_that_turns_off_forces_reduction_on_a_forcing_shipped_limit_is_refused() {
    // The other half of "structurally compatible": a file that left
    // `leverage`'s kind and bound untouched but set `forces_reduction` to
    // `false` disarms the one thing that limit adds beyond blocking — see
    // `LimitCheck::requires_reduction` — while keeping every name the
    // coverage loop checks for presence.
    let shipped = LimitSet::conservative_default();
    let mut weakened = shipped.clone();
    let leverage = weakened
        .limits
        .iter_mut()
        .find(|limit| limit.name == "leverage")
        .expect("premise: the shipped set carries leverage");
    assert!(
        leverage.forces_reduction,
        "premise: the shipped leverage limit forces a reduction"
    );
    leverage.forces_reduction = false;

    let refused = weakened
        .validate(&shipped)
        .expect_err("a file that turned off forces_reduction on leverage was admitted");
    assert!(
        refused.message().contains("forces_reduction"),
        "{}",
        refused.message()
    );
}

#[test]
fn a_file_that_changes_a_concentration_limits_axis_under_its_own_name_is_refused() {
    // Axis, bucket, confidence and horizon are as much a part of what a
    // limit measures as its kind is: `sector-concentration` renamed to read
    // the `country` axis is a country cap wearing the sector cap's name and
    // rationale.
    let shipped = LimitSet::conservative_default();
    let mut axis_swapped = shipped.clone();
    let sector = axis_swapped
        .limits
        .iter_mut()
        .find(|limit| limit.name == "sector-concentration")
        .expect("premise: the shipped set carries sector-concentration");
    let LimitKind::MaxAxisWeight { axis, limit: bound } = &sector.kind else {
        panic!("premise: sector-concentration is a MaxAxisWeight");
    };
    assert_eq!(
        axis, "sector",
        "premise: sector-concentration reads the sector axis"
    );
    let bound = *bound;
    sector.kind = LimitKind::MaxAxisWeight {
        axis: "country".into(),
        limit: bound,
    };

    let refused = axis_swapped
        .validate(&shipped)
        .expect_err("a file that changed sector-concentration's axis to country was admitted");
    assert!(refused.message().contains("axis"), "{}", refused.message());
}

#[test]
fn a_file_with_a_critical_multiple_beyond_the_sane_range_is_refused() {
    // Security review HIGH-1's third admitted shape: `critical_multiple:
    // 1e300` passed the old validation, which only checked the multiple was
    // finite and at least one. A multiple that large can never be reached by
    // any breach a real book produces, so the critical escalation never
    // fires — the same "reads as protection and is not" defect this crate
    // already records for `MaxExpectedShortfall`.
    let shipped = LimitSet::conservative_default();
    let mut poisoned = shipped.clone();
    poisoned.limits[0].critical_multiple = 1e300;
    assert!(
        poisoned.limits[0].critical_multiple > MAX_SANE_CRITICAL_MULTIPLE,
        "premise: 1e300 exceeds the sane range"
    );

    let refused = poisoned
        .validate(&shipped)
        .expect_err("a critical multiple of 1e300 was admitted");
    assert!(
        refused.message().contains("critical multiple"),
        "{}",
        refused.message()
    );
}

#[test]
fn a_file_that_only_widens_every_bound_to_an_extreme_is_admitted_and_every_move_is_reported() {
    // ADR 0061 §7 deliberately does not refuse a looser bound — loosening
    // through the file is the governed path — so widening every bound to the
    // most extreme value its representation can carry must still be
    // admitted (security review HIGH-1's first shape). What changed is that
    // the loosening is no longer silent: `LimitSet::bound_differences` must
    // name every limit that moved.
    let shipped = LimitSet::conservative_default();
    let mut widened = shipped.clone();
    for limit in &mut widened.limits {
        let extreme = match &limit.kind {
            // The largest value that survives the `f64` -> `Decimal`
            // crossing in `LimitKind::with_bound`; `f64::MAX` itself does not
            // fit the notional and would make this a refusal instead of the
            // admission this test is about.
            LimitKind::MaxOrderNotional { .. } | LimitKind::MaxPositionNotional { .. } => {
                9.223_372_036_854_776e18
            }
            _ => f64::MAX,
        };
        limit.kind = limit
            .kind
            .with_bound(extreme)
            .expect("an extreme positive bound rebounds");
    }
    // Premise: every bound actually moved, or the assertions below would be
    // vacuous.
    for (widened_limit, shipped_limit) in widened.limits.iter().zip(shipped.limits.iter()) {
        assert_ne!(
            widened_limit.kind.bound(),
            shipped_limit.kind.bound(),
            "premise failed: {}'s bound did not move",
            shipped_limit.name
        );
    }

    let text = serde_json::to_string(&widened).expect("serialises");
    let admitted = LimitSet::from_document(&text, "widened.json").expect(
        "widening every bound to an extreme loosens every control rather than removing one",
    );
    let differences = admitted.bound_differences(&shipped);
    for shipped_limit in &shipped.limits {
        assert!(
            differences.contains(&shipped_limit.name),
            "{} was widened but not reported among the bound differences: {differences:?}",
            shipped_limit.name
        );
    }
    assert_eq!(
        differences.len(),
        shipped.len(),
        "a name outside the shipped set was reported as a difference: {differences:?}"
    );
}

#[test]
fn a_money_bound_that_rounds_to_zero_after_the_decimal_crossing_is_refused() {
    // Security review LOW-2: `with_bound`'s finite-positive check runs on
    // the `f64` before the crossing to `Decimal`, which rounds to nine
    // decimal places. `5e-324` and `1e-10` both pass that check and both
    // produce `Decimal(0)` — a bound that read positive as `f64` and was no
    // limit at all once it became the number `LimitSet::check` actually
    // compares against, admitting every order rather than refusing the
    // caller's mistake.
    let ceiling = LimitKind::MaxOrderNotional {
        limit: Decimal::from_int(250_000),
    };
    for sub_scale in [5e-324, 1e-10, 4e-10] {
        let refused = ceiling
            .with_bound(sub_scale)
            .expect_err(&format!("{sub_scale} rounded to zero and was admitted"));
        assert!(
            refused.message().contains("rounds to"),
            "{}",
            refused.message()
        );
    }
    // The admitting half, so the refusal above is a choice about the
    // rounding and not a constructor that refuses every small bound: a
    // bound that survives the crossing with something left is still
    // admitted.
    let admitted = ceiling
        .with_bound(1.0)
        .expect("a one-unit bound survives the crossing");
    assert_eq!(admitted.bound(), 1.0);
}

#[test]
fn a_limits_document_with_an_unrecognised_key_is_refused_at_the_root_and_on_a_limit() {
    // Security review LOW-3: an unrecognised key used to be silently
    // ignored rather than refused, both at the document's root and on one
    // of its limits — `autonomy_ceiling` and `live` were the review's own
    // examples. A document a reviewer approved because it named twelve
    // familiar limits could carry either kind of key and nobody would ever
    // see it again once the file loaded.
    let shipped = LimitSet::conservative_default();
    let mut value: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&shipped).expect("serialises"))
            .expect("the shipped set round-trips through serde_json::Value");

    // The admitting half first: the same value, unmodified, still loads —
    // so the refusals below are choices about the unrecognised keys and not
    // a parser that has started refusing every document.
    let unmodified = LimitSet::from_document(
        &serde_json::to_string(&value).expect("serialises"),
        "unmodified.json",
    )
    .expect("the shipped set's own document, round-tripped through Value, still loads");
    assert_eq!(unmodified, shipped);

    value
        .as_object_mut()
        .expect("the document is an object")
        .insert(
            "autonomy_ceiling".to_string(),
            serde_json::Value::String("autonomous_live".to_string()),
        );
    let root_refused = LimitSet::from_document(
        &serde_json::to_string(&value).expect("serialises"),
        "root-unknown-key.json",
    )
    .expect_err("a document with an unrecognised root key was admitted");
    assert!(
        root_refused.message().contains("root-unknown-key.json"),
        "the refusal does not name the file: {}",
        root_refused.message()
    );

    // Undo the root addition and add the other shape: an unrecognised key on
    // one limit rather than at the root.
    value
        .as_object_mut()
        .expect("the document is an object")
        .remove("autonomy_ceiling");
    value
        .as_object_mut()
        .expect("the document is an object")
        .get_mut("limits")
        .and_then(|limits| limits.as_array_mut())
        .and_then(|limits| limits.first_mut())
        .and_then(|limit| limit.as_object_mut())
        .expect("the first limit is an object")
        .insert("live".to_string(), serde_json::Value::Bool(true));
    let limit_refused = LimitSet::from_document(
        &serde_json::to_string(&value).expect("serialises"),
        "limit-unknown-key.json",
    )
    .expect_err("a document with an unrecognised key on one limit was admitted");
    assert!(
        limit_refused.message().contains("limit-unknown-key.json"),
        "the refusal does not name the file: {}",
        limit_refused.message()
    );
}

#[test]
fn a_set_or_limit_name_containing_a_control_character_is_refused() {
    // Security review LOW-4: a limit set's name reaches the boot banner's
    // `println!` unescaped, unlike a metric label (`qip-observability`'s
    // `escape_label_value` does escape those). A name of
    // `x"} 1\nqip_probe{y="` used to be admitted and could forge a line in
    // the process log the next time the banner printed. Refusing a control
    // character in `validate` closes it structurally rather than relying on
    // every future caller of the name to remember to escape it.
    let shipped = LimitSet::conservative_default();

    let mut set_name_poisoned = shipped.clone();
    set_name_poisoned.name = "x\"} 1\nqip_probe{y=\"".to_string();
    let refused = set_name_poisoned
        .validate(&shipped)
        .expect_err("a set name containing a newline was admitted");
    assert!(
        refused.message().contains("control character"),
        "{}",
        refused.message()
    );

    let mut limit_name_poisoned = shipped.clone();
    limit_name_poisoned.limits[0].name = "order-notional\nqip_probe 1".to_string();
    let refused = limit_name_poisoned
        .validate(&shipped)
        .expect_err("a limit name containing a newline was admitted");
    assert!(
        refused.message().contains("control character"),
        "{}",
        refused.message()
    );

    // The admitting half: an ordinary name with no control character is
    // untouched by this check.
    assert!(
        shipped.validate(&shipped).is_ok(),
        "the shipped set's own ordinary names were refused"
    );
}
