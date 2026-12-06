//! Custody's freshness on the node's own pass (ADR 0242, R12-RES-7099).
//!
//! `qip-edge`'s `journal_pressure` suite proves a cell sizes by a custody
//! reading it is handed. What it cannot see is whether anything on the node
//! produces one: until the pass fed the venue's statement to the cell, no row
//! was ever recorded on a running node and custody read as nothing at all.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::degradation::{Capability, Freshness};
use qip_contracts::venue::VenueId;
use qip_core::SystemClock;
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_edge::cell::CellConfig;
use qip_edge_node::allocation::RegionCapital;
use qip_edge_node::feed::SimulatedFeed;
use qip_edge_node::gateway::SimulatedGateway;
use qip_edge_node::pass::{PassStats, arm_custody_watch, run_pass};
use qip_edge_node::{NodeAssembly, assemble};
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use std::sync::Arc;

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn venue() -> VenueId {
    VenueId::new("XLON")
}

fn node(config: CellConfig) -> Result<(NodeAssembly, SimulatedGateway, SimulatedFeed)> {
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let allocation = RegionCapital::read(Some("1000000000"))?;
    let mut node = assemble(config, features, Arc::new(SystemClock), allocation, None)?;
    let gateway = SimulatedGateway::new(venue(), 7, t(0))?;
    let feed = SimulatedFeed::new(venue());
    feed.attach(&mut node.cell)?;
    Ok((node, gateway, feed))
}

fn custody(node: &NodeAssembly, secs: i64) -> Option<Freshness> {
    node.cell.narrowing(t(secs)).observed(Capability::Custody)
}

#[test]
fn a_node_armed_for_custody_reads_it_from_the_venues_statement_and_ages_it_when_the_venue_goes_quiet()
-> Result<()> {
    let config =
        arm_custody_watch(CellConfig::new("london-1", "europe-west2").with_venue(venue()))?;
    let (mut node, mut gateway, mut feed) = node(config)?;

    // Premise: before the venue has stated anything the reading is
    // unavailable, not absent: a watch with no statement is a finding.
    assert_eq!(
        custody(&node, 10),
        Some(Freshness::Unavailable),
        "a cell armed for custody read nothing before any statement"
    );

    let mut stats = PassStats::default();
    run_pass(
        &mut node.cell,
        &mut gateway,
        &mut feed,
        None,
        &mut stats,
        t(10),
    )?;
    assert_eq!(
        custody(&node, 10),
        Some(Freshness::Fresh),
        "a pass did not hand the cell the venue's custody statement"
    );
    // One pass interval is one statement period: three late is past two
    // periods (stale), five is past four (unavailable), and no pass ran in
    // between to state anything.
    assert_eq!(custody(&node, 13), Some(Freshness::Stale));
    assert_eq!(custody(&node, 15), Some(Freshness::Unavailable));

    // And a later pass restores it: the reading is the newest statement.
    run_pass(
        &mut node.cell,
        &mut gateway,
        &mut feed,
        None,
        &mut stats,
        t(16),
    )?;
    assert_eq!(custody(&node, 16), Some(Freshness::Fresh));
    Ok(())
}

#[test]
fn a_node_not_armed_for_custody_records_no_custody_row() -> Result<()> {
    let config = CellConfig::new("london-1", "europe-west2").with_venue(venue());
    let (mut node, mut gateway, mut feed) = node(config)?;
    let mut stats = PassStats::default();
    run_pass(
        &mut node.cell,
        &mut gateway,
        &mut feed,
        None,
        &mut stats,
        t(10),
    )?;
    assert_eq!(
        custody(&node, 10),
        None,
        "a cell that was not armed recorded a custody row"
    );
    Ok(())
}

fn pass_at(
    node: &mut NodeAssembly,
    gateway: &mut SimulatedGateway,
    feed: &mut SimulatedFeed,
    stats: &mut PassStats,
    secs: i64,
) -> Result<()> {
    run_pass(&mut node.cell, gateway, feed, None, stats, t(secs))?;
    Ok(())
}

/// R12-RES-7099. The node used to state custody unconditionally on every
/// pass, so the narrowing read fresh on any pass that sized and could never
/// fire; the test above ages custody only by running no pass, which a running
/// node never does. Here passes keep running every second while the venue is
/// silenced, and sizing narrows by 0.75 then 0.5 as ADR 0242 states.
#[test]
fn a_node_that_keeps_running_passes_narrows_sizing_when_the_venue_stops_stating_custody()
-> Result<()> {
    use qip_core::{Decimal, dec};
    let config =
        arm_custody_watch(CellConfig::new("london-1", "europe-west2").with_venue(venue()))?;
    let (mut node, mut gateway, mut feed) = node(config)?;
    let mut stats = PassStats::default();
    let row = |node: &NodeAssembly, secs: i64| -> Decimal {
        node.cell
            .narrowing(t(secs))
            .dependency_row_multiplier(Capability::Custody)
    };

    pass_at(&mut node, &mut gateway, &mut feed, &mut stats, 10)?;
    assert_eq!(custody(&node, 10), Some(Freshness::Fresh), "premise");
    assert_eq!(
        row(&node, 10),
        dec!("1"),
        "premise: a stating venue does not narrow"
    );

    gateway.silence_custody(true);
    for secs in 11..=15 {
        pass_at(&mut node, &mut gateway, &mut feed, &mut stats, secs)?;
    }
    assert_eq!(custody(&node, 13), Some(Freshness::Stale));
    assert_eq!(
        row(&node, 13),
        dec!("0.75"),
        "stale custody did not narrow to 0.75"
    );
    assert_eq!(custody(&node, 15), Some(Freshness::Unavailable));
    assert_eq!(
        row(&node, 15),
        dec!("0.5"),
        "unavailable custody did not narrow to 0.5"
    );

    gateway.silence_custody(false);
    pass_at(&mut node, &mut gateway, &mut feed, &mut stats, 16)?;
    assert_eq!(
        row(&node, 16),
        dec!("1"),
        "a venue that states again restores sizing"
    );
    Ok(())
}

/// R12-RES-7099. The operator raises the flag by creating a file whose name
/// is written in the game day and in the node's template, not by importing a
/// Rust constant. The unit tests in `control.rs` build the path from
/// `CUSTODY_SILENCE_FILE` itself, so renaming the constant moved the test and
/// the code together and passed while every operator's `touch custody-silence`
/// stopped silencing custody. This test names the file as the operator does.
#[test]
fn the_flag_beside_the_halt_flag_is_the_file_named_custody_silence() {
    use qip_edge_node::control::CustodySilenceFlag;
    let dir = std::env::temp_dir().join(format!("qip-custody-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let flag = CustodySilenceFlag::beside(&dir.join("engaged")).expect("a halt flag has a parent");

    assert!(
        !flag.read(),
        "premise: with the mount present and no file, custody is not silenced"
    );
    std::fs::write(dir.join("custody-silence"), b"").unwrap();
    assert!(
        flag.read(),
        "a file named custody-silence beside the halt flag did not silence custody"
    );
    std::fs::remove_file(dir.join("custody-silence")).unwrap();
    assert!(!flag.read(), "removing the file did not lower the flag");
    let _ = std::fs::remove_dir_all(&dir);
}
