//! R12-RES-8026 on the node's own assembly: the cell `qip-edge-node` builds
//! carries a degradation envelope for every input it reads, and a
//! configuration that leaves an input with no usable envelope does not become
//! a node.
//!
//! The failure this prevents: the envelope was proven on `Cell::new` in
//! `qip-edge`'s own tests, and nothing showed the cell the binary assembles
//! is one. `qip_edge_node::assemble_with_risk` adds inputs of its own — it
//! arms venue health, which adds the venue-session row — so a cell built in
//! `qip-edge`'s tests is not the cell a node runs. The configuration the
//! binary hands the assembly is `qip_edge_node::cell_configuration`, which
//! `main.rs` calls and this file calls too, so the cell asserted on here is
//! the cell the binary builds.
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

/// The configuration the binary runs: `qip_edge_node::cell_configuration`,
/// the function `main.rs::cell_configuration` calls, for one venue with no
/// stated quote limits. Not a replica: until 2026-11-29 this built a copy of
/// the binary's chain, so reverting the binary's heartbeat bound to the bare
/// wire passed this file.
fn node_config() -> CellConfig {
    qip_edge_node::cell_configuration(
        "london-1",
        "europe-west2",
        &[VenueId::new("XLON")],
        &qip_edge_node::quote_limits::VenueQuoteLimits::default(),
    )
    .expect("the node's configuration assembles")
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
    // The inputs the node's committed cell reads, written out: compared with
    // the rows the assembled cell holds, so an input the node stops arming or
    // starts arming changes this list or fails. (Until 2026-11-29 this
    // compared the rows with `dependencies_of` on the same configuration,
    // which `DegradationEnvelope::new` already makes equal.)
    let expected: BTreeSet<Capability> = [
        Capability::Ingestion,
        Capability::CausalGraph,
        Capability::EpisodicMemory,
        Capability::BeliefState,
        Capability::Fabric,
        Capability::Feed,
        Capability::Clock,
        Capability::Ledger,
        Capability::Custody,
        Capability::VenueSession,
        // The pass reconciles the drop copy every pass (round 9).
        Capability::DropCopy,
    ]
    .into_iter()
    .collect();
    assert_eq!(
        envelope.rows().keys().copied().collect::<BTreeSet<_>>(),
        expected,
        "the node's assembled cell does not hold a row for exactly the inputs it arms"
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

/// R12-RES-8026: the ledger row's duration is the bound the node's spool
/// gauge halts on, read from the two functions the binary builds them with —
/// `qip_edge_node::cell_configuration` for the cell and
/// `qip_edge_node::spool_gauge` for the gauge — so the two cannot drift.
/// Until 2026-11-29 only `main.rs` handed the bound to the gauge, and no test
/// read that call. Premise: the row states a duration.
///
/// Mutation: give `spool_gauge` a bound other than `HEARTBEAT_BOUND`; this
/// fails.
#[test]
fn the_ledger_rows_duration_is_the_bound_the_nodes_spool_gauge_halts_on() {
    let node = assembled(node_config()).expect("the node assembles");
    let row = node
        .cell
        .degradation_envelope()
        .row(Capability::Ledger)
        .expect("a ledger row");
    let stated = row
        .bound
        .duration()
        .expect("premise: the ledger row states a duration");
    let thresholds = qip_edge_node::event_fabric::pressure::Thresholds::new(
        1 << 30,
        qip_core::dec!("0.5"),
        qip_core::dec!("0.9"),
    )
    .expect("thresholds");
    let (gauge, _spool, _drain) =
        qip_edge_node::spool_gauge(thresholds, Arc::new(SystemClock)).expect("the gauge builds");
    assert_eq!(
        stated,
        gauge.bound(),
        "the ledger row states {stated:?} and the node's gauge halts at {:?}",
        gauge.bound()
    );
}

/// Whether `needle` occurs in code rather than in a comment: on a line whose
/// part before any `//` holds it, neither preceded nor followed by a
/// character that would make it part of a longer name or path. The same
/// check `net_edge_armed.rs` makes of the cell's configuration call.
fn in_code(source: &str, needle: &str) -> bool {
    let continues = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':';
    source.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        code.match_indices(needle).any(|(at, _)| {
            let before = code[..at].chars().next_back().is_none_or(|c| !continues(c));
            let after = code[at + needle.len()..]
                .chars()
                .next()
                .is_none_or(|c| !continues(c) || needle.ends_with('('));
            before && after
        })
    })
}

/// R12-RES-8026: the binary builds its spool gauge through
/// `qip_edge_node::spool_gauge`, the function the test above reads the bound
/// from, and names `PressureGauge` nowhere in code. Without this the test
/// above held only the library: reverting `main.rs::run` to
/// `PressureGauge::new(thresholds, clock, Duration::from_secs(5))` passed
/// every suite while the ledger row stated 2 s and the deployed gauge halted
/// at 5 s. The second half is not a substring check on the call: any code
/// mention of the type — a direct constructor, an import, an alias — fails,
/// because the only gauge the binary may hold is the one `spool_gauge`
/// returns. Comments are ignored in both halves, so a comment quoting the
/// call satisfies neither.
///
/// Mutation: revert the call to `PressureGauge::new(.., from_secs(5))`, or
/// alias the type and leave the old call in a comment; this fails.
#[test]
fn the_binary_builds_its_spool_gauge_through_the_function_the_bound_is_read_from() {
    let main = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"),
    )
    .expect("main.rs");
    assert!(
        in_code(&main, "qip_edge_node::spool_gauge("),
        "main.rs no longer builds its gauge through qip_edge_node::spool_gauge"
    );
    let direct: Vec<&str> = main
        .lines()
        .filter(|line| {
            line.split("//")
                .next()
                .unwrap_or("")
                .contains("PressureGauge")
        })
        .collect();
    assert!(
        direct.is_empty(),
        "main.rs names PressureGauge in code, so its gauge's bound is not the ledger row's: {direct:?}"
    );
}
