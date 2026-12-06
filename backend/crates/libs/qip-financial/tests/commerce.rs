//! Contract tests for the simulated commerce plane.

// Fixture helpers outside `#[test]` functions state their premises with
// `expect`; a failed premise should stop the test with its name.
#![allow(clippy::expect_used)]

use qip_core::{Decimal, dec};
use qip_financial::commerce::*;
use qip_financial::physical::{
    Customs, Leg, LogisticsTerms, MarketplaceFees, Returns, Spoilage, TransportMode,
};
use std::collections::BTreeSet;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Deterministic generator so the property tests need no dependency.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

// ---- Scout (COMMERCE-008)

fn obs(channel: Channel, price: Decimal, avail: u32, prev: u32) -> Observation {
    Observation {
        product: "widget".into(),
        venue: format!("{channel:?}"),
        channel,
        price,
        reference_price: dec!("100"),
        units_available: avail,
        units_previously_available: prev,
    }
}

#[test]
fn product_scout_emits_one_typed_candidate_per_opportunity_kind_and_none_for_a_quiet_market() {
    let quiet = [
        obs(Channel::Retail, dec!("100"), 10, 10),
        obs(Channel::Auction, dec!("100"), 1, 1),
        obs(Channel::Wholesale, dec!("120"), 50, 50),
    ];
    assert!(!quiet.is_empty(), "premise: the quiet fixture has readings");
    assert!(scout(&quiet).is_empty(), "a quiet market produced a find");

    let busy = [
        obs(Channel::Retail, dec!("80"), 10, 10),
        obs(Channel::Auction, dec!("60"), 1, 1),
        obs(Channel::Liquidation, dec!("40"), 500, 500),
        obs(Channel::Wholesale, dec!("55"), 1000, 1000),
        obs(Channel::Retail, dec!("100"), 2, 10),
    ];
    let kinds: Vec<OpportunityKind> = scout(&busy).iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        vec![
            OpportunityKind::PriceGap,
            OpportunityKind::Auction,
            OpportunityKind::Liquidation,
            OpportunityKind::Wholesale,
            OpportunityKind::SupplyShock
        ]
    );
}

// ---- Resolver (COMMERCE-009, -010)

fn listing(
    id: &str,
    brand: &str,
    model: &str,
    variant: &str,
    gtin: Option<&str>,
    seller: &str,
) -> Listing {
    Listing {
        id: id.into(),
        region: "one-region".into(),
        brand: brand.into(),
        model: model.into(),
        variant: variant.into(),
        gtin: gtin.map(String::from),
        seller: seller.into(),
    }
}

#[test]
fn listings_of_one_product_under_different_identifiers_resolve_to_one_identity() {
    let ls = [
        listing(
            "amazon-us-1",
            "Acme",
            "Phone X",
            "256GB Black",
            Some("0001"),
            "acme",
        ),
        listing("ebay-uk-9", "ACME", "phone  x", "256gb black", None, "shop"),
        listing(
            "de-retail-3",
            "Acme",
            "Phone X",
            "256GB Black",
            Some("0001"),
            "mart",
        ),
    ];
    let r = Resolver::default().resolve(&ls).expect("resolves");
    let ids: BTreeSet<_> = r.values().map(|i| i.id.clone()).collect();
    assert_eq!(r.len(), 3, "premise: every listing resolved");
    assert_eq!(ids.len(), 1, "one product resolved to {ids:?}");
}

fn in_region(mut l: Listing, region: &str) -> Listing {
    l.region = region.into();
    l
}

/// R12-COMMERCE-5092, the region clause. One product listed in two regions,
/// once joined by text and once by GTIN, is one identity, and the span names
/// exactly those regions; a variant in a third region stays its own product
/// and spans nothing; the same counterfeit offered in a fourth and a fifth
/// region is one refused identity in two regions and is still no span.
///
/// The counterfeit is listed twice on purpose. Listed once, it sits in one
/// region and the more-than-one-region filter drops it whether or not
/// `regions_spanned` excludes refused identities, so the exclusion could be
/// deleted with this test green: an independent reader found exactly that on
/// 2026-11-22. Two regions make the exclusion the only thing keeping a fake
/// out of the span.
///
/// Mutations, each fired and restored: put the region in `Resolver::key` and
/// the two regions' listings stop being one product (with the shared GTIN, a
/// refused variant conflict); delete the counterfeit exclusion in
/// `regions_spanned` and the refused identity appears spanning `far-west` and
/// `west`; relax its filter to one region or more and the 512GB variant
/// appears spanning `east`; insert the raw region instead of the normalised
/// one and the product spans `North`, ` NORTH ` and `south`.
#[test]
fn one_product_listed_in_two_regions_is_one_identity_spanning_exactly_those_regions() {
    let ls = [
        in_region(
            listing("shop-a", "Acme", "Phone X", "256GB", Some("100"), "acme"),
            "North",
        ),
        in_region(
            listing("shop-b", "ACME", "phone  x", "256gb", Some("100"), "mart"),
            "south",
        ),
        in_region(
            listing("shop-c", "Acme", "Phone X", "256GB", None, "store"),
            " NORTH ",
        ),
        in_region(
            listing("shop-d", "Acme", "Phone X", "512GB", Some("101"), "acme"),
            "east",
        ),
        in_region(
            listing("shop-e", "Acme", "Phone X", "256GB", Some("666"), "bargain"),
            "west",
        ),
        in_region(
            listing("shop-f", "Acme", "Phone X", "256GB", Some("666"), "outlet"),
            "far-west",
        ),
    ];
    let regions: BTreeSet<&str> = ls.iter().map(|l| l.region.as_str()).collect();
    assert_eq!(regions.len(), 6, "premise: the raw region strings differ");
    let r = Resolver::new(set(&["666"]), BTreeSet::new())
        .resolve(&ls)
        .expect("resolves");
    assert_eq!(r.len(), 6, "premise: every listing resolved");
    let product = "product:acme|phone x|256gb".to_string();
    for id in ["shop-a", "shop-b", "shop-c"] {
        assert_eq!(r[id].id, product, "{id} is the same product in any region");
        assert_eq!(r[id].counterfeit_finding, None);
    }
    assert_eq!(r["shop-d"].id, "product:acme|phone x|512gb");
    for id in ["shop-e", "shop-f"] {
        assert!(
            r[id].counterfeit_finding.is_some(),
            "premise: {id} is refused as counterfeit"
        );
    }
    assert_eq!(
        r["shop-e"].id, r["shop-f"].id,
        "premise: the two fakes are one refused identity, so only the exclusion keeps its two \
         regions out of the span"
    );
    assert_ne!(
        r["shop-e"].id, product,
        "premise: a fake is not the product"
    );
    let spanned = regions_spanned(&ls, &r).expect("every listing was resolved");
    assert_eq!(
        spanned,
        [(product, set(&["north", "south"]))].into_iter().collect(),
        "the span is the one product and exactly its two regions"
    );
}

/// A listing with no region is refused, and so is a span asked over a
/// listing nobody resolved.
///
/// Mutations, each fired and restored: delete the blank-region guard in
/// `Resolver::resolve` and the first refusal is gone; make `regions_spanned`
/// skip a listing it cannot find instead of refusing, and the second call
/// returns an empty span where the refusal was owed.
#[test]
fn a_listing_that_names_no_region_is_refused_and_a_span_over_an_unresolved_listing_is_refused() {
    let named = listing("a", "Acme", "X", "1", None, "s");
    let blank = in_region(listing("b", "Acme", "X", "1", None, "s"), "  ");
    assert!(
        Resolver::default()
            .resolve(std::slice::from_ref(&named))
            .is_ok(),
        "premise: the same listing with a region resolves"
    );
    let error = Resolver::default()
        .resolve(&[named.clone(), blank])
        .expect_err("a regionless listing resolved");
    assert_eq!(
        error.message(),
        "listing b names no region; state the region it is offered in rather than resolving it \
         as if it were everywhere"
    );
    let resolved = Resolver::default()
        .resolve(std::slice::from_ref(&named))
        .expect("resolves");
    let stray = listing("c", "Acme", "X", "1", None, "s");
    let error = regions_spanned(&[named, stray], &resolved).expect_err("a partial span");
    assert_eq!(
        error.message(),
        "listing c has no resolved identity; resolve every listing before asking which regions a \
         product spans"
    );
}

#[test]
fn a_gtin_shared_by_listings_of_different_model_text_is_refused_rather_than_merged() {
    // A matches B on text, B matches C on GTIN: A and C are one product.
    let ls = [
        listing("a", "Acme", "X", "1", None, "s"),
        listing("b", "Acme", "X", "1", Some("77"), "s"),
        listing("c", "Acme", "X Pro rebadged", "1", Some("77"), "s"),
    ];
    let err = Resolver::default().resolve(&ls);
    // Different model text but one GTIN is a feed conflict: refused.
    assert!(err.is_err(), "a GTIN merged two different model texts");
}

#[test]
fn a_genuine_listing_a_variant_and_a_counterfeit_resolve_to_three_distinct_identities() {
    let ls = [
        listing("g", "Acme", "Phone X", "256GB", Some("100"), "acme"),
        listing("v", "Acme", "Phone X", "512GB", Some("101"), "acme"),
        listing("f", "Acme", "Phone X", "256GB", Some("666"), "bargain"),
    ];
    let r = Resolver::new(set(&["666"]), BTreeSet::new())
        .resolve(&ls)
        .expect("resolves");
    let ids: BTreeSet<_> = r.values().map(|i| i.id.clone()).collect();
    assert_eq!(ids.len(), 3, "got {ids:?}");
    assert!(r["g"].counterfeit_finding.is_none());
    assert!(r["v"].counterfeit_finding.is_none());
    assert!(
        r["f"]
            .counterfeit_finding
            .as_deref()
            .is_some_and(|f| f.contains("666")),
        "the counterfeit carries an explicit finding"
    );
    assert_ne!(r["f"].id, r["g"].id);
}

#[test]
fn resolution_over_generated_listing_sets_is_the_same_partition_in_any_order() {
    let mut rng = Lcg(7);
    for _ in 0..200 {
        let n = 3 + rng.next(10) as usize;
        let mut ls = Vec::new();
        let mut truth = Vec::new();
        for i in 0..n {
            let (p, v) = (rng.next(3), rng.next(2));
            let src = rng.next(4);
            truth.push((p, v));
            // GTIN is a pure function of (product, variant), like a real one.
            let gtin = (rng.next(2) == 0).then(|| format!("g{p}{v}"));
            ls.push(listing(
                &format!("l{i}"),
                "Brand",
                &format!("Model {p}"),
                &format!("v{v}"),
                gtin.as_deref(),
                &format!("seller{src}"),
            ));
        }
        let forward = Resolver::default().resolve(&ls).expect("resolves");
        ls.reverse();
        let backward = Resolver::default().resolve(&ls).expect("resolves");
        assert_eq!(forward, backward, "order changed the resolution");
        for i in 0..n {
            for j in 0..n {
                let same = forward[&format!("l{i}")] == forward[&format!("l{j}")];
                assert_eq!(same, truth[i] == truth[j], "pair {i},{j}");
                assert_eq!(same, forward[&format!("l{j}")] == forward[&format!("l{i}")]);
            }
        }
    }
}

// ---- Feasibility (COMMERCE-011)

fn terms() -> LogisticsTerms {
    LogisticsTerms {
        route: vec![Leg {
            from: "Shenzhen".into(),
            to: "Rotterdam".into(),
            mode: TransportMode::Sea,
            days: 10,
            freight_per_unit: dec!("2"),
            freight_per_shipment: Decimal::ZERO,
        }],
        customs: Customs {
            duty_rate: dec!("0.1"),
            clearance_fee: dec!("5"),
            clearance_days: 0,
        },
        spoilage: Spoilage::none("a non-perishable good, stated by the desk").expect("stated"),
        storage_per_unit_per_day: Decimal::ZERO,
        storage_days: 0,
        fees: MarketplaceFees {
            ad_valorem: dec!("0.1"),
            per_unit: dec!("0.5"),
            per_consignment: dec!("2"),
        },
        returns: Returns {
            rate: Decimal::ZERO,
            cost_per_unit: Decimal::ZERO,
            recovery_rate: Decimal::ZERO,
        },
    }
}

fn input() -> FeasibilityInput {
    FeasibilityInput {
        unit_price: Some(dec!("20")),
        quantity: Some(dec!("10")),
        declared_value_per_unit: Some(dec!("20")),
        terms: Some(terms()),
        resale: vec![(dec!("40"), dec!("0.5")), (dec!("30"), dec!("0.5"))],
        days_on_market: Some(20),
        daily_capital_cost: Some(dec!("0.001")),
        purchase_tax_rate: Some(dec!("0.05")),
        chargeback_rate: Some(Decimal::ZERO),
        insurance: Some(Insurance::Declined {
            reason: "a fixture with no delivery risk".to_string(),
        }),
        delivery_risk: Some(Decimal::ZERO),
    }
}

#[test]
fn feasibility_returns_all_six_figures_equal_to_the_hand_computation() {
    // goods 200, freight 20, duty 20, clearance 5, tax 10 (5% of goods);
    // resale 10 x 35 = 350; marketplace 10% of 350 + 0.5 x 10 + 2 = 42;
    // all-in 200+20+20+5+42+10 = 297. Time 10 + 20 days. Lockup
    // 200+20+20+5+10 = 255; carry 255 x 0.001 x 30 = 7.65.
    let a = input().assess().expect("assessed");
    assert_eq!(a.all_in_cost, dec!("297"));
    assert_eq!(a.expected_resale, dec!("350"));
    assert_eq!(a.time_to_sale_days, 30);
    assert_eq!(a.return_risk, Decimal::ZERO);
    assert_eq!(a.inventory_carry, dec!("7.65"));
    assert_eq!(a.capital_lockup, dec!("255"));
}

#[test]
fn a_candidate_lacking_any_input_a_figure_needs_is_refused_naming_it() {
    let mut cases: Vec<(&str, FeasibilityInput)> = Vec::new();
    let mut i = input();
    i.unit_price = None;
    cases.push(("unit price", i));
    let mut i = input();
    i.terms = None;
    cases.push(("logistics terms", i));
    let mut i = input();
    i.days_on_market = None;
    cases.push(("days on market", i));
    let mut i = input();
    i.daily_capital_cost = None;
    cases.push(("cost of capital", i));
    let mut i = input();
    i.purchase_tax_rate = None;
    cases.push(("purchase tax", i));
    let mut i = input();
    i.resale.clear();
    cases.push(("resale price distribution", i));
    assert!(input().assess().is_ok(), "premise: the full input assesses");
    for (what, i) in cases {
        let e = i.assess().expect_err("an incomplete input was assessed");
        assert!(e.message().contains(what), "{what}: {}", e.message());
    }
}

// ---- Purchase controls (COMMERCE-013, -014, -015)

fn executor() -> PurchaseExecutor {
    PurchaseExecutor::new(
        vec![Account {
            id: "acct-1".into(),
            identity_class: "commerce-buyer".into(),
            merchants: set(&["shop-a"]),
            per_purchase_limit: dec!("500"),
        }],
        FraudBook {
            merchants: set(&["shop-scam"]),
            listings: set(&["listing-bad"]),
            payments: set(&["card-stolen"]),
        },
        dec!("800"),
    )
}

fn request(price: Decimal) -> PurchaseRequest {
    PurchaseRequest {
        account_id: "acct-1".into(),
        credential: Credential {
            account_id: "acct-1".into(),
            identity_class: "commerce-buyer".into(),
        },
        merchant: "shop-a".into(),
        listing: "listing-ok".into(),
        payment: "card-ok".into(),
        sku: "sku-1".into(),
        quantity: dec!("1"),
        unit_price: price,
    }
}

#[test]
fn a_purchase_over_the_limit_is_refused_with_no_record_and_no_merchant_call_and_one_under_is_admitted()
 {
    let mut e = executor();
    let refused = e.purchase(&request(dec!("501")));
    assert!(refused.is_err());
    assert_eq!(e.merchant_calls(), 0, "the merchant was called");
    assert!(e.records().is_empty(), "a refused purchase left a record");
    let ok = e.purchase(&request(dec!("500"))).expect("under the limit");
    assert_eq!(ok.notional, dec!("500"));
    assert_eq!((e.merchant_calls(), e.records().len()), (1, 1));
    // The running ceiling is a limit too: 500 + 500 > 800.
    assert!(e.purchase(&request(dec!("500"))).is_err());
    assert_eq!(e.merchant_calls(), 1);
}

#[test]
fn a_purchase_without_authority_or_with_another_identitys_credential_is_refused_before_the_merchant()
 {
    let mut e = executor();
    let mut wrong_class = request(dec!("10"));
    wrong_class.credential.identity_class = "research-agent".into();
    let mut other_account = request(dec!("10"));
    other_account.credential.account_id = "acct-2".into();
    let mut unlisted = request(dec!("10"));
    unlisted.merchant = "shop-b".into();
    let mut unknown = request(dec!("10"));
    unknown.account_id = "acct-9".into();
    for r in [wrong_class, other_account, unlisted, unknown] {
        assert!(e.purchase(&r).is_err());
    }
    assert_eq!(e.merchant_calls(), 0);
    assert!(e.purchase(&request(dec!("10"))).is_ok());
    assert_eq!(e.merchant_calls(), 1);
}

#[test]
fn a_fraud_finding_on_merchant_listing_or_payment_refuses_before_any_payment() {
    let mut e = executor();
    let mut m = request(dec!("10"));
    m.merchant = "shop-scam".into();
    let mut l = request(dec!("10"));
    l.listing = "listing-bad".into();
    let mut p = request(dec!("10"));
    p.payment = "card-stolen".into();
    let mut e2 = PurchaseExecutor::new(
        vec![Account {
            id: "acct-1".into(),
            identity_class: "commerce-buyer".into(),
            merchants: set(&["shop-a", "shop-scam"]),
            per_purchase_limit: dec!("500"),
        }],
        FraudBook {
            merchants: set(&["shop-scam"]),
            listings: set(&["listing-bad"]),
            payments: set(&["card-stolen"]),
        },
        dec!("800"),
    );
    for r in [m, l, p] {
        let err = e2.purchase(&r).expect_err("fraud was admitted");
        assert!(err.message().contains("fraud finding"), "{}", err.message());
    }
    assert_eq!(e2.merchant_calls(), 0);
    assert!(
        e.purchase(&request(dec!("10"))).is_ok(),
        "the clean twin is admitted"
    );
}

// ---- Logistics plan (COMMERCE-016)

fn draft() -> LogisticsPlanDraft {
    LogisticsPlanDraft {
        route: terms().route,
        carrier: Some("Maersk".into()),
        consolidation: Some(Consolidation::Consolidate { with_shipments: 3 }),
        warehouse: Some("Rotterdam-DC1".into()),
        customs: Some(terms().customs),
        insurance: Some(Insurance::Declined {
            reason: "goods value under the premium threshold".into(),
        }),
        delivery_risk: Some(dec!("0.02")),
    }
}

#[test]
fn a_logistics_plan_missing_any_of_the_seven_parts_is_refused() {
    let plan = draft().into_plan().expect("the full draft is a plan");
    assert_eq!(plan.carrier, "Maersk");
    let mut cases: Vec<(&str, LogisticsPlanDraft)> = Vec::new();
    macro_rules! without {
        ($name:expr, $f:ident, $v:expr) => {{
            let mut d = draft();
            d.$f = $v;
            cases.push(($name, d));
        }};
    }
    without!("route", route, Vec::new());
    without!("carrier", carrier, None);
    without!("consolidation", consolidation, None);
    without!("warehouse", warehouse, None);
    without!("customs", customs, None);
    without!("insurance", insurance, None);
    without!("delivery-risk", delivery_risk, None);
    assert_eq!(cases.len(), 7);
    for (name, d) in cases {
        let e = d.into_plan().expect_err("a partial plan was accepted");
        assert!(e.message().contains(name), "{name}: {}", e.message());
    }
    let mut bad = draft();
    bad.delivery_risk = Some(dec!("1.5"));
    assert!(bad.into_plan().is_err(), "a risk above one was clamped");
}

/// R12-COMMERCE-5095: each of the seven parts is refused **by its own name
/// and no other's**, a blank carrier or warehouse is as missing as an absent
/// one, and a delivery risk outside `[0, 1]` is refused on either side.
///
/// The test above matches a substring, so it would pass a refusal that named
/// every part whichever one was missing, and it never tried a blank name or a
/// negative risk: a plan file with `"carrier": " "` or `"delivery_risk":
/// "-0.1"` was covered by no test. The whole message is compared here, and
/// the plan's premise is asserted first: the full draft is a plan, and the
/// risk's two bounds are admitted, so nothing below is a refusal of
/// everything.
///
/// Mutations, each failing this test: delete any one `missing.push` arm in
/// `LogisticsPlanDraft::into_plan`; make `blank` read `is_none()`; drop
/// either side of the delivery-risk range check.
#[test]
fn each_missing_part_of_a_logistics_plan_is_refused_by_its_own_name_and_a_blank_or_out_of_range_part_is_not_a_plan()
 {
    let full = draft()
        .into_plan()
        .expect("premise: the full draft is a plan");
    assert_eq!(full.route.len(), terms().route.len());
    assert_eq!(full.warehouse, "Rotterdam-DC1");
    for bound in [Decimal::ZERO, Decimal::ONE] {
        let mut d = draft();
        d.delivery_risk = Some(bound);
        assert_eq!(
            d.into_plan()
                .expect("premise: a risk on the bound is a probability")
                .delivery_risk,
            bound
        );
    }

    let refusal = |label: &str| {
        format!(
            "the logistics plan is missing: {label}; state each rather than executing a partial \
             plan"
        )
    };
    let without = |strip: &dyn Fn(&mut LogisticsPlanDraft)| {
        let mut d = draft();
        strip(&mut d);
        d.into_plan()
            .expect_err("a partial plan was accepted")
            .message()
            .to_string()
    };
    assert_eq!(without(&|d| d.route = Vec::new()), refusal("route"));
    assert_eq!(without(&|d| d.carrier = None), refusal("carrier"));
    assert_eq!(
        without(&|d| d.consolidation = None),
        refusal("consolidation decision")
    );
    assert_eq!(without(&|d| d.warehouse = None), refusal("warehouse"));
    assert_eq!(without(&|d| d.customs = None), refusal("customs step"));
    assert_eq!(
        without(&|d| d.insurance = None),
        refusal("insurance decision")
    );
    assert_eq!(
        without(&|d| d.delivery_risk = None),
        refusal("delivery-risk estimate")
    );
    // A name of spaces names nobody: it would be journalled as the carrier
    // that moved the goods, or the warehouse that holds them.
    assert_eq!(
        without(&|d| d.carrier = Some("  ".into())),
        refusal("carrier")
    );
    assert_eq!(
        without(&|d| d.warehouse = Some(String::new())),
        refusal("warehouse")
    );
    // An empty draft names all seven, in the order the requirement lists them.
    assert_eq!(
        LogisticsPlanDraft::default()
            .into_plan()
            .expect_err("an empty draft became a plan")
            .message(),
        refusal(
            "route, carrier, consolidation decision, warehouse, customs step, insurance \
             decision, delivery-risk estimate"
        )
    );
    for outside in [dec!("-0.01"), dec!("1.01")] {
        let mut d = draft();
        d.delivery_risk = Some(outside);
        assert_eq!(
            d.into_plan()
                .expect_err("a risk outside [0, 1] became a plan")
                .message(),
            "a delivery risk is a probability in [0, 1]",
            "risk {outside}"
        );
    }
}

/// R12-COMMERCE-5095: a consolidation with no shipment to consolidate with,
/// and an insurance policy that covers nothing or costs its whole cover,
/// are refused rather than journalled as decisions. Before this any count
/// and any pair of figures became a plan, so a typo in a plan file read as
/// a consolidated, insured shipment. The good values beside each bad one
/// are admitted, so the refusals are not a refusal of every plan.
///
/// Mutation: delete either check in `LogisticsPlanDraft::into_plan` and the
/// matching `expect_err` fails.
#[test]
fn a_consolidation_of_no_shipments_or_an_insurance_that_covers_nothing_is_refused() {
    let mut good = draft();
    good.consolidation = Some(Consolidation::Consolidate { with_shipments: 2 });
    good.insurance = Some(Insurance::Insured {
        coverage: dec!("10000"),
        premium: dec!("100"),
    });
    let plan = good
        .into_plan()
        .expect("two shipments, insured at one per cent");
    assert_eq!(
        plan.consolidation,
        Consolidation::Consolidate { with_shipments: 2 }
    );
    assert_eq!(
        plan.insurance,
        Insurance::Insured {
            coverage: dec!("10000"),
            premium: dec!("100"),
        }
    );

    let mut zero = draft();
    zero.consolidation = Some(Consolidation::Consolidate { with_shipments: 0 });
    let refusal = zero
        .into_plan()
        .expect_err("a consolidation with zero shipments became a plan");
    assert!(
        refusal
            .message()
            .starts_with("consolidation with zero shipments"),
        "refused for another reason: {}",
        refusal.message()
    );

    for (coverage, premium) in [
        (dec!("0"), dec!("0")),
        (dec!("-100"), dec!("1")),
        (dec!("100"), dec!("-1")),
        (dec!("100"), dec!("100")),
        (dec!("100"), dec!("150")),
    ] {
        let mut bad = draft();
        bad.insurance = Some(Insurance::Insured { coverage, premium });
        let refusal = bad
            .into_plan()
            .expect_err("an insurance that covers nothing became a plan");
        assert!(
            refusal.message().starts_with(&format!(
                "insurance for {coverage} at a premium of {premium} "
            )),
            "{coverage}/{premium} refused for another reason: {}",
            refusal.message()
        );
    }
    let mut free = draft();
    free.insurance = Some(Insurance::Insured {
        coverage: dec!("100"),
        premium: dec!("0"),
    });
    assert!(free.into_plan().is_ok(), "a zero premium is still cover");
}

#[test]
fn a_simulated_carrier_books_its_own_plan_and_refuses_another_carriers() {
    let plan = draft().into_plan().expect("the full draft is a plan");
    assert!(!plan.route.is_empty(), "the premise: the plan has legs");
    let mut other = SimulatedCarrier::new("Hapag");
    let e = other.book(&plan).expect_err("a plan for Maersk was booked");
    assert!(e.message().contains("Maersk"), "{}", e.message());
    assert_eq!(other.calls(), 0, "a refusal reached the carrier");
    let mut own = SimulatedCarrier::new("Maersk");
    let b = own.book(&plan).expect("the carrier named was refused");
    assert_eq!((b.sequence, b.legs), (1, plan.route.len()));
    assert_eq!(b.carrier, "Maersk");
    assert_eq!(own.book(&plan).expect("second booking").sequence, 2);
}

// ---- Ledger (COMMERCE-017, -018)

fn received(unit: &str, basis: Decimal) -> LedgerEvent {
    LedgerEvent::Received {
        unit: unit.into(),
        sku: "sku-1".into(),
        condition: Condition::New,
        location: "Rotterdam-DC1".into(),
        cost_basis: basis,
        owner: "platform".into(),
    }
}

#[test]
fn replaying_the_event_log_reproduces_every_unit_exactly() {
    let mut l = Ledger::default();
    for e in [
        received("u1", dec!("29.7")),
        received("u2", dec!("31")),
        LedgerEvent::Moved {
            unit: "u1".into(),
            to: "Berlin-DC2".into(),
        },
        LedgerEvent::Reserved {
            unit: "u2".into(),
            reservation: "r1".into(),
        },
        LedgerEvent::Sold {
            unit: "u2".into(),
            reservation: Some("r1".into()),
            sale: "s1".into(),
            buyer: "buyer-9".into(),
        },
    ] {
        l.apply(e).expect("applies");
    }
    assert_eq!(l.units().len(), 2, "premise: two units");
    let replayed = Ledger::replay(l.events()).expect("replays");
    assert_eq!(replayed, l);
    let u1 = &replayed.units()["u1"];
    assert_eq!(
        (u1.location.as_str(), u1.cost_basis, u1.owner.as_str()),
        ("Berlin-DC2", dec!("29.7"), "platform")
    );
    assert_eq!(replayed.units()["u2"].owner, "buyer-9");
}

#[test]
fn a_reserved_unit_is_never_reserved_twice_or_sold_to_another_buyer_and_refusals_change_nothing() {
    let mut rng = Lcg(42);
    let mut l = Ledger::default();
    for u in ["u0", "u1", "u2"] {
        l.apply(received(u, dec!("10"))).expect("received");
    }
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..3000 {
        let unit = format!("u{}", rng.next(3));
        let res = format!("r{}", rng.next(3));
        let event = match rng.next(3) {
            0 => LedgerEvent::Reserved {
                unit,
                reservation: res,
            },
            1 => LedgerEvent::Released {
                unit,
                reservation: res,
            },
            _ => LedgerEvent::Sold {
                unit,
                reservation: (rng.next(2) == 0).then_some(res),
                sale: format!("s{}", rng.next(1_000_000)),
                buyer: "b".into(),
            },
        };
        let before = l.clone();
        match l.apply(event.clone()) {
            Ok(()) => {
                accepted += 1;
                // Only a sale from a matching reservation or from free stock.
                if let LedgerEvent::Sold {
                    unit, reservation, ..
                } = &event
                {
                    let was = &before.units()[unit].state;
                    match (was, reservation) {
                        (UnitState::Held, None) => {}
                        (UnitState::Reserved { reservation: h }, Some(r)) => assert_eq!(h, r),
                        _ => panic!("sold from {was:?} under {reservation:?}"),
                    }
                }
                if let LedgerEvent::Reserved { unit, .. } = &event {
                    assert_eq!(before.units()[unit].state, UnitState::Held);
                }
            }
            Err(_) => {
                refused += 1;
                assert_eq!(l, before, "a refused {event:?} changed the ledger");
            }
        }
    }
    assert!(
        accepted > 0 && refused > 0,
        "premise: both outcomes were exercised"
    );
}

// ---- Returns and settlement (COMMERCE-002, -004)

fn plane() -> CommercePlane {
    let mut l = Ledger::default();
    l.apply(received("u1", dec!("29.7"))).expect("received");
    CommercePlane::new(
        l,
        MarketplaceFees {
            ad_valorem: dec!("0.1"),
            per_unit: dec!("0.5"),
            per_consignment: dec!("2"),
        },
    )
}

#[test]
fn a_sale_is_not_settled_until_its_record_exists_and_nets_gross_less_the_fee_schedule() {
    let mut p = plane();
    p.sell("s1", "u1", "buyer", dec!("40"), None).expect("sold");
    assert!(
        !p.is_settled("s1"),
        "reported settled before a record existed"
    );
    let s = p.settle("s1").expect("settled").clone();
    assert_eq!(
        (s.gross, s.fee, s.net),
        (dec!("40"), dec!("6.5"), dec!("33.5"))
    );
    assert!(p.is_settled("s1"));
    assert!(p.settle("s1").is_err(), "settled twice");
}

#[test]
fn a_buyer_return_links_to_the_sale_restores_the_unit_and_adjusts_the_settlement() {
    let mut p = plane();
    p.sell("s1", "u1", "buyer", dec!("40"), None).expect("sold");
    assert!(
        p.return_unit("s1", Condition::Used, "Berlin-DC2", "platform")
            .is_err(),
        "a return was accepted before settlement"
    );
    p.settle("s1").expect("settled");
    let ledger_before = p.ledger().clone();
    let net_before = p.settlement("s1").map(|s| s.net_after_adjustments());
    p.return_unit("s1", Condition::Used, "Berlin-DC2", "platform")
        .expect("returned");
    assert_ne!(p.ledger(), &ledger_before, "the ledger was left unchanged");
    let u = &p.ledger().units()["u1"];
    assert_eq!(
        (u.condition, u.owner.as_str(), u.state.clone()),
        (Condition::Used, "platform", UnitState::Held)
    );
    assert_eq!(p.ledger().returns().len(), 1);
    assert_eq!(p.ledger().returns()[0].sale, "s1");
    // net 33.5, refund -40, ad valorem fee back +4 => -2.5 (per-unit and
    // per-consignment fees kept).
    assert_eq!(net_before, Some(dec!("33.5")));
    assert_eq!(
        p.settlement("s1").map(|s| s.net_after_adjustments()),
        Some(dec!("-2.5"))
    );
    assert!(
        p.return_unit("s1", Condition::Used, "x", "platform")
            .is_err(),
        "returned twice"
    );
}

// ---- Paper boundary (COMMERCE-012's structural half)

#[test]
fn no_real_merchant_adapter_exists_in_the_commerce_module() {
    let src = include_str!("../src/commerce.rs");
    let body = src.split("#[cfg(test)]").next().unwrap_or(src);
    assert!(body.contains("pub struct SimulatedMerchant"), "premise");
    for forbidden in [
        "std::net",
        "qip_transport",
        "trait MerchantAdapter",
        "TcpStream",
    ] {
        assert!(
            !body.contains(forbidden),
            "commerce.rs mentions {forbidden}"
        );
    }
}

#[test]
fn a_listing_from_a_registered_counterfeit_seller_is_a_counterfeit_even_with_a_clean_gtin() {
    let ls = [
        listing("g", "Acme", "X", "1", Some("1"), "acme"),
        listing("f", "Acme", "X", "1", Some("1"), "  Fakes R Us "),
    ];
    let r = Resolver::new(BTreeSet::new(), set(&["fakes r us"]))
        .resolve(&ls)
        .expect("resolves");
    assert!(
        r["g"].counterfeit_finding.is_none(),
        "premise: the genuine one is clean"
    );
    assert!(r["f"].counterfeit_finding.is_some());
    assert_ne!(r["f"].id, r["g"].id);
}

#[test]
fn a_reserved_unit_is_sold_only_under_its_own_reservation() {
    let mut l = Ledger::default();
    l.apply(received("u1", dec!("1"))).expect("received");
    l.apply(LedgerEvent::Reserved {
        unit: "u1".into(),
        reservation: "r1".into(),
    })
    .expect("reserved");
    let sale = |r: Option<&str>| LedgerEvent::Sold {
        unit: "u1".into(),
        reservation: r.map(String::from),
        sale: "s".into(),
        buyer: "b".into(),
    };
    for wrong in [Some("r2"), None] {
        let before = l.clone();
        assert!(l.apply(sale(wrong)).is_err(), "sold under {wrong:?}");
        assert_eq!(l, before);
    }
    l.apply(sale(Some("r1"))).expect("the holder sells");
}

#[test]
fn availability_that_has_halved_is_a_supply_shock_and_slightly_less_is_not() {
    let kinds = |avail| scout(&[obs(Channel::Retail, dec!("100"), avail, 10)]).len();
    assert_eq!(kinds(5), 1, "exactly half is a shock");
    assert_eq!(kinds(6), 0, "a drop to six of ten is not");
}

// ---- External reconciliation (R12-LEDGER-5026)

/// The ledger is reconciled against the marketplace's own record and each
/// seeded difference is recorded as a break naming what differs; a record
/// that agrees produces none. The premise comes first: the simulated
/// marketplace's statement, kept by its own arithmetic, agrees with the
/// ledger after a sale and a return, so the breaks below are the seeded
/// differences and not a comparison that always fires.
///
/// Mutation (run, failed, restored): `CommercePlane::reconcile` skipping the
/// net comparison — the seeded short payment records no break.
#[test]
fn a_seeded_difference_between_the_ledger_and_the_marketplaces_record_is_recorded_as_a_break() {
    let mut p = plane();
    p.sell("s1", "u1", "buyer", dec!("40"), None).expect("sold");
    p.settle("s1").expect("settled");
    p.return_unit("s1", Condition::Used, "Berlin-DC2", "platform")
        .expect("returned");
    assert!(
        p.reconcile_with_marketplace().is_empty(),
        "premise: the marketplace's own record agrees with the ledger: {:?}",
        p.breaks()
    );
    assert_eq!(p.marketplace_statement().lines["s1"].net, dec!("-2.5"));

    // The marketplace paid a cent short, says the unit stayed with the
    // buyer, and reports a sale the ledger never made.
    let mut statement = p.marketplace_statement().clone();
    if let Some(line) = statement.lines.get_mut("s1") {
        line.net = dec!("-2.51");
        line.returned = false;
    }
    statement.lines.insert(
        "s9".to_string(),
        StatementLine {
            unit: "u9".to_string(),
            net: dec!("10"),
            returned: false,
        },
    );
    let found = p.reconcile(&statement);
    let findings: Vec<(&str, &str)> = found
        .iter()
        .map(|b| (b.sale.as_str(), b.finding.as_str()))
        .collect();
    assert_eq!(
        findings,
        vec![
            (
                "s1",
                "the ledger settled -2.5, the marketplace reports paying -2.51"
            ),
            (
                "s1",
                "the ledger records the unit returned and the marketplace kept"
            ),
            (
                "s9",
                "the marketplace reports a sale the ledger never settled"
            ),
        ]
    );
    assert_eq!(
        p.breaks(),
        found.as_slice(),
        "every break found is recorded"
    );
}

/// A difference the ledger and the marketplace have not resolved holds the
/// unit it is about (ADR 0153 decision 8).
///
/// The failure this prevents is acting on a guess: a recorded break that
/// nothing acts on lets the unit be sold again while nobody knows which side
/// is right, and the next reconciliation reads as though the first never
/// found anything. A break is acted on by refusing. It clears only by a
/// correction recorded on one side after which the two agree again — not by
/// a later pass that happens to agree, which says nothing about who was
/// wrong.
///
/// Mutation (run, failed, restored): removing the `hold_on` check from
/// `CommercePlane::sell` — the unit is sold with the break open.
#[test]
fn a_unit_with_an_open_reconciliation_break_is_not_listed_or_sold_until_corrected() {
    let mut p = plane();
    p.sell("s1", "u1", "buyer", dec!("40"), None).expect("sold");
    p.settle("s1").expect("settled");
    p.return_unit("s1", Condition::Used, "Berlin-DC2", "platform")
        .expect("returned");
    let agreed = p.marketplace_statement().clone();
    assert!(
        p.reconcile(&agreed).is_empty(),
        "premise: the two records agree before anything is seeded"
    );
    assert!(p.hold_on("u1").is_none(), "premise: nothing is held yet");
    assert!(
        p.clone()
            .sell("s2", "u1", "buyer-2", dec!("40"), None)
            .is_ok(),
        "premise: the returned unit is sellable while no break is open"
    );

    // The marketplace paid a cent short.
    let mut disagreeing = agreed.clone();
    if let Some(line) = disagreeing.lines.get_mut("s1") {
        line.net = dec!("-2.51");
    }
    assert_eq!(p.reconcile(&disagreeing).len(), 1, "one seeded break");
    assert_eq!(p.open_breaks(), vec!["s1"]);
    let hold = p.hold_on("u1").expect("the unit is held");
    assert!(hold.contains("u1") && hold.contains("s1"), "{hold}");

    let before = p.ledger().clone();
    let refusal = p
        .sell("s2", "u1", "buyer-2", dec!("40"), None)
        .expect_err("a held unit is not sold");
    assert_eq!(refusal.code(), "denied", "got {refusal:?}");
    assert_eq!(p.ledger(), &before, "a refused sale moves nothing");

    // A later pass against the marketplace's own, agreeing, record clears
    // nothing: nobody found out which side was wrong.
    assert!(p.reconcile_with_marketplace().is_empty());
    assert!(
        p.hold_on("u1").is_some(),
        "a clean pass is not a correction"
    );

    // No correction recorded: refused. A correction that does not make the
    // sides agree: refused, naming the difference.
    let uncorrected = p.clear_break("s1").expect_err("nothing was corrected");
    assert_eq!(uncorrected.code(), "denied", "got {uncorrected:?}");
    p.restate_marketplace_line(
        "s1",
        StatementLine {
            unit: "u1".to_string(),
            net: dec!("-2.51"),
            returned: true,
        },
        "the marketplace confirmed the short payment",
    )
    .expect("recorded");
    let still = p.clear_break("s1").expect_err("the sides still disagree");
    assert!(still.message().contains("-2.5"), "{still}");
    assert!(p.hold_on("u1").is_some());

    // The ledger side is corrected to the marketplace's figure: they agree,
    // the break clears and the unit is free.
    p.adjust_settlement("s1", "the marketplace short-paid by a cent", dec!("-0.01"))
        .expect("recorded");
    p.clear_break("s1").expect("corrected and agreeing");
    assert!(p.hold_on("u1").is_none(), "the hold is released");
    assert!(p.open_breaks().is_empty());
    p.sell("s2", "u1", "buyer-2", dec!("40"), None)
        .expect("a cleared unit sells");
}
