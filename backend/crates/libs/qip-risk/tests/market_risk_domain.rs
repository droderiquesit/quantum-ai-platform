//! The market-risk row (R12-RISK-4095): price, volatility, gap, basis,
//! Greeks, factor and causal-driver exposure each have a measurement and
//! either a deterministic limit or a recorded finding, and each is driven
//! here from both sides of its bound.
//!
//! The limits are the ones the shipped `LimitSet::conservative_default`
//! carries, found by name, so a limit renamed or dropped from the default
//! set fails here rather than leaving the row reading as covered. A
//! limit-backed row first proves the compliant state is admitted and then
//! that the breaching one names the limit: a rule that refuses everything
//! passes the second half alone, and a rule that never read the state passes
//! the first alone.
//!
//! Gap and basis have no shipped bound, because no owner has stated one and a
//! bound invented here would be an invented figure. They are recorded
//! findings, and the findings are driven through `assess` with a stated bound
//! on both sides and with none (`Unbounded`, never `Within`). Greeks are both:
//! a finding every cycle, and `MaxBookGamma`/`MaxBookVega` for an owner who
//! states a bound.
//!
//! `every_named_exposure_has_a_row` matches `Exposure` exhaustively, so a new
//! exposure kind without a row fails to compile.
//!
//! Mutations, each run and each failing the test named, files restored by
//! sha256 (`conservative_default` is in `src/limits.rs`):
//! - `factor-concentration` bound 1.20 to 9.0 fails
//!   `factor_exposure_is_bounded_by_the_shipped_limit`;
//! - `causal-driver-concentration` bound 0.50 to 0.95 fails
//!   `causal_driver_exposure_is_bounded_by_the_shipped_limit`;
//! - `volatility` bound 0.25 to 0.95 fails `volatility_is_bounded_by_the_shipped_limit`;
//! - `leverage` bound 1.5 to 15.0 fails
//!   `price_exposure_is_bounded_by_the_shipped_leverage_and_position_weight_limits`;
//! - `src/market_exposure.rs` `assess`: `figure > bound` to `figure >= bound` fails
//!   `gap_and_basis_are_recorded_findings_with_a_bound_on_both_sides` at its
//!   at-the-bound row;
//! - `LimitSet::evaluate`'s `MaxBookGamma` arm reading `book.vega` fails
//!   `greeks_are_bounded_when_an_owner_states_a_bound_and_recorded_when_none_does`;
//! - the `MaxBookVega` arm reading `book.gamma` with no division by equity
//!   fails the same test;
//! - `+ 0.05` on the bound in the position-weight, leverage and volatility
//!   arms, and `* 1.05` in the axis-weight arm (factor and causal driver),
//!   each fails `each_shipped_limit_admits_its_bound_exactly_and_refuses_the_next_step`;
//! - `+ 0.05` and `* 1.05` on the bound in the `MaxBookGamma` and `MaxBookVega`
//!   arms fail the at-bound rows of
//!   `greeks_are_bounded_when_an_owner_states_a_bound_and_recorded_when_none_does`;
//! - `assess`, for the basis finding alone (`bound + 0.05` only when the
//!   exposure is `Basis`), fails the basis iteration of the gap-and-basis test;
//! - `assess`: `figure > bound + 0.05` fails
//!   `gap_and_basis_are_recorded_findings_with_a_bound_on_both_sides` at its
//!   hair-under row.

use qip_core::Decimal;
use qip_risk::limits::{Convexity, LimitKind, LimitSet, RiskState};
use qip_risk::market_exposure::{
    BasisPosition, Exposure, GapWorld, Verdict, assess, book_basis_exposure, book_gap_exposure,
};
use qip_risk::shared_cause::{CAUSAL_DRIVER_AXIS, FACTOR_AXIS};
use std::collections::BTreeMap;

fn equity_book() -> RiskState {
    RiskState {
        equity: Decimal::from_int(1_000_000),
        gross_exposure: Decimal::from_int(900_000),
        ..RiskState::default()
    }
}

fn limit_named(name: &str) -> qip_risk::limits::Limit {
    LimitSet::conservative_default()
        .limits
        .iter()
        .find(|limit| limit.name == name)
        .unwrap_or_else(|| panic!("the shipped set carries no limit named `{name}`"))
        .clone()
}

/// Whether the one shipped limit `name` blocks on `state`. A breach inside the
/// warning band is a warning and blocks nothing; only a blocking one counts.
fn breaches(name: &str, state: &RiskState) -> bool {
    LimitSet::new("market-risk-domain")
        .with(limit_named(name))
        .check(state)
        .blocking()
        .iter()
        .any(|breach| breach.limit_name == name)
}

/// Compliant first, breaching second, both against the same limit.
fn bounded_both_sides(name: &str, compliant: &RiskState, breaching: &RiskState) {
    assert!(
        !breaches(name, compliant),
        "premise: `{name}` refuses even a compliant state"
    );
    assert!(
        breaches(name, breaching),
        "`{name}` admitted a state beyond its bound"
    );
}

#[test]
fn price_exposure_is_bounded_by_the_shipped_leverage_and_position_weight_limits() {
    let compliant = equity_book();
    let mut levered = equity_book();
    levered.gross_exposure = Decimal::from_int(2_000_000);
    bounded_both_sides("leverage", &compliant, &levered);

    let mut small = equity_book();
    small.position_notionals = BTreeMap::from([("AAPL".to_string(), Decimal::from_int(50_000))]);
    let mut dominant = equity_book();
    dominant.position_notionals =
        BTreeMap::from([("AAPL".to_string(), Decimal::from_int(300_000))]);
    bounded_both_sides("position-weight", &small, &dominant);
}

#[test]
fn volatility_is_bounded_by_the_shipped_limit() {
    let mut calm = equity_book();
    calm.volatility = 0.18;
    let mut wild = equity_book();
    wild.volatility = 0.40;
    bounded_both_sides("volatility", &calm, &wild);
}

fn axis_book(axis: &str, bucket: &str, notional: i64) -> RiskState {
    let mut state = equity_book();
    state.axis_exposures = BTreeMap::from([(
        axis.to_string(),
        BTreeMap::from([(bucket.to_string(), Decimal::from_int(notional))]),
    )]);
    state
}

#[test]
fn factor_exposure_is_bounded_by_the_shipped_limit() {
    // 1.2 of equity is the bound: 1.0 is inside it, 1.5 beyond.
    bounded_both_sides(
        "factor-concentration",
        &axis_book(FACTOR_AXIS, "market", 1_000_000),
        &axis_book(FACTOR_AXIS, "market", 1_500_000),
    );
}

#[test]
fn causal_driver_exposure_is_bounded_by_the_shipped_limit() {
    // 0.50 of equity is the bound: 0.40 is inside it, 0.60 beyond.
    bounded_both_sides(
        "causal-driver-concentration",
        &axis_book(CAUSAL_DRIVER_AXIS, "funding-stress", 400_000),
        &axis_book(CAUSAL_DRIVER_AXIS, "funding-stress", 600_000),
    );
}

/// Each shipped limit at its bound exactly, and one step past it. A rule that
/// is loosened or tightened by a few percent (`bound + 0.05`, `bound * 1.05`)
/// still refuses the far-side state and admits the near one, so only a pair
/// straddling the bound by a hair can tell the shipped figure from a nearby one.
#[test]
fn each_shipped_limit_admits_its_bound_exactly_and_refuses_the_next_step() {
    let mut at = equity_book();
    at.volatility = 0.25;
    let mut past = equity_book();
    past.volatility = 0.2501;
    bounded_both_sides("volatility", &at, &past);

    bounded_both_sides(
        "factor-concentration",
        &axis_book(FACTOR_AXIS, "market", 1_200_000),
        &axis_book(FACTOR_AXIS, "market", 1_200_100),
    );
    bounded_both_sides(
        "causal-driver-concentration",
        &axis_book(CAUSAL_DRIVER_AXIS, "funding-stress", 500_000),
        &axis_book(CAUSAL_DRIVER_AXIS, "funding-stress", 500_100),
    );

    let mut at = equity_book();
    at.gross_exposure = Decimal::from_int(1_500_000);
    let mut past = equity_book();
    past.gross_exposure = Decimal::from_int(1_500_100);
    bounded_both_sides("leverage", &at, &past);

    let mut at = equity_book();
    at.position_notionals = BTreeMap::from([("AAPL".to_string(), Decimal::from_int(100_000))]);
    let mut past = equity_book();
    past.position_notionals = BTreeMap::from([("AAPL".to_string(), Decimal::from_int(100_100))]);
    bounded_both_sides("position-weight", &at, &past);
}

#[test]
fn gap_and_basis_are_recorded_findings_with_a_bound_on_both_sides() {
    let worlds = [GapWorld {
        name: "tail-risk-event".into(),
        loss_fraction: 0.40,
    }];
    let (gap, name) = book_gap_exposure(&worlds, 1_000_000.0)
        .unwrap_or_else(|error| panic!("the gap was unmeasured: {}", error.message()));
    assert_eq!(name, "tail-risk-event");
    assert!((gap - 400_000.0).abs() < 1e-6, "gap read {gap}");
    let legs = [BasisPosition {
        label: "es-future".into(),
        // Large enough that a millionth of the figure is far above 0.05, so the
        // hair-under row below is not satisfied by a bound shifted by 0.05.
        notional: 100_000_000.0,
        basis_volatility: 0.005,
    }];
    let basis = book_basis_exposure(&legs, 4.0)
        .unwrap_or_else(|error| panic!("the basis was unmeasured: {}", error.message()));
    assert!(basis > 0.0, "a held hedge leg measured no basis");

    for (exposure, figure) in [(Exposure::Gap, gap), (Exposure::Basis, basis)] {
        let verdict = |bound: Option<f64>| {
            assess(exposure, figure, bound, "row")
                .unwrap_or_else(|error| panic!("{}", error.message()))
                .verdict
        };
        assert_eq!(
            verdict(Some(figure * 1.01)),
            Verdict::Within,
            "{exposure:?}"
        );
        assert_eq!(
            verdict(Some(figure)),
            Verdict::Within,
            "at the bound is within"
        );
        assert_eq!(
            verdict(Some(figure * 0.99)),
            Verdict::Breach,
            "{exposure:?}"
        );
        // A hair either side of the figure: a bound shifted by a few percent
        // still passes the 0.99 and 1.01 rows above, and these two do not.
        assert_eq!(
            verdict(Some(figure - 1e-6 * figure)),
            Verdict::Breach,
            "{exposure:?} a hair under the figure"
        );
        // An absolute hair, smaller than any shift the mutations make
        // (`bound + 0.05`), whatever the figure's scale: a relative one is
        // wider than 0.05 once the figure is large.
        assert_eq!(
            verdict(Some(figure - 0.01)),
            Verdict::Breach,
            "{exposure:?} 0.01 under the figure"
        );
        assert_eq!(
            verdict(Some(figure + 1e-9)),
            Verdict::Within,
            "{exposure:?} a hair over the figure"
        );
        assert_eq!(
            verdict(None),
            Verdict::Unbounded,
            "no stated bound must never read as within"
        );
    }
}

#[test]
fn greeks_are_bounded_when_an_owner_states_a_bound_and_recorded_when_none_does() {
    let mut book = equity_book();
    book.position_notionals = BTreeMap::from([("AAPL".to_string(), Decimal::from_int(80_000))]);
    book.convexity = BTreeMap::from([(
        "AAPL".to_string(),
        Convexity {
            gamma_per_notional: 0.001,
            vega_per_notional: 0.002,
        },
    )]);
    let limited = |kind: LimitKind| {
        LimitSet::new("greeks")
            .with(qip_risk::limits::Limit::new("greek", kind))
            .check(&book)
            .blocking()
            .iter()
            .any(|breach| breach.limit_name == "greek")
    };
    // Book gamma is 80,000 x 0.001 = 80; vega is 160 over a million.
    assert!(!limited(LimitKind::MaxBookGamma { limit: 90.0 }));
    assert!(limited(LimitKind::MaxBookGamma { limit: 70.0 }));
    assert!(!limited(LimitKind::MaxBookVega { limit: 0.0002 }));
    assert!(limited(LimitKind::MaxBookVega { limit: 0.0001 }));
    // At the bound and a hair under it (reader round 87): a bound shifted by
    // `+ 0.05` or `* 1.05` still passes the 90 and 70 rows above, and these
    // four do not. The premise comes first: the computed figures are the exact
    // doubles the bounds are written as, so "at the bound" is at it.
    let measured = book
        .book_convexity()
        .unwrap_or_else(|instrument| panic!("premise: {instrument} states its Greeks"));
    #[allow(clippy::float_cmp)]
    {
        assert_eq!(measured.gamma, 80.0, "premise: book gamma is exactly 80");
        assert_eq!(
            measured.vega / book.equity.to_f64(),
            0.00016,
            "premise: book vega over equity is exactly 0.00016"
        );
    }
    assert!(
        !limited(LimitKind::MaxBookGamma { limit: 80.0 }),
        "gamma exactly at its bound was refused"
    );
    assert!(
        limited(LimitKind::MaxBookGamma { limit: 79.999 }),
        "gamma just over its bound was admitted"
    );
    assert!(
        !limited(LimitKind::MaxBookVega { limit: 0.00016 }),
        "vega exactly at its bound was refused"
    );
    assert!(
        limited(LimitKind::MaxBookVega { limit: 0.000159 }),
        "vega just over its bound was admitted"
    );
    // No owner stated a bound, so the shipped set carries neither: the Greeks
    // reach the record as findings instead (see `non_linear_book.rs`).
    let shipped = LimitSet::conservative_default();
    assert!(
        shipped.limits.iter().all(|limit| !matches!(
            limit.kind,
            LimitKind::MaxBookGamma { .. } | LimitKind::MaxBookVega { .. }
        )),
        "a Greek bound shipped without an owner stating it"
    );
}

#[test]
fn every_named_exposure_has_a_row() {
    for exposure in [
        Exposure::Basis,
        Exposure::Gap,
        Exposure::Gamma,
        Exposure::Vega,
    ] {
        // Exhaustive on purpose: a new exposure kind must be given a row here.
        match exposure {
            Exposure::Basis | Exposure::Gap => {
                // gap_and_basis_are_recorded_findings_with_a_bound_on_both_sides
            }
            Exposure::Gamma | Exposure::Vega => {
                // greeks_are_bounded_when_an_owner_states_a_bound_and_recorded_when_none_does
            }
        }
    }
}
