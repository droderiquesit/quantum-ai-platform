//! The simulated venue's versioned fill rule (R12-ASSET-1160, ADR 0756).
//!
//! The fractional rule filled 60% of an order to nine decimal places, so a
//! sale of three lots left 1.2 lots after the immediate fill and the worked
//! remainder was whatever that arithmetic produced; a divestment then ended
//! with a sub-lot residue the ACT stage refuses, and a position never reached
//! `Closed` on the default cycle. The whole-lot rule floors every fill to
//! lots; the fractional rule stays selectable so a journal sealed under it
//! replays under it.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::ids::{ObjectId, OrderId};
use qip_core::time::Timestamp;
use qip_core::{Decimal, dec};
use qip_execution_engine::broker::{Broker, FillRule, SimulatedBroker, SimulationSettings};
use qip_execution_engine::order::{Order, OrderType, Side};

fn now() -> Timestamp {
    Timestamp::from_secs(1_700_000_000)
}

fn order(side: Side, quantity: &str) -> Order {
    Order::new(
        OrderId::from_string("ord-fill-rule"),
        ObjectId::from_string("obj-AAA"),
        side,
        Decimal::parse(quantity).unwrap(),
        OrderType::Market,
        dec!("100"),
        "prop-1",
        vec!["hyp-1".to_string()],
        "momentum",
        now(),
    )
}

/// The default fraction (60%) and rule, never rejecting, so only the rule varies.
fn settings() -> SimulationSettings {
    SimulationSettings::default()
        .with_rejection_probability(0.0)
        .expect("zero is a probability")
}

fn immediate(settings: SimulationSettings, side: Side, quantity: &str) -> Result<Decimal> {
    let mut broker = SimulatedBroker::new(settings, 1);
    let fills = broker.submit(&order(side, quantity), now())?;
    assert_eq!(fills.len(), 1, "premise: the order filled once: {fills:?}");
    Ok(fills[0].quantity)
}

/// Mutation: make `FillRule::applied` return `quantity` for `WholeLots`, and
/// the 60% of three lots is 1.8 again, failing the first assertion.
#[test]
fn the_default_rule_floors_the_immediate_fill_of_a_three_lot_sale_to_one_whole_lot() -> Result<()> {
    assert_eq!(
        settings().fill_rule(),
        FillRule::WholeLots,
        "premise: the default rule"
    );
    assert_eq!(
        settings().immediate_fill_fraction(),
        dec!("0.6"),
        "premise: the default fraction"
    );
    assert_eq!(immediate(settings(), Side::Sell, "3")?, dec!("1"));
    Ok(())
}

#[test]
fn the_fractional_rule_is_still_selectable_and_fills_the_unrounded_fraction_so_a_sealed_journal_replays()
-> Result<()> {
    let legacy = settings().with_fill_rule(FillRule::Fractional);
    assert_eq!(immediate(legacy, Side::Sell, "3")?, dec!("1.8"));
    Ok(())
}

/// Mutation: drop the `.max(lot)` in `FillRule::applied` and a one-lot order
/// fills floor(0.6) = nothing, failing this test.
#[test]
fn a_one_lot_order_fills_its_lot_and_does_not_rest_as_a_purchase_nobody_works() -> Result<()> {
    assert_eq!(immediate(settings(), Side::Buy, "1")?, dec!("1"));
    Ok(())
}

#[test]
fn an_order_smaller_than_a_lot_keeps_its_fractional_fill_because_flooring_it_would_make_it_untradeable()
-> Result<()> {
    assert_eq!(immediate(settings(), Side::Buy, "0.5")?, dec!("0.3"));
    Ok(())
}

/// Mutation: make the worked fill skip `applied` and 1.8 asked fills 1.8.
#[test]
fn a_worked_fill_is_floored_to_whole_lots_and_never_exceeds_what_was_asked() -> Result<()> {
    let mut broker = SimulatedBroker::new(settings(), 1);
    let sale = order(Side::Sell, "3");
    let worked = broker.work(&sale, dec!("1.8"), now())?;
    assert_eq!(worked.len(), 1, "premise: the work filled: {worked:?}");
    assert_eq!(worked[0].quantity, dec!("1"), "1.8 asked is one whole lot");
    let sub_lot = broker.work(&sale, dec!("0.7"), now())?;
    assert_eq!(
        sub_lot[0].quantity,
        dec!("0.7"),
        "less than a lot asked is filled as asked and never raised to a lot"
    );
    let whole = broker.work(&sale, dec!("2"), now())?;
    assert_eq!(whole[0].quantity, dec!("2"));
    Ok(())
}

#[test]
fn settings_written_before_the_rule_existed_read_back_as_the_fractional_rule_and_new_ones_round_trip()
-> Result<()> {
    let current = serde_json::to_value(settings())?;
    assert_eq!(
        current["fill_rule"], "whole_lots",
        "premise: the field is written"
    );
    let back: SimulationSettings = serde_json::from_value(current.clone())?;
    assert_eq!(back, settings());

    let mut sealed = current;
    sealed
        .as_object_mut()
        .expect("settings encode as an object")
        .remove("fill_rule");
    let replayed: SimulationSettings = serde_json::from_value(sealed)?;
    assert_eq!(
        replayed.fill_rule(),
        FillRule::Fractional,
        "a journal sealed before the rule existed was read back under the current default"
    );
    Ok(())
}

#[test]
fn frictionless_settings_keep_the_fractional_rule_because_flooring_would_be_a_friction() {
    assert_eq!(
        SimulationSettings::frictionless().fill_rule(),
        FillRule::Fractional
    );
}
