//! R12-RISK-4095: a non-linear book gives a nonzero gamma and vega finding.
//!
//! The market-risk row says book gamma and vega are measured (ADR 0492) and
//! limited by `MaxBookGamma` and `MaxBookVega`. Every fixture until this one
//! put the convexity on a single long leg. A book whose only convex leg is
//! long cannot tell a signed sum from a sum of absolutes, so a measurement
//! that dropped the sign of a short option would read the same and pass. It
//! also never set a linear-only book beside it, so nothing showed the
//! nonzero figure came from the options rather than from the notional.
//!
//! This book is one a desk could hold:
//! - a long index call, 200,000 notional, gamma 0.0005 and vega 0.004 per
//!   unit of notional;
//! - a short index put, -50,000 notional, gamma 0.0006 and vega 0.003;
//! - linear stock, 300,000 notional, whose catalogue record states zero
//!   Greeks.
//!
//! The book's gamma is 200,000 × 0.0005 − 50,000 × 0.0006 = 70. Its vega is
//! 200,000 × 0.004 − 50,000 × 0.003 = 650 per volatility point, 0.065% of
//! 1,000,000 equity. The findings are built the way `qip-kernel`'s hedge
//! stage builds them: `market_exposure::assess` on the absolute gamma, and
//! on the absolute vega over equity. Each limit is held to the same figure
//! from both sides of its bound.

use qip_core::Decimal;
use qip_risk::limits::{Convexity, Limit, LimitKind, LimitSet, RiskState};
use qip_risk::market_exposure::{Exposure, Verdict, assess};
use std::collections::BTreeMap;

const EQUITY: i64 = 1_000_000;
const BOOK_GAMMA: f64 = 70.0;
const BOOK_VEGA: f64 = 650.0;

fn convexity(gamma_per_notional: f64, vega_per_notional: f64) -> Convexity {
    Convexity {
        gamma_per_notional,
        vega_per_notional,
    }
}

/// The non-linear book, or with `linear_only` the same stock leg alone.
fn book(linear_only: bool) -> RiskState {
    let mut positions = BTreeMap::from([("STOCK".to_string(), Decimal::from_int(300_000))]);
    let mut greeks = BTreeMap::from([("STOCK".to_string(), Convexity::default())]);
    if !linear_only {
        positions.insert("INDEX-CALL".to_string(), Decimal::from_int(200_000));
        positions.insert("INDEX-PUT".to_string(), -Decimal::from_int(50_000));
        greeks.insert("INDEX-CALL".to_string(), convexity(0.0005, 0.004));
        greeks.insert("INDEX-PUT".to_string(), convexity(0.0006, 0.003));
    }
    RiskState {
        equity: Decimal::from_int(EQUITY),
        position_notionals: positions,
        convexity: greeks,
        ..RiskState::default()
    }
}

fn close(observed: f64, expected: f64) -> bool {
    (observed - expected).abs() < 1e-9
}

/// The book's convexity, and the two findings the hedge stage records from
/// it. Fails if a leg's sign is dropped (gamma would read 130 and vega 950),
/// if either option leg is left out, or if the stock's notional reaches
/// either figure.
///
/// Mutations in `src/limits.rs`, `RiskState::book_convexity`, each failing
/// this test, restored byte-for-byte:
/// - sum `notional.abs()` into gamma: 130 is read, not 70;
/// - leave vega unsummed: 0 is read, not 650;
/// - skip the first held instrument: INDEX-CALL is lost and gamma reads -30.
///
/// In `src/market_exposure.rs`, `assess`: file an unbounded figure as
/// `Within`, and the finding no longer says nobody stated a bound.
#[test]
fn a_non_linear_book_gives_a_nonzero_gamma_and_vega_finding_and_its_linear_leg_alone_gives_none() {
    let linear = book(true)
        .book_convexity()
        .unwrap_or_else(|instrument| panic!("premise: {instrument} has stated Greeks"));
    assert!(
        linear.gamma == 0.0 && linear.vega == 0.0,
        "premise: the stock leg alone is flat: {linear:?}"
    );

    let measured = book(false)
        .book_convexity()
        .unwrap_or_else(|instrument| panic!("{instrument} has stated Greeks and was unmeasured"));
    assert!(
        close(measured.gamma, BOOK_GAMMA) && close(measured.vega, BOOK_VEGA),
        "the book's convexity is not the signed sum over its legs: {measured:?}"
    );

    let gamma = assess(
        Exposure::Gamma,
        measured.gamma.abs(),
        None,
        "absolute book gamma",
    )
    .unwrap_or_else(|error| panic!("the gamma finding was refused: {}", error.message()));
    let vega_fraction = measured.vega.abs() / EQUITY as f64;
    let vega = assess(
        Exposure::Vega,
        vega_fraction,
        None,
        "absolute book vega over equity",
    )
    .unwrap_or_else(|error| panic!("the vega finding was refused: {}", error.message()));
    for finding in [&gamma, &vega] {
        assert!(
            finding.figure > 0.0,
            "the non-linear book gave a zero {:?} finding: {finding:?}",
            finding.exposure
        );
        // No owner has stated either bound (ADR 0492), so the finding is
        // recorded as unbounded and never read as inside one.
        assert_eq!(finding.verdict, Verdict::Unbounded, "{finding:?}");
    }
    assert!(close(gamma.figure, BOOK_GAMMA), "{gamma:?}");
    assert!(close(vega.figure, 0.00065), "{vega:?}");
}

/// The two limits read the same figures, from both sides of the bound. A
/// limit that admits the book just above the figure, and refuses it just
/// below, has read 70 and 0.065%. Neither limit ships in a default set,
/// because no owner stated a bound, so the bounds here are the test's own.
///
/// Mutation in `src/limits.rs`: hand the gamma arm of `LimitSet::check` the
/// vega figure. The book's 650 then passes no gamma bound near 70.
#[test]
fn both_convexity_limits_read_the_non_linear_books_figures_from_either_side_of_the_bound() {
    let state = book(false);
    let check = |kind: LimitKind| {
        LimitSet::new("non-linear book")
            .with(Limit::new("convexity", kind))
            .check(&state)
    };
    for (label, admits, refuses, figure) in [
        (
            "gamma",
            LimitKind::MaxBookGamma { limit: 71.0 },
            LimitKind::MaxBookGamma { limit: 69.0 },
            BOOK_GAMMA,
        ),
        (
            "vega",
            LimitKind::MaxBookVega { limit: 0.00066 },
            LimitKind::MaxBookVega { limit: 0.00064 },
            0.00065,
        ),
    ] {
        assert!(
            !check(admits).is_blocked(),
            "the {label} limit refused the book just above its figure"
        );
        let verdict = check(refuses);
        let breach =
            verdict.blocking().into_iter().next().unwrap_or_else(|| {
                panic!("the {label} limit admitted the book just below its figure")
            });
        assert!(
            close(breach.observed, figure),
            "the {label} limit read {} for a book whose figure is {figure}",
            breach.observed
        );
    }
}
