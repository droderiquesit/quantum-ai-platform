//! REFLEX-065: the previous policy payload stays resident, so a bad one is
//! undone by an assignment and not by waiting for the centre to re-ship.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::policy::Slot;
use qip_contracts::policy::{Dispositions, PolicyPayload};
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::{Duration, Timestamp};
use qip_edge::cell::{Cell, CellConfig};
use qip_edge::journal::Decision;
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use std::collections::BTreeMap;

const CELL: &str = "london-1";
const KEY: &[u8] = b"a-cell-policy-key-for-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn cell() -> Result<Cell> {
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    Cell::new(
        CellConfig::new(CELL, "europe-west2").with_venue(VenueId::new("XLON")),
        features,
    )
}

/// A verified payload; `marked` gives it a dispositions slot, the one field
/// this suite can read back from the cell to tell the two payloads apart.
fn payload(sequence: u64, at: Timestamp, marked: bool, halted: bool) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(sequence, CELL, at);
    payload.halted = halted;
    if marked {
        payload.dispositions = Slot::produced(
            Dispositions {
                unwinds: BTreeMap::new(),
            },
            at,
        );
    }
    VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, at)
}

fn last_applied_sequence(cell: &Cell) -> Option<u64> {
    cell.journal()
        .entries()
        .iter()
        .rev()
        .find_map(|entry| match &entry.decision {
            Decision::PolicyApplied { sequence, .. } => Some(*sequence),
            _ => None,
        })
}

#[test]
fn a_rollback_restores_the_previous_payload_without_a_fetch_and_the_rolled_away_one_cannot_return()
-> Result<()> {
    let mut cell = cell()?;
    assert!(
        cell.roll_back_policy(t(1)).is_err(),
        "a cell that never applied a payload has nothing to return to"
    );
    cell.apply_policy(payload(1, t(0), false, false)?, t(0))?;
    assert!(
        cell.roll_back_policy(t(1)).is_err(),
        "one payload applied: there is no previous one"
    );
    cell.apply_policy(payload(2, t(10), true, false)?, t(10))?;
    // Premise: the two payloads are distinguishable through the cell.
    assert_eq!(cell.policy_sequence(), Some(2));
    assert!(cell.dispositions().is_some());

    assert_eq!(cell.roll_back_policy(t(11))?, 1);
    assert_eq!(cell.policy_sequence(), Some(1));
    assert!(
        cell.dispositions().is_none(),
        "the cell still serves the payload it was meant to leave"
    );
    assert_eq!(last_applied_sequence(&cell), Some(1));

    // One step deep, and the newer payload is not replayable.
    assert!(cell.roll_back_policy(t(12)).is_err());
    assert!(
        cell.apply_policy(payload(2, t(13), true, false)?, t(13))
            .is_err(),
        "the rolled-away sequence was applied again"
    );
    cell.apply_policy(payload(3, t(14), true, false)?, t(14))?;
    assert_eq!(cell.policy_sequence(), Some(3));
    Ok(())
}

#[test]
fn a_rollback_never_releases_a_halt_returns_to_one_or_serves_an_expired_payload() -> Result<()> {
    // Halted by the newer payload: the older one would release it.
    let mut halted = cell()?;
    halted.apply_policy(payload(1, t(0), false, false)?, t(0))?;
    halted.apply_policy(payload(2, t(10), false, true)?, t(10))?;
    assert!(halted.is_halted(), "premise: the newer payload halts");
    assert!(halted.roll_back_policy(t(11)).is_err());
    assert!(halted.is_halted());
    assert_eq!(halted.policy_sequence(), Some(2));

    // The previous payload is itself a halt.
    let mut into_halt = cell()?;
    into_halt.apply_policy(payload(1, t(0), false, true)?, t(0))?;
    into_halt.apply_policy(payload(2, t(10), false, false)?, t(10))?;
    assert!(into_halt.roll_back_policy(t(11)).is_err());
    assert_eq!(into_halt.policy_sequence(), Some(2));

    // The previous payload is past its validity window (300 s by default).
    let mut stale = cell()?;
    stale.apply_policy(payload(1, t(0), false, false)?, t(0))?;
    stale.apply_policy(payload(2, t(10), false, false)?, t(10))?;
    assert!(stale.roll_back_policy(t(1000)).is_err());
    assert_eq!(stale.policy_sequence(), Some(2));
    Ok(())
}

// --- ARCH-009: global state is the authority for long-horizon knowledge -----

/// An unverified payload carrying the centre's knowledge as of `at`.
fn knowledge_payload(
    sequence: u64,
    at: Timestamp,
    belief: f64,
    edges: &[&str],
    episodes: u64,
) -> Result<PolicyPayload> {
    use qip_contracts::policy::{BeliefPriors, CausalDigest, EpisodicDigest};
    let mut payload = PolicyPayload::unproduced(sequence, CELL, at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::from([("rates".to_string(), belief)]),
        },
        at,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: edges.iter().map(|edge| (*edge).to_string()).collect(),
        },
        at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "episodes".to_string(),
            episodes,
        },
        at,
    );
    Ok(payload)
}

/// A verified payload carrying the centre's knowledge as of `at`.
fn knowledge(
    sequence: u64,
    at: Timestamp,
    belief: f64,
    edges: &[&str],
    episodes: u64,
) -> Result<VerifiedPolicy> {
    let payload = knowledge_payload(sequence, at, belief, edges, episodes)?;
    VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, at)
}

/// Every reconciliation the journal holds, as `(sequence, replaced, items)`.
fn reconciliations(cell: &Cell) -> Vec<(u64, u64, Vec<String>)> {
    cell.journal()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision {
            Decision::KnowledgeReconciled {
                sequence,
                replaced,
                items,
            } => Some((*sequence, *replaced, items.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_regional_copy_that_diverged_from_global_knowledge_is_resolved_to_the_global_version_and_the_divergence_is_journaled()
-> Result<()> {
    // The failure this prevents: a cell sizes on a belief the centre has
    // already abandoned, the next payload silently overwrites it, and the
    // journal reads as two unremarkable policy applications — so nobody can
    // say afterwards that the region and the centre ever disagreed, or about
    // what.
    let mut cell = cell()?;
    cell.apply_policy(knowledge(1, t(0), 0.7, &["rates->fx"], 4)?, t(0))?;
    assert!(
        reconciliations(&cell).is_empty(),
        "a first payload replaces no copy, so there is nothing to have diverged from"
    );

    // The centre moves on in two of the three knowledge items; the third it
    // re-publishes unchanged, at a later instant.
    let global = knowledge(2, t(60), 0.2, &["rates->fx", "oil->cad"], 4)?;
    // Premise, asserted before the property: the copy the cell serves does
    // disagree with global state, and about exactly these two items. Without
    // this the record below could be unconditional and the test would pass.
    let diverged: Vec<&str> = cell
        .knowledge_divergence_from(global.payload())
        .iter()
        .map(|item| item.as_str())
        .collect();
    assert_eq!(diverged, ["belief_priors", "causal_digest"]);

    cell.apply_policy(global.clone(), t(60))?;
    assert_eq!(cell.policy_sequence(), Some(2));
    assert!(
        cell.knowledge_divergence_from(global.payload()).is_empty(),
        "after reconciliation the regional copy still disagrees with global state"
    );
    assert_eq!(
        reconciliations(&cell),
        [(
            2,
            1,
            vec!["belief_priors".to_string(), "causal_digest".to_string()]
        )],
        "the divergence the swap resolved is not in the journal, or names the wrong items"
    );

    // The same knowledge re-published later is a fresher copy and not a
    // different one: it records nothing, which is what makes a record mean
    // something.
    cell.apply_policy(
        knowledge(3, t(120), 0.2, &["rates->fx", "oil->cad"], 4)?,
        t(120),
    )?;
    assert_eq!(reconciliations(&cell).len(), 1);

    // A rollback returns the cell to a copy the centre has since left; the
    // next payload reconciles that too, against the copy actually served.
    assert_eq!(cell.roll_back_policy(t(121))?, 2);
    cell.apply_policy(knowledge(4, t(130), 0.2, &["rates->fx"], 9)?, t(130))?;
    assert_eq!(
        reconciliations(&cell).last(),
        Some(&(
            4,
            2,
            vec!["episodic_digest".to_string(), "causal_digest".to_string()]
        ))
    );
    Ok(())
}

/// R12-ARCH-1070: a cell has no local writer for long-horizon knowledge. The
/// only door into the cell is [`Cell::apply_policy`], whose argument can be
/// built only by [`VerifiedPolicy::verify`] against the centre's shared key;
/// a peer region's signed copy is refused before it can reach the cell and
/// changes neither the served knowledge nor the journal. A centre-signed
/// payload is the one that writes, and the swap names what it reconciled.
///
/// Mutation: in `VerifiedPolicy::verify`, skip the keyed signature comparison
/// so any non-empty signature verifies; the peer-signed payload is accepted
/// and the refusal assertion fails.
#[test]
fn long_horizon_knowledge_is_written_only_by_a_centre_signed_payload() -> Result<()> {
    let mut cell = cell()?;
    cell.apply_policy(knowledge(1, t(0), 0.7, &["rates->fx"], 4)?, t(0))?;
    let applied_before = cell.policy_sequence();
    let entries_before = cell.journal().entries().len();

    // A peer region's copy: addressed to this cell and internally fresh, but
    // signed with the peer's key instead of the centre's. Its three
    // long-horizon items differ from the copy the cell serves, so accepting
    // it would visibly write all three.
    const PEER_KEY: &[u8] = b"a-peer-region-key-not-the-centres";
    let peer_signed =
        knowledge_payload(2, t(60), 0.2, &["rates->fx", "oil->cad"], 9)?.signed(PEER_KEY)?;
    let diverged = cell
        .knowledge_divergence_from(&peer_signed)
        .iter()
        .map(|item| item.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        diverged,
        ["belief_priors", "episodic_digest", "causal_digest"],
        "premise: the peer payload would change all three long-horizon items"
    );

    let refused = VerifiedPolicy::verify(peer_signed, KEY, CELL, t(60))
        .expect_err("a peer-signed knowledge payload was verified as the centre's");
    assert!(
        refused
            .message()
            .contains("does not verify against this cell's key"),
        "{refused}"
    );
    assert_eq!(
        cell.policy_sequence(),
        applied_before,
        "the refused peer payload changed the policy the cell serves"
    );
    assert_eq!(
        cell.journal().entries().len(),
        entries_before,
        "the refused peer payload touched the cell's journal"
    );

    let global = knowledge(2, t(60), 0.2, &["rates->fx", "oil->cad"], 9)?;
    cell.apply_policy(global.clone(), t(60))?;
    assert_eq!(cell.policy_sequence(), Some(2));
    assert!(
        cell.knowledge_divergence_from(global.payload()).is_empty(),
        "after the centre payload the served knowledge still disagrees with it"
    );
    assert_eq!(
        reconciliations(&cell),
        [(
            2,
            1,
            vec![
                "belief_priors".to_string(),
                "episodic_digest".to_string(),
                "causal_digest".to_string()
            ]
        )]
    );
    Ok(())
}

// --- ADR 0155 §11: a belief prior does not enter a cell's confidence --------

mod belief_is_freshness_only {
    use super::{CELL, KEY, t};
    use qip_contracts::capital::CapitalEnvelope;
    use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
    use qip_contracts::policy::{
        BeliefPriors, CausalDigest, EpisodicDigest, OpportunityManifest, PolicyPayload, Slot,
    };
    use qip_contracts::signal::{SignalKind, StrategyId};
    use qip_contracts::venue::{Origin, VenueId, VenueStatus};
    use qip_core::error::Result;
    use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
    use qip_edge::cell::{Cell, CellConfig, Placer, PricingPolicy, WorkReport};
    use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
    use qip_edge::policy::VerifiedPolicy;
    use qip_feature_dag::engine::FeatureEngine;
    use qip_feature_dag::state::MarketState;
    use qip_orderbook::venue::VenueState;
    use qip_strategy::catalogue::FeatureCatalogue;
    use qip_strategy::compile::StrategyCompiler;
    use qip_strategy::ir::{Expr, Rule, StrategySpec};
    use std::collections::BTreeMap;

    const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-tests";

    fn object() -> ObjectId {
        ObjectId::from_string("obj-ACME")
    }

    #[derive(Debug, Default)]
    struct PaperGateway;

    impl Placer for PaperGateway {
        fn is_simulated(&self) -> bool {
            true
        }

        fn place(
            &mut self,
            _order_id: &str,
            _object_id: &ObjectId,
            _venue: &VenueId,
            _side: BookSide,
            _quantity: Decimal,
            _price: Decimal,
            _at: Timestamp,
        ) -> Result<()> {
            Ok(())
        }
    }

    /// A payload every capability slot of which is produced and fresh, so the
    /// degradation table is at its widest, carrying the given knowledge.
    fn payload(prior: f64, definition: &str) -> Result<VerifiedPolicy> {
        let at = t(5);
        let mut payload = PolicyPayload::unproduced(1, CELL, at);
        payload.belief_priors = Slot::produced(
            BeliefPriors {
                priors: BTreeMap::from([("rates".to_string(), prior)]),
            },
            at,
        );
        payload.opportunity_definitions = Slot::produced(
            OpportunityManifest {
                opportunities: BTreeMap::from([("opp-1".to_string(), definition.to_string())]),
            },
            at,
        );
        payload.causal_digest = Slot::produced(
            CausalDigest {
                active_edges: Vec::new(),
            },
            at,
        );
        payload.episodic_digest = Slot::produced(
            EpisodicDigest {
                digest: "d".to_string(),
                episodes: 0,
            },
            at,
        );
        VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, at)
    }

    fn pass(policy: VerifiedPolicy) -> Result<(WorkReport, Cell)> {
        let (report, cell, _) = pass_as(policy, None)?;
        Ok((report, cell))
    }

    /// [`payload`] carrying an `acceptable_builds` set naming `builds`.
    fn payload_naming(builds: &[&str]) -> Result<VerifiedPolicy> {
        let at = t(5);
        let mut payload = payload(0.5, "digest")?.payload().clone();
        payload.acceptable_builds = Slot::produced(
            qip_contracts::policy::BuildSet {
                builds: builds.iter().map(|b| (*b).to_string()).collect(),
            },
            at,
        );
        payload.signature = String::new();
        VerifiedPolicy::verify(payload.signed(KEY)?, KEY, CELL, at)
    }

    fn pass_as(
        policy: VerifiedPolicy,
        identity: Option<&str>,
    ) -> Result<(
        WorkReport,
        Cell,
        std::sync::Arc<qip_observability::metrics::Metrics>,
    )> {
        let venue = VenueId::new("XLON");
        let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
        let mut config = CellConfig::new(CELL, "europe-west2").with_venue(venue.clone());
        if let Some(identity) = identity {
            config = config.with_build_identity(identity)?;
        }
        let metrics =
            std::sync::Arc::new(qip_observability::metrics::Metrics::new("qip-edge-node"));
        let mut cell = Cell::new(config, features)?.with_metrics(std::sync::Arc::clone(&metrics));
        cell.apply_policy(policy, t(5))?;

        let mut book = VenueState::aggregated(object(), venue.clone(), VenueStatus::Open);
        for (index, (side, price, size)) in
            [(BookSide::Bid, "99", "500"), (BookSide::Ask, "101", "400")]
                .iter()
                .enumerate()
        {
            let when = t(index as i64);
            book.apply(&MarketMessage::new(
                object(),
                Origin::new(venue.clone(), "feed-a", 0, index as u64),
                MessageBody::LevelSet {
                    side: *side,
                    price: Decimal::parse(price).expect("a decimal literal"),
                    quantity: Decimal::parse(size).expect("a decimal literal"),
                    order_count: None,
                },
                when,
                when,
            ))?;
        }
        cell.track(book);

        let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
        let spec = StrategySpec::new(StrategyId::new("alpha"), object(), Duration::from_secs(30))
            .with_rule(Rule::new(
                "always",
                SignalKind::Enter,
                Expr::Flag(true),
                Expr::Exact(dec!("10")),
                Expr::Statistic(0.5),
                10,
            ));
        let compiled = compiler.compile(&spec)?;
        let program = compiler.into_program();
        let build = |signature: &str| {
            CapitalEnvelope::new(
                StrategyId::new("alpha"),
                CELL,
                dec!("1000000"),
                dec!("100000"),
                dec!("50000"),
                vec![venue.clone()],
                t(0),
                t(3600),
                "alice@example.com",
                signature,
            )
        };
        let unsigned = build("unsigned")?;
        let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
        let envelope = VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))?;
        cell.deploy_with_pricing(compiled, program, envelope, PricingPolicy::Marketable)?;

        let report = cell.work(t(10), &mut PaperGateway)?;
        Ok((report, cell, metrics))
    }

    #[test]
    fn a_cell_sizes_identically_whatever_belief_priors_and_opportunity_definitions_its_policy_carries()
    -> Result<()> {
        // The failure this prevents: a blend of a centre prior into a cell's
        // conviction or its pass multiplier is arithmetic ADR 0005 says is
        // never assigned, and ADR 0088's belief slot is not built or scored.
        // Two cells whose payloads differ only in those two slots must size
        // the same order.
        let (low, low_cell) = pass(payload(0.05, "digest-a")?)?;
        let (high, high_cell) = pass(payload(0.95, "digest-b")?)?;

        // Premises: both payloads verified and applied, both cells traded, and
        // the slots really do differ, or the equality below proves nothing.
        assert_eq!(low_cell.policy_sequence(), Some(1));
        assert_eq!(high_cell.policy_sequence(), Some(1));
        assert_ne!(
            payload(0.05, "digest-a")?.payload().belief_priors,
            payload(0.95, "digest-b")?.payload().belief_priors
        );
        assert_eq!(low.orders.len(), 1, "premise: the cell trades: {low:?}");
        assert_eq!(high.orders.len(), 1, "premise: the cell trades: {high:?}");

        assert_eq!(low.orders[0].quantity, high.orders[0].quantity);
        assert_eq!(low.orders[0].price, high.orders[0].price);
        assert_eq!(low.signals.len(), high.signals.len());
        assert_eq!(
            low.signals[0].conviction, high.signals[0].conviction,
            "a belief prior reached the conviction the cell journals and sizes on"
        );
        Ok(())
    }

    /// R12-REFLEX-5030, ADR 0155 section 11: the cell consumes the belief
    /// slot — by its freshness, which is the only way any cell reads it. A
    /// payload whose belief slot is unproduced sizes the same signal smaller
    /// than one whose slot is fresh, so the slot is read and its absence
    /// narrows; and the fresh slot's *value* still moves nothing (the test
    /// above). The audit found the equality test alone survives removing the
    /// freshness reading; this one does not. Mutation: map
    /// `PolicyItem::BeliefPriors` to no capability in `PolicyItem::capability`
    /// and the two sizes are equal.
    #[test]
    fn a_cell_reads_the_belief_slot_by_its_freshness_and_its_absence_narrows_the_size() -> Result<()>
    {
        let fresh = payload(0.5, "digest")?;
        let mut stale = fresh.payload().clone();
        stale.belief_priors = Slot::unproduced();
        stale.signature = String::new();
        let stale = VerifiedPolicy::verify(stale.signed(KEY)?, KEY, CELL, t(5))?;
        // Premise: the two payloads differ in the belief slot alone.
        assert!(stale.payload().belief_priors.value().is_none());
        assert!(fresh.payload().belief_priors.value().is_some());

        let (with, _) = pass(fresh)?;
        let (without, _) = pass(stale)?;
        assert_eq!(
            with.orders.len(),
            1,
            "premise: the fresh cell trades: {with:?}"
        );
        assert_eq!(
            without.orders.len(),
            1,
            "premise: the narrowed cell still trades: {without:?}"
        );
        assert!(
            without.orders[0].quantity < with.orders[0].quantity,
            "an unproduced belief slot sized {} against the fresh slot's {}; the cell does not \
             read the slot",
            without.orders[0].quantity,
            with.orders[0].quantity
        );
        Ok(())
    }

    #[test]
    fn a_cell_whose_build_is_absent_from_a_produced_build_set_takes_no_new_exposure_while_an_unproduced_set_changes_nothing()
    -> Result<()> {
        // The failure this prevents: a cell left running a build the centre
        // has stopped accepting keeps sizing new positions until somebody
        // notices. The halt narrows only: it is derived from the applied
        // payload, so a fresh payload naming the build is the release.
        let halted_source = |metrics: &qip_observability::metrics::Metrics| {
            metrics.snapshot().gauge(
                qip_observability::metrics::names::EDGE_HALTED,
                &qip_observability::metrics::labels([
                    ("cell", CELL),
                    ("region", "europe-west2"),
                    ("source", "deployment"),
                ]),
            )
        };

        // Premises: with no set produced the cell trades and reports zero,
        // and a set naming its build changes nothing.
        let (unproduced, _, metrics) = pass_as(payload(0.5, "digest")?, Some("build-a"))?;
        assert_eq!(unproduced.orders.len(), 1, "premise: {unproduced:?}");
        assert!(!unproduced.halted);
        assert_eq!(halted_source(&metrics), Some(0.0));
        let (named, _, _) = pass_as(payload_naming(&["build-a", "build-b"])?, Some("build-a"))?;
        assert_eq!(
            named.orders.len(),
            1,
            "premise: a matching build sizes normally"
        );
        assert_eq!(named.orders[0].quantity, unproduced.orders[0].quantity);

        // Absent from the produced set: halted, nothing sent, refused under
        // its own gate, and charted under source=deployment.
        let (stopped, _, metrics) = pass_as(payload_naming(&["build-b"])?, Some("build-a"))?;
        assert!(stopped.halted, "{stopped:?}");
        assert!(stopped.orders.is_empty());
        assert!(
            stopped
                .refusals
                .iter()
                .any(|(gate, _)| gate == "deployment_halt"),
            "{stopped:?}"
        );
        assert_eq!(halted_source(&metrics), Some(1.0));

        // A cell built without the wire is not halted by the same set and
        // reports no deployment series at all: absent, not zero.
        let (wireless, _, metrics) = pass_as(payload_naming(&["build-b"])?, None)?;
        assert_eq!(wireless.orders.len(), 1, "{wireless:?}");
        assert_eq!(halted_source(&metrics), None);
        Ok(())
    }
}
