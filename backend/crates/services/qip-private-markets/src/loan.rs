//! Level-payment loan arithmetic, exact to well under a cent.
//!
//! [`Decimal`] keeps nine decimal places. A monthly rate rounded there and then
//! compounded 120 or 360 times drifts by a fraction of a cent on a small loan
//! and by whole cents on a large one, so the compounding runs on sixteen places
//! and only the finished payment is rounded to a `Decimal`.

use qip_core::Decimal;
use qip_core::decimal::SCALE;
use qip_core::error::{Error, Result};

/// 10^16: the working precision of a compounding factor.
const FINE: i128 = 10_000_000_000_000_000;
/// The longest loan accepted, in years.
pub const MAX_YEARS: u32 = 40;

fn overflow() -> Error {
    Error::numeric("the loan arithmetic does not fit; check the amount, the rate and the term")
}

/// Rounded product of two numbers held at [`FINE`].
fn times(a: i128, b: i128) -> Result<i128> {
    a.checked_mul(b)
        .and_then(|product| product.checked_add(FINE / 2))
        .map(|product| product / FINE)
        .ok_or_else(overflow)
}

/// What one unit borrowed costs each month, at [`FINE`].
fn monthly_factor(annual_rate: Decimal, years: u32) -> Result<i128> {
    if annual_rate.is_negative() || annual_rate > Decimal::ONE {
        return Err(Error::invalid(format!(
            "a yearly rate is a fraction from 0 to 1, and this one is {annual_rate}; write 7% as \
             0.07"
        )));
    }
    if years == 0 || years > MAX_YEARS {
        return Err(Error::invalid(format!(
            "a loan runs from 1 to {MAX_YEARS} years, and this one says {years}"
        )));
    }
    let months = i128::from(years) * 12;
    if annual_rate.is_zero() {
        return Ok(FINE / months);
    }
    let rate = annual_rate
        .raw()
        .checked_mul(FINE / SCALE)
        .ok_or_else(overflow)?
        / 12;
    let mut growth = FINE;
    for _ in 0..months {
        growth = times(growth, FINE + rate)?;
    }
    // rate * growth / (growth - 1)
    rate.checked_mul(growth)
        .map(|numerator| numerator / (growth - FINE))
        .ok_or_else(overflow)
}

/// The level monthly payment that repays `principal` over `years`.
pub fn monthly_payment(principal: Decimal, annual_rate: Decimal, years: u32) -> Result<Decimal> {
    if principal.is_negative() {
        return Err(Error::invalid(format!(
            "a loan cannot be negative, and this one is {principal}"
        )));
    }
    let factor = monthly_factor(annual_rate, years)?;
    principal
        .raw()
        .checked_mul(factor)
        .and_then(|raw| raw.checked_add(FINE / 2))
        .map(|raw| Decimal::from_raw(raw / FINE))
        .ok_or_else(overflow)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use qip_core::dec;

    #[test]
    fn a_payment_matches_the_published_schedule_and_a_free_loan_is_split_evenly() {
        // The textbook figure: 100,000 at 6% over 30 years is 599.55 a month.
        let payment = monthly_payment(dec!("100000"), dec!("0.06"), 30).unwrap();
        assert_eq!(payment.round_dp(2), dec!("599.55"));
        let free = monthly_payment(dec!("1200"), Decimal::ZERO, 1).unwrap();
        assert_eq!(free.round_dp(6), dec!("100"));
    }

    #[test]
    fn a_large_loan_is_paid_to_the_cent_and_not_to_the_nine_places_a_rate_is_stored_at() {
        // The rate's twelfth does not end. Rounded to nine places before it
        // compounds, this payment is off by five cents.
        let payment = monthly_payment(dec!("250000000"), dec!("0.1025"), 10).unwrap();
        assert_eq!(payment.round_dp(2), dec!("3338475.05"));
    }

    #[test]
    fn a_rate_written_as_a_percentage_and_a_loan_without_a_term_are_refused() {
        assert!(monthly_payment(dec!("1000"), dec!("7"), 10).is_err());
        assert!(monthly_payment(dec!("1000"), dec!("-0.01"), 10).is_err());
        assert!(monthly_payment(dec!("1000"), dec!("0.07"), 0).is_err());
        assert!(monthly_payment(dec!("1000"), dec!("0.07"), MAX_YEARS + 1).is_err());
        assert!(monthly_payment(dec!("-1000"), dec!("0.07"), 10).is_err());
    }
}
