//! The durable tick-lake replay path for `qip-edge-node replay <lake-dir>`
//! (R12-TICK-9006; owner decision 13 of 2026-11-29).
//!
//! Retained history is a filesystem lake a prior `qip-edge-node` process
//! sealed on the simulated feed. This module reads that lake back through
//! `qip_storage::lake_history` and drives [`run_replay_pass`] over a fresh
//! cell and a fresh simulated venue, with [`ReplayFeed`] as the only market
//! view. It opens no venue feed: the only feed it constructs is the replay
//! feed over the recorded ticks.
//!
//! # What it refuses
//!
//! * **A memory lake.** A memory lake has no directory and no retained
//!   history; [`read_durable_lake`] accepts only a filesystem directory, and
//!   the binary refuses a configuration whose storage target is memory
//!   before it looks at the directory. Memory is not a weaker form of the
//!   retained history, it is no history at all.
//! * **An empty lake.** A missing directory, a directory holding no market
//!   segment, a lake whose segments are all under an entitlement this
//!   replay is not granted, and a lake whose manifest holds no decodable
//!   tick are each refused by name. A successful exit over nothing would
//!   prove nothing.
//! * **A partial read.** A lake with withheld segments, an unparsed line or
//!   a failed checksum is refused rather than replayed over a cut history.
//!
//! The replay itself reads one pass per distinct tick capture instant, in
//! time order, and runs the same `run_replay_pass` the live node's pass path
//! shares with the spool replay. Every pass's outcome is rendered whole,
//! and the resulting journal entries and tail digest are returned so a
//! caller can compare them with the session that sealed the lake.

use crate::feed::{ReplayFeed, SIMULATED_DATASET};
use crate::gateway::SimulatedGateway;
use crate::pass::{PassOutcome, PassStats, run_replay_pass};
use crate::reprice::Requoter;
use qip_contracts::message::MarketMessage;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::hash::sha256_hex;
use qip_core::{ManualClock, Timestamp};
use qip_edge::cell::Cell;
use qip_edge::journal::{Decision, Journal};
use qip_storage::FileBlobStore;
use qip_storage::lake::Lake;
use qip_storage::lake_history::HistoryQuery;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The most market segments one replay will pin and read.
pub const MAX_SEGMENTS: usize = 10_000;
/// The most ticks one replay will hold and publish.
pub const MAX_TICKS: usize = 2_000_000;
/// The manifest name a replay pins the history under. It is metadata, not a
/// market segment: the sealed history it names is read-only to this path.
pub const REPLAY_MANIFEST: &str = "edge-lake-replay";

/// What one durable lake read found: the passes in time order, each with the
/// ticks recorded at that capture instant.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeReplayHistory {
    /// The filesystem root the lake was read from (the store root holding
    /// `lake/class=market/...`).
    pub root: PathBuf,
    /// Ticks grouped by the pass instant that captured them.
    pub passes: BTreeMap<Timestamp, Vec<MarketMessage>>,
    /// Every tick read, including any whose capture instant shares a pass.
    pub tick_count: usize,
    /// Market segments selected by the read.
    pub segments: usize,
}

impl LakeReplayHistory {
    /// The first pass instant, if the lake holds any tick.
    pub fn first_instant(&self) -> Option<Timestamp> {
        self.passes.keys().next().copied()
    }

    /// How many passes hold at least one tick.
    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }
}

/// What replaying a lake history did.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeReplayReport {
    /// Passes handed to `run_replay_pass`.
    pub passes: u64,
    /// Passes the cell was halted on.
    pub halted_passes: u64,
    /// Ticks published through the replay feed.
    pub ticks: usize,
    /// Every pass outcome rendered whole, in pass order.
    pub reports: Vec<String>,
    /// SHA-256 of the rendered reports joined by newlines.
    pub reports_digest: String,
    /// Journal entries the replayed cell ended with, rendered.
    pub journal: Vec<String>,
    /// The journal's chain tail: the last entry's digest, or genesis.
    pub journal_tail: String,
    /// How many journal entries were compared/recorded.
    pub journal_entries: u64,
    /// Fills among the journal entries.
    pub fills: u64,
    /// Running pass totals.
    pub stats: PassStats,
}

impl LakeReplayReport {
    /// One operator line naming what was replayed.
    pub fn describe(&self) -> String {
        format!(
            "lake replay: {} pass(es) ({} halted) over {} tick(s), {} journal entries ({} fills), \
             reports {}, chain tail {}: REPLAYED",
            self.passes,
            self.halted_passes,
            self.ticks,
            self.journal_entries,
            self.fills,
            self.reports_digest,
            self.journal_tail
        )
    }
}

/// Whether `path` should be handled as a lake replay rather than a recorded
/// spool replay.
///
/// A spool directory holds `SegmentLog` files (`segment.<offset>`) or its
/// `manifest` directory; a directory without those is a lake candidate, and
/// a missing path or a non-directory is refused by the lake reader by name.
/// This keeps `qip-edge-node replay <spool-dir>` working for the recorded
/// spool path while making `qip-edge-node replay <lake-dir>` the lake path.
pub fn is_lake_directory(path: &Path) -> bool {
    if !path.exists() || !path.is_dir() {
        return true;
    }
    if find_lake_root(path).is_some() {
        return true;
    }
    let has_spool = std::fs::read_dir(path)
        .map(|entries| {
            entries.flatten().any(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name == "manifest" || name.starts_with("segment.")
            })
        })
        .unwrap_or(false);
    !has_spool
}

/// Find the FileBlobStore root holding `lake/class=market/...` under `dir`.
///
/// Accepts the usual filesystem layouts: the store root itself (holding
/// `lake/...`), a node storage root whose `lake` namespace holds another
/// `lake/` prefix (because `Partition::prefix` starts with `lake/`), or the
/// directory that actually contains `class=market` entries inside a `lake`
/// directory. Returns `None` when no market path exists.
fn find_lake_root(dir: &Path) -> Option<PathBuf> {
    if dir.join("lake/class=market").is_dir() {
        return Some(dir.to_path_buf());
    }
    if dir.join("lake/lake/class=market").is_dir() {
        return Some(dir.join("lake"));
    }
    if dir.file_name().is_some_and(|name| name == "lake") && dir.join("class=market").is_dir() {
        if let Some(parent) = dir.parent() {
            return Some(parent.to_path_buf());
        }
    }
    None
}

/// Locate the durable lake root under `path`, refusing a missing, non-dir,
/// or empty lake by name.
pub fn resolve_durable_lake(path: &Path) -> Result<PathBuf> {
    if !path.exists() {
        return Err(Error::not_found(format!(
            "no lake at {}; `replay <lake-dir>` reads the filesystem lake a prior \
             qip-edge-node process sealed and does not create one",
            path.display()
        )));
    }
    if !path.is_dir() {
        return Err(Error::invalid(format!(
            "{} is not a directory; `replay <lake-dir>` takes the lake directory, not a file",
            path.display()
        )));
    }
    find_lake_root(path).ok_or_else(|| {
        Error::invalid(format!(
            "the lake at {} holds no market segment under lake/class=market/ (empty lake); \
             replay refuses an empty lake",
            path.display()
        ))
    })
}

/// Read and pin the market history from a durable filesystem lake.
///
/// Only the simulated feed's own dataset is granted: the shipped node seals
/// the simulated venue's depth under [`SIMULATED_DATASET`], and an
/// entitlement this replay is not granted is refused rather than silently
/// dropped. Every segment is checksum-verified by `qip_storage::lake`, and a
/// line that does not decode is refused. Ticks are grouped by the pass
/// instant the live feed stamped on them (`message.capture_time`).
pub fn read_durable_lake(path: &Path) -> Result<LakeReplayHistory> {
    let root = resolve_durable_lake(path)?;
    let store = FileBlobStore::open(&root)?;
    let lake = Lake::new(&store);
    let granted: BTreeSet<String> = BTreeSet::from([SIMULATED_DATASET.to_string()]);
    let query = HistoryQuery {
        from_date: "0001-01-01".to_string(),
        to_date: "9999-12-31".to_string(),
        venues: BTreeSet::new(),
        instruments: BTreeSet::new(),
        granted: granted.clone(),
        max_segments: MAX_SEGMENTS,
        max_ticks: MAX_TICKS,
    };
    let listing = lake.list_market_history(&query)?;
    if !listing.withheld.is_empty() {
        return Err(Error::denied(format!(
            "the lake at {} holds {} market segment(s) under an entitlement this replay is not \
             granted; refusing to replay a partial history",
            root.display(),
            listing.withheld.len()
        )));
    }
    if listing.segments.is_empty() {
        return Err(Error::invalid(format!(
            "the lake at {} holds no market segment under lake/class=market/ (empty lake); \
             replay refuses an empty lake",
            root.display()
        )));
    }
    let segments = listing.segments.len();
    lake.pin_market_history(REPLAY_MANIFEST, &query)?;
    let history = lake.read_market_history(REPLAY_MANIFEST, &granted, MAX_TICKS)?;
    if !history.withheld.is_empty() {
        return Err(Error::denied(format!(
            "the lake at {} withheld {} segment(s) from this replay; refusing a partial history",
            root.display(),
            history.withheld.len()
        )));
    }
    if history.unparsed > 0 {
        return Err(Error::schema(format!(
            "the lake at {} holds {} line(s) that decode as no retained tick; refusing to replay \
             a history with unreadable lines",
            root.display(),
            history.unparsed
        )));
    }
    if history.ticks.is_empty() {
        return Err(Error::invalid(format!(
            "the lake at {} holds no tick (empty lake); replay refuses an empty lake",
            root.display()
        )));
    }
    let tick_count = history.ticks.len();
    let mut passes: BTreeMap<Timestamp, Vec<MarketMessage>> = BTreeMap::new();
    for tick in history.ticks {
        passes
            .entry(tick.message.capture_time)
            .or_default()
            .push(tick.message);
    }
    Ok(LakeReplayHistory {
        root,
        passes,
        tick_count,
        segments,
    })
}

/// Render one pass outcome whole for comparison and the operator report.
///
/// Same shape as the lake replay test's original-session renderer: report,
/// requotes and breaks on a ran pass; fills on a halted one. The feed's own
/// tally is omitted because the live feed's tracked-instrument count and the
/// replay's ticked count are not a decision.
pub fn describe_pass_outcome(outcome: &PassOutcome) -> String {
    match outcome {
        PassOutcome::Ran {
            report,
            requotes,
            breaks,
            ..
        } => format!("ran {report:?} requotes {requotes:?} breaks {breaks:?}"),
        PassOutcome::Halted { fills, .. } => format!("halted fills {fills:?}"),
    }
}

/// Replay `history` through a fresh cell, fresh simulated venue and
/// [`ReplayFeed`], recording each pass report, the cell's journal and its
/// chain tail.
///
/// The caller builds the cell and simulated gateway from the same
/// configuration the original node ran under (so the matching engine starts
/// with the same tape, seed and settlement terms); this function constructs
/// only the replay feed over the recorded ticks and makes no other venue
/// feed. `clock` is the manual clock the fresh cell was assembled with and
/// is set to each pass instant before the pass runs.
pub fn replay_history(
    history: &LakeReplayHistory,
    cell: &mut Cell,
    gateway: &mut SimulatedGateway,
    mut requoter: Option<&mut Requoter>,
    clock: &ManualClock,
) -> Result<LakeReplayReport> {
    if history.passes.is_empty() {
        return Err(Error::invalid(
            "the lake history holds no pass to replay; an empty lake is not a replay",
        ));
    }
    let venue = VenueId::new(gateway.venue().to_string());
    let mut feed = ReplayFeed::new(venue.clone());
    feed.attach(cell)?;
    cell.install_settlement(&venue, gateway.settlement_terms())?;
    let mut stats = PassStats::default();
    let mut reports = Vec::with_capacity(history.passes.len());
    let mut halted_passes = 0u64;
    let mut ticks = 0usize;
    for (now, pass_ticks) in &history.passes {
        clock.set(*now);
        ticks += pass_ticks.len();
        let outcome = run_replay_pass(
            cell,
            gateway,
            &mut feed,
            pass_ticks,
            requoter.as_deref_mut(),
            &mut stats,
            *now,
        )?;
        if matches!(outcome, PassOutcome::Halted { .. }) {
            halted_passes = halted_passes.saturating_add(1);
        }
        reports.push(describe_pass_outcome(&outcome));
    }
    let entries = cell.journal().entries();
    let journal: Vec<String> = entries
        .iter()
        .map(|entry| {
            format!(
                "{} {} {:?}",
                entry.sequence,
                entry.at.as_nanos(),
                entry.decision
            )
        })
        .collect();
    let fills = entries
        .iter()
        .filter(|entry| matches!(entry.decision, Decision::Filled { .. }))
        .count() as u64;
    let journal_tail = entries
        .last()
        .map(|entry| entry.digest.clone())
        .unwrap_or_else(|| Journal::GENESIS.to_string());
    let reports_digest = sha256_hex(reports.join("\n").as_bytes());
    Ok(LakeReplayReport {
        passes: reports.len() as u64,
        halted_passes,
        ticks,
        reports,
        reports_digest,
        journal,
        journal_tail,
        journal_entries: entries.len() as u64,
        fills,
        stats,
    })
}
