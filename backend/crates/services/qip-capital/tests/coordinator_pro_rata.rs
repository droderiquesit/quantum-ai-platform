//! R12-CAPITAL-9047 (decision 33.363): a pooled figure is shared across cells
//! in proportion to their weights and never claims more than the figure.

#![allow(clippy::expect_used)] // in a test the assertion is the deliverable

use qip_capital::coordinator::pro_rata;
use qip_core::{Decimal, dec};
use std::collections::BTreeMap;

fn weights(entries: &[(&str, &str)]) -> BTreeMap<String, Decimal> {
    entries
        .iter()
        .map(|(cell, weight)| {
            (
                (*cell).to_string(),
                Decimal::parse(weight).expect("a decimal"),
            )
        })
        .collect()
}

#[test]
fn a_figure_is_shared_in_proportion_and_never_past_itself() {
    let shares = pro_rata(dec!("100"), &weights(&[("a", "300"), ("b", "100")])).expect("shares");
    assert_eq!(shares["a"], dec!("75"));
    assert_eq!(shares["b"], dec!("25"));

    // A third each does not divide: truncated to a cent, so the sum is under
    // the figure and never over it.
    let thirds =
        pro_rata(dec!("100"), &weights(&[("a", "1"), ("b", "1"), ("c", "1")])).expect("shares");
    let sum = thirds
        .values()
        .fold(Decimal::ZERO, |sum, share| sum + *share);
    assert_eq!(thirds["a"], dec!("33.33"));
    assert!(sum <= dec!("100") && sum > dec!("99.9"), "{sum}");
}

#[test]
fn a_cell_holding_no_grant_is_claimed_nothing_and_nobody_to_claim_on_claims_nothing() {
    let shares = pro_rata(dec!("100"), &weights(&[("a", "5"), ("none", "0")])).expect("shares");
    assert_eq!(shares["none"], Decimal::ZERO);
    assert_eq!(shares["a"], dec!("100"));
    assert!(
        pro_rata(dec!("100"), &weights(&[("none", "0")]))
            .expect("shares")
            .is_empty()
    );
    assert!(
        pro_rata(dec!("100"), &BTreeMap::new())
            .expect("shares")
            .is_empty()
    );
}

#[test]
fn a_negative_figure_or_weight_is_refused_not_read_as_zero() {
    assert!(pro_rata(dec!("-1"), &weights(&[("a", "1")])).is_err());
    assert!(pro_rata(dec!("1"), &weights(&[("a", "-1")])).is_err());
}
