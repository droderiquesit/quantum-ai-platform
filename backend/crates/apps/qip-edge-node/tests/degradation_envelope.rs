//! R12-RES-8026 on the node's own assembly: the cell `qip-edge-node` builds
//! carries a degradation envelope for every input it reads, and a
//! configuration that leaves an input with no usable envelope does not become
//! a node.
//!
//! The failure this prevents: the envelope was proven on `Cell::new` in
//! `qip-edge`'s own tests, and nothing showed the cell the binary assembles
//! is one. `qip_edge_node::assemble_with_risk` adds inputs of its own — it
//! arms venue health, which adds the venue-session row — so a cell built in
//! `qip-edge`'s tests is not the cell a node runs. `main.rs`'s
//! `cell_configuration` arms the journal wire and the custody watch before it
//! calls the assembly; it is a binary function no test can call, so this file
//! arms the same two the same way (`with_journal_heartbeat(HEARTBEAT_BOUND)`,
//! `pass::arm_custody_watch`) and asserts the outcome on the assembled cell.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::degradation::Capability;
use qip_contracts::venue::VenueId;
use qip_core::{Duration, SystemClock};
use qip_edge::cell::CellConfig;
use qip_edge::degradation::{DegradationEnvelope, FreshnessBound};
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::{NodeAssembly, assemble};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_routing::health::HealthPolicy;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The configuration `main.rs::cell_configuration` hands the assembly, in the
/// parts that decide which inputs the cell reads: its venue, the journal
/// wire, and the custody watch.
fn node_config() -> CellConfig {
    let config = CellConfig::new("london-1", "europe-west2")
        .with_venue(VenueId::new("XLON"))
        .with_journal_heartbeat(qip_edge_node::event_fabric::pressure::HEARTBEAT_BOUND)
        .expect("the heartbeat bound is positive");
    qip_edge_node::pass::arm_custody_watch(config).expect("the pass interval is positive")
}

fn assembled(config: CellConfig) -> qip_core::Result<NodeAssembly> {
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    assemble(config, features, Arc::new(SystemClock), allocation, None)
}

/// The assembled cell's table has one row per input the assembled cell's own
/// configuration reads — the configuration after the assembly armed venue
/// health, not the one handed in — and that includes the three the node adds
/// or arms: the ledger (journal wire), custody (custody watch) and the venue
/// session (venue health). Premise: the configuration handed in does not hold
/// venue health, so the session row is the assembly's doing.
///
/// Mutation: delete the `with_venue_health` line in `assemble_with_risk` —
/// the session row is absent and the assertion naming it fires.
#[test]
fn the_cell_a_node_assembles_carries_an_envelope_row_for_every_input_it_reads() {
    let handed_in = node_config();
    assert!(
        !DegradationEnvelope::dependencies_of(&handed_in).contains(&Capability::VenueSession),
        "premise: the session row is not in the configuration handed to the assembly"
    );
    let node = assembled(handed_in).expect("the node assembles");
    let envelope = node.cell.degradation_envelope();
    let declared = DegradationEnvelope::dependencies_of(node.cell.config());
    assert_eq!(
        envelope.rows().keys().copied().collect::<BTreeSet<_>>(),
        declared,
        "the assembled cell's table and its own dependencies disagree"
    );
    let period = Duration::from_millis(
        i64::try_from(qip_edge_node::outbox::PASS_INTERVAL.as_millis()).expect("fits"),
    );
    for (capability, bound) in [
        // The ledger row states the heartbeat bound the node's gauge judges
        // the spool by: two seconds, written here rather than read from
        // `HEARTBEAT_BOUND`, so changing the node's bound without the
        // envelope noticing — or the row losing its duration — fails here.
        (
            Capability::Ledger,
            FreshnessBound::SpoolHeartbeat(Duration::from_secs(2)),
        ),
        // The node arms the custody watch at the pass interval, so custody
        // ages in statement periods: stale past two, unavailable past four
        // (ADR 0242), not "someone else's reading".
        (
            Capability::Custody,
            FreshnessBound::StatementPeriods {
                stale_after: period * 2,
                unavailable_after: period * 4,
            },
        ),
        (
            Capability::VenueSession,
            FreshnessBound::Quarantine(HealthPolicy::default().quarantine_for),
        ),
    ] {
        assert_eq!(
            envelope.row(capability).map(|row| row.bound),
            Some(bound),
            "the node's cell has no {} row with the bound the node armed",
            capability.as_str()
        );
    }
}

/// A node configured so an input has no usable envelope is refused at
/// assembly, through the node's own entry point: a zero staleness bound
/// leaves the feed row a bound under which nothing is ever fresh. Premise:
/// the same configuration with its default bound assembles.
///
/// Mutation: delete the `duration <= Duration::ZERO` refusal in
/// `qip_edge::degradation::DegradationEnvelope::new` — the node assembles and
/// `expect_err` fires.
#[test]
fn a_node_whose_configuration_leaves_an_input_without_an_envelope_does_not_assemble() {
    assert!(
        assembled(node_config()).is_ok(),
        "premise: the node assembles"
    );
    let mut config = node_config();
    config.max_staleness = Duration::ZERO;
    let Err(error) = assembled(config) else {
        panic!("a node with a zero feed bound assembled");
    };
    assert!(
        error.message().contains("freshness bound of 0 ms"),
        "the refusal is not the envelope's: {}",
        error.message()
    );
}
