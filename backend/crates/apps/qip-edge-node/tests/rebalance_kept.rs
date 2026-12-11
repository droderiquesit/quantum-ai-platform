//! One reader of the peer status keeps the rebalancing tasks (R12-CAPITAL-5067).
//!
//! `PeerStatus::rebalance_new` is consumed by a read. The scheduler once read
//! `port.status()` twice a turn, for the telemetry and for the health body,
//! and each read drained what the other left, so tasks reached a caller that
//! looked at none. The property is that exactly one call in the scheduler
//! reads the status, and that call hands the tasks to the keeper.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

fn scheduler() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/scheduler.rs"))
        .expect("scheduler.rs is readable")
}

#[test]
fn the_scheduler_reads_the_peer_status_once_and_keeps_its_tasks() {
    let source = scheduler();
    let reads = source.matches("port.status()").count();
    assert_eq!(
        reads, 1,
        "the scheduler reads the peer status {reads} times; a second read drains the rebalancing \
         tasks the first one delivered"
    );
    assert!(
        source.contains(".keep(std::mem::take(&mut status.rebalance_new))"),
        "the one read does not hand rebalance_new to the keeper"
    );
    // And the turn journals what it kept, after keeping it. A scan, so it
    // names the one call shape the scheduler uses; the behaviour that call
    // has is proven against a real cell below.
    let keep = source
        .find(".keep(std::mem::take(&mut status.rebalance_new))")
        .expect("the keep call is present");
    let journal = source
        .find("self.rebalance_kept.journal(&mut self.cell, now)")
        .expect("the scheduler's turn does not journal the kept rebalancing tasks");
    assert!(
        journal > keep,
        "the scheduler journals the kept tasks before it keeps this turn's"
    );
}

use qip_contracts::reflex::Decision;
use qip_contracts::venue::VenueId;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Decimal, dec};
use qip_edge::cell::{Cell, CellConfig};
use qip_edge_node::event_fabric::writer::is_outcome;
use qip_edge_node::rebalance_kept::RebalanceKept;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_peer_link::boundary::RebalanceTask;

fn cell() -> Cell {
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(30));
    Cell::new(
        CellConfig::new("americas-1", "us-east4").with_venue(VenueId::new("XNYS")),
        features,
    )
    .expect("a cell assembles")
}

fn task(place: &str, amount: Decimal, sequence: u64) -> RebalanceTask {
    RebalanceTask {
        place: place.to_string(),
        amount,
        opportunity: "opp-usd-eur".to_string(),
        epoch_sequence: sequence,
    }
}

fn raised(cell: &Cell) -> Vec<(u64, String, String, String, u64)> {
    cell.journal()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision {
            Decision::RebalanceTaskRaised {
                place,
                amount,
                opportunity,
                epoch_sequence,
            } => Some((
                entry.sequence,
                place.clone(),
                amount.clone(),
                opportunity.clone(),
                *epoch_sequence,
            )),
            _ => None,
        })
        .collect()
}

/// R12-CAPITAL-5067: inventory drift a closed epoch left becomes a
/// treasury/capital rebalancing task on the cell's own chain, one entry per
/// drifting place, each citing the epoch that closed.
///
/// The failure this prevents is the one the register recorded for weeks:
/// tasks raised by the saga, carried through the port, kept by the node —
/// and then written nowhere, so drift that slowly removes pre-positioned
/// inventory left no fact anybody could act on or audit.
#[test]
fn kept_rebalancing_tasks_become_journal_entries_on_the_cells_chain_citing_their_epoch() {
    let mut cell = cell();
    assert!(
        raised(&cell).is_empty(),
        "the premise is a chain holding no rebalancing task"
    );
    let mut kept = RebalanceKept::new();
    kept.keep(vec![
        task("americas-1/XNYS/ACME", dec!("-4"), 17),
        task("europe-1/XLON/ACME", dec!("2.5"), 17),
    ]);
    assert_eq!(kept.pending(), 2, "the premise is two kept tasks");

    let now = Timestamp::from_secs(1_760_000_000);
    let sequences = kept.journal(&mut cell, now);

    let entries = raised(&cell);
    assert_eq!(
        entries.len(),
        2,
        "one entry per drifting place: {entries:?}"
    );
    assert_eq!(
        entries
            .iter()
            .map(|(sequence, ..)| *sequence)
            .collect::<Vec<_>>(),
        sequences,
        "the sequences answered are not the entries journaled"
    );
    assert_eq!(entries[0].1, "americas-1/XNYS/ACME", "oldest task first");
    assert_eq!(entries[0].2, "-4", "the signed drift is not carried");
    assert_eq!(entries[1].1, "europe-1/XLON/ACME");
    assert_eq!(entries[1].2, "2.5");
    for (_, _, _, opportunity, epoch) in &entries {
        assert_eq!(
            opportunity, "opp-usd-eur",
            "the entry does not cite the opportunity"
        );
        assert_eq!(*epoch, 17, "the entry does not cite the epoch that closed");
    }
    assert_eq!(kept.pending(), 0, "a journaled task is still kept");
    assert_eq!(kept.journaled(), 2);
    assert_eq!(kept.refused(), 0);
    assert!(
        kept.journal(&mut cell, now).is_empty() && raised(&cell).len() == 2,
        "a task was journaled twice"
    );
}

/// A task that names no drift is refused by the cell and counted, never
/// journaled: an entry recording it would read as drift nobody can find.
#[test]
fn a_task_with_no_drift_is_refused_and_counted_rather_than_journaled() {
    let mut cell = cell();
    let mut kept = RebalanceKept::new();
    kept.keep(vec![
        task("americas-1/XNYS/ACME", Decimal::ZERO, 3),
        task("europe-1/XLON/ACME", dec!("1"), 3),
    ]);
    let sequences = kept.journal(&mut cell, Timestamp::from_secs(1_760_000_000));
    assert_eq!(sequences.len(), 1, "the drifting task was not journaled");
    let entries = raised(&cell);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].1, "europe-1/XLON/ACME");
    assert_eq!(kept.refused(), 1, "the refused task was not counted");
    assert_eq!(kept.pending(), 0, "a refused task is kept to be retried");
}

/// The entry is journaled on P2, as ADR 0154 decision 6 says, and never on
/// the P1 outcome row it does not belong to.
#[test]
fn a_rebalancing_task_is_a_p2_entry_and_not_an_outcome() {
    let entry = Decision::RebalanceTaskRaised {
        place: "americas-1/XNYS/ACME".to_string(),
        amount: "-4".to_string(),
        opportunity: "opp-usd-eur".to_string(),
        epoch_sequence: 17,
    };
    assert!(!is_outcome(&entry), "a rebalancing task was put on P1");
    assert_eq!(entry.kind(), "rebalance_task_raised");
}
