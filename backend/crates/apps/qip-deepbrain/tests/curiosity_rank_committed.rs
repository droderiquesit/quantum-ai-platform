//! R12-AMBIENT-3106 on committed configuration: the deep brain's research
//! pass, assembled as `main.rs` assembles it, prices information requests
//! that clear the viability floor and launches each sweep's requests in the
//! Curiosity Engine's order (`rank_acquisitions`, ADR 0712 decision 9).
//!
//! The failure this prevents: every other test of the rank builds its gaps by
//! hand, so a rank that is correct in arithmetic and reached by nothing on a
//! deployed path would pass them all. Here the inputs are the committed
//! ones: `data/datasets/universe.json`, the synthetic arm `node_assembly`
//! builds over it at the committed cycle interval, `PlatformConfig`,
//! `EvolutionConfig`, `ResearchConfig` and `DeepBrainConfig` at their
//! defaults (no committed deployment sets a research or evolution variable),
//! and the discovery desk `main.rs` always attaches, with no catalogued
//! source candidates (`QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH` is set by no
//! environment). Only the wall-clock wait between cycles is shortened; the
//! node's clock still advances by the committed interval.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration tests may unwrap: a panic is the failure report

use qip_core::{Clock, Context, Duration, ManualClock, Timestamp};
use qip_deepbrain::config::DeepBrainConfig;
use qip_deepbrain::discovery::{DiscoveryConfig, DiscoveryDesk, SCOUT_QUEUE};
use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
use qip_deepbrain::node::{self, Loops};
use qip_deepbrain::research::{MIN_VIABLE_BP, ResearchConfig, ResearchLoop, ScoutRequest};
use qip_deepbrain::status::NodeStatus;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_storage::{ChainArchive, MemoryKeyValueStore};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Sweeps enough for several to launch more than one request; measured
/// 2026-11-29 on this configuration: 40 sweeps launched 50 requests, and the
/// first sweep launched four.
const CYCLES: u64 = 40;

/// Each sweep's launches, in the order `launch_ranked` made them.
fn committed_sweeps() -> Vec<Vec<ScoutRequest>> {
    committed_run().0
}

/// The same run, and what the discovery desk's scout queue held when the
/// node stopped.
fn committed_run() -> (Vec<Vec<ScoutRequest>>, Vec<ScoutRequest>) {
    // After every record in the committed catalogue was knowable.
    let start = Timestamp::from_secs(1_796_000_000);
    let manual = Arc::new(ManualClock::new(start));
    let clock: Arc<dyn Clock> = manual.clone();
    let path = repository_root().join("data/datasets/universe.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let catalogue = qip_financial::catalogue::load(&text, start).expect("the catalogue loads");
    let coverage = qip_expansion::detectors::coverage_universe(&catalogue.universe);
    let config = PlatformConfig::default();
    let seed = config.seed;
    let interval = DeepBrainConfig::default().cycle_interval;
    let (universe, arm) = qip_deepbrain::reference::node_assembly(
        catalogue.universe,
        false,
        false,
        seed,
        interval,
        start,
    )
    .expect("the node assembles its universe");
    let mut platform = Platform::new(
        config,
        Context::new(clock.clone(), seed),
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles");
    let mut engine = EvolutionEngine::over_synthetic(
        EvolutionConfig::default(),
        arm.expect("no tape and no replay: the synthetic arm is built"),
        seed,
        start,
    )
    .expect("the engine assembles")
    .with_discovery(DiscoveryDesk::new(
        DiscoveryConfig::from_lookup(&|_| None).expect("the default discovery configuration"),
        Vec::new(),
    ));
    let mut research =
        ResearchLoop::new(ResearchConfig::default(), coverage).expect("the loop assembles");
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(CYCLES),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start).expect("roster");
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start,
    )));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default())).expect("archive");
    let mut sweeps = Vec::new();
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        Some(&mut engine),
        Loops {
            research: Some(&mut research),
            ..Loops::default()
        },
        |outcome| {
            if let Some(round) = &outcome.research {
                sweeps.push(round.scouted.clone());
            }
            manual.advance(interval);
        },
    )
    .expect("the node runs");
    let queued = engine
        .discovery_desk()
        .expect("the engine holds the desk it was given")
        .scout_queue()
        .cloned()
        .collect();
    (sweeps, queued)
}

fn repository_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("the crate is four levels below the repository root")
        .to_path_buf()
}

/// Every request a committed sweep launches cleared `MIN_VIABLE_BP` at its
/// launch rank, and each sweep's launches run highest rank first, ties by
/// request id — the order `rank_acquisitions` states. Premise: some sweep
/// launched two requests of different rank, so the order was exercised and
/// not satisfied by a sweep of one.
///
/// Mutations: launch in reverse rank order in `launch_ranked`; admit a
/// candidate below the floor in `cheapest_viable`; each fails here.
#[test]
fn on_committed_configuration_every_launched_request_clears_the_floor_and_launches_in_rank_order() {
    let sweeps = committed_sweeps();
    assert_eq!(
        sweeps.len() as u64,
        CYCLES,
        "premise: research swept every cycle"
    );
    assert!(
        sweeps.iter().any(|launched| {
            launched.len() >= 2 && launched.windows(2).any(|w| w[0].rank_bp != w[1].rank_bp)
        }),
        "premise: no sweep launched two requests of different rank: {:?}",
        sweeps.iter().map(Vec::len).collect::<Vec<_>>()
    );
    for (index, launched) in sweeps.iter().enumerate() {
        for scout in launched {
            assert!(
                scout.rank_bp >= MIN_VIABLE_BP,
                "sweep {index} launched {} at rank {} below the {MIN_VIABLE_BP} bp floor",
                scout.request_id,
                scout.rank_bp
            );
        }
        for pair in launched.windows(2) {
            let in_order = pair[0].rank_bp > pair[1].rank_bp
                || (pair[0].rank_bp == pair[1].rank_bp && pair[0].request_id < pair[1].request_id);
            assert!(
                in_order,
                "sweep {index} launched {} ({}) before {} ({}), against the rank",
                pair[0].request_id, pair[0].rank_bp, pair[1].request_id, pair[1].rank_bp
            );
        }
    }
}

/// R12-AMBIENT-9033 at the node seam: every new-source request a committed
/// sweep launches is in the discovery desk's scout queue when the node
/// stops, in the order the sweeps launched them, which within a sweep is the
/// Curiosity Engine's rank.
///
/// The failure this prevents: `DiscoveryDesk::hand_off` and the rank were
/// each tested by hand, and the one line that joins them,
/// `desk.hand_off(&to_desk)` in `node::run_research`, was tested by nothing:
/// deleted, every request was still ranked, launched and journaled, and the
/// scout was handed none of them.
///
/// What this does not show: a pass reading the queue. No committed
/// environment sets the discovery cadence (`DiscoveryConfig::from_lookup`
/// with nothing set, as here), so the queue is filled and never drained.
/// That is also why the expected queue below is exact: nothing took from it.
///
/// Mutations: delete `desk.hand_off(&to_desk)` in `node.rs` (the queue is
/// empty); hand off `round.scouted` reversed (the order assertion fails).
#[test]
fn on_committed_configuration_every_launched_new_source_request_reaches_the_scout_queue_in_launch_order()
 {
    let (sweeps, queued) = committed_run();
    let handed: Vec<ScoutRequest> = sweeps
        .iter()
        .flat_map(|launched| qip_deepbrain::acquisition_dispatch::dispatch(launched).0)
        .collect();
    assert!(
        handed.len() >= 2,
        "premise: the committed run launched {} new-source request(s); two are needed for an order",
        handed.len()
    );
    assert!(
        sweeps.iter().any(|launched| {
            let to_desk = qip_deepbrain::acquisition_dispatch::dispatch(launched).0;
            to_desk.windows(2).any(|w| w[0].rank_bp > w[1].rank_bp)
        }),
        "premise: no sweep handed the desk two requests of different rank"
    );
    assert!(
        handed.iter().all(|scout| !scout.entities.is_empty()),
        "premise: every job names what to look for"
    );
    // The queue is bounded: it holds the newest `SCOUT_QUEUE` jobs.
    let kept = handed.len().min(SCOUT_QUEUE);
    let expected = &handed[handed.len() - kept..];
    assert_eq!(
        queued.iter().map(|s| &s.request_id).collect::<Vec<_>>(),
        expected.iter().map(|s| &s.request_id).collect::<Vec<_>>(),
        "the scout queue is not the launched requests in launch order"
    );
    assert_eq!(queued, expected);
}
