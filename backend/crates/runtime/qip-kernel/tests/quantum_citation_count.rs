//! R12-QUANT-4044: the kernel counts a quantum result offered as causal proof
//! apart from every other refused causal claim.
//!
//! Until this, `WorldModel::claim_causal` refused such an edge and the kernel
//! folded the denial into one undifferentiated `refused` count beside edges
//! naming no cause — so the one refusal the requirement exists for could fire
//! every cycle and read, to an operator, as a malformed price symbol. The
//! causal graph now records the refusal itself and the cycle publishes the
//! graph's count as `qip_causal_quantum_citations_refused`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_contracts::quantum::{SolverKind, SolverResult};
use qip_core::error::Result;
use qip_core::ids::ObjectId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_observability::Telemetry;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_world_model::causal::{CausalEdge, Mechanism};
use std::collections::BTreeSet;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA"),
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
    universe
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let limits = LimitSet::new("kernel-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    );
    Platform::new(config, context, Telemetry::silent(), universe(), limits)
}

fn edge(cause: &str, evidence: String) -> CausalEdge {
    CausalEdge {
        cause: cause.to_string(),
        effect: "AAA".to_string(),
        mechanism: Mechanism::Sentiment,
        strength: 0.5,
        lag: Duration::from_hours(1),
        confidence: 0.7,
        evidence: vec![evidence],
        recorded_at: start(),
        decayed_at: None,
        adjusted_for: BTreeSet::new(),
        suspected_confounders: BTreeSet::new(),
        holds_in: BTreeSet::new(),
        fails_in: BTreeSet::new(),
        failure_run: None,
        retired: None,
        evidence_unretrievable: false,
        slope: None,
    }
}

fn published(platform: &Platform) -> Option<f64> {
    platform
        .telemetry()
        .metrics
        .snapshot()
        .gauge(names::CAUSAL_QUANTUM_CITATIONS_REFUSED, &labels([]))
}

#[test]
fn a_causal_claim_citing_a_quantum_result_is_counted_apart_from_a_malformed_one() {
    let mut platform = platform().expect("platform");

    // Premise: the cycle publishes the count when nothing has been refused,
    // so zero below is a measurement and not an absent series.
    platform.run_cycle(start());
    assert_eq!(published(&platform), Some(0.0));

    // A malformed claim — no cause — is refused, and is not a quantum
    // citation: the distinct count must not move for it.
    assert!(
        platform
            .claim_causal(edge("", "observation:aaa-close".to_string()))
            .is_err(),
        "premise: a claim naming no cause is refused"
    );

    // The id a produced quantum result carries, from the producer's own
    // contract rather than a literal this test could drift from.
    let quantum = SolverResult::new(SolverKind::Quantum, vec![true, false], 1.0, 0, "req-7")
        .expect("valid result")
        .evidence_id()
        .expect("a quantum result carries an evidence id");
    assert!(
        platform.claim_causal(edge("BBB", quantum)).is_err(),
        "premise: a claim citing a quantum result is refused"
    );

    platform.run_cycle(start().saturating_add(Duration::from_hours(1)));
    assert_eq!(
        published(&platform),
        Some(1.0),
        "exactly the one quantum citation is counted, and the malformed claim is not"
    );
    assert_eq!(platform.world().causal().quantum_citations_refused(), 1);
}
