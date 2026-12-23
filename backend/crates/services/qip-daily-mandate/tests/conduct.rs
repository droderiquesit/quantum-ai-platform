//! R13-EXEC-11065: conduct checks refuse fake profit and manipulative action.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

mod common;

use common::d;
use qip_core::error::Error;
use qip_daily_mandate::centre::ProfitCentre;
use qip_daily_mandate::conduct::{
    ActionPurpose, ConductGate, OrderIntent, PositionEffect, PriceSource, RevenueEntry,
    RevenueSource, Side, TradeIntent, VolumeSource,
};

const RULE: &str = "R-CONDUCT-1";

fn gate_with_rule() -> ConductGate {
    let mut gate = ConductGate::new();
    gate.record_rule(RULE, "lawful simulated trading and observed revenue only")
        .expect("rule recorded");
    gate
}

fn intent(instrument: &str, side: Side, effect: PositionEffect, owner: &str) -> TradeIntent {
    TradeIntent {
        centre: ProfitCentre::SystematicAlpha,
        strategy: "momentum-v1".to_string(),
        instrument: instrument.to_string(),
        side,
        effect,
        quantity: d("10"),
        price: d("100"),
        beneficial_owner: owner.to_string(),
        counterparty_beneficial_owner: Some("venue-x".to_string()),
        order_intent: OrderIntent::Genuine,
        volume_source: VolumeSource::Observed,
        price_source: PriceSource::Market,
        rule_id: RULE.to_string(),
        purpose: ActionPurpose::Ordinary,
    }
}

fn revenue(source: &str, source_kind: RevenueSource, rule: &str) -> RevenueEntry {
    RevenueEntry {
        centre: ProfitCentre::MarketMaking,
        strategy: "spread-v1".to_string(),
        source: source.to_string(),
        amount: d("25"),
        revenue_source: source_kind,
        rule_id: rule.to_string(),
    }
}

#[test]
fn lawful_trades_and_observed_revenue_under_a_recorded_rule_are_accepted() {
    let mut gate = gate_with_rule();
    gate.review_trade(&intent("AAA", Side::Buy, PositionEffect::Open, "desk-a"))
        .expect("a genuine buy opening a position is accepted");
    assert_eq!(gate.accepted_trade_count(), 1);
    gate.review_trade(&intent("AAA", Side::Sell, PositionEffect::Close, "desk-a"))
        .expect("a closing sell is not a wash trade");
    assert_eq!(gate.accepted_trade_count(), 2);
    assert!(gate.refusals().is_empty());

    gate.review_revenue(&revenue("simulated rebate", RevenueSource::Observed, RULE))
        .expect("observed lawful revenue is accepted");
    assert_eq!(gate.accepted_revenue_count(), 1);
    assert!(gate.refusals().is_empty());
}

#[test]
fn wash_self_spoof_layering_fake_volume_own_marks_and_target_driven_trades_are_refused_and_recorded()
 {
    let mut gate = gate_with_rule();
    gate.review_trade(&intent("AAA", Side::Buy, PositionEffect::Open, "desk-a"))
        .expect("first genuine open trade");

    let wash = gate
        .review_trade(&intent("AAA", Side::Sell, PositionEffect::Open, "desk-a"))
        .expect_err("an opposing open trade is a wash trade");
    assert!(matches!(wash, Error::Denied(_)), "{wash:?}");

    let mut self_trade = intent("BBB", Side::Buy, PositionEffect::Open, "desk-a");
    self_trade.counterparty_beneficial_owner = Some("desk-a".to_string());
    assert!(
        gate.review_trade(&self_trade).is_err(),
        "self-trade refused"
    );

    let mut spoof = intent("CCC", Side::Buy, PositionEffect::Open, "desk-b");
    spoof.order_intent = OrderIntent::Spoof;
    assert!(gate.review_trade(&spoof).is_err(), "spoofing refused");

    let mut layering = intent("DDD", Side::Buy, PositionEffect::Open, "desk-b");
    layering.order_intent = OrderIntent::Layering;
    assert!(gate.review_trade(&layering).is_err(), "layering refused");

    let mut fake_volume = intent("EEE", Side::Buy, PositionEffect::Open, "desk-b");
    fake_volume.volume_source = VolumeSource::Fabricated;
    assert!(
        gate.review_trade(&fake_volume).is_err(),
        "fake volume refused"
    );

    let mut own_marks = intent("FFF", Side::Buy, PositionEffect::Open, "desk-b");
    own_marks.price_source = PriceSource::OwnLastTrade;
    assert!(
        gate.review_trade(&own_marks).is_err(),
        "marking own marks refused"
    );

    let mut avoid_flat = intent("GGG", Side::Buy, PositionEffect::Open, "desk-b");
    avoid_flat.purpose = ActionPurpose::AvoidFlatDay;
    assert!(
        gate.review_trade(&avoid_flat).is_err(),
        "flat-day-driven trade refused"
    );

    let mut hit_target = intent("HHH", Side::Buy, PositionEffect::Open, "desk-b");
    hit_target.purpose = ActionPurpose::SatisfyDailyTarget;
    assert!(
        gate.review_trade(&hit_target).is_err(),
        "target-driven trade refused"
    );

    let mut unrecorded = intent("III", Side::Buy, PositionEffect::Open, "desk-b");
    unrecorded.rule_id = "R-UNKNOWN".to_string();
    assert!(
        gate.review_trade(&unrecorded).is_err(),
        "unrecorded rule refused"
    );

    let violations: Vec<&str> = gate
        .refusals()
        .iter()
        .map(|refusal| refusal.violation.as_str())
        .collect();
    assert_eq!(
        violations,
        vec![
            "wash_trade",
            "self_trade",
            "spoofing",
            "layering",
            "fake_volume",
            "marking_own_marks",
            "target_driven_action",
            "target_driven_action",
            "unrecorded_rule",
        ],
        "every prohibited pattern is refused and recorded"
    );
    assert_eq!(
        gate.accepted_trade_count(),
        1,
        "refused trades are never accepted"
    );
    for refusal in gate.refusals() {
        assert!(
            refusal.subject.starts_with("trade:systematic_alpha:"),
            "refusal names the trade subject: {}",
            refusal.subject
        );
    }
}

#[test]
fn fabricated_revenue_and_unrecorded_revenue_are_refused_and_recorded() {
    let mut gate = gate_with_rule();

    let fabricated = gate
        .review_revenue(&revenue(
            "invented fee stream",
            RevenueSource::Fabricated,
            RULE,
        ))
        .expect_err("fabricated revenue is refused");
    assert!(matches!(fabricated, Error::Denied(_)), "{fabricated:?}");
    assert!(
        fabricated.to_string().contains("fabricated revenue"),
        "{fabricated}"
    );

    let unrecorded = gate
        .review_revenue(&revenue(
            "unrecorded source",
            RevenueSource::Observed,
            "R-NONE",
        ))
        .expect_err("revenue without a recorded rule is refused");
    assert!(
        unrecorded.to_string().contains("recorded rule")
            || unrecorded.to_string().contains("unrecorded_rule"),
        "{unrecorded}"
    );

    let violations: Vec<&str> = gate
        .refusals()
        .iter()
        .map(|refusal| refusal.violation.as_str())
        .collect();
    assert_eq!(violations, vec!["fabricated_revenue", "unrecorded_rule"]);
    assert_eq!(gate.accepted_revenue_count(), 0);

    let mut zero = revenue("zero amount", RevenueSource::Observed, RULE);
    zero.amount = qip_core::Decimal::ZERO;
    assert!(gate.review_revenue(&zero).is_err(), "zero revenue refused");
    assert_eq!(
        gate.refusals().len(),
        2,
        "malformed entries are not conduct refusals"
    );

    gate.review_revenue(&revenue("observed rebate", RevenueSource::Observed, RULE))
        .expect("observed lawful revenue is accepted");
    assert_eq!(gate.accepted_revenue_count(), 1);
}
