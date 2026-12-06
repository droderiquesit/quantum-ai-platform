//! Tests for the REASON stage.
//!
//! The properties worth defending here are all about not being fooled: by
//! correlated evidence dressed as confirmation, by a confidence that drifted
//! from its evidence, by a mechanism that quietly reverses sign, and by a red
//! team that approves everything.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]

use std::collections::BTreeMap;

use qip_agents::finding::{AgentFinding, Direction, NumericFact};
use qip_core::error::Result;
use qip_core::ids::{AgentRunId, ChallengeId, EvidenceId, HypothesisId, ObjectId};
use qip_core::rng::{Rng, Xoshiro256};
use qip_core::testing::{Property, check_approx, is_exactly_zero};
use qip_core::time::{Duration, Timestamp};
use qip_reasoning_engine::bayes::{BaseRate, EvidenceStrength, from_log_odds, to_log_odds, update};
use qip_reasoning_engine::engine::{ReasoningEngine, SynthesisInput};
use qip_reasoning_engine::evidence::{
    Evidence, EvidenceKind, EvidencePosture, EvidenceSet, Stance,
};
use qip_reasoning_engine::hypothesis::{
    CausalChain, CausalStep, Claim, Hypothesis, HypothesisDraft, HypothesisStatus,
    SINGLE_ORIGIN_CONFIDENCE_CEILING, UncertaintyType,
};
use qip_reasoning_engine::redteam::{ChallengeKind, RedTeam, ReviewPolicy};
use qip_world_model::causal::Mechanism;

fn now() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn evidence(
    id: &str,
    kind: EvidenceKind,
    stance: Stance,
    origin: &str,
    reliability: f64,
    diagnosticity: f64,
) -> Evidence {
    Evidence::new(
        EvidenceId::from_string(id),
        kind,
        stance,
        format!("statement for {id}"),
        format!("rec-{id}"),
        origin,
        now(),
        now(),
    )
    .with_reliability(reliability)
    .with_diagnosticity(diagnosticity)
}

/// A two-step chain that preserves sign, both steps well evidenced.
fn sound_chain() -> CausalChain {
    CausalChain::new(vec![
        CausalStep::new(
            "policy-rate",
            "funding-cost",
            Mechanism::CreditConditions,
            "commercial paper rates rise",
            Duration::from_days(2),
            0.85,
        ),
        CausalStep::new(
            "funding-cost",
            "obj-ACME",
            Mechanism::CreditConditions,
            "gross margin compresses in the next quarterly report",
            Duration::from_days(20),
            0.75,
        ),
    ])
}

fn draft(evidence: EvidenceSet, chain: CausalChain) -> HypothesisDraft {
    HypothesisDraft {
        hypothesis_id: HypothesisId::from_string("hyp-1"),
        opportunity_id: None,
        formed_at: now(),
        as_of: now(),
        class: "funding-cost-pass-through".to_string(),
        claim: Claim::Overvalued,
        statement: "ACME's margin guidance does not reflect its floating-rate funding".to_string(),
        subjects: vec![object("ACME")],
        chain,
        evidence,
        prior: 0.25,
        uncertainty_type: UncertaintyType::Epistemic,
        falsifiers: vec![
            "the next quarterly report shows flat gross margin".to_string(),
            "the company discloses a funding hedge covering the exposure".to_string(),
        ],
        leading_alternative:
            "the market already knows the funding structure and has priced the margin path"
                .to_string(),
        horizon: Duration::from_days(60),
        contributors: Vec::new(),
        models: Vec::new(),
    }
}

fn well_supported() -> EvidenceSet {
    EvidenceSet::from_items(vec![
        evidence(
            "e1",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.95,
            0.8,
        ),
        evidence(
            "e2",
            EvidenceKind::MarketObservation,
            Stance::Supports,
            "exchange",
            0.9,
            0.6,
        ),
        evidence(
            "e3",
            EvidenceKind::Computation,
            Stance::Supports,
            "credit-model",
            0.85,
            0.5,
        ),
    ])
}

// --- log-odds arithmetic ----------------------------------------------------

#[test]
fn log_odds_round_trips() {
    for p in [0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99] {
        let back = from_log_odds(to_log_odds(p));
        assert!((back - p).abs() < 1e-9, "{p} became {back}");
    }
}

#[test]
fn no_finite_evidence_drives_a_belief_to_certainty() {
    // A belief pinned at 1.0 could never be revised by later evidence, which
    // is exactly the state a learning system must not be able to reach.
    let overwhelming: Vec<EvidenceStrength> = (0..50)
        .map(|i| EvidenceStrength {
            id: format!("e{i}"),
            signed_weight: 0.99,
            origin: format!("origin-{i}"),
        })
        .collect();
    let result = update(0.5, &overwhelming);
    assert!(result.posterior < 1.0);
    assert!(result.posterior > 0.999);
}

#[test]
fn correlated_evidence_moves_a_belief_less_than_independent_evidence() {
    // Five reports from one newsroom are not five confirmations.
    let independent: Vec<EvidenceStrength> = (0..5)
        .map(|i| EvidenceStrength {
            id: format!("e{i}"),
            signed_weight: 0.6,
            origin: format!("origin-{i}"),
        })
        .collect();
    let correlated: Vec<EvidenceStrength> = (0..5)
        .map(|i| EvidenceStrength {
            id: format!("e{i}"),
            signed_weight: 0.6,
            origin: "one-newsroom".to_string(),
        })
        .collect();

    let a = update(0.25, &independent);
    let b = update(0.25, &correlated);
    assert!(
        a.posterior > b.posterior + 0.05,
        "independent {:.3} vs correlated {:.3}",
        a.posterior,
        b.posterior
    );
    assert_eq!(a.distinct_origins, 5);
    assert_eq!(b.distinct_origins, 1);
    assert!((b.independence_discount - (1.0f64 / 5.0).sqrt()).abs() < 1e-12);
}

#[test]
fn contradicting_evidence_lowers_a_belief() {
    let mixed = vec![
        EvidenceStrength {
            id: "for".into(),
            signed_weight: 0.7,
            origin: "a".into(),
        },
        EvidenceStrength {
            id: "against".into(),
            signed_weight: -0.7,
            origin: "b".into(),
        },
    ];
    let result = update(0.4, &mixed);
    // Symmetric evidence must leave the prior where it was.
    assert!(
        (result.posterior - 0.4).abs() < 1e-9,
        "{:?}",
        result.posterior
    );
}

#[test]
fn one_item_cannot_carry_a_belief_from_doubt_to_certainty() {
    let single = vec![EvidenceStrength {
        id: "e".into(),
        signed_weight: 0.999,
        origin: "a".into(),
    }];
    let result = update(0.10, &single);
    assert!(
        result.posterior < 0.5,
        "one item took the belief to {:.3}",
        result.posterior
    );
    assert!((result.dominance() - 1.0).abs() < 1e-12);
}

#[test]
fn a_base_rate_from_a_thin_sample_is_shrunk_toward_a_coin_flip() {
    let thin = BaseRate::new("rare-event", 0.9, 5, "internal study");
    let solid = BaseRate::new("common-event", 0.9, 500, "twenty years of history");
    assert!(thin.shrunk() < 0.65, "{}", thin.shrunk());
    assert!(solid.shrunk() > 0.88);
    assert!(!thin.is_well_established());
    assert!(solid.is_well_established());
}

// --- evidence ---------------------------------------------------------------

#[test]
fn a_rumour_cannot_be_promoted_to_the_reliability_of_a_filing() {
    let rumour = evidence(
        "r",
        EvidenceKind::Rumour,
        Stance::Supports,
        "chat",
        0.99,
        1.0,
    );
    assert!(rumour.reliability <= EvidenceKind::Rumour.reliability_ceiling());
    assert!(rumour.validate().is_ok());

    // Constructed by hand rather than through the clamping setter, which is
    // how a bad value would actually arrive: through deserialisation.
    let mut forged = rumour.clone();
    forged.reliability = 0.99;
    assert!(forged.validate().unwrap_err().message().contains("ceiling"));
}

#[test]
fn evidence_cannot_be_known_before_it_was_true() {
    let mut item = evidence("e", EvidenceKind::Filing, Stance::Supports, "sec", 0.9, 0.5);
    item.known_at = item.valid_at.saturating_sub(Duration::from_days(1));
    assert!(
        item.validate()
            .unwrap_err()
            .message()
            .contains("before it was true")
    );
}

#[test]
fn evidence_is_read_point_in_time() {
    let mut set = well_supported();
    let mut future = evidence(
        "late",
        EvidenceKind::Filing,
        Stance::Supports,
        "sec",
        0.9,
        0.9,
    );
    future.valid_at = now().saturating_add(Duration::from_days(3));
    future.known_at = now().saturating_add(Duration::from_days(3));
    set.push(future);

    assert_eq!(set.len(), 4);
    assert_eq!(
        set.as_of(now()).len(),
        3,
        "tomorrow's filing cannot inform today"
    );
}

#[test]
fn independent_weight_collapses_reports_from_one_origin() {
    let three_from_one = EvidenceSet::from_items(vec![
        evidence("a", EvidenceKind::News, Stance::Supports, "wire", 0.7, 0.8),
        evidence("b", EvidenceKind::News, Stance::Supports, "wire", 0.7, 0.8),
        evidence("c", EvidenceKind::News, Stance::Supports, "wire", 0.7, 0.8),
    ]);
    let three_origins = EvidenceSet::from_items(vec![
        evidence(
            "a",
            EvidenceKind::News,
            Stance::Supports,
            "wire-1",
            0.7,
            0.8,
        ),
        evidence(
            "b",
            EvidenceKind::News,
            Stance::Supports,
            "wire-2",
            0.7,
            0.8,
        ),
        evidence(
            "c",
            EvidenceKind::News,
            Stance::Supports,
            "wire-3",
            0.7,
            0.8,
        ),
    ]);
    let collapsed = three_from_one.independent_weight(Stance::Supports);
    let genuine = three_origins.independent_weight(Stance::Supports);
    assert!(collapsed < 0.5 * genuine, "{collapsed} vs {genuine}");

    // EVID-006: copies count as one source, not as many. Three identical
    // copies of one origin must weigh exactly what a single one of them
    // weighs — not "less than three, but still more than one", which is what
    // a partial per-copy discount produces.
    let one_item = evidence(
        "solo",
        EvidenceKind::News,
        Stance::Supports,
        "wire",
        0.7,
        0.8,
    )
    .weight();
    assert!(
        (collapsed - one_item).abs() < 1e-12,
        "three copies from one origin must weigh exactly one item: {collapsed} vs {one_item}"
    );
    assert!((three_from_one.concentration() - 1.0).abs() < 1e-12);
    assert!((three_origins.concentration() - 1.0 / 3.0).abs() < 1e-9);
}

/// A generated corroboration case: a two-origin base set, the strongest
/// weight already carried by one of those origins, a batch of further
/// same-origin copies each no stronger than that, and the weight for one
/// item from a brand-new origin.
#[derive(Debug)]
struct CorroborationCase {
    base: EvidenceSet,
    strongest: f64,
    copies: Vec<f64>,
    new_origin_weight: f64,
}

fn weighted_supporter(id: &str, origin: &str, weight: f64) -> Evidence {
    // `weight() == reliability * diagnosticity`; fixing diagnosticity at 1.0
    // makes the item's weight exactly the `weight` argument, with no clamp in
    // play as long as it stays inside `Filing`'s 0.98 reliability ceiling.
    evidence(
        id,
        EvidenceKind::Filing,
        Stance::Supports,
        origin,
        weight,
        1.0,
    )
}

fn generated_corroboration_case(rng: &mut Xoshiro256) -> CorroborationCase {
    let strongest = rng.uniform(0.05, 0.98);
    let other_origin_weight = rng.uniform(0.01, 0.98);
    let base = EvidenceSet::from_items(vec![
        weighted_supporter("base-present", "origin-present", strongest),
        weighted_supporter("base-other", "origin-other", other_origin_weight),
    ]);
    let copy_count = rng.below(20) + 1; // 1..=20 further copies, per EVID-006.
    let copies = (0..copy_count)
        .map(|_| rng.uniform(0.0, strongest))
        .collect();
    let new_origin_weight = rng.uniform(0.01, 0.98);
    CorroborationCase {
        base,
        strongest,
        copies,
        new_origin_weight,
    }
}

#[test]
fn adding_copies_from_an_origin_already_present_leaves_the_weight_unchanged_and_a_new_origin_raises_it()
 {
    // EVID-006's whole content, checked as arithmetic rather than on one
    // fixed example: any number of further items from an origin the set
    // already holds, each no stronger than that origin's strongest, must
    // leave `independent_weight` exactly where it was, and one item from a
    // genuinely new origin must always raise it. The deleted per-copy
    // discount let a copy add a fraction of its own weight on top of the
    // strongest, which breaks the first half for any non-empty batch of
    // copies.
    Property::new("copies from a present origin do not move independent_weight")
        .cases(1_000)
        .for_all(generated_corroboration_case, |case| {
            // Premise: the generated base actually carries weight from two
            // distinct origins, so there is something for a copy to fail to
            // leave alone and something for a new origin to raise.
            let baseline = case.base.independent_weight(Stance::Supports);
            if baseline <= 0.0 {
                return Err(format!("generated base carried no weight: {baseline}"));
            }
            if case.base.origins().len() != 2 {
                return Err(format!(
                    "generated base did not have two distinct origins: {:?}",
                    case.base.origins()
                ));
            }

            let mut with_copies = case.base.clone();
            for (i, weight) in case.copies.iter().enumerate() {
                if *weight > case.strongest {
                    return Err(format!(
                        "generated copy {weight} exceeded the origin's strongest {}",
                        case.strongest
                    ));
                }
                with_copies.push(weighted_supporter(
                    &format!("copy-{i}"),
                    "origin-present",
                    *weight,
                ));
            }
            let after_copies = with_copies.independent_weight(Stance::Supports);
            check_approx(
                "weight after correlated copies from a present origin",
                after_copies,
                baseline,
                1e-12,
            )?;

            let mut with_new_origin = with_copies.clone();
            with_new_origin.push(weighted_supporter(
                "new-origin-item",
                "origin-new",
                case.new_origin_weight,
            ));
            let after_new_origin = with_new_origin.independent_weight(Stance::Supports);
            if after_new_origin <= after_copies {
                return Err(format!(
                    "one item from a new origin did not raise the weight: {after_copies} -> {after_new_origin}"
                ));
            }
            Ok(())
        });
}

#[test]
fn a_thesis_on_news_alone_has_no_primary_source() {
    let secondary = EvidenceSet::from_items(vec![
        evidence("a", EvidenceKind::News, Stance::Supports, "wire", 0.7, 0.8),
        evidence(
            "b",
            EvidenceKind::ThirdPartyResearch,
            Stance::Supports,
            "broker",
            0.6,
            0.7,
        ),
    ]);
    assert!(!secondary.has_primary_source());
    assert!(well_supported().has_primary_source());
}

// --- causal chains ----------------------------------------------------------

#[test]
fn a_broken_chain_is_rejected() {
    let disconnected = CausalChain::new(vec![
        CausalStep::new(
            "a",
            "b",
            Mechanism::CreditConditions,
            "b moves",
            Duration::from_days(1),
            0.9,
        ),
        CausalStep::new(
            "c",
            "d",
            Mechanism::CreditConditions,
            "d moves",
            Duration::from_days(1),
            0.9,
        ),
    ]);
    assert!(
        disconnected
            .validate()
            .unwrap_err()
            .message()
            .contains("broken")
    );
}

#[test]
fn a_step_with_nothing_observable_cannot_be_checked_and_is_rejected() {
    let vague = CausalChain::new(vec![CausalStep::new(
        "a",
        "b",
        Mechanism::CreditConditions,
        "  ",
        Duration::from_days(1),
        0.9,
    )]);
    assert!(
        vague
            .validate()
            .unwrap_err()
            .message()
            .contains("observable")
    );
}

#[test]
fn chain_confidence_is_multiplicative_so_long_stories_are_weak() {
    let long = CausalChain::new(
        (0..5)
            .map(|i| {
                CausalStep::new(
                    format!("n{i}"),
                    format!("n{}", i + 1),
                    Mechanism::CreditConditions,
                    "something moves",
                    Duration::from_days(1),
                    0.8,
                )
            })
            .collect(),
    );
    // Five individually plausible steps at 0.8 hold together only 33% of the time.
    assert!((long.confidence() - 0.8_f64.powi(5)).abs() < 1e-12);
    assert!(long.confidence() < 0.35);
}

#[test]
fn a_substitution_step_flips_the_sign_and_two_flip_it_back() {
    let single = CausalChain::new(vec![CausalStep::new(
        "a",
        "b",
        Mechanism::CompetitiveSubstitution,
        "share shifts",
        Duration::from_days(5),
        0.8,
    )]);
    assert!(!single.preserves_sign());

    let double = CausalChain::new(vec![
        CausalStep::new(
            "a",
            "b",
            Mechanism::CompetitiveSubstitution,
            "share shifts",
            Duration::from_days(5),
            0.8,
        ),
        CausalStep::new(
            "b",
            "c",
            Mechanism::CompetitiveSubstitution,
            "share shifts back",
            Duration::from_days(5),
            0.8,
        ),
    ]);
    assert!(double.preserves_sign());
}

// --- hypothesis formation ---------------------------------------------------

#[test]
fn confidence_is_computed_from_evidence_not_asserted() {
    let hypothesis = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    assert!(hypothesis.confidence > hypothesis.prior);
    // The stated confidence must equal the arithmetic, exactly.
    assert!(hypothesis.validate().is_ok());

    let mut tampered = hypothesis.clone();
    tampered.confidence = 0.99;
    assert!(
        tampered
            .validate()
            .unwrap_err()
            .message()
            .contains("implies"),
        "editing a confidence in isolation must be rejected"
    );
}

#[test]
fn a_poorly_calibrated_dissenter_is_not_discounted_so_a_factor_never_raises_a_posterior() {
    // The failure this guards, found in review: the self-model factor was
    // applied to every item from a measured origin, contrary evidence
    // included. An analyst measured at 0.15 accuracy had its objection cut
    // to fifteen percent, so the posterior rose relative to the unweighted
    // computation, and a thesis could cross the action bar because the
    // voice against it had a bad record. A factor may only ever lower a
    // posterior: it is applied to support, never to dissent.
    let mut contested = well_supported();
    contested.push(evidence(
        "e4",
        EvidenceKind::Computation,
        Stance::Contradicts,
        "dissenter",
        0.9,
        0.8,
    ));
    let unweighted = Hypothesis::form(draft(contested.clone(), sound_chain())).unwrap();
    // Premise: the dissent is load-bearing — it contributes a negative
    // log-likelihood ratio and holds the confidence below what the support
    // alone would give.
    let llr = |hypothesis: &Hypothesis, id: &str| -> f64 {
        hypothesis
            .belief
            .contributions
            .iter()
            .find(|c| c.evidence_id == id)
            .map(|c| c.log_likelihood_ratio)
            .unwrap_or_else(|| panic!("{id} contributed nothing"))
    };
    assert!(llr(&unweighted, "e4") < 0.0, "the premise is a dissent");
    let uncontested = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    assert!(
        unweighted.confidence < uncontested.confidence,
        "the premise is a dissent that moves the confidence"
    );

    // A factor on the dissenter alone: the record says it is usually wrong.
    let mut factors = std::collections::BTreeMap::new();
    factors.insert("dissenter".to_string(), 0.15);
    let weighted =
        Hypothesis::form_with_factors(draft(contested.clone(), sound_chain()), &factors).unwrap();
    assert_eq!(
        weighted.origin_factors.get("dissenter"),
        Some(&0.15),
        "premise: the factor was recorded on the hypothesis"
    );
    // The dissent is not discounted: same contribution, same posterior, same
    // confidence as the unweighted computation. Not merely "not higher" —
    // equal, because a factor that lowered a dissent's weight by any amount
    // would raise the posterior by some amount.
    assert!(
        (llr(&weighted, "e4") - llr(&unweighted, "e4")).abs() < 1e-12,
        "the dissent was discounted: {} vs {}",
        llr(&weighted, "e4"),
        llr(&unweighted, "e4")
    );
    assert!(
        (weighted.belief.posterior - unweighted.belief.posterior).abs() < 1e-12,
        "a factor on a dissenter moved the posterior: {} vs {}",
        weighted.belief.posterior,
        unweighted.belief.posterior
    );
    assert!(
        weighted.confidence <= unweighted.confidence,
        "a factor raised a confidence: {} vs {}",
        weighted.confidence,
        unweighted.confidence
    );

    // And the same factor on a supporter is applied — so the equality above
    // is the rule and not a factor that reaches nothing.
    let mut factors = std::collections::BTreeMap::new();
    factors.insert("sec-edgar".to_string(), 0.15);
    let support_discounted =
        Hypothesis::form_with_factors(draft(contested, sound_chain()), &factors).unwrap();
    assert!(
        support_discounted.belief.posterior < unweighted.belief.posterior,
        "a factor on a supporter did not lower the posterior"
    );
    assert!(llr(&support_discounted, "e1") < llr(&unweighted, "e1"));
}

#[test]
fn adding_evidence_is_the_only_way_confidence_moves() {
    let mut hypothesis = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    let before = hypothesis.confidence;
    hypothesis
        .add_evidence(evidence(
            "e4",
            EvidenceKind::Filing,
            Stance::Supports,
            "companies-house",
            0.95,
            0.8,
        ))
        .unwrap();
    assert!(hypothesis.confidence > before);
    assert!(hypothesis.validate().is_ok());
}

#[test]
fn evidence_from_after_the_as_of_time_is_refused() {
    let mut hypothesis = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    let mut future = evidence(
        "late",
        EvidenceKind::Filing,
        Stance::Supports,
        "sec",
        0.95,
        0.9,
    );
    future.valid_at = now().saturating_add(Duration::from_days(5));
    future.known_at = now().saturating_add(Duration::from_days(5));
    let error = hypothesis.add_evidence(future).unwrap_err();
    assert!(error.message().contains("after the hypothesis as-of"));
}

#[test]
fn a_hypothesis_without_a_falsifier_is_refused() {
    let mut d = draft(well_supported(), sound_chain());
    d.falsifiers.clear();
    assert!(
        Hypothesis::form(d)
            .unwrap_err()
            .message()
            .contains("falsifier")
    );
}

#[test]
fn a_hypothesis_with_no_considered_alternative_is_refused() {
    let mut d = draft(well_supported(), sound_chain());
    d.leading_alternative = String::new();
    assert!(
        Hypothesis::form(d)
            .unwrap_err()
            .message()
            .contains("alternative")
    );
}

#[test]
fn a_hypothesis_with_no_mechanism_is_refused() {
    let mut d = draft(well_supported(), CausalChain::default());
    d.leading_alternative = "the market has priced it".to_string();
    let error = Hypothesis::form(d).unwrap_err();
    assert!(error.message().contains("correlation with an opinion"));
}

#[test]
fn a_hypothesis_with_only_contradicting_evidence_is_refused() {
    let against = EvidenceSet::from_items(vec![evidence(
        "e1",
        EvidenceKind::Filing,
        Stance::Contradicts,
        "sec-edgar",
        0.95,
        0.8,
    )]);
    assert!(
        Hypothesis::form(draft(against, sound_chain()))
            .unwrap_err()
            .message()
            .contains("no supporting evidence")
    );
}

#[test]
fn a_weak_mechanism_caps_confidence_however_good_the_evidence() {
    let weak = CausalChain::new(vec![CausalStep::new(
        "a",
        "obj-ACME",
        Mechanism::Sentiment,
        "sentiment indices move together",
        Duration::from_days(1),
        0.35,
    )]);
    let strong_evidence = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    let weak_mechanism = Hypothesis::form(draft(well_supported(), weak)).unwrap();
    assert!(
        weak_mechanism.confidence < strong_evidence.confidence,
        "a weak causal story must cap confidence: {} vs {}",
        weak_mechanism.confidence,
        strong_evidence.confidence
    );
}

#[test]
fn a_weak_mechanism_never_takes_confidence_below_the_base_rate() {
    // Regression: multiplying the posterior by the chain confidence made a
    // long causal story assert the claim was *less* likely than its own base
    // rate. A weak mechanism means the evidence tells you less, which pulls
    // confidence back toward the prior — never underneath it.
    let very_long = CausalChain::new(
        (0..8)
            .map(|i| {
                CausalStep::new(
                    if i == 0 {
                        "a".to_string()
                    } else {
                        format!("n{i}")
                    },
                    if i == 7 {
                        "obj-ACME".to_string()
                    } else {
                        format!("n{}", i + 1)
                    },
                    Mechanism::Sentiment,
                    "something moves",
                    Duration::from_hours(6),
                    0.6,
                )
            })
            .collect(),
    );
    assert!(
        very_long.confidence() < 0.02,
        "the fixture must be a weak chain"
    );

    let hypothesis = Hypothesis::form(draft(well_supported(), very_long)).unwrap();
    assert!(
        hypothesis.confidence >= hypothesis.prior,
        "confidence {:.4} fell below the prior of {:.4}",
        hypothesis.confidence,
        hypothesis.prior
    );
    // And it must still be lower than the same evidence on a sound mechanism.
    let sound = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    assert!(hypothesis.confidence < sound.confidence);
}

#[test]
fn confidence_is_monotone_in_the_strength_of_the_mechanism() {
    let mut previous = 0.0;
    for step_confidence in [0.4, 0.6, 0.8, 0.95] {
        let chain = CausalChain::new(vec![CausalStep::new(
            "policy-rate",
            "obj-ACME",
            Mechanism::CreditConditions,
            "funding cost rises",
            Duration::from_days(3),
            step_confidence,
        )]);
        let hypothesis = Hypothesis::form(draft(well_supported(), chain)).unwrap();
        assert!(
            hypothesis.confidence > previous,
            "a stronger mechanism must not lower confidence: {step_confidence} gave {:.4} after {previous:.4}",
            hypothesis.confidence
        );
        previous = hypothesis.confidence;
    }
}

#[test]
fn concentrated_support_reduces_effective_confidence() {
    let one_origin = EvidenceSet::from_items(vec![
        evidence(
            "a",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.95,
            0.8,
        ),
        evidence(
            "b",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.95,
            0.8,
        ),
    ]);
    let concentrated = Hypothesis::form(draft(one_origin, sound_chain())).unwrap();
    assert!(concentrated.effective_confidence() < concentrated.confidence);
    let diverse = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    assert!(
        (diverse.effective_confidence() - diverse.confidence).abs() < 1e-12,
        "evidence spread across origins should not be penalised"
    );
}

// --- absence versus conflict ------------------------------------------------

/// Two supporting and two contradicting items of equal independent weight,
/// spread over four origins so nothing here is a concentration penalty in
/// disguise.
fn evenly_divided() -> EvidenceSet {
    EvidenceSet::from_items(vec![
        evidence(
            "c1",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.8,
            0.5,
        ),
        evidence(
            "c2",
            EvidenceKind::Filing,
            Stance::Contradicts,
            "credit-model",
            0.8,
            0.5,
        ),
        evidence(
            "c3",
            EvidenceKind::Filing,
            Stance::Supports,
            "exchange",
            0.8,
            0.5,
        ),
        evidence(
            "c4",
            EvidenceKind::Filing,
            Stance::Contradicts,
            "auditor",
            0.8,
            0.5,
        ),
    ])
}

/// The same four documents, each of which turns out to bear on nothing.
fn says_nothing() -> EvidenceSet {
    EvidenceSet::from_items(vec![
        evidence(
            "n1",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.8,
            0.0,
        ),
        evidence(
            "n2",
            EvidenceKind::Filing,
            Stance::Contradicts,
            "credit-model",
            0.8,
            0.0,
        ),
        evidence(
            "n3",
            EvidenceKind::Filing,
            Stance::Supports,
            "exchange",
            0.8,
            0.0,
        ),
        evidence(
            "n4",
            EvidenceKind::Filing,
            Stance::Contradicts,
            "auditor",
            0.8,
            0.0,
        ),
    ])
}

#[test]
fn an_absence_of_evidence_and_a_conflict_of_evidence_do_not_size_the_same() {
    // The defect this is written against, and it shipped: a Bayesian update
    // returns the prior both when nothing bore on the question and when what
    // bore on it cancelled out. Those arrived at position sizing as the same
    // number, so the platform sized them identically and could not report
    // which had happened — in a system whose purpose is saying why it did
    // what it did.
    let absent = Hypothesis::form(draft(says_nothing(), sound_chain())).unwrap();
    let conflicted = Hypothesis::form(draft(evenly_divided(), sound_chain())).unwrap();

    // Premise first: the two really are indistinguishable before the measure
    // runs. Same item count, same origins, same posterior, same raw
    // confidence, and neither is narrowed for concentration.
    assert_eq!(absent.evidence.len(), conflicted.evidence.len());
    assert_eq!(absent.evidence.origins(), conflicted.evidence.origins());
    assert!(
        (absent.belief.posterior - absent.prior).abs() < 1e-9,
        "premise: an absence should leave the posterior on the prior, got {:.9}",
        absent.belief.posterior
    );
    assert!(
        (conflicted.belief.posterior - conflicted.prior).abs() < 1e-9,
        "premise: evenly divided evidence should cancel to the prior, got {:.9}",
        conflicted.belief.posterior
    );
    assert!(
        (absent.confidence - conflicted.confidence).abs() < 1e-9,
        "premise: the two states must be indistinguishable by confidence alone, \
         got {:.9} and {:.9}",
        absent.confidence,
        conflicted.confidence
    );

    // The distinction, stated: not merely that both are small.
    assert_eq!(absent.evidence_posture(), EvidencePosture::Absent);
    assert_eq!(conflicted.evidence_posture(), EvidencePosture::Conflicted);
    assert!(
        is_exactly_zero(absent.evidence.net_stance_disagreement()),
        "an absence disagrees with nothing, got {}",
        absent.evidence.net_stance_disagreement()
    );
    assert!(
        (conflicted.evidence.net_stance_disagreement() - 1.0).abs() < 1e-12,
        "equal independent weight on both sides is total disagreement, got {}",
        conflicted.evidence.net_stance_disagreement()
    );

    // And the distinction reaches size. This is the assertion that fails if
    // the two states are ever collapsed back into one number.
    assert!(
        conflicted.confidence_for_sizing() < absent.confidence_for_sizing(),
        "a conflict must size smaller than an absence of the same confidence: \
         conflicted {:.9} against absent {:.9}",
        conflicted.confidence_for_sizing(),
        absent.confidence_for_sizing()
    );

    // And the narrowing is a sizing decision, not an admission decision. Both
    // theses are still admissible on the same terms; what differs is how much
    // capital each would be given. A narrowing that moved the action bar as
    // well would stop the platform forming any view on a contested question,
    // and so stop it ever learning which side was right.
    assert!(
        (conflicted.effective_confidence() - absent.effective_confidence()).abs() < 1e-9,
        "the action bar moved: {:.9} against {:.9}",
        conflicted.effective_confidence(),
        absent.effective_confidence()
    );
}

#[test]
fn contradiction_only_ever_narrows_the_confidence_a_position_is_sized_on() {
    // Direction, checked deliberately rather than assumed, and checked
    // against the thesis's *own* admission confidence rather than against a
    // different thesis. Comparing two hypotheses would pass on the belief
    // update alone — contrary evidence already lowers a posterior — and so
    // would keep passing with this narrowing wired backwards. A narrowing
    // with its sign reversed reads in a diff like a control and behaves like
    // leverage, and only this comparison can tell.
    let mut sizes = Vec::new();
    for (i, dissent) in [0.0_f64, 0.3, 0.6, 0.9].into_iter().enumerate() {
        let mut set = well_supported();
        if dissent > 0.0 {
            set.push(evidence(
                "against",
                EvidenceKind::OfficialStatistic,
                Stance::Contradicts,
                "statistics-office",
                0.9,
                dissent,
            ));
        }
        let hypothesis = Hypothesis::form(draft(set, sound_chain())).unwrap();

        // Premise: the run really does span both postures, so the loop is
        // not four repetitions of the undisputed case.
        let expected = if i == 0 {
            EvidencePosture::Unopposed
        } else {
            EvidencePosture::Conflicted
        };
        assert_eq!(hypothesis.evidence_posture(), expected);

        // The property: the sizing number is the admission number narrowed,
        // never widened. At `dissent == 0` the two coincide, which is what
        // makes the inequality non-vacuous in the other three rows.
        assert!(
            hypothesis.confidence_for_sizing() <= hypothesis.effective_confidence() + 1e-12,
            "dissent of {dissent} raised the size above the confidence the thesis              was admitted on: {:.9} against {:.9}",
            hypothesis.confidence_for_sizing(),
            hypothesis.effective_confidence()
        );
        if i == 0 {
            assert!(
                (hypothesis.confidence_for_sizing() - hypothesis.effective_confidence()).abs()
                    < 1e-12,
                "an undisputed thesis must size on exactly what admitted it"
            );
        } else {
            assert!(
                hypothesis.confidence_for_sizing() < hypothesis.effective_confidence(),
                "dissent of {dissent} narrowed nothing: {:.9} against {:.9}",
                hypothesis.confidence_for_sizing(),
                hypothesis.effective_confidence()
            );
        }
        sizes.push((
            dissent,
            hypothesis.confidence_for_sizing() / hypothesis.effective_confidence(),
        ));
    }

    // And more dissent is never less of a narrowing.
    for pair in sizes.windows(2) {
        assert!(
            pair[1].1 < pair[0].1,
            "dissent rose from {} to {} and the narrowing loosened: {} then {}",
            pair[0].0,
            pair[1].0,
            pair[0].1,
            pair[1].1
        );
    }
}

#[test]
fn evidence_that_all_points_one_way_is_not_narrowed_for_disagreement() {
    // The other half of a control that can fire: it must also be able to not
    // fire. A narrowing that applied to every thesis would be a constant, and
    // a constant haircut tells an operator nothing about any thesis.
    let agreed = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();

    // Premise: there is something to disagree with, and nothing does.
    assert!(!agreed.evidence.with_stance(Stance::Supports).is_empty());
    assert!(agreed.evidence.with_stance(Stance::Contradicts).is_empty());
    assert_eq!(agreed.evidence_posture(), EvidencePosture::Unopposed);

    assert!(
        is_exactly_zero(agreed.evidence.net_stance_disagreement()),
        "undisputed evidence must measure no disagreement, got {}",
        agreed.evidence.net_stance_disagreement()
    );
    assert!(
        (agreed.confidence_for_sizing() - agreed.confidence).abs() < 1e-12,
        "an undisputed thesis across three origins must size at its confidence: \
         {:.9} against {:.9}",
        agreed.confidence_for_sizing(),
        agreed.confidence
    );
}

#[test]
fn one_dissenting_origin_restated_five_times_is_still_one_dissent() {
    // The measure is built on independent weight for the same reason the
    // belief update is: otherwise a single contrary source could manufacture
    // a conflict — and so shrink a position — by republishing itself.
    let mut items = vec![
        evidence(
            "s1",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.8,
            0.5,
        ),
        evidence(
            "s2",
            EvidenceKind::Filing,
            Stance::Supports,
            "exchange",
            0.8,
            0.5,
        ),
    ];
    for i in 0..5 {
        items.push(evidence(
            &format!("d{i}"),
            EvidenceKind::Filing,
            Stance::Contradicts,
            "one-newsroom",
            0.8,
            0.5,
        ));
    }
    let set = EvidenceSet::from_items(items);

    // Premise: five contrary items, one contrary origin. A measure that
    // counted items rather than origins would see the dissent outweigh the
    // support five to two.
    assert_eq!(set.with_stance(Stance::Contradicts).len(), 5);
    assert_eq!(set.with_stance(Stance::Supports).len(), 2);
    assert_eq!(
        set.with_stance(Stance::Contradicts)
            .iter()
            .map(|e| e.origin.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        1
    );

    // Each item weighs 0.4. Support: two origins, each counted once, 0.8.
    // Dissent: one origin, so the four restatements beyond the first add
    // nothing — 0.4, not 0.4 * (1 + 4 * 0.15) = 0.64. So 0.4 / 0.8 = 0.5: one
    // dissenting origin restated five times weighs exactly what one
    // dissenting item would, no more.
    assert!(
        (set.net_stance_disagreement() - 0.5).abs() < 1e-12,
        "five copies of one dissenting origin must weigh what one would: {}",
        set.net_stance_disagreement()
    );
}

#[test]
fn a_stack_of_documents_that_bear_on_nothing_is_an_absence_and_says_so() {
    // An absence is not an empty set. Evidence can be entirely reliable,
    // filed in quantity, and tell you nothing about the question in front of
    // you; reading that as support is how a thesis reaches size on paperwork.
    let set = says_nothing();

    // Premise: the set is not empty and its items are not junk.
    assert_eq!(set.len(), 4);
    assert!(set.iter().all(|e| e.reliability > 0.5));
    assert!(set.validate().is_ok());

    assert_eq!(set.posture(), EvidencePosture::Absent);
    assert!(set.iter().all(|e| is_exactly_zero(e.weight())));
}
// --- the red team -----------------------------------------------------------

fn ids() -> impl FnMut() -> ChallengeId {
    let mut n = 0;
    move || {
        n += 1;
        ChallengeId::from_string(format!("ch-{n}"))
    }
}

#[test]
fn a_sound_hypothesis_survives_review() {
    let hypothesis = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.2), now(), &mut ids());
    assert!(
        outcome.approved(),
        "rejected a sound thesis: {} / {:?}",
        outcome.rationale,
        outcome.kinds()
    );
    assert!(outcome.fatal().is_empty());
}

#[test]
fn a_thesis_that_is_already_priced_is_rejected_outright() {
    let hypothesis = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.95), now(), &mut ids());
    assert!(!outcome.approved());
    assert!(outcome.kinds().contains(&ChallengeKind::AlreadyPriced));
    assert!(is_exactly_zero(outcome.confidence_after));
}

#[test]
fn a_thesis_whose_mechanism_is_slower_than_its_horizon_is_rejected() {
    let mut d = draft(well_supported(), sound_chain());
    // The chain's own lags total 22 days; a five-day horizon cannot contain it.
    d.horizon = Duration::from_days(5);
    let hypothesis = Hypothesis::form(d).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(!outcome.approved());
    assert!(outcome.kinds().contains(&ChallengeKind::HorizonMismatch));
}

#[test]
fn tightening_the_staleness_limit_actually_tightens_the_check() {
    // Regression: the staleness check computed its limit as a hardcoded
    // `horizon * 2` and used `ReviewPolicy::staleness_limit` only as an
    // on/off switch (`> 0.0`), discarding the configured multiplier itself.
    // A desk that tightened the policy from 2.0 to 0.5 got no stricter
    // behaviour at all — the number was calculated into the policy and then
    // ignored, which looks like a control and is not one.
    let mut d = draft(well_supported(), sound_chain());
    d.as_of = now().saturating_add(Duration::from_days(50));
    d.formed_at = d.as_of;
    let hypothesis = Hypothesis::form(d).unwrap();

    let mut lenient = RedTeam::new(ReviewPolicy::default()); // staleness_limit 2.0 -> 120-day limit
    let lenient_outcome = lenient.review(&hypothesis, Some(0.1), hypothesis.as_of, &mut ids());
    assert!(
        !lenient_outcome
            .kinds()
            .contains(&ChallengeKind::StaleEvidence),
        "50-day-old evidence must pass the default 120-day limit: {:?}",
        lenient_outcome.kinds()
    );

    let strict_policy = ReviewPolicy {
        staleness_limit: 0.5, // must tighten the limit to 30 days
        ..ReviewPolicy::default()
    };
    let mut strict = RedTeam::new(strict_policy);
    let strict_outcome = strict.review(&hypothesis, Some(0.1), hypothesis.as_of, &mut ids());
    assert!(
        strict_outcome
            .kinds()
            .contains(&ChallengeKind::StaleEvidence),
        "a staleness_limit tightened to 0.5 must actually tighten the check: {:?}",
        strict_outcome.kinds()
    );
}

#[test]
fn a_thesis_resting_entirely_on_rumour_is_rejected() {
    let gossip = EvidenceSet::from_items(vec![
        evidence(
            "r1",
            EvidenceKind::Rumour,
            Stance::Supports,
            "chat-a",
            0.25,
            0.9,
        ),
        evidence(
            "r2",
            EvidenceKind::Rumour,
            Stance::Supports,
            "chat-b",
            0.25,
            0.9,
        ),
    ]);
    let hypothesis = Hypothesis::form(draft(gossip, sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(!outcome.approved());
    assert!(
        outcome
            .fatal()
            .iter()
            .any(|c| c.kind == ChallengeKind::NoPrimarySource)
    );
}

#[test]
fn a_thesis_whose_support_comes_from_one_origin_is_challenged() {
    let one_origin = EvidenceSet::from_items(vec![
        evidence(
            "a",
            EvidenceKind::Filing,
            Stance::Supports,
            "sec-edgar",
            0.95,
            0.8,
        ),
        evidence(
            "b",
            EvidenceKind::News,
            Stance::Supports,
            "sec-edgar",
            0.7,
            0.7,
        ),
    ]);
    let hypothesis = Hypothesis::form(draft(one_origin, sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(outcome.kinds().contains(&ChallengeKind::CorrelatedEvidence));
}

#[test]
fn every_challenge_says_what_would_resolve_it() {
    // A challenge without a resolution is a complaint, and complaints do not
    // make a thesis better.
    let thin = EvidenceSet::from_items(vec![evidence(
        "a",
        EvidenceKind::News,
        Stance::Supports,
        "wire",
        0.7,
        0.8,
    )]);
    let hypothesis = Hypothesis::form(draft(thin, sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, None, now(), &mut ids());
    assert!(!outcome.challenges.is_empty());
    for challenge in &outcome.challenges {
        assert!(
            !challenge.resolution.trim().is_empty(),
            "{} has no resolution",
            challenge.kind
        );
        assert!(!challenge.finding.trim().is_empty());
    }
}

#[test]
fn the_red_team_rejects_often_enough_to_be_doing_something() {
    let mut team = RedTeam::new(ReviewPolicy::default());
    let mut generator = ids();

    // A deliberately mixed batch: sound, priced-in, rumour-only, slow.
    let sound = Hypothesis::form(draft(well_supported(), sound_chain())).unwrap();
    team.review(&sound, Some(0.15), now(), &mut generator);
    team.review(&sound, Some(0.95), now(), &mut generator);

    let gossip = EvidenceSet::from_items(vec![evidence(
        "r",
        EvidenceKind::Rumour,
        Stance::Supports,
        "chat",
        0.25,
        0.9,
    )]);
    let weak = Hypothesis::form(draft(gossip, sound_chain())).unwrap();
    team.review(&weak, Some(0.1), now(), &mut generator);

    let mut slow = draft(well_supported(), sound_chain());
    slow.horizon = Duration::from_days(3);
    let slow = Hypothesis::form(slow).unwrap();
    team.review(&slow, Some(0.1), now(), &mut generator);

    assert_eq!(team.reviewed(), 4);
    let rate = team.rejection_rate().unwrap();
    assert!((rate - 0.75).abs() < 1e-12, "rejection rate was {rate}");
}

#[test]
fn the_action_bar_refuses_a_thesis_with_no_primary_source() {
    let secondary = EvidenceSet::from_items(vec![
        evidence(
            "a",
            EvidenceKind::News,
            Stance::Supports,
            "wire-1",
            0.7,
            0.8,
        ),
        evidence(
            "b",
            EvidenceKind::News,
            Stance::Supports,
            "wire-2",
            0.7,
            0.8,
        ),
        evidence(
            "c",
            EvidenceKind::ThirdPartyResearch,
            Stance::Supports,
            "broker",
            0.6,
            0.8,
        ),
    ]);
    let mut hypothesis = Hypothesis::form(draft(secondary, sound_chain())).unwrap();
    hypothesis
        .apply_review(&qip_reasoning_engine::redteam::ReviewOutcome {
            hypothesis_id: hypothesis.hypothesis_id.as_str().to_string(),
            reviewed_at: now(),
            challenges: Vec::new(),
            confidence_before: 0.0,
            confidence_after: 0.0,
            verdict: HypothesisStatus::Approved,
            rationale: "a test's review".to_string(),
        })
        .unwrap();
    let refusal = hypothesis.meets_action_bar(0.1).unwrap_err();
    assert!(refusal.contains("primary source"));
}

// --- the engine -------------------------------------------------------------

fn finding(agent: &str, direction: Direction, conviction: f64, records: usize) -> AgentFinding {
    AgentFinding::new(
        AgentRunId::from_string(format!("run-{agent}")),
        agent,
        now(),
        now(),
        format!("{agent} view on ACME funding costs"),
    )
    .with_direction(direction, conviction)
    .with_evidence((0..records).map(|i| format!("rec-{agent}-{i}")).collect())
    .with_falsifiers(vec!["the margin holds".to_string()])
}

fn synthesis(findings: Vec<AgentFinding>, priced_in: Option<f64>) -> SynthesisInput {
    SynthesisInput {
        hypothesis_id: HypothesisId::from_string("hyp-e1"),
        opportunity_id: None,
        as_of: now(),
        now: now(),
        class: "funding-cost-pass-through".to_string(),
        claim: Claim::Overvalued,
        statement: "ACME's guidance does not reflect its floating-rate funding".to_string(),
        subjects: vec![object("ACME")],
        chain: sound_chain(),
        findings,
        direct_evidence: well_supported(),
        prior: 0.25,
        uncertainty_type: UncertaintyType::Epistemic,
        falsifiers: vec!["the next quarterly report shows flat gross margin".to_string()],
        leading_alternative:
            "the market already knows the funding structure and has priced the margin path"
                .to_string(),
        horizon: Duration::from_days(60),
        market_priced_in: priced_in,
        models: Vec::new(),
    }
}

#[test]
fn the_engine_forms_and_reviews_a_hypothesis_from_agent_findings() -> Result<()> {
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let outcome = engine.reason(synthesis(
        vec![
            // Overvalued is a negative claim, so a Negative finding supports it.
            finding("credit", Direction::Negative, 0.8, 3),
            finding("equity", Direction::Negative, 0.7, 2),
        ],
        Some(0.2),
    ))?;
    assert_eq!(outcome.hypothesis.status(), HypothesisStatus::Approved);
    assert!(outcome.dissenters.is_empty());
    assert!(outcome.narrate().contains("Mechanism:"));
    Ok(())
}

#[test]
fn disagreement_is_carried_through_rather_than_averaged_away() -> Result<()> {
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let agreeing = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    ))?;
    let contested = engine.reason(synthesis(
        vec![
            finding("credit", Direction::Negative, 0.8, 3),
            finding("equity", Direction::Positive, 0.8, 3),
        ],
        Some(0.2),
    ))?;

    assert_eq!(contested.dissenters, vec!["equity".to_string()]);
    assert!(
        contested.hypothesis.confidence < agreeing.hypothesis.confidence,
        "a contested thesis must be less confident: {:.3} vs {:.3}",
        contested.hypothesis.confidence,
        agreeing.hypothesis.confidence
    );
    Ok(())
}

#[test]
fn forming_a_hypothesis_moves_the_belief_states_last_update_and_nothing_else_does() -> Result<()> {
    // The failure this prevents: §6.2 row 4 read "fresh by construction" at
    // the centre because nothing recorded when evidence last became a
    // belief, so a centre whose REASON stage had silently stopped sized on a
    // confidence from whenever it last ran. The fact is now written at the
    // seam — a hypothesis forming in `reason` — and only there.
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    // Premise: a fresh engine has formed nothing and says so.
    assert_eq!(engine.belief_clock().last_updated(), None);
    assert_eq!(engine.belief_clock().hypotheses_formed(), 0);

    // The self-model's factors weight the next belief; they are not
    // evidence, and handing them over must not call the belief state
    // current.
    engine.set_origin_factors(std::collections::BTreeMap::from([(
        "credit".to_string(),
        0.9,
    )]));
    assert_eq!(
        engine.belief_clock().last_updated(),
        None,
        "handing over origin factors moved the belief state's last update"
    );

    // A refused draft is not evidence absorbed. Reasoning at a clock before
    // its own as-of is the refusal `reason` makes before forming anything.
    let mut refused = synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    );
    refused.now = now().saturating_sub(Duration::from_secs(1));
    assert!(
        engine.reason(refused).is_err(),
        "the premise failed: not refused"
    );
    assert_eq!(
        engine.belief_clock().last_updated(),
        None,
        "a refused hypothesis moved the belief state's last update"
    );

    let formed_at = now();
    let outcome = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    ))?;
    assert_eq!(outcome.hypothesis.formed_at, formed_at);
    assert_eq!(
        engine.belief_clock().last_updated(),
        Some(formed_at),
        "forming a hypothesis did not record its instant"
    );
    assert_eq!(engine.belief_clock().hypotheses_formed(), 1);

    // Reading the outcome against the action bar is not evidence either.
    let _ = engine.clears_action_bar(&outcome);
    assert_eq!(engine.belief_clock().last_updated(), Some(formed_at));
    assert_eq!(engine.belief_clock().hypotheses_formed(), 1);

    // A later belief moves it forward; an earlier one — a replay — counts
    // but does not rewind it.
    let mut later = synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    );
    later.as_of = formed_at.saturating_add(Duration::from_hours(1));
    later.now = later.as_of;
    engine.reason(later)?;
    assert_eq!(
        engine.belief_clock().last_updated(),
        Some(formed_at.saturating_add(Duration::from_hours(1)))
    );
    engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    ))?;
    assert_eq!(engine.belief_clock().hypotheses_formed(), 3);
    assert_eq!(
        engine.belief_clock().last_updated(),
        Some(formed_at.saturating_add(Duration::from_hours(1))),
        "a replayed hypothesis rewound the belief state's last update"
    );
    Ok(())
}

#[test]
fn an_agent_that_defers_is_recorded_and_not_counted_as_agreement() -> Result<()> {
    let deferred = AgentFinding::deferred(
        AgentRunId::from_string("run-macro"),
        "macro",
        now(),
        now(),
        "single-name credit is outside the macro remit",
    );
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let with_deferral = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3), deferred],
        Some(0.2),
    ))?;
    let without = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    ))?;

    assert_eq!(with_deferral.deferred_by, vec!["macro".to_string()]);
    assert!(
        (with_deferral.hypothesis.confidence - without.hypothesis.confidence).abs() < 1e-12,
        "a deferral must not change the conclusion"
    );
    Ok(())
}

#[test]
fn a_better_grounded_finding_counts_for_more() -> Result<()> {
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let thin = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 0)],
        Some(0.2),
    ))?;
    let grounded = engine.reason(synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 6)],
        Some(0.2),
    ))?;
    assert!(
        grounded.hypothesis.confidence > thin.hypothesis.confidence,
        "grounding must matter: {:.4} vs {:.4}",
        grounded.hypothesis.confidence,
        thin.hypothesis.confidence
    );
    Ok(())
}

#[test]
fn the_engine_refuses_a_finding_from_the_future() {
    let mut ahead = finding("credit", Direction::Negative, 0.8, 3);
    ahead.as_of = now().saturating_add(Duration::from_days(1));
    ahead.produced_at = ahead.as_of;
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let error = engine
        .reason(synthesis(vec![ahead], Some(0.2)))
        .unwrap_err();
    assert!(error.message().contains("after this hypothesis's"));
}

#[test]
fn the_engine_refuses_to_reason_about_a_time_it_has_not_reached() {
    let mut input = synthesis(
        vec![finding("credit", Direction::Negative, 0.8, 3)],
        Some(0.2),
    );
    input.as_of = now().saturating_add(Duration::from_days(1));
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    assert!(
        engine
            .reason(input)
            .unwrap_err()
            .message()
            .contains("in its future")
    );
}

#[test]
fn agent_facts_are_preserved_with_their_provenance() -> Result<()> {
    // The finding's own numbers must not be lost on the way into a thesis:
    // they are what makes the conclusion checkable.
    let with_fact =
        finding("credit", Direction::Negative, 0.8, 2).with_fact(NumericFact::computed(
            "margin_compression_bps",
            85.0,
            "bps",
            "funding-model",
            vec!["floating_debt".into(), "rate_delta".into()],
        ));
    let mut engine = ReasoningEngine::new(ReviewPolicy::default());
    let outcome = engine.reason(synthesis(vec![with_fact], Some(0.2)))?;
    assert!(
        outcome
            .hypothesis
            .contributors
            .contains(&"run-credit".to_string())
    );
    Ok(())
}

// --- §56.5 rule 56: no belief exceeds a threshold on a single source --------

/// Eight strong supporting items, `origins` distinct origins between them,
/// round-robin so the weight is spread as evenly as the count allows.
fn supported_from(origins: usize) -> EvidenceSet {
    EvidenceSet::from_items(
        (0..8)
            .map(|i| {
                evidence(
                    &format!("r56-{i}"),
                    EvidenceKind::Filing,
                    Stance::Supports,
                    &format!("registry-{}", i % origins.max(1)),
                    0.99,
                    0.95,
                )
            })
            .collect(),
    )
}

#[test]
fn an_all_one_origin_thesis_never_exceeds_the_single_origin_ceiling() -> Result<()> {
    // §56.5 rule 56: "No belief exceeds a confidence threshold on a single
    // information source." The threshold is
    // `SINGLE_ORIGIN_CONFIDENCE_CEILING`, and it is enforced by the shape of
    // the concentration discount in `effective_confidence` rather than by a
    // clamp, because a clamp at that value could never fire.
    //
    // The failure this prevents is specific and was live when the test was
    // written: the rule's other candidate home, `Hypothesis::meets_action_bar`,
    // is reached only through `ReasoningEngine::clears_action_bar`, which has
    // no production caller — the cycle reads `effective_confidence` and
    // `confidence_for_sizing` directly. A later edit to the discount's slope
    // would have moved the threshold with nothing objecting.
    let hypothesis = Hypothesis::form(draft(supported_from(1), sound_chain()))?;

    // Premise, asserted before the property: this really is one source, and
    // the raw belief really does sit above the ceiling — otherwise the bound
    // below would hold for a reason that has nothing to do with the rule.
    assert!(
        (hypothesis.evidence.concentration() - 1.0).abs() < 1e-12,
        "premise: every supporting item must come from one origin, got concentration {}",
        hypothesis.evidence.concentration()
    );
    assert!(
        hypothesis.confidence > SINGLE_ORIGIN_CONFIDENCE_CEILING,
        "premise: the raw posterior must exceed the ceiling for the bound to be doing \
         anything, got {}",
        hypothesis.confidence
    );

    assert!(
        hypothesis.effective_confidence() <= SINGLE_ORIGIN_CONFIDENCE_CEILING,
        "a belief resting entirely on one origin reached {} against a {} ceiling",
        hypothesis.effective_confidence(),
        SINGLE_ORIGIN_CONFIDENCE_CEILING
    );
    // The sizing number is the admission number narrowed further, so the
    // ceiling binds there too. Asserted rather than assumed: the cycle sizes
    // on this one, not on the one above.
    assert!(hypothesis.confidence_for_sizing() <= SINGLE_ORIGIN_CONFIDENCE_CEILING);
    Ok(())
}

#[test]
fn the_single_origin_ceiling_admits_the_same_evidence_once_it_is_corroborated() -> Result<()> {
    // The other half of the gate, and the half that distinguishes a working
    // control from one that refuses everything: the identical items, split
    // across four origins instead of one, are allowed past the ceiling. If
    // this failed, the bound above would be a blanket cap on confidence and
    // would say nothing about sources.
    let corroborated = Hypothesis::form(draft(supported_from(4), sound_chain()))?;
    assert!(
        corroborated.evidence.concentration() <= 0.5,
        "premise: four origins must leave no origin holding more than half the \
         supporting weight, got {}",
        corroborated.evidence.concentration()
    );
    assert!(
        corroborated.effective_confidence() > SINGLE_ORIGIN_CONFIDENCE_CEILING,
        "corroborated evidence was held to the single-origin ceiling at {}",
        corroborated.effective_confidence()
    );
    Ok(())
}

#[test]
fn a_hypothesis_carries_uncertainty_type_classification() -> Result<()> {
    // CONTRACT-010: A hypothesis must carry uncertainty_type to classify the
    // source of uncertainty (aleatoric/epistemic/model) for downweighting or
    // invalidating beliefs when evidence sources are found poisoned or stale.
    let hypothesis = Hypothesis::form(draft(supported_from(1), sound_chain()))?;

    // Premise: the hypothesis was formed with UncertaintyType::Epistemic
    assert_eq!(
        hypothesis.uncertainty_type,
        UncertaintyType::Epistemic,
        "hypothesis uncertainty_type must be set; test assumes Epistemic"
    );

    // Verify: the uncertainty_type field is present and readable
    let uncertainty_str = hypothesis.uncertainty_type.as_str();
    assert_eq!(uncertainty_str, "epistemic");

    // Verify: different uncertainty types can be classified
    let mut draft_aleatoric = draft(supported_from(1), sound_chain());
    draft_aleatoric.uncertainty_type = UncertaintyType::Aleatoric;
    let hyp_aleatoric = Hypothesis::form(draft_aleatoric)?;
    assert_eq!(hyp_aleatoric.uncertainty_type, UncertaintyType::Aleatoric);

    let mut draft_model = draft(supported_from(1), sound_chain());
    draft_model.uncertainty_type = UncertaintyType::Model;
    let hyp_model = Hypothesis::form(draft_model)?;
    assert_eq!(hyp_model.uncertainty_type, UncertaintyType::Model);

    Ok(())
}

#[test]
fn a_hypothesis_is_expired_when_read_after_its_ttl() -> Result<()> {
    // CONTRACT-010: A hypothesis has a TTL (as_of + horizon). Reading a
    // hypothesis after its TTL should be refused as expired.
    let hypothesis = Hypothesis::form(draft(supported_from(1), sound_chain()))?;

    // Premise: the hypothesis has a valid horizon
    assert!(
        hypothesis.horizon.as_nanos() > 0,
        "premise: horizon must be positive"
    );

    let as_of = hypothesis.as_of;
    let horizon = hypothesis.horizon;
    let expires_at = hypothesis.expires_at();

    // Verify: expires_at() returns as_of + horizon
    assert_eq!(expires_at, as_of.saturating_add(horizon));

    // Verify: is_resolvable() returns true at and after expiry
    assert!(!hypothesis.is_resolvable(expires_at.saturating_sub(Duration::from_nanos(1))));
    assert!(hypothesis.is_resolvable(expires_at));
    assert!(hypothesis.is_resolvable(expires_at.saturating_add(Duration::from_nanos(1))));

    // Verify: is_expired() returns true after expiry time
    assert!(!hypothesis.is_expired(expires_at.saturating_sub(Duration::from_nanos(1))));
    assert!(!hypothesis.is_expired(expires_at)); // expires_at itself is not yet expired
    assert!(hypothesis.is_expired(expires_at.saturating_add(Duration::from_nanos(1))));

    Ok(())
}

/// R12-QUANT-4042, §11: quantum-assisted exploration of a hypothesis space is
/// research, never validation. A hypothesis whose only support is
/// exploration results is rejected in adversarial review with a fatal
/// `ResearchOnlySupport` challenge, however reliable the items claim to be.
/// The same results beside an observed market price raise no such
/// challenge: exploration may suggest where to look, and observed data
/// supports the claim. The kind's reliability ceiling sits no higher than a
/// rumour's.
///
/// Mutation: delete the exploration-only check in `RedTeam::review` -- the
/// fatal `ResearchOnlySupport` challenge is then absent.
#[test]
fn a_hypothesis_whose_only_support_is_a_quantum_exploration_result_is_rejected_by_adversarial_review()
 {
    assert!(
        EvidenceKind::QuantumExploration.reliability_ceiling()
            <= EvidenceKind::Rumour.reliability_ceiling()
    );
    assert!(!EvidenceKind::QuantumExploration.is_primary());
    let explored = |id: &str, origin: &str| {
        evidence(
            id,
            EvidenceKind::QuantumExploration,
            Stance::Supports,
            origin,
            0.25,
            0.9,
        )
    };
    let only = EvidenceSet::from_items(vec![explored("q1", "qaoa-a"), explored("q2", "qaoa-b")]);
    let hypothesis = Hypothesis::form(draft(only, sound_chain())).unwrap();
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(
        !outcome.approved(),
        "an exploration-only thesis was approved"
    );
    assert!(
        outcome
            .fatal()
            .iter()
            .any(|c| c.kind == ChallengeKind::ResearchOnlySupport),
        "{:?}",
        outcome.kinds()
    );

    let observed = EvidenceSet::from_items(vec![
        explored("q1", "qaoa-a"),
        evidence(
            "m1",
            EvidenceKind::MarketObservation,
            Stance::Supports,
            "xnys",
            0.95,
            0.8,
        ),
    ]);
    let hypothesis = Hypothesis::form(draft(observed, sound_chain())).unwrap();
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(
        !outcome
            .kinds()
            .contains(&ChallengeKind::ResearchOnlySupport),
        "observed support beside an exploration result was refused as research-only: {:?}",
        outcome.kinds()
    );
}

/// R12-QUANT-4042: one weak primary item beside quantum exploration no
/// longer clears the research-only check. Eight exploration items lift a
/// thesis over the surviving floor that its single weak market observation
/// alone leaves far below it. The old check fired only when every
/// supporting item was exploration, so this thesis passed it; it is now
/// refused with a fatal `ResearchOnlySupport`.
///
/// Mutation: drop `leans_on_exploration` from the research-only condition.
#[test]
fn a_weak_primary_item_beside_quantum_exploration_does_not_clear_the_research_only_check() {
    let mut items = vec![evidence(
        "m1",
        EvidenceKind::MarketObservation,
        Stance::Supports,
        "xnys",
        0.3,
        0.5,
    )];
    for i in 0..8 {
        items.push(evidence(
            &format!("q{i}"),
            EvidenceKind::QuantumExploration,
            Stance::Supports,
            &format!("qaoa-{i}"),
            0.25,
            0.9,
        ));
    }
    let hypothesis =
        Hypothesis::form(draft(EvidenceSet::from_items(items), sound_chain())).unwrap();
    let floor = ReviewPolicy::default().minimum_surviving_confidence;
    assert!(
        hypothesis.effective_confidence() >= floor
            && hypothesis.confidence_without_exploration() < floor,
        "premise: exploration lifts the thesis over the floor ({} with, {} without)",
        hypothesis.effective_confidence(),
        hypothesis.confidence_without_exploration()
    );
    let mut team = RedTeam::new(ReviewPolicy::default());
    let outcome = team.review(&hypothesis, Some(0.1), now(), &mut ids());
    assert!(
        outcome
            .fatal()
            .iter()
            .any(|c| c.kind == ChallengeKind::ResearchOnlySupport),
        "a thesis lifted by exploration passed the research-only check: {:?}",
        outcome.kinds()
    );
}

/// R12-QUANT-4042: a hypothesis's status is set only through its own review,
/// and an Approved verdict on exploration alone is refused even there. A
/// review of another hypothesis is refused, and the status is left as it
/// was. The premise is that the same review applied to a thesis with
/// observed support is accepted.
///
/// Mutation: drop the exploration-only refusal from `Hypothesis::validate`.
#[test]
fn an_approved_verdict_on_quantum_exploration_alone_is_refused_when_applied() {
    let review = |id: &str| qip_reasoning_engine::redteam::ReviewOutcome {
        hypothesis_id: id.to_string(),
        reviewed_at: now(),
        challenges: Vec::new(),
        confidence_before: 0.0,
        confidence_after: 0.0,
        verdict: HypothesisStatus::Approved,
        rationale: "a test's review".to_string(),
    };
    let explored = EvidenceSet::from_items(vec![
        evidence(
            "q1",
            EvidenceKind::QuantumExploration,
            Stance::Supports,
            "qaoa-a",
            0.25,
            0.9,
        ),
        evidence(
            "q2",
            EvidenceKind::QuantumExploration,
            Stance::Supports,
            "qaoa-b",
            0.25,
            0.9,
        ),
    ]);
    let mut hypothesis = Hypothesis::form(draft(explored, sound_chain())).unwrap();
    assert!(hypothesis.apply_review(&review("hyp-1")).is_err());
    assert_eq!(
        hypothesis.status(),
        HypothesisStatus::Draft,
        "a refused review moved the status"
    );
    assert!(hypothesis.apply_review(&review("hyp-other")).is_err());

    let observed = EvidenceSet::from_items(vec![evidence(
        "m1",
        EvidenceKind::MarketObservation,
        Stance::Supports,
        "xnys",
        0.95,
        0.8,
    )]);
    let mut grounded = Hypothesis::form(draft(observed, sound_chain())).unwrap();
    grounded.apply_review(&review("hyp-1")).unwrap();
    assert_eq!(grounded.status(), HypothesisStatus::Approved);
}

// --- R12-RES-7097: a quarantined or stale source's evidence leaves the belief

#[test]
fn withdrawing_a_quarantined_origin_lowers_confidence_to_what_the_rest_implies() -> Result<()> {
    let mut hypothesis = Hypothesis::form(draft(well_supported(), sound_chain()))?;
    let before = hypothesis.confidence;
    let outcome = hypothesis.withdraw_origin("exchange")?;
    assert_eq!(
        outcome,
        qip_reasoning_engine::hypothesis::OriginRevision::Withdrawn { removed: 1 }
    );
    assert!(
        hypothesis.confidence < before,
        "withdrawing support did not lower confidence"
    );
    assert!(hypothesis.evidence.iter().all(|e| e.origin != "exchange"));
    // validate holds: the stated confidence is the one the remaining evidence implies.
    hypothesis.validate()?;
    assert_eq!(
        hypothesis.withdraw_origin("exchange")?,
        qip_reasoning_engine::hypothesis::OriginRevision::Unaffected
    );
    Ok(())
}

#[test]
fn a_hypothesis_left_with_no_support_is_rejected_not_left_standing() -> Result<()> {
    let single = EvidenceSet::from_items(vec![evidence(
        "e1",
        EvidenceKind::Filing,
        Stance::Supports,
        "sec-edgar",
        0.95,
        0.8,
    )]);
    let mut hypothesis = Hypothesis::form(draft(single, sound_chain()))?;
    assert_eq!(
        hypothesis.withdraw_origin("sec-edgar")?,
        qip_reasoning_engine::hypothesis::OriginRevision::Invalidated
    );
    assert_eq!(
        hypothesis.status(),
        qip_reasoning_engine::hypothesis::HypothesisStatus::Rejected
    );
    assert_eq!(
        hypothesis.evidence.iter().count(),
        1,
        "the record of what it stood on was dropped"
    );
    Ok(())
}

#[test]
fn a_stale_origin_is_held_down_and_a_second_report_cannot_raise_it_back() -> Result<()> {
    let mut hypothesis = Hypothesis::form(draft(well_supported(), sound_chain()))?;
    let before = hypothesis.confidence;
    assert!(hypothesis.downweight_origin("exchange", 0.5)?);
    let held = hypothesis.confidence;
    assert!(held < before, "a stale source did not lower confidence");
    hypothesis.validate()?;
    assert!(hypothesis.downweight_origin("exchange", 0.9)?);
    assert!(
        (hypothesis.confidence - held).abs() < 1e-12,
        "a milder second report raised the held confidence"
    );
    assert!(!hypothesis.downweight_origin("nobody", 0.5)?);
    assert!(hypothesis.downweight_origin("exchange", 1.5).is_err());
    Ok(())
}

// --- R12-QUANT-4042: the research-only arm's floor boundaries, driven through
// `ReasoningEngine::reason_weighing` as the kernel's REASON stage calls it.
//
// The floor is a configured `ReviewPolicy` field, so each test measures the
// thesis first and then sets the floor to exactly the measured confidence.
// A thesis cannot otherwise be steered onto the floating-point boundary, and
// without that the `>=`/`>` and `<`/`<=` comparisons were never distinguished
// by anything (three mutations survived the kernel suite on that account).

/// One weak market observation beside eight exploration items.
fn explored_thesis() -> EvidenceSet {
    let mut items = vec![evidence(
        "m1",
        EvidenceKind::MarketObservation,
        Stance::Supports,
        "xnys",
        0.3,
        0.5,
    )];
    for i in 0..8 {
        items.push(evidence(
            &format!("q{i}"),
            EvidenceKind::QuantumExploration,
            Stance::Supports,
            &format!("qaoa-{i}"),
            0.25,
            0.9,
        ));
    }
    EvidenceSet::from_items(items)
}

/// Reason over `explored_thesis` under a policy whose floor is `floor`, and
/// return the outcome with the confidences it was judged on.
fn reason_at_floor(
    floor: Option<f64>,
) -> Result<(qip_reasoning_engine::engine::ReasoningOutcome, f64, f64)> {
    let mut input = synthesis(Vec::new(), Some(0.1));
    input.direct_evidence = explored_thesis();
    input.prior = 0.25;
    let probe = Hypothesis::form(draft(explored_thesis(), sound_chain()))?;
    let with = probe.effective_confidence();
    let without = probe.confidence_without_exploration();
    let mut policy = ReviewPolicy::default();
    policy.minimum_surviving_confidence = floor.unwrap_or(policy.minimum_surviving_confidence);
    let mut engine = ReasoningEngine::new(policy);
    let outcome =
        engine.reason_weighing(input, &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new())?;
    Ok((outcome, with, without))
}

fn research_only(outcome: &qip_reasoning_engine::engine::ReasoningOutcome) -> bool {
    outcome
        .review
        .kinds()
        .contains(&ChallengeKind::ResearchOnlySupport)
}

/// Exactly at the floor with exploration, below it without: refused. Kills
/// `effective_confidence() >= floor` becoming `> floor`.
#[test]
fn a_thesis_exactly_at_the_floor_only_because_of_exploration_is_refused_as_research_only() {
    let (_, with, without) = reason_at_floor(None).unwrap();
    let (outcome, ..) = reason_at_floor(Some(with)).unwrap();
    assert!(
        without < with,
        "premise: exploration lifts the thesis ({without} without, {with} with)"
    );
    assert!(
        (outcome.hypothesis.effective_confidence() - with).abs() == 0.0,
        "premise: the engine judged the thesis the probe measured"
    );
    assert!(research_only(&outcome), "{:?}", outcome.review.kinds());
    assert!(!outcome.is_actionable());
}

/// Exactly at the floor without exploration: the empirical evidence alone
/// clears it, so exploration is not what lifts the thesis. Kills
/// `confidence_without_exploration() < floor` becoming `<= floor`.
#[test]
fn a_thesis_whose_empirical_evidence_alone_sits_at_the_floor_is_not_refused_as_research_only() {
    let (_, with, without) = reason_at_floor(None).unwrap();
    let (outcome, ..) = reason_at_floor(Some(without)).unwrap();
    assert!(
        without < with,
        "premise: exploration is present and lifts the thesis ({without} without, {with} with)"
    );
    assert!(
        outcome.hypothesis.effective_confidence() >= without,
        "premise: the thesis clears the floor with exploration"
    );
    assert!(
        outcome
            .hypothesis
            .evidence
            .iter()
            .any(|e| e.kind == EvidenceKind::QuantumExploration),
        "premise: exploration is among the supporting items"
    );
    assert!(!research_only(&outcome), "{:?}", outcome.review.kinds());
}

/// Below the floor with exploration (and so without it): the confidence
/// floor's to refuse, not this check's. Kills deleting the
/// `effective_confidence() >= floor` clause, which would blame exploration
/// for a thesis that fails with or without it.
#[test]
fn a_thesis_below_the_floor_with_or_without_exploration_is_left_to_the_floor() {
    let (_, with, without) = reason_at_floor(None).unwrap();
    let above = f64::midpoint(with, 1.0);
    let (outcome, ..) = reason_at_floor(Some(above)).unwrap();
    assert!(
        with < above && without < above,
        "premise: the thesis is below the floor either way ({without}, {with} vs {above})"
    );
    assert!(!research_only(&outcome), "{:?}", outcome.review.kinds());
    assert!(
        !outcome.is_actionable(),
        "premise: the floor itself still refuses it"
    );
}
