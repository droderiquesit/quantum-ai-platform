//! The World Model Federation and the symbolic reasoners, in the cycle
//! (blueprint §9.3 and §9.4).
//!
//! Each seam is proven by driving a real cycle and reading the record back
//! from the journal alone — the property the register asks for is not that
//! the code exists but that a run left a replayable trace of it.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::error::Result;
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_kernel::federation_stage::{self, ON_CHAIN, REQUIRED_FAMILIES};
use qip_kernel::platform::Platform;
use qip_kernel::symbolic_stage::{self, Step};
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_world_model::federation::Decision;

/// The liquidity every fixture in this file states, because nothing states it
/// for them any more.
///
/// [`qip_financial::costs::LiquidityProfile`] has no `Default`: the one it had
/// asserted a 10bp quote and a one-session exit for any instrument at all, and
/// `MinLiquidity` and `MaxDaysToLiquidate` — controls whose job is to veto
/// trading — read exactly those two figures. A fixture may state its own
/// premise; it may not inherit one nobody wrote down. A liquid listed name on
/// five million units a day, quoted at three basis points.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(qip_core::Decimal::from_int(5_000_000), 3.0)
}

// --- fixtures, the shape `tests/learning.rs` feeds ----------------------------

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    fixture_liquidity(),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(dec!("100"))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    universe
}

fn limits() -> LimitSet {
    LimitSet::new("kernel-test")
        .with(
            Limit::new(
                "max-position-weight",
                LimitKind::MaxPositionWeight { limit: 0.10 },
            )
            .with_rationale("no single name may dominate the book"),
        )
        .with(
            Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
                .with_rationale("gross exposure is capped at 2x equity"),
        )
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(config, context, Telemetry::silent(), universe(), limits())
}

fn bar(symbol: &str, at: Timestamp, open: f64, close: f64) -> SensedRecord {
    SensedRecord::Bar(Box::new(Bar {
        object_id: object(symbol),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at,
        open: Decimal::from_f64(open).expect("a price"),
        high: Decimal::from_f64(open.max(close) * 1.002).expect("a price"),
        low: Decimal::from_f64(open.min(close) * 0.998).expect("a price"),
        close: Decimal::from_f64(close).expect("a price"),
        volume: dec!("1000000"),
        trade_count: 5_000,
        vwap: Decimal::from_f64((open + close) / 2.0),
        quality: DataQuality::default(),
    }))
}

fn bars(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

#[test]
fn every_cycle_journals_one_federation_review_and_each_replays_and_reproduces_its_arbitrations()
-> Result<()> {
    // The failure this guards: the federation was built, tested and
    // constructed by no composition root, so the cycle had one world model
    // and nothing in the log could say the models disagreed.
    let mut platform = platform()?;
    let mut records = bars("AAA", 120);
    records.extend(bars("BBB", 120));
    platform.observe(records);
    for step in 0..3 {
        let at = start().saturating_add(Duration::from_mins(5 * step));
        let report = platform.run_cycle(at);
        let understand = report.stage(Stage::Understand).expect("understand ran");
        assert!(
            understand.detail.contains("; federation of "),
            "UNDERSTAND did not report the federation: {}",
            understand.detail
        );
    }
    let reviews = federation_stage::replay(&platform)?;
    assert_eq!(reviews.len(), 3, "one review per cycle, read from the log");
    let first = &reviews[0];
    // Premise: the population exists and every family is covered.
    // Fifteen members (the company member, R12-WORLD-3044, the capital
    // member, R12-WORLD-3048, the counterparty member, R12-WORLD-3049, the
    // order-flow member, ADR 0255, and the macro member, ADR 0256, among
    // them) plus the one domain member the
    // platform now declares for the universe's single asset class
    // (MODEL-4009): the composition names the classes itself, so a deployed
    // cycle carries the member too.
    // ADR 0257 adds the capital-floor and settlement members.
    assert_eq!(first.population.len(), 18, "{:?}", first.population);
    // The platform hands the capital member its paper book every cycle
    // (ADR 0194): a funded book with positive equity is never silent.
    // Mutation: build `FederationInputs` with `capital: None`.
    assert!(
        reviews
            .iter()
            .all(|r| !r.silent.contains(&federation_stage::CAPITAL.to_string())),
        "the capital member was fed nothing on the platform's own cycle"
    );
    // The desk's broker is always a counterparty, so the counterparty member
    // is fed on every cycle (R12-WORLD-3049). Mutation: build
    // `FederationInputs` with `counterparties: Vec::new()`.
    assert!(
        reviews.iter().all(|r| !r
            .silent
            .contains(&federation_stage::COUNTERPARTY.to_string())),
        "the counterparty member was fed nothing on the platform's own cycle"
    );
    // ADR 0257: the platform hands the settlement member what is settling,
    // and the floor member the room above the survival floor, on every
    // cycle. Mutation: build the capital view with `floor_headroom: None`,
    // or with an `unsettled` that never converts.
    assert!(
        reviews
            .iter()
            .all(|r| !r.silent.contains(&federation_stage::SETTLEMENT.to_string())),
        "the settlement member was fed nothing on the platform's own cycle"
    );
    assert!(
        reviews.iter().all(|r| !r
            .silent
            .contains(&federation_stage::CAPITAL_FLOOR.to_string())),
        "the floor member was fed nothing on the platform's own cycle: {:?}",
        reviews.iter().map(|r| &r.silent).collect::<Vec<_>>()
    );
    assert!(
        first
            .population
            .iter()
            .any(|m| m.id == federation_stage::FederationStage::domain_member("equity")),
        "no domain member for the universe's asset class: {:?}",
        first.population
    );
    for family in REQUIRED_FAMILIES {
        assert!(
            !first.uncovered.contains(&family.to_string()),
            "{family} uncovered"
        );
    }
    // No chain was observed, no issuer reported a surprise, no print stated
    // an aggressor and no macro release surprised its consensus, so the
    // company, on-chain, macro and order-flow members are the silent ones —
    // present, unexpired, and honest that they produced nothing
    // (R12-WORLD-3044, ADR 0255, ADR 0256).
    assert_eq!(
        first.silent,
        vec![
            federation_stage::COMPANY.to_string(),
            ON_CHAIN.to_string(),
            federation_stage::MACRO.to_string(),
            federation_stage::ORDER_FLOW.to_string()
        ]
    );
    let instrument: Vec<_> = first
        .arbitrations
        .iter()
        .filter(|a| a.proposition.contains(":next-close-up@"))
        .collect();
    assert_eq!(instrument.len(), 2, "one proposition per instrument");
    for a in &instrument {
        assert_eq!(a.disagreement.views.len(), 9, "{a:?}");
        // Unscored members cannot be weighed, and the record says so rather
        // than averaging them.
        assert!(matches!(a.decision, Decision::RequestMoreInformation(_)));
        assert_eq!(a.arbitrated_probability, None);
    }
    Ok(())
}

/// A steady climb: one percent a day with a little deterministic noise, so
/// the short-window momentum member and the long-window reversion member read
/// the same tape and answer opposite questions.
fn trend(symbol: &str, count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.002;
            let open = price;
            price *= 1.01 + noise;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

/// R12-MODEL-4009 and R12-MODEL-3091 through a real cycle, read back from the
/// log alone: two members holding opposite views produce a recorded
/// disagreement — both views kept, the spread measured, no merged number —
/// and that material disagreement becomes a research task citing the record.
///
/// The failure this prevents is the one an ensemble invites: averaging a
/// near-certain "up" and a near-certain "down" into a confident-looking 0.5,
/// which says "no view" when the truth is "two strong views, irreconciled".
#[test]
fn opposite_member_views_are_journaled_as_a_disagreement_and_raise_research_citing_it() -> Result<()>
{
    use qip_world_model::federation::Event;
    let mut platform = platform()?;
    platform.observe(trend("AAA", 120));
    platform.run_cycle(start());

    let reviews = federation_stage::replay(&platform)?;
    assert_eq!(reviews.len(), 1, "one review, read from the log");
    let review = &reviews[0];
    let arbitration = review
        .arbitrations
        .iter()
        .find(|a| a.proposition.contains(":next-close-up@"))
        .expect("the instrument was arbitrated");
    let view = |model: &str| {
        arbitration
            .disagreement
            .views
            .iter()
            .find(|v| v.model == model)
            .unwrap_or_else(|| panic!("{model} has no view: {arbitration:?}"))
            .probability
    };
    let (momentum, reversion) = (
        view(federation_stage::MOMENTUM),
        view(federation_stage::REVERSION),
    );
    // Premise: the two members really are on opposite sides of even odds.
    assert!(
        momentum > 0.5 && reversion < 0.5,
        "momentum {momentum}, reversion {reversion}"
    );
    assert!(
        arbitration.disagreement.spread >= momentum - reversion,
        "the spread covers both views: {arbitration:?}"
    );
    assert!(
        arbitration.disagreement.spread
            >= qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD,
        "{arbitration:?}"
    );
    assert_eq!(
        arbitration.arbitrated_probability, None,
        "no merged number stands in for two irreconciled views: {arbitration:?}"
    );

    // The research task, journaled in the same review, cites the decision
    // record the disagreement is in — by absolute position.
    let task = arbitration
        .research
        .as_ref()
        .unwrap_or_else(|| panic!("a material disagreement raised no research: {arbitration:?}"));
    assert!(
        review
            .events
            .iter()
            .any(|e| matches!(e, Event::ResearchRaised(t) if t == task)),
        "the task is in the journaled events"
    );
    let cited = task
        .cites
        .checked_sub(review.journal_base)
        .and_then(|i| review.events.get(i))
        .unwrap_or_else(|| panic!("task cites {} outside the review", task.cites));
    match cited {
        Event::Decided {
            proposition,
            disagreement,
            ..
        } => {
            assert_eq!(proposition, &arbitration.proposition);
            assert_eq!(disagreement, &arbitration.disagreement);
        }
        other => panic!("the task cites {other:?}, not the decision"),
    }
    assert!(
        task.models
            .contains(&federation_stage::MOMENTUM.to_string())
    );
    assert!(
        task.models
            .contains(&federation_stage::REVERSION.to_string())
    );
    Ok(())
}

#[test]
fn a_formed_hypothesis_is_journaled_with_a_symbolic_derivation_whose_rule_verdict_reproduces()
-> Result<()> {
    // The failure this guards: rules, timeline, network, constraint solver,
    // lifecycle, abduction and intervention were each tested and none was
    // called by REASON, so no hypothesis carried a derivation a person could
    // re-run.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    // Premise: a hypothesis was formed — the same fixture the self-model
    // suite relies on to write a claim.
    assert!(
        !platform.predictions().is_empty(),
        "no hypothesis was formed:\n{}",
        report.summarise()
    );
    let reason = report.stage(Stage::Reason).expect("reason ran");
    assert!(
        reason.detail.contains("; symbolic: rules "),
        "REASON did not report the derivation: {}",
        reason.detail
    );
    let derivations = symbolic_stage::replay(&platform)?;
    assert_eq!(derivations.len(), 1, "one derivation per formed hypothesis");
    let derivation = &derivations[0];
    assert!(derivation.hypothesis_id.starts_with("hyp-1-"));
    assert!(
        matches!(derivation.rules.verdict, Step::Derived(_)),
        "{:?}",
        derivation.rules.verdict
    );
    assert!(derivation.rules.verified);
    assert!(derivation.lifecycle.derived().is_some());
    assert!(derivation.posterior.derived().is_some());
    assert!(derivation.acting.derived().is_some());
    // Premise for the `all` below: anomaly -> hypothesis -> deadline is
    // always posed, so an empty list would mean the timeline never ran.
    assert!(
        derivation.temporal.links.len() >= 2,
        "{:?}",
        derivation.temporal.links
    );
    assert!(
        derivation
            .temporal
            .links
            .iter()
            .all(|link| matches!(link.admitted, Step::Derived(()))),
        "{:?}",
        derivation.temporal.links
    );
    // R12-REASON-1133: the timeline orders the anomaly before the hypothesis
    // it gave rise to. In the cycle the two can share an instant, and then
    // only the admitted causal link orders them — so a link posed backwards
    // is admitted just the same and only this ordering tells the difference.
    assert_eq!(
        derivation.temporal.anomaly_to_hypothesis,
        qip_reasoning_engine::temporal::Order::Before,
        "{:?}",
        derivation.temporal
    );
    // R12-REASON-1136: the constraint solver's answer follows the rule
    // pack's eligibility — acting is satisfiable exactly when the pack
    // derived eligibility, and otherwise the conflict names the rule that
    // blocks it. An answer that ignored either is not a derivation.
    let eligible = matches!(
        &derivation.rules.verdict,
        Step::Derived(v) if v.facts.get("eligible") == Some(&qip_reasoning_engine::rules::Value::Bool(true))
    );
    match derivation.acting.derived().expect("acting was derived") {
        qip_reasoning_engine::constraint::Answer::Satisfied(_) => {
            assert!(
                eligible,
                "acting was satisfiable for an ineligible hypothesis"
            )
        }
        qip_reasoning_engine::constraint::Answer::Unsatisfiable { conflict } => {
            assert!(!eligible, "acting was blocked for an eligible hypothesis");
            assert!(
                conflict.iter().any(|c| c == "acting-requires-eligibility"),
                "{conflict:?}"
            );
        }
    }
    Ok(())
}

/// `count` deterministic daily bars ending the day before `end`, with a 2%
/// jump every seventeenth bar so momentum and reversion have a real move to
/// disagree about rather than `bars`' single late jump.
fn tape(symbol: &str, count: usize, end: Timestamp) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i % 17 == 0 { 0.02 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = end.saturating_sub(Duration::from_days((count - i) as i64));
            bar(symbol, at, open, price)
        })
        .collect()
}

#[test]
fn competing_world_models_are_scored_against_reality_and_a_material_disagreement_reaches_the_log_as_a_research_task()
-> Result<()> {
    // R12-WORLD-9004, -1003, -1023, -1129, -1130, -3039, -3040 and -1181,
    // read from the hash-chained log a shipped binary's Platform writes.
    //
    // The failure this guards is the federation that exists and decides
    // nothing: the three-cycle test above sees only unscored members asking
    // for more information, which is also exactly what a federation whose
    // forecasts were never scored, or whose disagreements were averaged,
    // would journal. Here reality answers every pass, so members carry a
    // Brier record, arbitration weighs all four dimensions, and a spread over
    // the material threshold must become a research task citing the record.
    let cycles: u64 = 14;
    let mut platform = platform()?;
    let total = 120 + cycles as usize;
    let end = start().saturating_add(Duration::from_days(cycles as i64));
    let mut aaa = tape("AAA", total, end);
    let mut bbb = tape("BBB", total, end);
    let later_aaa = aaa.split_off(120);
    let later_bbb = bbb.split_off(120);
    aaa.extend(bbb);
    platform.observe(aaa);
    for (step, (a, b)) in later_aaa.into_iter().zip(later_bbb).enumerate() {
        // One new close per instrument per pass, so the previous pass's
        // forecasts are answered by an observation that did not exist when
        // they were made.
        platform.observe(vec![a, b]);
        let at = start().saturating_add(Duration::from_days(step as i64 + 1));
        platform.run_cycle(at);
    }

    let reviews = federation_stage::replay(&platform)?;
    assert_eq!(reviews.len() as u64, cycles, "one review per cycle");

    // More than one model, with distinct scopes, live in the cycle (1003,
    // 1129): seven tape members on every instrument proposition.
    let last = reviews.last().expect("reviews");
    let scopes: std::collections::BTreeSet<String> = last
        .population
        .iter()
        .map(|m| format!("{:?}", m.scope))
        .collect();
    assert_eq!(
        scopes.len(),
        last.population.len(),
        "two members share a scope"
    );
    assert!(last.population.len() >= 5, "{:?}", last.population);

    // Reality answered: forecasts were resolved, and members are scored.
    let resolved: usize = reviews.iter().map(|r| r.resolved.len()).sum();
    assert!(
        resolved > 0,
        "no forecast was ever resolved against a later close"
    );
    let scored: Vec<_> = reviews
        .iter()
        .flat_map(|r| &r.arbitrations)
        .filter(|a| a.proposition.contains(":next-close-up@"))
        .filter(|a| {
            a.disagreement
                .views
                .iter()
                .all(|v| v.predictive_performance.is_some())
        })
        .collect();
    assert!(
        !scored.is_empty(),
        "no instrument arbitration ever weighed scored members"
    );
    for a in &scored {
        // Every view kept, minority included, on all four dimensions, with
        // the composite present only because performance is (1130, 3040).
        // Eight roots (seven tape members and the causal model); a branch the stage opened on an earlier split
        // (WORLD-1181) is an eighth voice and carries its parent.
        let roots = a
            .disagreement
            .views
            .iter()
            .filter(|v| v.lineage.parents.is_empty())
            .count();
        assert_eq!(roots, 9, "{a:?}");
        for v in &a.disagreement.views {
            assert!(v.evidence_fit.is_finite() && v.causal_coherence.is_finite());
            assert!(v.uncertainty.is_finite() && v.composite.is_some(), "{v:?}");
        }
        // A scored arbitration is a decision, not a request for scores.
        assert!(
            !matches!(a.decision, Decision::RequestMoreInformation(_)),
            "scored members still asked for more information: {a:?}"
        );
        // An arbitrated number exists only beside its disagreement (3039).
        if a.arbitrated_probability.is_some() {
            assert!(matches!(a.decision, Decision::Merge), "{a:?}");
        }
    }

    // A material disagreement becomes research, citing the record (9004).
    let material: Vec<_> = reviews
        .iter()
        .flat_map(|r| r.arbitrations.iter().map(move |a| (r, a)))
        .filter(|(_, a)| a.research.is_some())
        .collect();
    assert!(
        !material.is_empty(),
        "no arbitration raised a research task; spreads seen: {:?}",
        reviews
            .iter()
            .flat_map(|r| &r.arbitrations)
            .map(|a| a.disagreement.spread)
            .collect::<Vec<_>>()
    );
    for (review, a) in &material {
        let task = a.research.as_ref().expect("filtered");
        assert!(
            task.spread >= qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD,
            "{task:?}"
        );
        assert_eq!(task.spread.to_bits(), a.disagreement.spread.to_bits());
        assert_eq!(task.models.len(), a.disagreement.views.len());
        // The task reached the log in the federation's own journal, and the
        // record it cites is the decision it came from.
        let raised = review.events.iter().any(
            |e| matches!(e, qip_world_model::federation::Event::ResearchRaised(t) if t == task),
        );
        assert!(raised, "the research task is not in the journaled events");
        let cited = task
            .cites
            .checked_sub(review.journal_base)
            .and_then(|i| review.events.get(i));
        assert!(
            matches!(
                cited,
                Some(qip_world_model::federation::Event::Decided { proposition, .. })
                    if *proposition == task.proposition
            ),
            "the task cites {:?}, not its decision",
            cited
        );
    }
    Ok(())
}

/// REASON-3056: a derivation explains the surprise counterfactually, not
/// only by naming a cause. The failure this guards: `CausalGraph::intervene`
/// ran in REASON and said what the subject reaches, while
/// `CausalGraph::counterfactual` existed with no caller, so no record ever
/// said what the subject would have done had its abduced cause stayed flat.
///
/// Kestrel supplies Northwind at strength 0.5 and confidence 0.8 (transmission
/// 0.4) and fell 5%; Northwind was expected flat and fell 4%. Had Kestrel not
/// moved, the graph implies Northwind at -0.04 - (-0.05) * 0.4 = -0.02.
#[test]
fn a_derivation_records_what_the_subject_would_have_done_had_its_abduced_cause_stayed_flat()
-> Result<()> {
    use qip_kernel::symbolic_stage::{AnomalyFacts, SymbolicInput, derive};
    use qip_world_model::causal::{CausalEdge, CausalGraph, Mechanism};
    use std::collections::BTreeMap;

    let now = start();
    let recorded = now.saturating_sub(Duration::from_days(10));
    let mut causal = CausalGraph::new();
    causal.add(
        CausalEdge::new(
            "kestrel",
            "northwind",
            Mechanism::SupplyChain,
            0.5,
            Duration::from_days(1),
            recorded,
        )?
        .with_confidence(0.8)?
        .with_evidence(vec!["ev-supply".into()]),
    );
    let input = SymbolicInput {
        cycle: 1,
        hypothesis_id: "hyp-1-northwind".into(),
        subject: "northwind".into(),
        status: "draft".into(),
        confidence: 0.6,
        contested: false,
        dissenters: 0,
        evidence_items: 1,
        kill_switch: false,
        live_authority: false,
        anomaly: AnomalyFacts {
            detector: "zscore".into(),
            detected_at: now,
            observed: -0.04,
            expected: 0.0,
            confidence: 0.9,
        },
        catalyst: None,
        formed_at: now,
        horizon: Duration::from_days(5),
        moves: BTreeMap::from([("kestrel".to_string(), -0.05)]),
        settlement: None,
        subject_class: Some("equity".into()),
        lot_headroom: None,
        cash_headroom: None,
        contract_expiry_margin_days: None,
    };
    let derivation = derive(input, &causal, now);
    // Premise: abduction named Kestrel, seen to move, so there is a cause to
    // hold flat; and the intervention step itself ran.
    let abduction = derivation
        .abduction
        .derived()
        .ok_or_else(|| qip_core::error::Error::invalid("abduction refused"))?;
    assert_eq!(
        abduction.best().map(|c| c.edge.cause.as_str()),
        Some("kestrel"),
        "premise: kestrel is the abduced cause"
    );
    let intervention = derivation
        .intervention
        .derived()
        .ok_or_else(|| qip_core::error::Error::invalid("intervention refused"))?;
    assert_eq!(intervention.counterfactuals.len(), 1, "{intervention:?}");
    let cf = &intervention.counterfactuals[0];
    assert_eq!(cf.cause, "kestrel");
    assert!((cf.observed_move + 0.05).abs() < 1e-12);
    assert!((cf.observed_subject + 0.04).abs() < 1e-12);
    assert!((cf.total_effect - 0.4).abs() < 1e-12, "{cf:?}");
    assert!(
        (cf.counterfactual_subject + 0.02).abs() < 1e-12,
        "had kestrel stayed flat, northwind reads -0.02: {cf:?}"
    );
    assert_eq!(cf.paths, 1);
    // The record round-trips, and one written before the field existed
    // still decodes, as none rather than a refusal.
    let json = serde_json::to_value(&derivation)?;
    let back: qip_kernel::symbolic_stage::SymbolicDerivation = serde_json::from_value(json)?;
    assert_eq!(back, derivation);
    Ok(())
}

/// R12-MODEL-6016: a world-model federation member is scored after its
/// outcome resolves, charged to its own component in the self-model, as a
/// detector or an analyst is. The federation kept its own Brier record and
/// the self-model never heard of a world model. Mutation: dropping the
/// charge loop in `Platform`'s federation pass leaves every member's
/// component absent.
#[test]
fn a_resolved_federation_forecast_is_charged_to_its_world_model_in_the_self_model() -> Result<()> {
    use qip_learning_engine::self_model::{ComponentKey, ComponentKind};

    let cycles: u64 = 8;
    let mut platform = platform()?;
    let total = 120 + cycles as usize;
    let end = start().saturating_add(Duration::from_days(cycles as i64));
    let mut aaa = tape("AAA", total, end);
    let later = aaa.split_off(120);
    platform.observe(aaa);
    for (step, a) in later.into_iter().enumerate() {
        platform.observe(vec![a]);
        platform.run_cycle(start().saturating_add(Duration::from_days(step as i64 + 1)));
    }

    // Premise: reality answered forecasts that named the members who made
    // them, on a side each took.
    let reviews = federation_stage::replay(&platform)?;
    let mut charged: std::collections::BTreeMap<String, usize> = Default::default();
    for resolution in reviews.iter().flat_map(|r| &r.resolved) {
        for (member, probability) in &resolution.forecasts {
            if probability.total_cmp(&0.5).is_ne() {
                *charged.entry(member.clone()).or_default() += 1;
            }
        }
    }
    assert!(!charged.is_empty(), "no resolved forecast named a member");

    for (member, count) in &charged {
        let key = ComponentKey::new(ComponentKind::WorldModel, member.as_str())?;
        let estimate = platform.self_model().get(&key).unwrap_or_else(|| {
            panic!("{member} resolved {count} forecast(s) and holds no estimate")
        });
        assert_eq!(estimate.sample_count(), *count, "{member}");
    }
    Ok(())
}

/// R12-MODEL-6016: the federation's arbitrated view is an ensemble, scored
/// after its proposition resolves under its own self-model component, apart
/// from the members it arbitrated between. Before this only the members were
/// charged, so whether the arbitration beat its members had no record.
/// Mutation: deleting the ensemble charge in `Platform`'s federation pass
/// leaves the component absent; recording no arbitrated probability in
/// `FederationStage::run` leaves every resolution's `ensemble` empty and the
/// premise fails.
#[test]
fn a_resolved_federation_arbitration_is_charged_to_the_ensembles_own_component() -> Result<()> {
    use qip_kernel::platform::FEDERATION_ENSEMBLE;
    use qip_learning_engine::self_model::{ComponentKey, ComponentKind};

    let cycles: u64 = 8;
    let mut platform = platform()?;
    let total = 120 + cycles as usize;
    let end = start().saturating_add(Duration::from_days(cycles as i64));
    let mut aaa = tape("AAA", total, end);
    let later = aaa.split_off(120);
    platform.observe(aaa);
    let key = ComponentKey::new(ComponentKind::Ensemble, FEDERATION_ENSEMBLE)?;
    for (step, a) in later.into_iter().enumerate() {
        platform.observe(vec![a]);
        platform.run_cycle(start().saturating_add(Duration::from_days(step as i64 + 1)));
        if step == 0 {
            // The unresolved half: arbitrations are pending after the first
            // cycle and nothing has answered them, so nothing is charged.
            let first = federation_stage::replay(&platform)?;
            assert!(
                first.iter().all(|r| r.resolved.is_empty())
                    && first.iter().any(|r| !r.arbitrations.is_empty()),
                "premise: the first cycle arbitrated and resolved nothing"
            );
            assert!(
                platform.self_model().get(&key).is_none(),
                "an arbitration was charged before its proposition resolved"
            );
        }
    }

    let reviews = federation_stage::replay(&platform)?;
    let resolutions: Vec<&federation_stage::Resolution> =
        reviews.iter().flat_map(|r| &r.resolved).collect();
    assert!(!resolutions.is_empty(), "premise: propositions resolved");
    let sided: Vec<(f64, bool)> = resolutions
        .iter()
        .filter_map(|r| r.ensemble.map(|p| (p, r.outcome)))
        .filter(|(p, _)| p.total_cmp(&0.5).is_ne())
        .collect();
    assert!(
        !sided.is_empty(),
        "premise: an arbitration took a side and resolved"
    );
    let called = sided
        .iter()
        .filter(|(p, outcome)| (*p > 0.5) == *outcome)
        .count();
    let estimate = platform.self_model().get(&key).unwrap_or_else(|| {
        panic!(
            "{} arbitration(s) resolved and the ensemble holds none",
            sided.len()
        )
    });
    assert_eq!(estimate.sample_count(), sided.len());
    // Graded by the side the arbitration took against what happened.
    assert_eq!(estimate.hits(), called, "{sided:?}");
    // Never in the facts the sizing bound reads.
    assert!(
        platform
            .self_model()
            .sample_facts()
            .all(|(component, _, _)| !component.starts_with("ensemble:")),
        "an ensemble record reached the self-model freshness facts"
    );
    Ok(())
}

/// The one journaled derivation of the fixture every replay test reads, and
/// the platform whose causal graph re-runs its intervention.
fn journaled_derivation() -> Result<(Platform, symbolic_stage::SymbolicDerivation)> {
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let mut derivations = symbolic_stage::replay(&platform)?;
    assert_eq!(derivations.len(), 1, "one derivation per formed hypothesis");
    let derivation = derivations.remove(0);
    // Premise: the intact record passes the checker every corruption below
    // is put through, so a refusal is the corruption's doing.
    symbolic_stage::verify(&derivation, platform.world().causal())?;
    Ok((platform, derivation))
}

/// [`journaled_derivation`] on a world model holding one causal claim out of
/// the cycle's subject, `AAA -> BBB`, so an intervention on the subject
/// reaches an instrument and causal reasoning has something to report.
///
/// The default cycle's graph holds no edge at `AAA`: `abduce` and
/// `intervene` both answer `Ok` with nothing in either answer, which is not
/// causal reasoning derived (R12-REASON-3026). A coverage test that wants the
/// causal series to read 1 needs a real edge, not a reading of `Ok` as one.
fn journaled_derivation_with_a_causal_edge()
-> Result<(Platform, symbolic_stage::SymbolicDerivation)> {
    let mut platform = platform()?;
    platform.claim_causal(
        qip_world_model::causal::CausalEdge::new(
            object("AAA").as_str(),
            object("BBB").as_str(),
            qip_world_model::causal::Mechanism::DiscountRate,
            0.5,
            Duration::from_days(1),
            start().saturating_sub(Duration::from_days(365)),
        )?
        .with_confidence(0.8)?,
    )?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let mut derivations = symbolic_stage::replay(&platform)?;
    assert_eq!(derivations.len(), 1, "one derivation per formed hypothesis");
    let derivation = derivations.remove(0);
    assert_eq!(derivation.subject, object("AAA").as_str());
    assert!(
        causal_produced(&derivation),
        "premise: the claimed edge reached the derivation: {:?}",
        derivation.intervention
    );
    symbolic_stage::verify(&derivation, platform.world().causal())?;
    Ok((platform, derivation))
}

/// Whether causal reasoning produced anything in `derivation`, counted from
/// the record: an abduction holding at least one candidate, or an
/// intervention reaching at least one instrument. An `Ok` with nothing in it
/// is the graph having nothing to say.
fn causal_produced(derivation: &symbolic_stage::SymbolicDerivation) -> bool {
    matches!(&derivation.abduction, Step::Derived(a) if !a.candidates.is_empty())
        || matches!(&derivation.intervention, Step::Derived(i) if !i.affected.is_empty())
}

/// Refused, and refused for the part that was corrupted: the message names
/// that part, so a checker refusing the record for some other reason does
/// not pass for one that catches this corruption.
fn assert_refused_for(
    platform: &Platform,
    corrupted: &symbolic_stage::SymbolicDerivation,
    part: &str,
) {
    let refusal = symbolic_stage::verify(corrupted, platform.world().causal())
        .expect_err("a corrupted derivation was accepted as reproducible");
    let expected = format!("the {part} is not reproducible");
    assert!(
        refusal.message().ends_with(&expected),
        "refused, but not for the {part}: {}",
        refusal.message()
    );
}

#[test]
fn a_journaled_rule_verdict_carrying_a_proof_step_the_pack_never_took_is_refused_on_replay()
-> Result<()> {
    // R12-REASON-1138. The failure this guards: the rule verdict is journaled
    // with its proof trace, and replay is what makes that trace evidence.
    // `rules.verified` is computed when the record is written, so it says
    // nothing about the record read back; a trace edited afterwards to cite a
    // rule that never fired would read as a proof unless replay re-derives
    // it. The fixture's facts fire no rule, so the journaled trace is empty
    // and any step in it is a fabrication.
    let (platform, derivation) = journaled_derivation()?;
    let Step::Derived(verdict) = &derivation.rules.verdict else {
        panic!(
            "premise: the rule pack derived a verdict: {:?}",
            derivation.rules.verdict
        );
    };
    assert!(
        verdict.trace.is_empty(),
        "premise: the fixture fires no rule, so a pushed step is not one the pack took: {:?}",
        verdict.trace
    );
    let mut corrupted = derivation.clone();
    if let Step::Derived(verdict) = &mut corrupted.rules.verdict {
        verdict.trace.push(qip_reasoning_engine::rules::TraceStep {
            rule: "r10-eligible".to_string(),
            fact: "eligible".to_string(),
            value: qip_reasoning_engine::rules::Value::Bool(true),
        });
    }
    let refusal = symbolic_stage::verify(&corrupted, platform.world().causal())
        .expect_err("a verdict with a fabricated proof step was accepted as reproducible");
    assert!(
        refusal
            .message()
            .contains("the claimed verdict differs from re-evaluation of the pack"),
        "refused, but not for the rule verdict: {}",
        refusal.message()
    );
    Ok(())
}

#[test]
fn a_journaled_timeline_that_does_not_rebuild_from_its_recorded_instants_is_refused_on_replay()
-> Result<()> {
    // R12-REASON-1133. The failure this guards: replay re-checked only the
    // rule verdict, so a journaled ordering could say anything — an anomaly
    // placed after the hypothesis it gave rise to replayed as a proof.
    let (platform, derivation) = journaled_derivation()?;
    assert!(
        derivation.temporal.inputs.is_some(),
        "the record keeps the instants its timeline was built from"
    );
    // R12-REASON-3055: the platform hands the subject's settlement
    // convention from its asset-class record, and the timeline poses it
    // against the deadline.
    let settlement = derivation
        .temporal
        .inputs
        .as_ref()
        .and_then(|inputs| inputs.settlement.clone())
        .expect("the platform handed the subject's settlement convention");
    let posed = format!("settlement:{}:{}", settlement.0, derivation.hypothesis_id);
    assert!(
        derivation.temporal.links.iter().any(|l| l.cause == posed),
        "{:?}",
        derivation.temporal.links
    );
    assert_eq!(
        derivation.temporal.anomaly_to_hypothesis,
        qip_reasoning_engine::temporal::Order::Before
    );
    let mut corrupted = derivation.clone();
    corrupted.temporal.anomaly_to_hypothesis = qip_reasoning_engine::temporal::Order::After;
    assert_refused_for(&platform, &corrupted, "temporal derivation");
    let mut moved = derivation;
    if let Some(inputs) = moved.temporal.inputs.as_mut() {
        inputs.formed_at = inputs.formed_at.saturating_add(Duration::from_secs(1));
    }
    assert_refused_for(&platform, &moved, "temporal derivation");
    Ok(())
}

/// R12-REASON-1133: a derivation whose timeline cannot be rebuilt is refused
/// on replay by name, not passed over. A record with its `TemporalInputs`
/// stripped — the shape one written before the field existed decodes to —
/// was skipped by the timeline check, so replay called a derivation
/// identical when nothing about its ordering had been checked. Mutation:
/// restore `if let Some(inputs)` around the comparison in `verify` and the
/// stripped record is accepted.
#[test]
fn a_derivation_with_no_timeline_inputs_is_refused_on_replay_by_name() -> Result<()> {
    let (platform, derivation) = journaled_derivation()?;
    assert!(
        derivation.temporal.inputs.is_some(),
        "premise: the cycle recorded the instants its timeline was built from"
    );
    let mut stripped = derivation;
    stripped.temporal.inputs = None;
    assert_refused_for(&platform, &stripped, "temporal derivation");
    // By name: the hypothesis, and the reason — not the mismatch message a
    // rebuilt timeline that disagreed would give.
    let refusal = symbolic_stage::verify(&stripped, platform.world().causal())
        .expect_err("a derivation with no timeline inputs was accepted");
    assert!(
        refusal.message().contains(&stripped.hypothesis_id)
            && refusal
                .message()
                .contains("no instants to rebuild its timeline from"),
        "{}",
        refusal.message()
    );
    Ok(())
}

#[test]
fn a_journaled_posterior_that_the_recorded_network_does_not_yield_is_refused_on_replay()
-> Result<()> {
    // R12-REASON-1134: the posterior was journaled and never recomputed, so
    // an edited probability replayed as the network's own conclusion.
    let (platform, derivation) = journaled_derivation()?;
    let mut corrupted = derivation.clone();
    let symbolic_stage::Step::Derived(posterior) = &mut corrupted.posterior else {
        panic!(
            "premise: the posterior was derived: {:?}",
            derivation.posterior
        );
    };
    let first = posterior
        .values_mut()
        .next()
        .expect("premise: the posterior names at least one state");
    *first = (*first + 0.25) % 1.0;
    assert_refused_for(&platform, &corrupted, "posterior");
    Ok(())
}

#[test]
fn a_journaled_acting_answer_the_recorded_verdict_does_not_solve_to_is_refused_on_replay()
-> Result<()> {
    // R12-REASON-1136: the constraint answer was journaled and never
    // re-solved, so a record could say acting was satisfiable for a
    // hypothesis the rule pack held ineligible.
    let (platform, derivation) = journaled_derivation()?;
    assert!(
        derivation.acting.derived().is_some(),
        "premise: {:?}",
        derivation.acting
    );
    let mut corrupted = derivation;
    corrupted.acting = symbolic_stage::Step::Refused("edited".into());
    assert_refused_for(&platform, &corrupted, "constraint derivation");
    Ok(())
}

#[test]
fn a_journaled_intervention_the_causal_graph_does_not_reach_at_its_instant_is_refused_on_replay()
-> Result<()> {
    // R12-REASON-1132: the intervention was journaled and replay never
    // re-ran it, so what the record said an intervention on the subject
    // reaches was taken on trust.
    let (platform, derivation) = journaled_derivation()?;
    let symbolic_stage::Step::Derived(summary) = &derivation.intervention else {
        panic!(
            "premise: the intervention ran: {:?}",
            derivation.intervention
        );
    };
    let mut corrupted = derivation.clone();
    if let symbolic_stage::Step::Derived(edited) = &mut corrupted.intervention {
        edited.paths = summary.paths + 1;
    }
    assert_refused_for(&platform, &corrupted, "intervention");
    let mut reached = derivation;
    if let symbolic_stage::Step::Derived(edited) = &mut reached.intervention {
        edited
            .affected
            .insert("an instrument nothing reaches".into());
    }
    assert_refused_for(&platform, &reached, "intervention");
    Ok(())
}

#[test]
fn a_derivation_records_its_violated_assumptions_and_uncertainty_and_replay_refuses_either_edited()
-> Result<()> {
    // R12-REASON-3062. The failure this guards: a derivation said what it
    // concluded and never what failed beneath the conclusion or how
    // undecided it was, so a reader could not tell a confident record from
    // a coin flip, or a clean one from one whose acting was blocked.
    let (platform, derivation) = journaled_derivation()?;
    let posterior = derivation
        .posterior
        .derived()
        .expect("premise: the posterior was derived");
    assert_eq!(posterior.len(), 2, "premise: claim_holds is binary");
    let uncertainty = derivation
        .uncertainty
        .expect("a derived posterior carries its spread");
    assert!(
        uncertainty > 0.0 && uncertainty < 1.0,
        "a posterior strictly between certain and even: {uncertainty}"
    );
    // The acting conflict, when there is one, is named constraint by
    // constraint; a satisfiable answer contributes nothing.
    match derivation.acting.derived() {
        Some(qip_reasoning_engine::constraint::Answer::Unsatisfiable { conflict }) => {
            for id in conflict {
                let token = format!("constraint: {id}");
                assert!(
                    derivation.violated_assumptions.contains(&token),
                    "{token} missing from {:?}",
                    derivation.violated_assumptions
                );
            }
        }
        Some(_) => assert!(
            !derivation
                .violated_assumptions
                .iter()
                .any(|v| v.starts_with("constraint: ")),
            "{:?}",
            derivation.violated_assumptions
        ),
        None => panic!("premise: acting was solved: {:?}", derivation.acting),
    }
    let mut hidden = derivation.clone();
    hidden.violated_assumptions = vec!["constraint: an-edit".into()];
    assert_refused_for(&platform, &hidden, "violated-assumptions list");
    let mut steadied = derivation;
    steadied.uncertainty = Some(0.0);
    assert_refused_for(&platform, &steadied, "uncertainty");
    Ok(())
}

#[test]
fn the_self_system_member_is_fed_the_previous_cycles_stage_latency_and_the_degradation_table()
-> Result<()> {
    // R12-WORLD-3052. The failure this guards: the self/system member read
    // the kill switch, the autonomy level and expired manifests, and never
    // how slow the platform ran or how stale its own capabilities were, so
    // a platform degrading quietly forecast itself as healthy.
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    for step in 0..2 {
        platform.run_cycle(start().saturating_add(Duration::from_mins(5 * step)));
    }
    let reviews = federation_stage::replay(&platform)?;
    assert_eq!(reviews.len(), 2, "premise: one review per cycle");
    // The first pass has no finished cycle behind it, and says so.
    assert_eq!(reviews[0].system.slowest_stage, None);
    assert!(
        reviews[1].system.slowest_stage.is_some(),
        "the second pass did not read the first cycle's stage latency"
    );
    for review in &reviews {
        let degraded = review
            .system
            .degraded_capabilities
            .expect("the degradation table was read");
        assert!(
            degraded <= qip_contracts::degradation::Capability::all().len(),
            "{degraded}"
        );
    }
    Ok(())
}

/// R12-REASON-1131: a reasoning task uses the ontology. The symbolic stage
/// types every hypothesis's subject against `platform_ontology`, from the
/// asset class the platform registered it under, and journals the typing on
/// the derivation; a subject the ontology cannot type is recorded as
/// refused rather than reasoned about as if it were known. Until this,
/// `OntologyRegistry` was constructed only in its own tests.
///
/// Mutations: in `Platform::reason_symbolically`, pass `subject_class: None`
/// — the shipped cycle's derivation is untyped and the first assertion
/// fires; in `symbolic_stage::derive`, record `Step::Derived` whatever
/// `type_subject` returns — the untyped subjects read as typed and the
/// refusal assertions fire.
#[test]
fn the_symbolic_stage_types_its_subject_against_the_ontology_and_records_an_untyped_subject_as_refused()
-> Result<()> {
    use qip_kernel::symbolic_stage::{Step, derive};

    // The shipped cycle: AAA is a common stock, so an equity.
    let (platform, derivation) = journaled_derivation()?;
    let typing = derivation
        .subject_type
        .as_ref()
        .expect("a derivation written by this build records its subject's typing");
    assert_eq!(typing.class.as_deref(), Some("equity"));
    assert_eq!(typing.typed, Step::Derived("asset/equity v1".to_string()));

    // A subject with no registered class, and one whose class the ontology
    // does not hold: both refused, each naming why.
    let mut input = {
        use qip_kernel::symbolic_stage::{AnomalyFacts, SymbolicInput};
        SymbolicInput {
            cycle: 1,
            hypothesis_id: "hyp-1-unknown".into(),
            subject: "unknown".into(),
            status: "draft".into(),
            confidence: 0.6,
            contested: false,
            dissenters: 0,
            evidence_items: 1,
            kill_switch: false,
            live_authority: false,
            anomaly: AnomalyFacts {
                detector: "zscore".into(),
                detected_at: start(),
                observed: -0.04,
                expected: 0.0,
                confidence: 0.9,
            },
            catalyst: None,
            formed_at: start(),
            horizon: Duration::from_days(5),
            moves: std::collections::BTreeMap::new(),
            settlement: None,
            subject_class: None,
            lot_headroom: None,
            cash_headroom: None,
            contract_expiry_margin_days: None,
        }
    };
    let unregistered = derive(input.clone(), platform.world().causal(), start());
    match unregistered.subject_type.as_ref().map(|t| &t.typed) {
        Some(Step::Refused(why)) => assert!(why.contains("no registered asset class"), "{why}"),
        other => panic!("a subject with no class was typed: {other:?}"),
    }
    input.subject_class = Some("weather_derivative".into());
    let foreign = derive(input, platform.world().causal(), start());
    match foreign.subject_type.as_ref().map(|t| &t.typed) {
        Some(Step::Refused(why)) => {
            assert!(
                why.contains("`weather_derivative` is not a type the ontology holds"),
                "{why}"
            )
        }
        other => panic!("a class the ontology does not hold was typed: {other:?}"),
    }
    assert!(
        foreign.detail().ends_with(", subject untyped"),
        "the stage line does not say the subject was untyped: {}",
        foreign.detail()
    );

    // And the typing is part of the proof: a journaled typing the ontology
    // does not reproduce is refused on replay.
    let mut corrupted = derivation;
    if let Some(typing) = corrupted.subject_type.as_mut() {
        typing.typed = Step::Derived("asset/credit v1".to_string());
    }
    assert_refused_for(&platform, &corrupted, "subject typing");
    Ok(())
}

// --- the federation's disagreement narrows DECIDE's bound (R12-RES-7105) ----

#[test]
fn a_material_federation_disagreement_narrows_the_instruments_bound_and_an_agreeing_one_does_not()
-> Result<()> {
    // The failure this guards: the federation kept every view, measured the
    // spread, raised research, and the order path never heard of any of it, so
    // two strong irreconciled views sized exactly as one confident one.
    use qip_reasoning_engine::redteam::ReviewPolicy;
    let config = PlatformConfig {
        review: ReviewPolicy {
            minimum_surviving_confidence: 0.10,
            ..ReviewPolicy::default()
        },
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());

    // Premise: the journaled arbitration really is a material disagreement,
    // and the platform kept a narrowing for exactly that spread.
    let reviews = federation_stage::replay(&platform)?;
    let arbitration = reviews[0]
        .arbitrations
        .iter()
        .find(|a| a.proposition.contains("obj-AAA:next-close-up@"))
        .expect("the instrument was arbitrated");
    let spread = arbitration.disagreement.spread;
    assert!(
        spread >= qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD,
        "premise: a material disagreement, got {spread}"
    );
    let (narrowing, kept) = platform
        .federation_narrowing()
        .get("obj-AAA")
        .copied()
        .expect("a material disagreement earned no narrowing");
    assert!(
        (kept - spread).abs() < f64::EPSILON,
        "the narrowing rests on the journaled spread: {kept} against {spread}"
    );
    assert!(narrowing.multiplier() > 0.0 && narrowing.multiplier() < 1.0);

    // And DECIDE says so: the cycle sized the thesis and named the narrowing.
    let decide = report.stage(Stage::Decide).expect("DECIDE ran");
    assert!(
        decide.detail.contains("the world models disagree by"),
        "DECIDE did not name the federation's narrowing: {}",
        decide.detail
    );

    // An agreeing population earns nothing: below the material spread there is
    // no schedule band, and a spread nobody could measure earns none either.
    assert!(federation_stage::Narrowing::of_spread(0.0).is_none());
    assert!(
        federation_stage::Narrowing::of_spread(
            qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD - 0.01
        )
        .is_none()
    );
    assert!(federation_stage::Narrowing::of_spread(f64::NAN).is_none());
    // Nothing in the schedule enlarges a bound.
    assert!(
        federation_stage::NARROWING_SCHEDULE
            .iter()
            .all(|(_, multiplier)| *multiplier > 0.0 && *multiplier < 1.0)
    );
    Ok(())
}

#[test]
fn a_federation_narrowing_multiplies_into_the_cap_once_per_instrument_and_an_agreeing_one_leaves_it_at_one()
-> Result<()> {
    // The failure this guards: the sibling test reads DECIDE's detail line, and
    // `narrow` pushes that line whether or not it multiplied, so a narrowing
    // that was named and never applied passed it. The cap is the number the
    // constructor reads, so it is asserted here directly (ADR 0125 decisions 4
    // and 6).
    let (narrowing, spread) = federation_stage::Narrowing::of_spread(
        qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD,
    )
    .map(|n| (n, qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD))
    .expect("premise: the material spread earns a narrowing");
    assert!(narrowing.multiplier() < 1.0, "premise: it narrows");
    let narrowings =
        std::collections::BTreeMap::from([("obj-AAA".to_string(), (narrowing, spread))]);
    let objects = || ["obj-AAA", "obj-AAA", "obj-BBB"].map(String::from);

    // A disagreeing instrument compounds with an existing cap, once however
    // many theses name it; an instrument with no arbitration is untouched.
    let mut caps = std::collections::BTreeMap::from([("obj-AAA".to_string(), 0.8)]);
    let mut notes = Vec::new();
    federation_stage::narrow(&mut caps, &mut notes, objects(), &narrowings);
    assert!(
        (caps["obj-AAA"] - 0.8 * narrowing.multiplier()).abs() < 1e-12,
        "narrowed once, not squared: {}",
        caps["obj-AAA"]
    );
    assert!(!caps.contains_key("obj-BBB"), "absence is not disagreement");
    assert_eq!(notes.len(), 1, "one note per instrument: {notes:?}");

    // An agreeing population leaves every cap where it was.
    let mut caps = std::collections::BTreeMap::new();
    let mut notes = Vec::new();
    federation_stage::narrow(
        &mut caps,
        &mut notes,
        objects(),
        &std::collections::BTreeMap::new(),
    );
    assert!(caps.is_empty() && notes.is_empty());
    Ok(())
}

/// R12-QUANT-4040. The symbolic reasoner's constraint encoder produced a QUBO
/// for the quantum path's solver port and nothing ever ran a quantum solver on
/// one, so "the constraint problem is compared to classical solvers" was a
/// sentence about a type signature.
///
/// The problem here is a selection the encoder admits - four 0/1 variables
/// and one linear equality - and not `symbolic_stage::acting()`'s, which the
/// encoder correctly refuses: its eligibility and halt facts are Boolean
/// domains and its guards are conditions, not linear equalities. The quantum
/// entrant is the in-tree statevector simulator behind `ProviderSolver`, the
/// baseline is exhaustive search, and the decoded quantum answer must equal
/// the symbolic engine's own proven minimiser.
///
/// Mutation: drop the penalty term for the equality in `Problem::to_qubo`
/// (skip the `(sum - bound)^2` block) - the QUBO's minimum selects nothing or
/// everything, the decode refuses it as violating the constraint, and the
/// assertion that the quantum entrant decodes fails.
#[test]
fn the_constraint_encoders_qubo_is_solved_by_a_quantum_entrant_and_decodes_to_the_symbolic_optimum()
-> Result<()> {
    use qip_quantum::benchmark::SolverBenchmark;
    use qip_quantum::provider::SimulatedProvider;
    use qip_quantum::qaoa::QaoaSettings;
    use qip_quantum::solver::{ClassicalSolver, ProviderSolver, SolverKind};
    use qip_reasoning_engine::constraint::{Constraint, Form, Problem, Variable};
    use qip_reasoning_engine::rules::{Op, Value};
    use std::sync::Arc;

    let bits = ["a", "b", "c", "d"];
    let problem = Problem {
        variables: bits
            .iter()
            .map(|name| Variable {
                name: (*name).to_string(),
                domain: vec![Value::Int(0), Value::Int(1)],
            })
            .collect(),
        constraints: vec![Constraint {
            id: "choose-exactly-two".into(),
            form: Form::Linear {
                terms: bits.iter().map(|name| (1, (*name).to_string())).collect(),
                op: Op::Eq,
                bound: 2,
            },
        }],
    };
    let objective: Vec<(i64, String)> = [3, 1, 4, 2]
        .iter()
        .zip(bits)
        .map(|(cost, name)| (*cost, name.to_string()))
        .collect();

    let optimum = problem
        .minimise(&objective)?
        .expect("the selection has a solution");
    assert_eq!(
        optimum.objective, 3,
        "premise: the cheapest two of 3, 1, 4, 2 cost 1 + 2"
    );

    let qubo = problem.to_qubo(&objective)?;
    let report = SolverBenchmark::new(ClassicalSolver::exhaustive(20))
        .with_solver(Arc::new(ProviderSolver::new(
            Arc::new(SimulatedProvider::new(7)),
            QaoaSettings {
                layers: 2,
                optimiser_iterations: 80,
                shots: 0,
            },
        )))
        .with_repeats(1)
        .run(&qubo)?;

    let quantum = report
        .entrants
        .iter()
        .find(|record| record.kind == SolverKind::Quantum)
        .expect("a quantum entrant ran on the constraint QUBO");
    let solution = quantum
        .usable_solution()
        .expect("the quantum entrant produced a validated answer");
    let decoded = problem.decode(&objective, solution.assignment())?;
    assert_eq!(
        decoded.objective, optimum.objective,
        "the quantum answer decodes to a feasible assignment, but not the proven optimum"
    );
    assert_eq!(decoded.assignment, optimum.assignment);
    Ok(())
}

// --- a held instrument's disagreement is worth a question (R12-AMBIENT-10093)

/// The failure this guards: `FederationStage::run` could price a disagreement
/// but `Platform::understand_federation` never stated what was at stake, so
/// every request was gated on a stake of nothing and the deployed path issued
/// none. The desk holds AAA in one platform and nothing in the other; both
/// see the same material disagreement on it, and only the held one asks.
/// Mutation: drop the `set_stakes` call in `understand_federation` — the held
/// platform issues no request and the first assertion fails.
#[test]
fn a_material_disagreement_on_a_held_instrument_issues_a_request_and_on_an_unheld_one_issues_none()
-> Result<()> {
    use qip_execution_engine::order::Side;
    use qip_reasoning_engine::redteam::ReviewPolicy;
    let build = || -> Result<Platform> {
        let config = PlatformConfig {
            review: ReviewPolicy {
                minimum_surviving_confidence: 0.10,
                ..ReviewPolicy::default()
            },
            ..PlatformConfig::default()
        };
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform =
            Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
        platform.observe(bars("AAA", 120));
        Ok(platform)
    };

    let mut unheld = build()?;
    unheld.run_cycle(start());
    let reviews = federation_stage::replay(&unheld)?;
    let spread = reviews[0]
        .arbitrations
        .iter()
        .find(|a| a.proposition.contains("obj-AAA:next-close-up@"))
        .expect("the instrument was arbitrated")
        .disagreement
        .spread;
    assert!(
        spread >= qip_world_model::federation::MATERIAL_DISAGREEMENT_SPREAD,
        "premise: a material disagreement, got {spread}"
    );
    assert!(
        unheld.positions_at_cost().is_empty(),
        "premise: nothing held"
    );
    assert!(unheld.federation_information_requests().is_empty());

    let mut held = build()?;
    let order = held.order_from(
        ObjectId::from_string("obj-AAA"),
        Side::Buy,
        dec!("100"),
        dec!("100"),
        "prop-book",
        vec!["hyp-book".to_string()],
        start(),
    );
    held.submit_order(order, start())?;
    assert!(
        held.positions_at_cost().contains_key("obj-AAA"),
        "premise: the desk holds AAA"
    );
    held.run_cycle(start());
    let requests = held.federation_information_requests();
    assert_eq!(requests.len(), 1, "one held instrument, one request");
    let (request, spread_bp) = &requests[0];
    assert!(request.question.contains("obj-AAA:next-close-up@"));
    assert!(request.expected_information_value.is_positive());
    // The spread travels beside the contract, which does not carry it.
    assert!(
        (f64::from(*spread_bp) / 10_000.0 - spread).abs() < 1e-4,
        "{spread_bp} bp against {spread}"
    );
    Ok(())
}

/// R12-REASON-3057, the contract rule on the cycle rather than on a hand-built
/// input: a universe whose one instrument is a future that expired the day
/// before the cycle. The hypothesis the panel forms on it has a horizon of at
/// least a day, so the contract's expiry falls short of the claim's deadline,
/// the kernel's `reason_symbolically` seam reads the margin off the future's
/// extension, and the journaled derivation rules the hypothesis ineligible
/// under `r70-contract-expires-before-horizon` and replays to that verdict.
/// The same tape on a common stock carries no expiry and the fact is absent.
///
/// Mutation: in `Platform::new`'s `contract_expiries`, map a future to `None`
/// — the margin is never read, the fact is absent from the inputs and the
/// first assertion on the future fails. Verified and restored.
#[test]
fn a_hypothesis_on_a_future_that_expires_before_its_horizon_is_ruled_against_on_the_cycle()
-> Result<()> {
    use qip_financial::extensions::{Extension, FutureDetails, SettlementStyle};
    use qip_reasoning_engine::rules::Value;

    let future_universe = || -> Universe {
        let mut universe = Universe::new();
        universe
            .insert(
                FinancialObject::builder(
                    object("AAA"),
                    "AAA",
                    InstrumentType::Future,
                    fixture_liquidity(),
                )
                .venue("XCME")
                .price(dec!("100"))
                .contract_multiplier(Decimal::from_int(1))
                .underlying(object("BBB"))
                .extension(Extension::Future(FutureDetails {
                    underlying_object_id: "AAA-SPOT".into(),
                    // Expired the day before the cycle runs: every horizon the
                    // panel can give the claim ends after this.
                    expiry: start().saturating_sub(Duration::from_days(1)),
                    contract_size: Decimal::from_int(1),
                    tick_size: dec!("0.25"),
                    tick_value: dec!("0.25"),
                    initial_margin: Decimal::from_int(10),
                    maintenance_margin: Decimal::from_int(8),
                    settlement: SettlementStyle::Cash,
                    contract_month_index: 1,
                }))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid future"),
            )
            .expect("insertable");
        universe
    };
    let margin_of = |derivation: &symbolic_stage::SymbolicDerivation| {
        derivation
            .rules
            .inputs
            .iter()
            .find(|(name, _)| name == "expiry_margin_days")
            .map(|(_, value)| value.clone())
    };

    // The stock: the same tape, no expiry, no fact. The premise that the
    // fixture forms a hypothesis at all is carried by the sibling test above.
    let mut stock = platform()?;
    stock.observe(bars("AAA", 120));
    stock.run_cycle(start());
    let stock_derivations = symbolic_stage::replay(&stock)?;
    assert_eq!(
        stock_derivations.len(),
        1,
        "premise: one hypothesis on the stock"
    );
    assert_eq!(
        margin_of(&stock_derivations[0]),
        None,
        "a stock has no expiry"
    );

    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        future_universe(),
        limits(),
    )?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    let derivations = symbolic_stage::replay(&platform)?;
    assert_eq!(
        derivations.len(),
        1,
        "premise: one hypothesis on the future:\n{}",
        report.summarise()
    );
    let derivation = &derivations[0];
    let Some(Value::Int(margin)) = margin_of(derivation) else {
        panic!(
            "the future's expiry did not reach the pack: {:?}",
            derivation.rules.inputs
        );
    };
    assert!(
        margin < 0,
        "the contract expired before the horizon: {margin}"
    );
    let verdict = derivation
        .rules
        .verdict
        .derived()
        .expect("the pack evaluated");
    assert_eq!(
        verdict.facts.get("contract_expires_before_horizon"),
        Some(&Value::Bool(true))
    );
    assert_ne!(verdict.facts.get("eligible"), Some(&Value::Bool(true)));
    assert!(
        derivation.rules.verified,
        "the journaled verdict reproduces"
    );
    Ok(())
}

/// R12-WORLD-1181, "detect contradictions": a contradiction is recorded as a
/// finding of its own, distinct from a wide spread, on a real pass. On a
/// trending tape the momentum member says the next close is up and the
/// reversion member says it is down, each past `CONTRADICTION_MARGIN`. The
/// review journals the pair, both views as recorded, and replay recomputes
/// it from the recorded views. Every proposition the review names has views
/// on both sides; none whose views all lean one way is named.
///
/// Mutation: in `FederationStage::run`, record no contradictions -- the
/// replay then finds the recorded list is not the one the recorded views
/// contain and refuses the record. Mutation: drop the against-side condition
/// in `contradictions_in` -- the macro member's unopposed view is named a
/// contradiction and the straddle assertion fails ("is named but its views
/// do not straddle"). That mutation survived this
/// test until the pass carried a one-sided arbitration and the test asserted
/// that it did (it is also killed by the unit test
/// `only_views_on_opposite_sides_past_the_margin_are_a_contradiction`).
#[test]
fn opposed_views_past_the_margin_are_journaled_as_a_contradiction_distinct_from_a_wide_spread()
-> Result<()> {
    use federation_stage::CONTRADICTION_MARGIN;
    let mut platform = platform()?;
    let mut records = trend("AAA", 120);
    // One CPI release above its consensus, so the macro member holds a view
    // on its persistence with no member against it: the one-sided case the
    // unopposed assertion below needs on this pass, and the only arbitration
    // here confident upward without opposition, which is what a contradiction
    // check that forgot the against side would name.
    let period = start().saturating_sub(Duration::from_days(20));
    records.push(SensedRecord::Macro(Box::new(
        qip_financial::intelligence::MacroObservation {
            series_id: "US.CPI.YOY".to_string(),
            region: "US".to_string(),
            value: 3.4,
            unit: "percent".to_string(),
            reference_date: period,
            consensus: Some(3.1),
            previous: None,
            is_revision: false,
            provenance: Provenance::new(
                "wire",
                period,
                start().saturating_sub(Duration::from_days(1)),
            ),
            quality: DataQuality::clean(),
            evidence_unretrievable: false,
        },
    )));
    platform.observe(records);
    platform.run_cycle(start());
    let reviews = federation_stage::replay(&platform)?;
    let review = reviews.first().expect("one review, read from the log");
    let arbitration = review
        .arbitrations
        .iter()
        .find(|a| a.proposition.contains(":next-close-up@"))
        .expect("the instrument was arbitrated");
    let probability = |model: &str| {
        arbitration
            .disagreement
            .views
            .iter()
            .find(|v| v.model == model)
            .map(|v| v.probability)
            .unwrap_or_else(|| panic!("{model} has no view"))
    };
    let (up, down) = (
        probability(federation_stage::MOMENTUM),
        probability(federation_stage::REVERSION),
    );
    assert!(
        up >= 0.5 + CONTRADICTION_MARGIN && down <= 0.5 - CONTRADICTION_MARGIN,
        "premise: the members are on opposite sides past the margin: {up} vs {down}"
    );

    let found = review
        .contradictions
        .iter()
        .find(|c| c.proposition == arbitration.proposition)
        .unwrap_or_else(|| panic!("no contradiction recorded: {:?}", review.contradictions));
    assert!(found.for_probability >= up, "{found:?}");
    assert!(found.against_probability <= down, "{found:?}");
    assert!(found.for_probability >= 0.5 + CONTRADICTION_MARGIN);
    assert!(found.against_probability <= 0.5 - CONTRADICTION_MARGIN);

    // Distinct from a spread: every named proposition straddles even odds,
    // and at least one arbitration whose views do not straddle is not named.
    for c in &review.contradictions {
        let a = review
            .arbitrations
            .iter()
            .find(|a| a.proposition == c.proposition)
            .expect("a contradiction names an arbitrated proposition");
        assert!(
            a.disagreement
                .views
                .iter()
                .any(|v| v.probability >= 0.5 + CONTRADICTION_MARGIN)
                && a.disagreement
                    .views
                    .iter()
                    .any(|v| v.probability <= 0.5 - CONTRADICTION_MARGIN),
            "{} is named but its views do not straddle: {:?}",
            c.proposition,
            a.disagreement.views
        );
    }
    let confident = |a: &qip_world_model::federation::Arbitration, up: bool| {
        a.disagreement.views.iter().any(|v| {
            if up {
                v.probability >= 0.5 + CONTRADICTION_MARGIN
            } else {
                v.probability <= 0.5 - CONTRADICTION_MARGIN
            }
        })
    };
    let unopposed: Vec<_> = review
        .arbitrations
        .iter()
        .filter(|a| confident(a, true) != confident(a, false))
        .collect();
    // Premise for the loop below: the real pass holds at least one
    // arbitration with a confident side and no confident opposition, so
    // the one-sided case is exercised here and not only by the unit test.
    assert!(
        unopposed.iter().any(|a| confident(a, true)),
        "premise: no arbitration on this pass is confident upward without opposition: {:?}",
        review
            .arbitrations
            .iter()
            .map(|a| &a.proposition)
            .collect::<Vec<_>>()
    );
    for a in unopposed {
        assert!(
            review
                .contradictions
                .iter()
                .all(|c| c.proposition != a.proposition),
            "{} has one confident side only and was named a contradiction",
            a.proposition
        );
    }
    Ok(())
}

/// ADR 0255, R12-WORLD-3046: the paper feed's signed aggressor flow gives
/// the order-flow member a view of the instrument it traded, leaning with
/// the side that dominated. A print that stated no aggressor, or formed no
/// price, gives it nothing, and a cycle with no new prints finds it silent
/// again, because each cycle's flow is taken, not accumulated. (That the
/// member can only narrow follows from the federation's narrowing, which
/// this test does not exercise.)
///
/// The failure this prevents: each trade's aggressor side reached the
/// market snapshot and nothing modelled it, so the population had no member
/// that read who was crossing the spread. Mutation: ignore the aggressor in
/// `Platform::record_order_flow`, reading every print as a buy. BBB's
/// unattributed prints then give the member a view, and AAA's
/// sell-dominated flow leans up; both assertions fail. Dropping the
/// `is_price_forming` filter counts BBB's off-exchange cross and gives BBB a
/// view; reading the flow by `clone` instead of `take` keeps the member fed
/// on the second cycle.
#[test]
fn signed_trade_flow_gives_the_order_flow_member_a_view() -> Result<()> {
    use qip_market::book::Side;
    use qip_market::quote::{Trade, TradeCondition};
    let mut platform = platform()?;
    let mut records = bars("AAA", 120);
    records.extend(bars("BBB", 120));
    platform.observe(records);
    let print =
        |symbol: &str, n: i64, size: i64, aggressor: Option<Side>, condition: TradeCondition| {
            let at = start().saturating_sub(Duration::from_mins(60 - n));
            SensedRecord::Trade(Trade {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                at,
                capture_time: at,
                sequence: Some(n as u64),
                price: dec!("100"),
                size: Decimal::from_int(size),
                aggressor,
                condition,
                trade_id: Some(format!("{symbol}-{n}")),
                quality: DataQuality::default(),
            })
        };
    // AAA: three times as much selling as buying. BBB: prints naming no
    // side, and a block crossed off the exchange that does name one.
    platform.observe(vec![
        print("AAA", 1, 100, Some(Side::Buy), TradeCondition::Regular),
        print("AAA", 2, 300, Some(Side::Sell), TradeCondition::Regular),
        print("BBB", 3, 200, None, TradeCondition::Regular),
        print("BBB", 4, 200, None, TradeCondition::Regular),
        print(
            "BBB",
            5,
            5_000,
            Some(Side::Buy),
            TradeCondition::OffExchange,
        ),
    ]);
    platform.run_cycle(start());
    let reviews = federation_stage::replay(&platform)?;
    let review = reviews
        .last()
        .expect("premise: the cycle journaled a federation review");
    assert!(
        !review
            .silent
            .contains(&federation_stage::ORDER_FLOW.to_string()),
        "the order-flow member was silent on a cycle with signed prints: {:?}",
        review.silent
    );
    let flow_views: Vec<(String, f64)> = review
        .arbitrations
        .iter()
        .flat_map(|a| {
            a.disagreement
                .views
                .iter()
                .filter(|v| v.model == federation_stage::ORDER_FLOW)
                .map(|v| (a.proposition.clone(), v.probability))
        })
        .collect();
    assert_eq!(
        flow_views.len(),
        1,
        "one view, on the instrument with signed prints and not on BBB: {flow_views:?}"
    );
    let (proposition, probability) = &flow_views[0];
    assert!(
        proposition.starts_with(object("AAA").as_str()),
        "{proposition}"
    );
    assert!(
        *probability < 0.5,
        "sell-dominated flow leaned the next close up: {probability}"
    );
    // A cycle with no new prints: the last cycle's flow was taken.
    platform.run_cycle(start().saturating_add(Duration::from_mins(5)));
    let reviews = federation_stage::replay(&platform)?;
    let next = reviews
        .last()
        .expect("premise: the second cycle journaled a review");
    assert!(
        next.silent
            .contains(&federation_stage::ORDER_FLOW.to_string()),
        "the member was fed again on a cycle with no new prints: {:?}",
        next.silent
    );
    Ok(())
}

/// ADR 0256, R12-WORLD-3043: a cycle with a macro surprise feeds the macro
/// member a persistence forecast on that series, a cycle without a new
/// release reports it silent, and the series' next release answers the
/// forecast.
///
/// The failure this prevents: macro releases reached the NOW stage and the
/// world model, and the federation had no member that read the economy, so
/// a surprise in a policy-relevant series changed no member's view.
/// Mutation: build `FederationInputs` with `macros: Vec::new()` in
/// `Platform::understand_federation`. The member is silent on the release
/// cycle, and the first assertion fails.
#[test]
fn a_cycle_with_a_macro_surprise_feeds_the_macro_member_and_a_cycle_without_one_reports_it_silent()
-> Result<()> {
    use qip_financial::intelligence::MacroObservation;
    let mut platform = platform()?;
    let mut records = bars("AAA", 120);
    records.extend(bars("BBB", 120));
    platform.observe(records);
    let release_of = |series: &str, period: Timestamp, value: f64, provenance: Provenance| {
        SensedRecord::Macro(Box::new(MacroObservation {
            series_id: series.to_string(),
            region: "US".to_string(),
            value,
            unit: "percent".to_string(),
            reference_date: period,
            consensus: Some(3.1),
            previous: None,
            is_revision: false,
            provenance,
            quality: DataQuality::clean(),
            evidence_unretrievable: false,
        }))
    };
    let release = |period: Timestamp, ingested: Timestamp, value: f64| {
        release_of(
            "US.CPI.YOY",
            period,
            value,
            Provenance::new("wire", period, ingested),
        )
    };
    let first_period = start().saturating_sub(Duration::from_days(20));
    // A wire release, and a synthetic tape's release of another series.
    platform.observe(vec![
        release(
            first_period,
            start().saturating_sub(Duration::from_days(1)),
            3.4,
        ),
        release_of(
            "US.PPI.YOY",
            first_period,
            2.9,
            Provenance::synthetic(
                "tape:fixture",
                start().saturating_sub(Duration::from_days(1)),
            ),
        ),
    ]);
    platform.run_cycle(start());
    platform.run_cycle(start().saturating_add(Duration::from_hours(1)));
    let reviews = federation_stage::replay(&platform)?;
    let macro_member = federation_stage::MACRO.to_string();
    assert!(
        !reviews[0].silent.contains(&macro_member),
        "a cycle with a macro surprise left the macro member silent: {:?}",
        reviews[0].silent
    );
    let proposition = federation_stage::macro_proposition("US.CPI.YOY", 1, false);
    assert!(
        reviews[0]
            .arbitrations
            .iter()
            .any(|a| a.proposition == proposition),
        "no arbitration on {proposition}: {:?}",
        reviews[0]
            .arbitrations
            .iter()
            .map(|a| a.proposition.clone())
            .collect::<Vec<_>>()
    );
    // The synthetic tape's surprise is labelled simulated in the journal.
    let simulated = federation_stage::macro_proposition("US.PPI.YOY", 1, true);
    assert!(
        reviews[0]
            .arbitrations
            .iter()
            .any(|a| a.proposition == simulated),
        "the synthetic release's forecast is not labelled simulated: {:?}",
        reviews[0]
            .arbitrations
            .iter()
            .map(|a| a.proposition.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        reviews[1].silent.contains(&macro_member),
        "the macro member was fed again with no new release: {:?}",
        reviews[1].silent
    );

    // The next release surprises the same way: the forecast resolves true.
    let next_period = first_period.saturating_add(Duration::from_days(30));
    let later = start().saturating_add(Duration::from_days(15));
    platform.observe(vec![release(
        next_period,
        later.saturating_sub(Duration::from_hours(1)),
        3.5,
    )]);
    platform.run_cycle(later);
    let reviews = federation_stage::replay(&platform)?;
    let resolution = reviews
        .last()
        .and_then(|r| r.resolved.iter().find(|x| x.proposition == proposition))
        .unwrap_or_else(|| panic!("the next release did not answer {proposition}"));
    assert!(
        resolution.outcome,
        "a same-direction surprise resolved false"
    );

    // A currency fixing states no consensus; the member reads its move
    // through the default path's `currencies` input. Two fixings that move
    // give one move forecast.
    let fixing = |period: Timestamp, level: f64| {
        SensedRecord::Macro(Box::new(MacroObservation {
            series_id: "FX.EUR.USD".to_string(),
            region: "EU".to_string(),
            value: level,
            unit: "USD per EUR".to_string(),
            reference_date: period,
            consensus: None,
            previous: None,
            is_revision: false,
            provenance: Provenance::new("ecb", period, period),
            quality: DataQuality::clean(),
            evidence_unretrievable: false,
        }))
    };
    platform.observe(vec![fixing(
        later.saturating_sub(Duration::from_days(1)),
        1.10,
    )]);
    platform.run_cycle(later.saturating_add(Duration::from_hours(1)));
    platform.observe(vec![fixing(later, 1.12)]);
    platform.run_cycle(later.saturating_add(Duration::from_hours(2)));
    let reviews = federation_stage::replay(&platform)?;
    let moved = reviews.last().is_some_and(|r| {
        r.arbitrations
            .iter()
            .any(|a| a.proposition.starts_with("macro:FX.EUR.USD:move-persists@"))
    });
    assert!(
        moved,
        "a currency fixing that moved gave the macro member no forecast: {:?}",
        reviews.last().map(|r| r
            .arbitrations
            .iter()
            .map(|a| a.proposition.clone())
            .collect::<Vec<_>>())
    );
    Ok(())
}

/// R12-REASON-3055: the settlement lag the platform hands the timeline is
/// walked in settlement days on the home jurisdiction's calendar. The failure
/// this guards: the lag was the convention's count of calendar days, so a
/// T+1 claim formed on a Friday read as settling on the Saturday and a claim
/// due over the weekend was admitted as resolving after its trade settled.
/// The fixture's start is a Thursday; this cycle runs a day later, on the
/// Friday, so a one-day convention must cross the weekend. Mutation: hand
/// `Duration::from_days(convention.days())` again in the platform's
/// settlement member and the lag is one day, not three.
#[test]
fn a_friday_claims_settlement_lag_is_walked_in_settlement_days_across_the_weekend() -> Result<()> {
    let friday = start().saturating_add(Duration::from_days(1));
    // Premise: the fixture's start is a Thursday (Monday = 0), so this is a
    // Friday and the next calendar day settles nothing.
    assert_eq!(start().weekday(), 3, "the fixture start is a Thursday");
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(friday, config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(friday);
    let derivations = symbolic_stage::replay(&platform)?;
    let inputs = derivations
        .first()
        .and_then(|derivation| derivation.temporal.inputs.clone())
        .expect("the Friday cycle formed a hypothesis and kept its timeline inputs");
    let (convention, lag) = inputs
        .settlement
        .expect("the platform handed the subject's settlement convention");
    assert_eq!(
        inputs.formed_at.weekday(),
        4,
        "the claim was formed on the Friday"
    );
    assert_eq!(convention, "T+1", "the fixture's common stock settles T+1");
    assert_eq!(
        lag,
        Duration::from_days(3),
        "a Friday T+1 settles on the Monday, three calendar days on, not on the Saturday"
    );
    Ok(())
}

#[test]
fn a_journaled_derivation_carries_its_subject_as_a_closed_knowledge_graph_and_replay_refuses_an_edited_closure()
-> Result<()> {
    // R12-REASON-3054. The failure this guards: the cycle typed a subject
    // against a list of names and could not say what followed from the
    // type — that an equity is an instrument, that a hypothesis about an
    // anomaly on it rests on it. Every fact below is one the cycle inferred
    // rather than asserted, read back from the journal.
    use qip_reasoning_engine::ontology::{Derivation, Fact};
    let (platform, derivation) = journaled_derivation()?;
    let knowledge = derivation
        .knowledge
        .as_ref()
        .expect("the cycle journals a knowledge-graph part");
    let Step::Derived(inference) = &knowledge.inference else {
        panic!(
            "the knowledge graph refused the cycle's facts: {:?}",
            knowledge.inference
        );
    };
    assert!(inference.is_consistent(), "{:?}", inference.violations);
    let hypothesis = format!("hypothesis:{}", derivation.hypothesis_id);
    let instrument = format!("instrument:{}", derivation.subject);
    // Premise: neither fact is asserted, so holding them is inference.
    let typed = Fact::instance(&instrument, "instrument");
    let grounded = Fact::related(&hypothesis, "grounded_in", &instrument);
    let inverse = Fact::related(&instrument, "concerned_by", &hypothesis);
    for fact in [&typed, &grounded, &inverse] {
        assert!(!knowledge.asserted.contains(fact), "{fact:?} was asserted");
    }
    assert!(matches!(
        inference.derivation(&typed),
        Some(Derivation::IsA { .. })
    ));
    assert!(matches!(
        inference.derivation(&grounded),
        Some(Derivation::Transitive { .. })
    ));
    assert!(matches!(
        inference.derivation(&inverse),
        Some(Derivation::Inverse { .. })
    ));
    // An equity is not a dated contract, so no claim outlives it.
    assert!(!knowledge.outlived_by_claim(&derivation.hypothesis_id, &derivation.subject));

    let mut edited = derivation.clone();
    if let Some(k) = edited.knowledge.as_mut()
        && let Step::Derived(i) = &mut k.inference
    {
        i.facts.retain(|(f, _)| f != &grounded);
    }
    assert_refused_for(&platform, &edited, "knowledge graph");
    Ok(())
}

/// R12-WORLD-3049's population check, per scope part: the counterparty
/// member's journaled review names every counterparty role — broker,
/// exchange, custodian, bridge, settlement agent — that no counterparty held
/// on the platform's own cycle. A platform declaring all of them reports
/// none unmodelled; one omitting any single role reports exactly that one,
/// so an absent part fails the check by name rather than reading as a
/// network without it. The broker is the desk's own and is never absent.
///
/// Mutations: report every role as modelled; build the counterparty views
/// without declared roles; drop `counterparty_unmodelled` from the review.
#[test]
fn the_counterparty_review_names_each_network_role_no_counterparty_held() -> Result<()> {
    use federation_stage::{CounterpartyRole, DependencyKind};
    let unmodelled = |omit: Option<CounterpartyRole>| -> Result<Vec<String>> {
        let mut platform = platform()?;
        for role in CounterpartyRole::ALL {
            if Some(role) == omit || role == CounterpartyRole::Broker {
                continue;
            }
            platform.declare_counterparty(&format!("cp-{}", role.as_str()), role)?;
        }
        // An edge's undeclared end is read as an exchange, so the edge is
        // declared only when every role is.
        if omit.is_none() {
            platform.declare_counterparty_dependency(
                "cp-exchange",
                "cp-custodian",
                DependencyKind::Custody,
            )?;
        }
        platform.run_cycle(start());
        let reviews = federation_stage::replay(&platform)?;
        assert_eq!(reviews.len(), 1, "one review from the log");
        Ok(reviews[0].counterparty_unmodelled.clone())
    };
    assert_eq!(unmodelled(None)?, Vec::<String>::new());
    for role in CounterpartyRole::ALL {
        if role == CounterpartyRole::Broker {
            continue;
        }
        assert_eq!(
            unmodelled(Some(role))?,
            vec![role.as_str().to_string()],
            "omitting {} was not reported",
            role.as_str()
        );
    }
    Ok(())
}

/// R12-WORLD-3025, ADR 0488. The World Model Arbitration Brain reads the
/// review UNDERSTAND has just journaled, on the platform's own desk: the
/// slot the kernel writes names the replayed review's cycle and journal
/// position, holds its arbitrations unchanged, and the specialist run over
/// that desk reports the same number of decisions — every one a request for
/// more data on a fresh federation, whose members are all unscored.
///
/// The failure this guards: a specialist that reads a slot the kernel never
/// writes reports "no data" forever, and the organisation's coverage of
/// world-model arbitration is a test fixture's and not the platform's.
///
/// Mutation: drop the `self.brief_the_desk_on_arbitration(&review)` call in
/// `Platform::stage_understand`'s federation pass — the slot stays
/// unobserved and the first assertion fails.
#[test]
fn understand_briefs_the_desk_from_the_federation_review_it_journals_and_the_arbitration_brain_reports_it()
-> Result<()> {
    use qip_agents::runtime::{Agent, AgentHost};
    use qip_investment_agents::world_model_brain::WorldModelArbitrationAnalyst;
    use qip_investment_agents::{ids, manifests};

    let mut platform = platform()?;
    let mut records = bars("AAA", 120);
    records.extend(bars("BBB", 120));
    platform.observe(records);
    for step in 0..2 {
        platform.run_cycle(start().saturating_add(Duration::from_mins(5 * step)));
    }
    let reviews = federation_stage::replay(&platform)?;
    let last = reviews.last().expect("premise: a review was journaled");
    assert!(
        !last.arbitrations.is_empty(),
        "premise: the federation arbitrated something"
    );
    {
        let view = platform.desk_arbitration_view();
        assert!(view.observed, "UNDERSTAND did not brief the desk");
        assert_eq!(view.cycle, last.cycle);
        assert_eq!(view.journal_base, last.journal_base);
        assert_eq!(view.arbitrations, last.arbitrations);
        assert_eq!(view.calibrations.len(), last.population.len());
    }

    let agent = WorldModelArbitrationAnalyst::new(
        manifests::world_model_arbitration_brain(start()),
        platform.desk().clone(),
    );
    assert_eq!(agent.manifest().id, ids::WORLD_MODEL_ARBITRATION);
    let brief = qip_agents::finding::AgentBrief::new(
        "how did the world model federation arbitrate",
        start(),
        Duration::from_days(1),
    );
    let record = AgentHost::new(1).run(
        &agent,
        &brief,
        start(),
        qip_core::lineage::Lineage::root(
            qip_core::lineage::CorrelationId::from_string("wma"),
            "test",
        ),
        qip_core::ids::AgentRunId::from_string("run-wma"),
    );
    let finding = record.finding.expect("the specialist answered");
    let fact = |label: &str| {
        finding
            .facts
            .iter()
            .find(|f| f.label == label)
            .map(|f| f.value)
    };
    assert_eq!(
        fact("arbitrations_decided"),
        Some(last.arbitrations.len() as f64),
        "{}",
        finding.claim
    );
    let requests = last
        .arbitrations
        .iter()
        .filter(|a| matches!(a.decision, Decision::RequestMoreInformation(_)))
        .count();
    assert_eq!(
        fact("arbitrations_request_more_data"),
        Some(requests as f64)
    );
    Ok(())
}

/// R12-REASON-1138. The failure this guards: the one cycle test that journals
/// a derivation fires no rule, so the journaled proof trace was always empty
/// and "recorded and reproducible" was proven only for a trace of nothing. On
/// an expired future the pack does fire rules, so the trace the cycle
/// journals is non-empty; replay must accept it, and must refuse it once a
/// step the pack took is dropped. Every step must also agree with the facts
/// the verdict ends with, so the trace is the path to the verdict and not a
/// decoration beside it.
///
/// Mutation: in `RulePack::evaluate`, push no trace step -- the premise that
/// the journaled trace is non-empty fails. Mutation: in `RulePack::verify`,
/// do not compare the trace -- the dropped-step refusal fails.
#[test]
fn a_non_empty_proof_trace_journaled_by_the_cycle_is_accepted_on_replay_and_refused_once_a_step_is_dropped()
-> Result<()> {
    use qip_financial::extensions::{Extension, FutureDetails, SettlementStyle};

    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                object("AAA"),
                "AAA",
                InstrumentType::Future,
                fixture_liquidity(),
            )
            .venue("XCME")
            .price(dec!("100"))
            .contract_multiplier(Decimal::from_int(1))
            .underlying(object("BBB"))
            .extension(Extension::Future(FutureDetails {
                underlying_object_id: "AAA-SPOT".into(),
                expiry: start().saturating_sub(Duration::from_days(1)),
                contract_size: Decimal::from_int(1),
                tick_size: dec!("0.25"),
                tick_value: dec!("0.25"),
                initial_margin: Decimal::from_int(10),
                maintenance_margin: Decimal::from_int(8),
                settlement: SettlementStyle::Cash,
                contract_month_index: 1,
            }))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid future"),
        )
        .expect("insertable");
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe, limits())?;
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let derivations = symbolic_stage::replay(&platform)?;
    assert_eq!(
        derivations.len(),
        1,
        "premise: one hypothesis on the future"
    );
    let derivation = &derivations[0];
    let verdict = derivation
        .rules
        .verdict
        .derived()
        .expect("premise: the pack evaluated");
    assert!(
        !verdict.trace.is_empty(),
        "premise: a rule fired, so the journaled trace is not empty"
    );
    // The trace is the path to the verdict: each step's value is the value
    // the verdict holds for that fact once chaining has finished.
    for step in &verdict.trace {
        assert_eq!(
            verdict.facts.get(&step.fact),
            Some(&step.value),
            "step {step:?} disagrees with the verdict's facts"
        );
    }
    // Accepted on replay as journaled.
    symbolic_stage::verify(derivation, platform.world().causal())?;

    let mut dropped = derivation.clone();
    if let Step::Derived(verdict) = &mut dropped.rules.verdict {
        verdict.trace.pop();
    }
    let refusal = symbolic_stage::verify(&dropped, platform.world().causal())
        .expect_err("a verdict missing a proof step was accepted as reproducible");
    assert!(
        refusal
            .message()
            .contains("the claimed verdict differs from re-evaluation of the pack"),
        "refused, but not for the rule verdict: {}",
        refusal.message()
    );
    Ok(())
}

/// R12-REASON-3026. REASON's symbolic stage briefs the desk from the very
/// derivation it journals, and the Symbolic Reasoning Brain run over the
/// platform's own desk restates it: the slot names the replayed derivation's
/// cycle, hypothesis and subject, the brain's figures equal the derivation's
/// own, and its scope is covered by the finding.
///
/// The failure this guards: a specialist that reads a slot the kernel never
/// writes reports "no data" forever, so "the Symbolic Reasoning Brain emits
/// findings for its scope" would be a fixture's claim and not the platform's.
///
/// Mutation: drop the `self.symbolic_view.update(..)` call in
/// `Platform::reason_symbolically` -- the slot stays unobserved and the first
/// assertion fails.
#[test]
fn reason_briefs_the_desk_from_the_derivation_it_journals_and_the_symbolic_brain_reports_it()
-> Result<()> {
    use qip_agents::runtime::{Agent, AgentHost};
    use qip_investment_agents::coverage::{Scope, covered_by};
    use qip_investment_agents::symbolic_brain::SymbolicReasoningAnalyst;
    use qip_investment_agents::{ids, manifests};

    let (platform, derivation) = journaled_derivation_with_a_causal_edge()?;
    {
        let view = platform.desk_symbolic_view();
        assert!(view.observed, "REASON did not brief the desk");
        assert_eq!(view.cycle, derivation.cycle);
        assert_eq!(view.hypothesis_id, derivation.hypothesis_id);
        assert_eq!(view.subject, derivation.subject);
        // Expected values computed here from the derivation's own fields, not
        // by calling the mapping under test: a mapping that read the wrong
        // part would otherwise equal itself.
        let eligible = match &derivation.rules.verdict {
            symbolic_stage::Step::Derived(v) => Some(
                v.facts.get("eligible") == Some(&qip_reasoning_engine::rules::Value::Bool(true)),
            ),
            symbolic_stage::Step::Refused(_) => None,
        };
        assert_eq!(view.rules_eligible, eligible);
        assert_eq!(view.rules_verified, derivation.rules.verified);
        assert_eq!(view.agrees_with_review, derivation.rules.agrees_with_review);
        assert_eq!(view.timeline_links, derivation.temporal.links.len());
        let probability = match &derivation.posterior {
            symbolic_stage::Step::Derived(p) => p.get("true").copied(),
            symbolic_stage::Step::Refused(_) => None,
        };
        assert_eq!(view.claim_probability, probability);
        assert_eq!(view.claim_uncertainty, derivation.uncertainty);
        let blocking = match &derivation.acting {
            symbolic_stage::Step::Derived(qip_reasoning_engine::constraint::Answer::Satisfied(
                _,
            )) => Some(Vec::new()),
            symbolic_stage::Step::Derived(
                qip_reasoning_engine::constraint::Answer::Unsatisfiable { conflict },
            ) => Some(conflict.clone()),
            symbolic_stage::Step::Refused(_) => None,
        };
        assert_eq!(view.blocking_constraints, blocking);
        let explanations = match &derivation.abduction {
            symbolic_stage::Step::Derived(a) => Some(a.candidates.len()),
            symbolic_stage::Step::Refused(_) => None,
        };
        assert_eq!(view.causal_explanations, explanations);
        let reach = match &derivation.intervention {
            symbolic_stage::Step::Derived(i) => Some(i.affected.len()),
            symbolic_stage::Step::Refused(_) => None,
        };
        assert_eq!(view.causal_reach, reach);
        let typed = derivation
            .subject_type
            .as_ref()
            .and_then(|t| match &t.typed {
                symbolic_stage::Step::Derived(name) => Some(name.clone()),
                symbolic_stage::Step::Refused(_) => None,
            });
        assert_eq!(view.subject_type, typed);
        let inferred = derivation
            .knowledge
            .as_ref()
            .and_then(|k| match &k.inference {
                symbolic_stage::Step::Derived(i) => Some(i.facts.len()),
                symbolic_stage::Step::Refused(_) => None,
            });
        assert_eq!(view.facts_inferred, inferred);
        assert_eq!(view.violated_assumptions, derivation.violated_assumptions);
    }

    let agent = SymbolicReasoningAnalyst::new(
        manifests::symbolic_reasoning_brain(start()),
        platform.desk().clone(),
    );
    assert_eq!(agent.manifest().id, ids::SYMBOLIC_REASONING);
    let brief = qip_agents::finding::AgentBrief::new(
        "what did the symbolic reasoners conclude",
        start(),
        Duration::from_days(1),
    );
    let record = AgentHost::new(1).run(
        &agent,
        &brief,
        start(),
        qip_core::lineage::Lineage::root(
            qip_core::lineage::CorrelationId::from_string("sym"),
            "test",
        ),
        qip_core::ids::AgentRunId::from_string("run-sym"),
    );
    let finding = record.finding.expect("the specialist answered");
    let fact = |label: &str| {
        finding
            .facts
            .iter()
            .find(|f| f.label == label)
            .map(|f| f.value)
    };
    let refused_links = derivation
        .temporal
        .links
        .iter()
        .filter(|link| !matches!(link.admitted, symbolic_stage::Step::Derived(())))
        .count();
    assert_eq!(
        fact("timeline_links_refused"),
        Some(refused_links as f64),
        "{}",
        finding.claim
    );
    assert_eq!(
        fact("assumptions_violated"),
        Some(derivation.violated_assumptions.len() as f64)
    );
    // Counted here from the derivation itself, one reasoner at a time.
    let held = derivation.temporal.links.len() > refused_links;
    let derived = [
        matches!(derivation.rules.verdict, symbolic_stage::Step::Derived(_)),
        held,
        matches!(derivation.posterior, symbolic_stage::Step::Derived(_)),
        matches!(derivation.acting, symbolic_stage::Step::Derived(_)),
        causal_produced(&derivation),
        derivation
            .subject_type
            .as_ref()
            .is_some_and(|t| matches!(t.typed, symbolic_stage::Step::Derived(_)))
            || derivation
                .knowledge
                .as_ref()
                .is_some_and(|k| matches!(k.inference, symbolic_stage::Step::Derived(_))),
    ]
    .into_iter()
    .filter(|d| *d)
    .count();
    assert_eq!(fact("reasoners_derived"), Some(derived as f64));
    assert!(finding.claim.contains(&derivation.hypothesis_id));
    assert!(covered_by(std::slice::from_ref(&finding)).contains(&Scope::SymbolicReasoning));
    Ok(())
}

/// R12-REASON-3026. The Symbolic Reasoning Brain reports on the derivation of
/// the hypothesis the cycle just reasoned, in the same pass. The cycle's own
/// panel report is what its REASON stage journaled, run by run, so the test
/// reads the journal of a `run_cycle` on `PlatformConfig::default` and asserts
/// the brain's finding for that cycle names the hypothesis the derivation was
/// computed for, and that it ran after the panel (its run is the last one).
///
/// The failure this guards: the brain was on the panel, which dispatched
/// before `reason_symbolically` wrote the slot, so the first hypothesis got a
/// no-data finding and every later one the previous hypothesis's derivation
/// under the new brief's `as_of`.
///
/// Mutation: call `dispatch_late` before `reason_symbolically` in
/// `reason_about_the_queue` (the old order) -- the finding is a no-data one
/// and the claim check fails.
#[test]
fn the_cycles_own_panel_report_carries_a_symbolic_finding_for_the_hypothesis_just_reasoned()
-> Result<()> {
    use qip_agents::finding::FindingStatus;
    use qip_events::{EventFilter, Topic};
    use qip_investment_agents::ids;
    use qip_kernel::agent_journal::AgentRunJournal;

    let mut platform = platform()?;
    let mut records = bars("AAA", 120);
    records.extend(bars("BBB", 120));
    platform.observe(records);
    for step in 0..2 {
        platform.run_cycle(start().saturating_add(Duration::from_mins(5 * step)));
    }
    let derivations = symbolic_stage::replay(&platform)?;
    assert!(
        !derivations.is_empty(),
        "premise: the cycles formed a hypothesis"
    );
    let runs: Vec<AgentRunJournal> = platform
        .replay_journal(&EventFilter::new().topic(Topic::AgentRunCompleted))?
        .into_iter()
        .filter_map(|e| e.decode::<AgentRunJournal>().ok().map(|d| d.body))
        .collect();
    for derivation in &derivations {
        let in_cycle: Vec<&AgentRunJournal> = runs
            .iter()
            .filter(|run| run.cycle == derivation.cycle)
            .collect();
        let symbolic: Vec<&&AgentRunJournal> = in_cycle
            .iter()
            .filter(|run| run.record.agent_id == ids::SYMBOLIC_REASONING)
            .collect();
        assert_eq!(
            symbolic.len(),
            1,
            "cycle {} ran the symbolic brain {} time(s)",
            derivation.cycle,
            symbolic.len()
        );
        let finding = symbolic[0]
            .record
            .finding
            .as_ref()
            .expect("the brain answered");
        assert_ne!(finding.status, FindingStatus::NoView, "{}", finding.claim);
        assert!(
            finding.claim.contains(&derivation.hypothesis_id),
            "cycle {}: the finding names a different hypothesis than the one just reasoned: {}",
            derivation.cycle,
            finding.claim
        );
        assert_eq!(
            in_cycle.last().map(|run| run.record.agent_id.as_str()),
            Some(ids::SYMBOLIC_REASONING),
            "the late phase runs after the panel and the arbiters"
        );
    }
    Ok(())
}

/// R12-REASON-3026. A scope is covered in a cycle only when a finding for it
/// was reported in that cycle (principle 6): after a cycle that reasoned, the
/// platform's record of reported scopes holds symbolic reasoning and the
/// `qip_organisation_scope_covered` gauge for it reads 1; before any cycle the
/// record is empty.
///
/// Mutations: drop the `record_scopes_reported` call after `dispatch_late`
/// -- the symbolic scope is missing from the record and the gauge reads 0;
/// return an empty list from `chief::standard_late_agents`, the production
/// roster path `Organisation::standard` builds the brain on -- the record
/// does not hold symbolic reasoning. This is the removal clause proved on
/// the deployed construction rather than on a registry built from manifests.
#[test]
fn a_scope_is_covered_in_a_cycle_only_because_a_finding_for_it_reported() -> Result<()> {
    use qip_investment_agents::coverage::Scope;
    use qip_observability::metrics::names;

    let mut platform = platform()?;
    assert!(
        platform.scopes_reported_this_cycle().is_empty(),
        "premise: nothing reported before a cycle"
    );
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    assert!(
        !symbolic_stage::replay(&platform)?.is_empty(),
        "premise: the cycle formed a hypothesis"
    );
    assert!(
        platform
            .scopes_reported_this_cycle()
            .contains(&Scope::SymbolicReasoning)
    );
    let snapshot = platform.telemetry().metrics.snapshot();
    let gauge = |scope: Scope| {
        snapshot.gauge(
            names::ORGANISATION_SCOPE_COVERED,
            &qip_observability::metrics::labels([("scope", scope.as_str())]),
        )
    };
    assert_eq!(gauge(Scope::SymbolicReasoning), Some(1.0));
    Ok(())
}

/// Which of the six reasoners derived in `derivation`, by the per-kind scope,
/// counted here from the journaled record itself, not through the brain.
fn kinds_derived(
    derivation: &symbolic_stage::SymbolicDerivation,
) -> Vec<(qip_investment_agents::coverage::Scope, bool)> {
    use qip_investment_agents::coverage::Scope;
    let refused_links = derivation
        .temporal
        .links
        .iter()
        .filter(|link| !matches!(link.admitted, symbolic_stage::Step::Derived(())))
        .count();
    vec![
        (
            Scope::SymbolicOntology,
            derivation
                .subject_type
                .as_ref()
                .is_some_and(|t| matches!(t.typed, symbolic_stage::Step::Derived(_)))
                || derivation
                    .knowledge
                    .as_ref()
                    .is_some_and(|k| matches!(k.inference, symbolic_stage::Step::Derived(_))),
        ),
        (
            Scope::SymbolicTemporal,
            derivation.temporal.links.len() > refused_links,
        ),
        (Scope::SymbolicCausal, causal_produced(derivation)),
        (
            Scope::SymbolicRule,
            matches!(derivation.rules.verdict, symbolic_stage::Step::Derived(_)),
        ),
        (
            Scope::SymbolicProbabilistic,
            matches!(derivation.posterior, symbolic_stage::Step::Derived(_)),
        ),
        (
            Scope::SymbolicConstraint,
            matches!(derivation.acting, symbolic_stage::Step::Derived(_)),
        ),
    ]
}

/// R12-REASON-3026. On a `run_cycle` over `PlatformConfig::default`, each of
/// the six kinds of symbolic reasoning reaches `qip_organisation_scope_covered`
/// as its own series, reading 1 exactly where the cycle's journaled
/// derivation shows that reasoner derived and 0 where it refused — so a blind
/// spot in one kind is a 0 an operator can chart, not a 1 averaged over six.
///
/// The failure this guards: the six kinds shared one scope, and the gauge for
/// it read 1 whatever any one reasoner did.
///
/// Each series is read by the literal label an operator charts, never
/// through `Scope::as_str`, which is the mapping under test: read through it,
/// mapping `SymbolicTemporal` to `"symbolic_ontology"` passed, and an operator
/// would have had no temporal series at all. The seven literals are asserted
/// distinct, and every one is asserted written.
///
/// Mutations: in `symbolic_brain.rs::reasoners`, make the rule entry `false`
/// — the rule series reads 0 against a derivation whose pack evaluated; in
/// `coverage.rs::Scope::as_str`, map `SymbolicTemporal` to
/// `"symbolic_ontology"` — the `"symbolic_temporal"` series is never written
/// and reads `None`.
#[test]
fn each_kind_of_symbolic_reasoning_is_its_own_covered_series_on_a_cycle() -> Result<()> {
    use qip_investment_agents::coverage::Scope;
    use qip_observability::metrics::names;

    let (platform, derivation) = journaled_derivation_with_a_causal_edge()?;
    let kinds = kinds_derived(&derivation);
    assert!(
        kinds.iter().any(|(_, derived)| *derived),
        "premise: at least one reasoner derived in the cycle"
    );
    let snapshot = platform.telemetry().metrics.snapshot();
    let gauge = |series: &str| {
        snapshot.gauge(
            names::ORGANISATION_SCOPE_COVERED,
            &qip_observability::metrics::labels([("scope", series)]),
        )
    };
    let series = |scope: Scope| match scope {
        Scope::SymbolicOntology => "symbolic_ontology",
        Scope::SymbolicTemporal => "symbolic_temporal",
        Scope::SymbolicCausal => "symbolic_causal",
        Scope::SymbolicRule => "symbolic_rule",
        Scope::SymbolicProbabilistic => "symbolic_probabilistic",
        Scope::SymbolicConstraint => "symbolic_constraint",
        other => panic!("not a kind of symbolic reasoning: {other:?}"),
    };
    let literals: std::collections::BTreeSet<&str> =
        kinds.iter().map(|(scope, _)| series(*scope)).collect();
    assert_eq!(kinds.len(), 6, "premise: six kinds of symbolic reasoning");
    assert_eq!(
        literals.len(),
        6,
        "two kinds share one series: {literals:?}"
    );
    assert!(!literals.contains("symbolic_reasoning"));
    assert_eq!(
        gauge("symbolic_reasoning"),
        Some(1.0),
        "the aggregate series reads 1 when any kind derived"
    );
    for (scope, derived) in kinds {
        assert_eq!(
            gauge(series(scope)),
            Some(if derived { 1.0 } else { 0.0 }),
            "{scope:?}: derived {derived}"
        );
        assert_eq!(
            platform.scopes_reported_this_cycle().contains(&scope),
            derived,
            "{scope:?}"
        );
    }
    Ok(())
}

/// R12-REASON-3026. On a `run_cycle` whose causal graph holds no edge at the
/// subject, `abduce` and `intervene` both answer `Ok` with nothing in either
/// answer, and the `symbolic_causal` series reads 0 while the aggregate still
/// reads 1; the same cycle on a graph holding `AAA -> BBB` reads 1.
///
/// The failure this guards: the brain read either `Ok` as causal reasoning
/// derived, so the default cycle charted causal coverage for a derivation
/// that named no cause and reached no instrument.
///
/// Mutation: in `symbolic_brain.rs::reasoners`, read the causal entry as
/// `is_some()` again — the edgeless series reads 1.
#[test]
fn a_cycle_over_an_edgeless_causal_graph_charts_no_causal_coverage() -> Result<()> {
    use qip_investment_agents::coverage::Scope;
    use qip_observability::metrics::names;

    let causal_series = |platform: &Platform, series: &str| {
        platform.telemetry().metrics.snapshot().gauge(
            names::ORGANISATION_SCOPE_COVERED,
            &qip_observability::metrics::labels([("scope", series)]),
        )
    };
    let (edgeless, derivation) = journaled_derivation()?;
    // Premise: both causal calls answered, and neither answer holds anything.
    assert!(
        matches!(&derivation.abduction, Step::Derived(a) if a.candidates.is_empty()),
        "{:?}",
        derivation.abduction
    );
    assert!(
        matches!(&derivation.intervention, Step::Derived(i) if i.affected.is_empty()),
        "{:?}",
        derivation.intervention
    );
    assert_eq!(causal_series(&edgeless, "symbolic_reasoning"), Some(1.0));
    assert_eq!(causal_series(&edgeless, "symbolic_causal"), Some(0.0));
    assert!(
        !edgeless
            .scopes_reported_this_cycle()
            .contains(&Scope::SymbolicCausal)
    );

    let (with_edge, _) = journaled_derivation_with_a_causal_edge()?;
    assert_eq!(causal_series(&with_edge, "symbolic_causal"), Some(1.0));
    assert!(
        with_edge
            .scopes_reported_this_cycle()
            .contains(&Scope::SymbolicCausal)
    );
    Ok(())
}

/// R12-REASON-3026. The constraint reasoner's conflict reaches the brain's
/// finding as machine-checkable evidence, with the ids the kernel's own
/// acting problem poses, on a `run_cycle` over `PlatformConfig::default`.
/// The kill switch is tripped so the acting problem is unsatisfiable: the
/// hypothesis may not be acted on, and the conflict names why.
///
/// The failure this guards: the evidence was asserted only against fixture
/// ids no production problem poses, so a mapping that dropped or renamed the
/// solver's ids in a cycle would have passed.
///
/// Mutation: in `symbolic_brain.rs`, map each id to `blocking_constraint`
/// without the id — the journaled evidence no longer names `posed-acting`.
#[test]
fn a_blocked_act_reaches_the_symbolic_finding_as_the_ids_of_the_constraints_that_block_it()
-> Result<()> {
    use qip_events::{EventFilter, Topic};
    use qip_investment_agents::ids;
    use qip_kernel::agent_journal::AgentRunJournal;

    let mut platform = platform()?;
    platform.autonomy_mut().kill_switch_mut().trip_global(
        start(),
        "operator",
        "a halt so the acting problem is unsatisfiable".to_string(),
    );
    assert!(platform.autonomy().kill_switch().is_globally_tripped());
    platform.observe(bars("AAA", 120));
    platform.run_cycle(start());
    let derivations = symbolic_stage::replay(&platform)?;
    let derivation = derivations
        .first()
        .expect("premise: the halted cycle still derived a hypothesis");
    let symbolic_stage::Step::Derived(qip_reasoning_engine::constraint::Answer::Unsatisfiable {
        conflict,
    }) = &derivation.acting
    else {
        return Err(qip_core::error::Error::invalid(format!(
            "premise: a halted act is blocked, got {:?}",
            derivation.acting
        )));
    };
    let conflict = conflict.clone();
    // The ids are the kernel's acting problem's own: the posed act and at
    // least one of the two constraints a halt or an ineligible verdict fires,
    // and nothing else.
    assert!(
        conflict.iter().all(|id| [
            "posed-acting",
            "acting-requires-eligibility",
            "a-halt-forbids-acting"
        ]
        .contains(&id.as_str())),
        "{conflict:?}"
    );
    assert!(
        conflict.iter().any(|id| id == "posed-acting"),
        "{conflict:?}"
    );
    assert!(
        conflict
            .iter()
            .any(|id| id == "a-halt-forbids-acting" || id == "acting-requires-eligibility"),
        "{conflict:?}"
    );

    let run = platform
        .replay_journal(&EventFilter::new().topic(Topic::AgentRunCompleted))?
        .into_iter()
        .filter_map(|e| e.decode::<AgentRunJournal>().ok().map(|d| d.body))
        .find(|run| run.cycle == derivation.cycle && run.record.agent_id == ids::SYMBOLIC_REASONING)
        .expect("the symbolic brain ran in the halted cycle");
    let finding = run.record.finding.expect("the brain answered");
    let expected: Vec<String> = conflict
        .iter()
        .map(|id| format!("blocking_constraint:{id}"))
        .collect();
    assert_eq!(finding.evidence, expected);
    let blocking = finding
        .facts
        .iter()
        .find(|f| f.label == "constraints_blocking")
        .map(|f| f.value);
    assert_eq!(blocking, Some(conflict.len() as f64));
    Ok(())
}

/// R12-WORLD-1181, owner decision 1 of 2026-11-28, through
/// `Platform::run_cycle`: a scenario world opposing a reading of the
/// present is dispersion, not a contradiction, so the cycle records none on
/// that instrument, hands REASON nothing, and REASON does not abstain on the
/// thesis it forms there. On this tape the stress world reads AAA's next
/// close down past the margin while the domain member, a reading of the
/// present, reads it up past the margin, and no reading of the present
/// reads it down. The round-85 rule counted that pair and capped the thesis.
///
/// Mutation: make `state_claim` return `Present` for every member -- the
/// stress world becomes one side of a recorded contradiction on AAA and the
/// first assertion fails.
#[test]
fn a_scenario_world_opposing_a_reading_of_the_present_is_not_a_contradiction_and_reason_does_not_abstain()
-> Result<()> {
    use federation_stage::{
        ALTERNATE_FUTURE, CONTRADICTION_MARGIN, RARE_REGIME, STANDING_ASIDE, STRESS_SCENARIO,
    };
    let mut platform = platform()?;
    platform.observe(bars("AAA", 120));
    let report = platform.run_cycle(start());
    let reviews = federation_stage::replay(&platform)?;
    let review = reviews.first().expect("one review, read from the log");
    let proposition = federation_stage::instrument_proposition(object("AAA").as_str(), 1);
    let arbitration = review
        .arbitrations
        .iter()
        .find(|a| a.proposition == proposition)
        .expect("premise: AAA was arbitrated");
    let views = &arbitration.disagreement.views;
    // The members' kinds as the stage declares them (the scenario and
    // counterfactual worlds by name), stated here rather than read from
    // `state_claim`, so a classifier that breaks cannot also break the
    // premise that would catch it.
    let worlds = [
        STRESS_SCENARIO,
        RARE_REGIME,
        ALTERNATE_FUTURE,
        STANDING_ASIDE,
    ];
    let side = |world: bool, up: bool| {
        views.iter().any(|v| {
            worlds.contains(&v.model.as_str()) == world
                && if up {
                    v.probability >= 0.5 + CONTRADICTION_MARGIN
                } else {
                    v.probability <= 0.5 - CONTRADICTION_MARGIN
                }
        })
    };
    // Premise: a reading of the present and a scenario world point opposite
    // ways past the margin, and no two readings of the present do.
    assert!(
        side(false, true) && side(true, false) && !side(false, false),
        "premise: only a scenario opposes the present on AAA: {views:?}"
    );
    assert!(
        review
            .contradictions
            .iter()
            .all(|c| c.proposition != proposition),
        "a scenario opposing the present was recorded as a contradiction: {:?}",
        review.contradictions
    );
    assert_eq!(
        platform
            .federation_contradicted()
            .get(object("AAA").as_str()),
        None
    );
    let reason = report.stage(Stage::Reason).expect("reason ran");
    // Premise: REASON formed a thesis on this tape, so not abstaining is a
    // decision about a thesis and not the absence of one.
    assert!(
        reason.detail.contains(" at confidence "),
        "premise: REASON formed a thesis: {}",
        reason.detail
    );
    assert!(
        reason.problems.iter().all(|p| !p.starts_with("abstained:")),
        "REASON abstained on dispersion: {:?}",
        reason.problems
    );
    Ok(())
}

/// R12-WORLD-1181, "decide merge", through `Platform::run_cycle`: on a run
/// of daily bars, a pass reaches a `Merge` decision on an arbitration in
/// which two live branches hold views, and the stage folds those two
/// branches into one -- never a root. Until this test the merge was shown
/// only on the stage's own `FederationStage::run` with inputs the test
/// built (`real_passes_open_two_branches_that_both_hold_views_and_a_merge_decision_folds_them`),
/// whose returns did not follow from its closes.
///
/// Why a seeded walk and not a hand-shaped tape: a merge needs a clear
/// leader among fully scored views (`decide` in `qip-world-model`), and the
/// scenario members read near 0 or 1, so their spread never counts as
/// agreement; and it needs two branches live on the same proposition at
/// that pass, while a branch that forecast the wrong side is closed when
/// the close answers it. Of 18 seeds searched with this generator, two
/// produced a merge within 120 passes (seed 1 at the 22nd, seed 8 at the
/// 32nd); this is seed 1. Rare on the default path, and present.
///
/// Mutation: make the `Decision::Merge` arm in `act_on_decisions` `continue`
/// before merging -- no pass journals a `Merged` event and the `expect`
/// fails.
#[test]
fn a_cycle_on_daily_bars_reaches_a_merge_decision_and_folds_two_branches_never_a_root() -> Result<()>
{
    use qip_world_model::federation::{Event, Lineage};
    // The search's generator, seed 1: a linear congruential walk of daily
    // returns within one per cent either way.
    let mut state = 1u64
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let mut step = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (((state >> 33) as f64 / (1u64 << 31) as f64) - 0.5) * 0.02
    };
    let mut platform = platform()?;
    let (mut a, mut b) = (100.0_f64, 100.0_f64);
    let mut history = Vec::new();
    for i in 0..40 {
        let at = start().saturating_sub(Duration::from_days(40 - i));
        let (open_a, open_b) = (a, b);
        a *= 1.0 + step();
        b *= 1.0 + step();
        history.push(bar("AAA", at, open_a, a));
        history.push(bar("BBB", at, open_b, b));
    }
    platform.observe(history);
    for k in 0..30 {
        let at = start().saturating_add(Duration::from_days(k));
        let (open_a, open_b) = (a, b);
        a *= 1.0 + step();
        b *= 1.0 + step();
        platform.observe(vec![bar("AAA", at, open_a, a), bar("BBB", at, open_b, b)]);
        platform.run_cycle(at.saturating_add(Duration::from_hours(23)));
    }
    let reviews = federation_stage::replay(&platform)?;
    let roots: Vec<String> = reviews
        .first()
        .expect("premise: the first pass journaled a review")
        .population
        .iter()
        .map(|m| m.id.clone())
        .collect();
    let (review, lineage): (&federation_stage::FederationReview, &Lineage) = reviews
        .iter()
        .find_map(|r| {
            r.events.iter().find_map(|e| match e {
                Event::Merged { lineage, .. } => Some((r, lineage)),
                _ => None,
            })
        })
        .expect("no pass of the cycle merged two branches");
    // Premise: the pass decided `Merge` on an arbitration in which both
    // parents held views.
    let deciding = review
        .arbitrations
        .iter()
        .find(|x| {
            x.decision == Decision::Merge
                && lineage
                    .parents
                    .iter()
                    .all(|p| x.disagreement.views.iter().any(|v| &v.model == p))
        })
        .unwrap_or_else(|| {
            panic!(
                "cycle {} merged {:?} without a Merge on both of their views",
                review.cycle, lineage.parents
            )
        });
    assert!(deciding.arbitrated_probability.is_some(), "{deciding:?}");
    assert_eq!(lineage.parents.len(), 2, "{lineage:?}");
    for parent in &lineage.parents {
        assert!(
            parent.contains("~branch-"),
            "a parent of the merge is not a branch: {parent}"
        );
        assert!(!roots.contains(parent), "a root was merged: {parent}");
    }
    // The merge removed no root: every root in the population of the pass
    // before it is in the population of the merging pass, apart from a
    // member whose lease had run out by then (the company member is fed
    // nothing here and lapses on its own clock).
    let position = reviews
        .iter()
        .position(|r| r.cycle == review.cycle)
        .expect("found above");
    assert!(position > 0, "premise: the merge is not on the first pass");
    for member in &reviews[position - 1].population {
        if !roots.contains(&member.id) || member.expires_at <= review.at {
            continue;
        }
        assert!(
            review.population.iter().any(|m| m.id == member.id),
            "{} left the population on the merging pass",
            member.id
        );
    }
    Ok(())
}
