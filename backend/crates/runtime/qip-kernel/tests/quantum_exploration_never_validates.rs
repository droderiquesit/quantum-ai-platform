//! R12-QUANT-4042: a hypothesis whose only support is a quantum exploration
//! result cannot reach a validated state.
//!
//! No production finding cites a quantum id today (ADR 0150 A2: no producer),
//! so the guard on the REASON path is a fault guard in the sense of owner
//! decision 23. It counts when the cycle's true reading on committed
//! configuration is stated, and the same production function the cycle calls
//! is driven through the fault. Part one states the reading; part two drives
//! `ReasoningEngine::reason_weighing`, the call `Platform::synthesise` makes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)]

use qip_agents::finding::{AgentFinding, Direction};
use qip_contracts::quantum::QUANTUM_EVIDENCE_PREFIX;
use qip_core::error::Result;
use qip_core::ids::{AgentRunId, EvidenceId, HypothesisId, ObjectId};
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, dec};
use qip_events::{EventFilter, Topic};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::agent_journal::{AgentRunJournal, IDEMPOTENCY_PREFIX};
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_observability::metrics::names;
use qip_reasoning_engine::UncertaintyType;
use qip_reasoning_engine::engine::{ReasoningEngine, SynthesisInput};
use qip_reasoning_engine::evidence::{Evidence, EvidenceKind, EvidenceSet, Stance};
use qip_reasoning_engine::hypothesis::{CausalChain, CausalStep, Claim, HypothesisStatus};
use qip_reasoning_engine::redteam::ChallengeKind;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_world_model::causal::Mechanism;
use std::collections::BTreeMap;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                object("AAA"),
                "AAA",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid object"),
        )
        .expect("insertable");
    let limits = LimitSet::new("kernel-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    );
    Platform::new(config, context, Telemetry::silent(), universe, limits)
}

fn bars(count: usize) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..count)
        .map(|i| {
            let noise = ((i as f64 * 0.7548776662) % 1.0 - 0.5) * 0.008;
            let jump = if i == count * 2 / 3 { 0.09 } else { 0.0 };
            let open = price;
            price *= 1.0 + noise + jump;
            let at = start().saturating_sub(Duration::from_days((count - i) as i64));
            SensedRecord::Bar(Box::new(Bar {
                object_id: object("AAA"),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: at,
                open: Decimal::from_f64(open).unwrap(),
                high: Decimal::from_f64(open.max(price) * 1.002).unwrap(),
                low: Decimal::from_f64(open.min(price) * 0.998).unwrap(),
                close: Decimal::from_f64(price).unwrap(),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

/// The deployed cycle's true reading: REASON convened and formed a
/// hypothesis, and not one finding it weighed cites a quantum result, so no
/// evidence is typed `QuantumExploration` and nothing is approved on it.
#[test]
fn on_committed_configuration_the_cycle_weighs_no_quantum_finding() -> Result<()> {
    let mut platform = platform()?;
    platform.observe(bars(120));
    let _report = platform.run_cycle(start());

    let snapshot = platform.telemetry().metrics.snapshot();
    assert!(
        snapshot.counter_total(names::HYPOTHESES_CREATED) >= 1,
        "premise: REASON formed no hypothesis, so the cycle weighed nothing"
    );
    let runs: Vec<AgentRunJournal> = platform
        .replay_journal(&EventFilter::new().topic(Topic::AgentRunCompleted))?
        .into_iter()
        .filter(|e| e.idempotency_key().contains(IDEMPOTENCY_PREFIX))
        .map(|e| e.decode::<AgentRunJournal>().expect("an agent run").body)
        .collect();
    let findings: Vec<&AgentFinding> = runs
        .iter()
        .filter_map(|r| r.record.finding.as_ref())
        .collect();
    assert!(
        !findings.is_empty(),
        "premise: no agent finding reached the log, so there is nothing to type"
    );
    let cited: Vec<&String> = findings
        .iter()
        .flat_map(|f| f.evidence.iter())
        .filter(|id| id.starts_with(QUANTUM_EVIDENCE_PREFIX))
        .collect();
    assert!(
        cited.is_empty(),
        "no producer exists (ADR 0150 A2), yet a finding cites a quantum id: {cited:?}"
    );
    Ok(())
}

fn finding(agent: &str, records: Vec<String>) -> AgentFinding {
    AgentFinding::new(
        AgentRunId::from_string(format!("run-{agent}")),
        agent,
        start(),
        start(),
        format!("{agent} view on AAA"),
    )
    .with_direction(Direction::Negative, 0.9)
    .with_evidence(records)
    .with_falsifiers(vec!["the move reverts".to_string()])
}

fn input(findings: Vec<AgentFinding>, direct: EvidenceSet) -> SynthesisInput {
    SynthesisInput {
        hypothesis_id: HypothesisId::from_string("hyp-q1"),
        opportunity_id: None,
        as_of: start(),
        now: start(),
        class: "funding-cost-pass-through".to_string(),
        claim: Claim::Overvalued,
        statement: "AAA is overvalued".to_string(),
        subjects: vec![object("AAA")],
        chain: CausalChain::new(vec![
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
                "obj-AAA",
                Mechanism::CreditConditions,
                "gross margin compresses",
                Duration::from_days(20),
                0.75,
            ),
        ]),
        findings,
        direct_evidence: direct,
        prior: 0.25,
        uncertainty_type: UncertaintyType::Epistemic,
        falsifiers: vec!["margin holds".to_string()],
        leading_alternative: "the market has priced it".to_string(),
        horizon: Duration::from_days(60),
        market_priced_in: Some(0.2),
        models: Vec::new(),
    }
}

fn observed(reliability: f64) -> EvidenceSet {
    EvidenceSet::from_items(vec![
        Evidence::new(
            EvidenceId::from_string("m1"),
            EvidenceKind::MarketObservation,
            Stance::Supports,
            "a market observation".to_string(),
            "rec-m1".to_string(),
            "exchange",
            start(),
            start(),
        )
        .with_reliability(reliability)
        .with_diagnosticity(0.8),
    ])
}

const RELIABILITY: f64 = 0.4;

fn ids(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

/// The fault, driven through the function the cycle calls: the same findings
/// are approved when their evidence ids are ordinary records and are not
/// approved when every id carries the quantum prefix. Without the control the
/// refusal could be some other gate.
///
/// Mutation: drop the exploration-only refusal in `Hypothesis::validate`, or
/// the prefix test in `evidence_from_finding`.
#[test]
fn a_thesis_supported_only_by_findings_citing_a_quantum_result_is_not_approved() -> Result<()> {
    let policy = PlatformConfig::default().review;
    let ordinary = ReasoningEngine::new(policy).reason_weighing(
        input(
            vec![finding("a", ids("rec-a", 3)), finding("b", ids("rec-b", 3))],
            observed(RELIABILITY),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    )?;
    assert_eq!(
        ordinary.hypothesis.status(),
        HypothesisStatus::Approved,
        "premise: the same findings with ordinary ids must be approved, or the refusal below proves nothing: {:?}",
        ordinary.review.rationale
    );

    let quantum_ids = |p: &str| ids(&format!("{QUANTUM_EVIDENCE_PREFIX}{p}"), 3);
    let explored = ReasoningEngine::new(policy).reason_weighing(
        input(
            vec![
                finding("a", quantum_ids("a")),
                finding("b", quantum_ids("b")),
            ],
            observed(RELIABILITY),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    )?;
    assert_ne!(
        explored.hypothesis.status(),
        HypothesisStatus::Approved,
        "a thesis supported only by quantum exploration was approved"
    );
    assert!(!explored.is_actionable());

    // And where the exploration is the only support, the research-only gate is
    // the one that refuses it, not the confidence floor by accident.
    let alone = ReasoningEngine::new(policy).reason_weighing(
        input(
            vec![
                finding("a", quantum_ids("a")),
                finding("b", quantum_ids("b")),
            ],
            EvidenceSet::from_items(Vec::new()),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    )?;
    assert!(
        alone
            .review
            .kinds()
            .contains(&ChallengeKind::ResearchOnlySupport),
        "exploration alone was refused by another gate, if at all: {:?}",
        alone.review.kinds()
    );
    assert_ne!(alone.hypothesis.status(), HypothesisStatus::Approved);
    Ok(())
}

/// The mixed case, through the same call: one weak observed item beside many
/// findings citing quantum results. Exploration is what lifts the thesis over
/// the surviving floor, so the research-only gate must be the refusal, not
/// the confidence floor by accident. The control is the same weak item with
/// the same number of findings citing ordinary records, which must not raise
/// it.
///
/// Mutation: drop `leans_on_exploration` from the research-only condition in
/// `RedTeam::review`.
#[test]
fn exploration_that_lifts_a_weak_observed_thesis_over_the_floor_is_refused_as_research_only()
-> Result<()> {
    let policy = PlatformConfig::default().review;
    let many = |prefix: &str| -> Vec<AgentFinding> {
        (0..8)
            .map(|i| finding(&format!("agent{i}"), ids(&format!("{prefix}r{i}-"), 2)))
            .collect()
    };
    let run = |prefix: &str| {
        ReasoningEngine::new(policy).reason_weighing(
            input(many(prefix), observed(0.7)),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
    };
    let control = run("rec-")?;
    assert!(
        !control
            .review
            .kinds()
            .contains(&ChallengeKind::ResearchOnlySupport),
        "premise: ordinary ids must not raise the research-only gate: {:?}",
        control.review.kinds()
    );
    let explored = run(QUANTUM_EVIDENCE_PREFIX)?;
    assert!(
        explored
            .review
            .kinds()
            .contains(&ChallengeKind::ResearchOnlySupport),
        "exploration lifting a weak observed thesis was not refused as research-only: {:?}",
        explored.review.kinds()
    );
    assert_ne!(explored.hypothesis.status(), HypothesisStatus::Approved);
    Ok(())
}
