//! R12-REFLEX-7061: a cell keeps trading at narrowing size under its last
//! policy payload while the payload is inside its `valid_for` window, and
//! refuses at exactly `valid_for` with no grace when no fresh payload has
//! arrived (owner decision 33.178).
//!
//! The check asks: "With no new payload, the cell keeps trading at narrowing
//! size and refuses after valid_for elapses." Before this gate an aged payload
//! only narrowed the sizing multiplier and the cell kept forming orders at the
//! narrowed size forever; the only policy refusals were a rollback onto an
//! expired payload and each strategy's own envelope expiry. A cell cut off
//! from the centre must stop forming new orders when the package it was
//! working under is no longer valid, and still withdraw resting exposure and
//! confirm fills while it is stopped. The test asserts both: the expired pass
//! confirms a venue fill reported for an order sent inside the window, and
//! withdraws a resting order whose time to live ends at the same instant.
//!
//! Mutations: drop the validity-window check in `Cell::work_into` — the
//! expired pass trades again and the refusal assertion fails naming zero
//! refusals; widen the window comparison to accept a pass at exactly
//! `valid_for` (`now > expires_at`) — the same assertion fails; remove the
//! fresh-payload recovery assertion's apply call — the recovered pass refuses
//! instead of trading.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::degradation::Capability;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{BeliefPriors, CausalDigest, EpisodicDigest, PolicyPayload, Slot};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::cell::{
    Cell, CellConfig, ExecutionReport, GATE_POLICY_EXPIRED, Placer, PricingPolicy, WorkReport,
};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::Decision;
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_orderbook::venue::VenueState;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use std::collections::BTreeMap;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const ENVELOPE_KEY: &[u8] = b"envelope-key-tests";
const POLICY_KEY: &[u8] = b"policy-key-tests";
const ASK: &str = "10";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn object() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("decimal")
}

fn level(sequence: u64, side: BookSide, price: &str, size: &str, when: Timestamp) -> MarketMessage {
    MarketMessage::new(
        object(),
        Origin::new(venue(), "feed-a", 0, sequence),
        MessageBody::LevelSet {
            side,
            price: d(price),
            quantity: d(size),
            order_count: None,
        },
        when,
        when,
    )
}

fn book() -> Result<VenueState> {
    let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
    for (index, (side, price, size)) in
        [(BookSide::Bid, "99", "500"), (BookSide::Ask, "101", "400")]
            .iter()
            .enumerate()
    {
        state.apply(&level(index as u64, *side, price, size, t(index as i64)))?;
    }
    Ok(state)
}

fn strategy(id: &str, kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(id), object(), Duration::from_secs(30)).with_rule(
        Rule::new(
            "always",
            kind,
            Expr::Flag(true),
            Expr::Exact(d(size)),
            Expr::Statistic(0.5),
            10,
        ),
    );
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn envelope(strategy_id: &str, expires_at: Timestamp) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(strategy_id),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            vec![venue()],
            t(0),
            expires_at,
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))
}

/// A verified payload issued at `at` with the default 300 s `valid_for`.
/// `stale_causal` produces the causal digest a day and a second before `at`,
/// so the §6.2 table narrows to 0.75 while the payload itself is still inside
/// its validity window.
fn payload(sequence: u64, at: Timestamp, stale_causal: bool) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        at,
    );
    let causal_at = if stale_causal {
        at.saturating_sub(Duration::from_secs(86_401))
    } else {
        at
    };
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        causal_at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        at,
    );
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, CELL, at)
}

#[derive(Debug, Default)]
struct PaperGateway {
    placed: Vec<(String, Decimal)>,
    reports: Vec<ExecutionReport>,
    filled: Vec<(String, Decimal)>,
    cancelled: Vec<String>,
}

impl Placer for PaperGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.placed.push((order_id.to_string(), quantity));
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        let reports = std::mem::take(&mut self.reports);
        for report in &reports {
            self.filled.push((report.order_id.clone(), report.quantity));
        }
        reports
    }

    fn can_cancel(&self) -> bool {
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _at: Timestamp,
    ) -> Result<Decimal> {
        let quantity = self
            .placed
            .iter()
            .find(|(id, _)| id == order_id)
            .map(|(_, quantity)| *quantity)
            .ok_or_else(|| Error::not_found(format!("no order {order_id}")))?;
        let filled = self
            .filled
            .iter()
            .filter(|(id, _)| id == order_id)
            .map(|(_, quantity)| *quantity)
            .fold(Decimal::ZERO, |sum, quantity| sum + quantity);
        let remaining = quantity.checked_sub(filled).unwrap_or(Decimal::ZERO);
        self.cancelled.push(order_id.to_string());
        Ok(remaining)
    }
}

fn refusals_under<'a>(report: &'a WorkReport, gate: &str) -> Vec<&'a str> {
    report
        .refusals
        .iter()
        .filter(|(g, _)| g == gate)
        .map(|(_, reason)| reason.as_str())
        .collect()
}

#[test]
fn a_cell_trades_at_narrowed_size_within_valid_for_and_refuses_once_it_elapses() -> Result<()> {
    let config = CellConfig::new(CELL, REGION).with_venue(venue());
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;

    // Payload 1 is issued at t(5) and expires at t(305) (the 300 s default).
    cell.apply_policy(payload(1, t(5), true)?, t(5))?;
    cell.track(book()?);
    let (compiled, program) = strategy("alpha", SignalKind::Enter, ASK)?;
    // The order rests at the mid with a time to live ending at the policy
    // expiry instant t(305), so the expired pass has both a resting order to
    // withdraw and an order to confirm a venue fill on.
    cell.deploy_with_pricing(
        compiled,
        program,
        envelope("alpha", t(3600))?,
        PricingPolicy::rest_at_mid(Duration::from_secs(295))?,
    )?;
    let mut gateway = PaperGateway::default();

    // Premise: with no new payload, the causal digest is stale inside the
    // payload's own window, so the cell sizes at 0.75 and still trades.
    let narrowing = cell.narrowing(t(10));
    assert!(
        !narrowing.freshness(Capability::CausalGraph).is_fresh(),
        "premise: the causal row is stale at t(10)"
    );
    assert_eq!(narrowing.sizing_multiplier(), dec!("0.75"));
    let within = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        within.orders.len(),
        1,
        "the cell did not trade inside valid_for: {within:?}"
    );
    assert_eq!(
        within.orders[0].quantity,
        d(ASK).checked_mul(dec!("0.75")).expect("a size"),
        "the order was not sized by the reported narrowing"
    );
    assert!(
        refusals_under(&within, GATE_POLICY_EXPIRED).is_empty(),
        "a payload inside its validity window was refused: {:?}",
        within.refusals
    );

    // Premise for fill confirmation and withdrawal under the expired payload:
    // the venue reports part of the order sent inside the window as filled,
    // and the order's remaining quantity rests until its time to live ends at
    // t(305). Both are handled by the expired pass, above the policy gate.
    let filled_order = &within.orders[0];
    let partial = filled_order
        .quantity
        .checked_mul(dec!("0.5"))
        .ok_or_else(|| Error::numeric("half the order quantity overflows".to_string()))?;
    gateway.reports.push(ExecutionReport {
        order_id: filled_order.order_id.clone(),
        venue: venue(),
        quantity: partial,
        price: filled_order.price,
        at: t(305),
    });

    // At exactly t(305) (issued at t(5), valid for 300 s), no fresh payload has
    // arrived: the cell forms no order and names the gate, and the report still
    // agrees with the cell's halt state. The fill is confirmed and the resting
    // order is withdrawn before the gate refuses new exposure.
    let after = cell.work(t(305), &mut gateway)?;
    assert!(
        after.orders.is_empty(),
        "an order was formed under an expired policy payload: {after:?}"
    );
    assert_eq!(
        after.fills.len(),
        1,
        "a fill confirmation did not run under the expired payload: {after:?}"
    );
    assert_eq!(
        after.fills[0].order_id, filled_order.order_id,
        "the confirmed fill was not the order sent inside the window: {:?}",
        after.fills
    );
    assert!(
        gateway
            .cancelled
            .iter()
            .any(|order_id| order_id == &filled_order.order_id),
        "a resting order due for withdrawal was not withdrawn under the expired \
         payload: {:?}",
        gateway.cancelled
    );
    let expired = refusals_under(&after, GATE_POLICY_EXPIRED);
    assert_eq!(
        expired.len(),
        1,
        "the expired payload was not what refused: {:?}",
        after.refusals
    );
    assert!(
        expired[0].contains("outside its validity window"),
        "the refusal does not name the window: {:?}",
        expired[0]
    );
    assert!(
        expired[0].contains("fresh payload"),
        "the refusal does not say what releases it: {:?}",
        expired[0]
    );
    assert_eq!(
        after.halted,
        cell.is_halted(),
        "the report disagrees with the cell about whether it is halted"
    );
    assert!(
        !cell.is_halted(),
        "policy expiry is a pass refusal, not a halt"
    );
    assert!(
        cell.journal().entries().iter().any(|entry| matches!(
            &entry.decision,
            Decision::Refused { gate, .. } if gate == GATE_POLICY_EXPIRED
        )),
        "the policy-expiry refusal was not journaled under {GATE_POLICY_EXPIRED}"
    );

    // A fresh payload inside its own window releases the refusal and the cell
    // trades again, at the size the fresh table reports.
    cell.apply_policy(payload(2, t(310), false)?, t(310))?;
    let recovered = cell.work(t(311), &mut gateway)?;
    assert_eq!(
        recovered.orders.len(),
        1,
        "a fresh payload did not restore trading: {recovered:?}"
    );
    assert_eq!(recovered.orders[0].quantity, d(ASK));
    assert!(
        refusals_under(&recovered, GATE_POLICY_EXPIRED).is_empty(),
        "a fresh payload was still refused: {:?}",
        recovered.refusals
    );
    Ok(())
}
