//! The valuation against its reference model, and each stated rule against a
//! deal it passes and a deal it refuses.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Decimal, Timestamp, dec};
use qip_private_markets::valuation::{Deal, Structure, Target};
use serde::Deserialize;

const EXAMPLE: &str = include_str!("fixtures/example-deal.json");

#[derive(Deserialize)]
struct Golden {
    name: String,
    target: Target,
    structure: Structure,
    expected: Expected,
}

#[derive(Deserialize)]
struct Expected {
    verified_earnings: Decimal,
    cash_flow: Decimal,
    total_need: Decimal,
    yearly_debt_service: Decimal,
    stressed_covers: Vec<Option<Decimal>>,
    flips_at_price: Option<Decimal>,
}

fn today() -> Timestamp {
    Timestamp::parse_rfc3339("2026-12-30").unwrap()
}

fn example() -> Deal {
    serde_json::from_str(EXAMPLE).unwrap()
}

/// A deal every rule passes, so that a test can break one thing.
fn sound() -> Deal {
    let mut deal = example();
    deal.structure.asking_price = dec!("900000");
    let screen = deal.screen(today()).unwrap();
    assert!(screen.passes, "premise: {:?}", screen.findings);
    deal
}

/// The rules that refuse `deal`.
fn refused(deal: &Deal) -> Vec<&'static str> {
    let screen = deal.screen(today()).unwrap();
    assert_eq!(screen.passes, screen.findings.iter().all(|f| f.passed));
    screen
        .findings
        .iter()
        .filter(|finding| !finding.passed)
        .map(|finding| finding.rule)
        .collect()
}

#[test]
fn every_figure_matches_the_reference_model_to_the_cent() {
    // `golden.json` was written by running the published reference model,
    // `docs/blueprint-v4/tools/deal_model.py`, on each case. It was not
    // written by this code, which is what makes it a check.
    let cases: Vec<Golden> = serde_json::from_str(include_str!("fixtures/golden.json")).unwrap();
    assert!(cases.len() >= 10, "premise: ten or more cases");
    for case in cases {
        let deal = Deal {
            target: case.target,
            structure: case.structure,
            ..example()
        };
        let screen = deal.screen(today()).unwrap();
        let want = case.expected;
        let cents = |figure: Decimal| figure.round_dp(2);
        assert_eq!(
            cents(screen.verified_earnings),
            want.verified_earnings,
            "{}",
            case.name
        );
        assert_eq!(cents(screen.cash_flow), want.cash_flow, "{}", case.name);
        assert_eq!(cents(screen.total_need), want.total_need, "{}", case.name);
        assert_eq!(
            cents(screen.yearly_debt_service),
            want.yearly_debt_service,
            "{}",
            case.name
        );
        let covers: Vec<Option<Decimal>> =
            screen.stresses.iter().map(|s| s.cover.map(cents)).collect();
        assert_eq!(covers, want.stressed_covers, "{}", case.name);
        assert_eq!(
            screen.flips_at_price.map(cents),
            want.flips_at_price,
            "{}",
            case.name
        );
        // Sources pay for uses, whatever the structure.
        let sources = screen.debt + screen.buyer_cash + screen.investor_equity;
        assert!(
            (sources - screen.total_need).abs() < dec!("0.01"),
            "{}",
            case.name
        );
    }
}

#[test]
fn a_price_just_under_the_flip_passes_both_cover_rules_and_one_just_over_does_not() {
    let mut deal = example();
    let flip = deal.screen(today()).unwrap().flips_at_price.unwrap();
    deal.structure.asking_price = flip - dec!("1");
    assert!(refused(&deal).is_empty(), "{:?}", refused(&deal));
    deal.structure.asking_price = flip + dec!("1");
    assert!(!refused(&deal).is_empty());
}

#[test]
fn each_stated_rule_refuses_the_deal_that_breaks_it_and_only_that_rule() {
    let mut thin = sound();
    thin.policy.minimum_cover = dec!("4");
    assert_eq!(refused(&thin), ["Cash flow covers the debt"]);

    let mut fragile = sound();
    fragile.policy.minimum_stressed_cover = dec!("1.3");
    assert_eq!(
        refused(&fragile),
        ["Cash flow covers the debt in the worst stress case"]
    );

    let mut concentrated = sound();
    concentrated.policy.maximum_customer_share = dec!("0.17");
    assert_eq!(
        refused(&concentrated),
        ["No customer is too large a share of revenue"]
    );

    let mut claimed = sound();
    claimed.policy.maximum_unsupported_share = dec!("0.05");
    assert_eq!(
        refused(&claimed),
        ["The seller's claimed earnings are mostly evidenced"]
    );
}

#[test]
fn a_business_that_loses_money_does_not_pass_because_nothing_was_borrowed() {
    let mut deal = sound();
    deal.structure.bank_share = Decimal::ZERO;
    deal.structure.buyer_cash_share = Decimal::ONE;
    assert!(
        refused(&deal).is_empty(),
        "premise: a profitable one passes"
    );
    // Through costs, not claims: lower claimed earnings would trip the
    // evidence rule too, and this test would pass with the loss ignored.
    deal.target.replacement_manager = dec!("600000");
    let screen = deal.screen(today()).unwrap();
    assert!(screen.cash_flow.is_negative() && screen.cover.is_none());
    assert_eq!(
        refused(&deal),
        [
            "Cash flow covers the debt",
            "Cash flow covers the debt in the worst stress case"
        ]
    );
}

#[test]
fn an_all_cash_deal_that_one_customer_leaving_would_sink_is_refused_by_the_stress_rule() {
    let mut deal = sound();
    deal.structure.bank_share = Decimal::ZERO;
    deal.structure.buyer_cash_share = Decimal::ONE;
    assert!(
        refused(&deal).is_empty(),
        "premise: it passes while it holds up"
    );
    // Still profitable, and no longer able to lose a tenth of its revenue.
    deal.target.replacement_manager = dec!("500000");
    let screen = deal.screen(today()).unwrap();
    assert!(
        screen.cash_flow.is_positive(),
        "premise: the base case earns"
    );
    assert_eq!(
        refused(&deal),
        ["Cash flow covers the debt in the worst stress case"]
    );
}

#[test]
fn a_standby_note_with_no_bank_ahead_of_it_is_refused_because_nothing_would_measure_it() {
    let mut deal = sound();
    deal.structure.standby_share = dec!("0.05");
    deal.structure.buyer_cash_share = dec!("0.05");
    assert!(
        deal.screen(today()).is_ok(),
        "premise: behind a bank it is fine"
    );
    deal.structure.bank_share = Decimal::ZERO;
    deal.structure.standby_share = dec!("0.95");
    let refusal = deal.screen(today()).unwrap_err();
    assert!(refusal.message().contains("no bank loan"), "{refusal:?}");
}

#[test]
fn lending_terms_past_their_last_day_price_nothing_and_secondary_ones_say_so() {
    let mut deal = example();
    let screen = deal.screen(today()).unwrap();
    assert!(
        screen
            .caveats
            .iter()
            .any(|c| c.contains("secondary source")),
        "{:?}",
        screen.caveats
    );
    deal.lending.valid_through = "2026-12-30".into();
    assert!(deal.screen(today()).is_ok(), "the last day still counts");
    deal.lending.valid_through = "2026-12-29".into();
    let refusal = deal.screen(today()).unwrap_err();
    assert!(refusal.message().contains("ran out on 2026-12-29"));
}

#[test]
fn inputs_that_would_price_a_different_deal_are_refused() {
    type Break = fn(&mut Deal);
    let breaks: [(&str, Break); 7] = [
        ("shares that do not add up", |d| {
            d.structure.buyer_cash_share = dec!("0.05")
        }),
        ("a percentage written whole", |d| {
            d.target.largest_customer_share = dec!("18")
        }),
        ("a cost entered as negative", |d| {
            d.target.maintenance_capex = dec!("-30000")
        }),
        ("a cover limit below one", |d| {
            d.policy.minimum_cover = dec!("0.9")
        }),
        ("terms with no source", |d| d.lending.source = " ".into()),
        ("a fee band that leaves large loans free", |d| {
            d.lending.fee_bands.last_mut().unwrap().loan_up_to = Some(dec!("5000000"));
        }),
        ("fee bands out of order", |d| d.lending.fee_bands.swap(0, 1)),
    ];
    for (what, break_it) in breaks {
        let mut deal = sound();
        break_it(&mut deal);
        assert!(deal.screen(today()).is_err(), "{what} was accepted");
    }
    // A misspelt field is a figure somebody thinks was used.
    let misspelt = EXAMPLE.replace("\"maintenance_capex\"", "\"maintenance_capx\"");
    assert_ne!(misspelt, EXAMPLE, "premise");
    assert!(serde_json::from_str::<Deal>(&misspelt).is_err());
}
