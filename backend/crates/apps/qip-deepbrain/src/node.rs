//! The run loop: cycle, archive, wait, repeat, and stop when told.
//!
//! Four things matter here and each is a function rather than a paragraph
//! inside the loop:
//!
//! * [`step`] is one pass — run a cycle and time it. It takes the clock reading
//!   as an argument, so a test can drive a cycle without a process and without
//!   a sleep.
//! * [`Stop`] is every way the loop may end. All of them are reached by
//!   finishing a cycle and then deciding, never by abandoning one, which is
//!   what makes shutdown clean: there is no partial cycle to reconcile because
//!   the node never stops inside one. That is worth more here than on the fast
//!   path, where an abandoned cycle costs a millisecond of market view; here it
//!   costs a research run.
//! * [`wait`] is the cadence, and it is interruptible. A five-minute sleep that
//!   ignored a quiesce would make "please stop" take five minutes to land,
//!   against a 120-second termination grace period — the node would be killed
//!   asleep, holding everything it had not archived.
//! * [`appended_since`] and [`flush`] are what survives the process, and
//!   between them they carry the one subtlety in this file. See below.
//!
//! # Why the archive is still here now that the event log has a file
//!
//! [`qip_kernel::EventLogDestination`] lets this node point the kernel's event
//! log at a JSONL file, and [`qip_events::log::EventLog::open`] reads that file
//! back, so the log's own hash chain continues across a restart instead of
//! beginning again at sequence one. That removes the *reason* the app-level
//! archive was originally written down in `qip_storage::chain` — and it does
//! not remove the archive, for two reasons.
//!
//! The first is substrate. The log's file is a path on this container's
//! filesystem; in this workload that is an `emptyDir`, which does not outlive
//! the pod. The archive is a [`qip_storage::ChainArchive`] over whatever
//! `QIP_STORAGE_TARGET` resolves to, which is where the evidence is meant to
//! end up and is what `qip-api` and `qip-cli` read back and verify. A file log
//! makes the chain span *restarts of this process*; the archive makes it span
//! *replacements of this pod*. Those are different guarantees and the node
//! needs both.
//!
//! The second is that the two mechanisms are not automatically composable, and
//! this is the trap [`appended_since`] exists to avoid.
//! [`qip_storage::ChainArchive::open`] deliberately resets its
//! `absorbed_through` watermark to zero, documented there as being because "a
//! restarted process has a fresh source log whose sequence 1 is a genuinely new
//! record". With a file-backed log that assumption is *false*: the log comes
//! back holding sequences 1..=N that a previous run already archived. Handing
//! the whole slice over would append every one of them a second time, at fresh
//! archive positions, and the result would verify perfectly — a chain in which
//! the platform's history appears twice, once per restart, with nothing to say
//! which entries are the duplicates. So this node hands over only what *it*
//! appended, and the watermark it filters on is
//! [`qip_kernel::Platform::inherited_through`] — the platform's own answer,
//! not one derived from the log here. That distinction is load-bearing now
//! that `Platform::new` appends the universe record: after assembly the log's
//! last record is one *this* run wrote, so deriving the boundary from the log
//! marks it inherited and the node hands the first record of its own chain to
//! nobody.

use qip_core::error::Result;
use qip_core::{Duration, Timestamp};
use qip_events::log::LogRecord;
use qip_kernel::{CycleReport, Platform};
use qip_observability::golden::{GoldenSignals, Outcome};
use qip_storage::ChainArchive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::config::DeepBrainConfig;
use crate::status::{CycleRecord, NodeStatus};

/// How often an interruptible wait looks at the stop flag.
///
/// A quarter second: short enough that a quiesce lands promptly against a
/// cadence measured in minutes, long enough that a node idling between cycles
/// is not measurably awake.
const QUIESCE_POLL: std::time::Duration = std::time::Duration::from_millis(250);

/// How often the desk's open orders are aged between cycles: the kernel's own
/// tick, half the shortest time to live an order carries.
pub const AGEING_TICK: Duration = qip_kernel::platform::OPEN_ORDER_AGEING_TICK;

/// Why the loop ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The configured cycle count was reached.
    CycleLimit,
    /// The configured runtime was reached.
    TimeLimit,
    /// A tape ran out of periods. The session is over, not broken.
    FeedExhausted,
    /// Somebody asked, through the quiesce endpoint.
    Requested,
}

impl Stop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CycleLimit => "the configured cycle count was reached",
            Self::TimeLimit => "the configured runtime was reached",
            Self::FeedExhausted => "the tape has no periods left",
            Self::Requested => "a quiesce was requested",
        }
    }
}

/// What one pass produced.
#[derive(Debug)]
pub struct StepOutcome {
    pub report: CycleReport,
    /// Records the evolution engine's adapter fed the platform this cycle.
    /// Zero when no engine is attached — the node then runs blind, exactly as
    /// it did before evolution existed, and the cycle line shows it.
    pub observed: usize,
    /// What the evolution round did, on the cycles where one ran.
    pub evolution: Option<crate::evolution::RoundSummary>,
    /// What the learning round did, on the cycles where one ran.
    ///
    /// A separate field and a separate cadence: fitting a function and
    /// searching for a strategy are different questions, and a cycle line that
    /// merged them would not say which one produced nothing.
    pub learning: Option<crate::learning::LearningRound>,
    /// What a source-discovery pass found, on the cycles where one ran
    /// (§7.4-§7.6.2). A third cadence beside evolution and learning, for the
    /// same reason those two are separate: a search, a fit and a discovery
    /// pass answer different questions and a cycle line that merged them
    /// would not say which one ran.
    pub discovery: Option<qip_kernel::SourceAssessment>,
    /// What re-fetching the connector arms' referenced extents found, on the
    /// cycles where a pass ran (R12-DATA-1037).
    pub refetch: Option<Vec<qip_data_finder::refetch::ReFetchFinding>>,
    /// What scoring the connector sources found, on the cycles where a pass
    /// ran (R12-DATA-2022, 2025, 1105).
    pub source_alpha: Option<crate::source_alpha::SourceAlphaRound>,
    /// What reading the scout bucket kept this cycle (R12-DATA-8014): valid
    /// records whose manifest went through the registry keep step, and
    /// objects that did not validate and were absent.
    pub scout_records: Option<crate::scout_records::ScoutBucketRound>,
    /// What the research loop's sweep did, on the cycles where one ran
    /// (`research.rs`). A fourth cadence beside the three above.
    pub research: Option<crate::research::ResearchRound>,
    /// What routing the sweep's activated attention events through the
    /// agency's door did (`ambient_agency.rs`).
    pub agency: Option<crate::ambient_agency::AgencyRound>,
    /// What shipping resolved outcomes to the research warehouse did this
    /// cycle (`warehouse.rs`), where a sink is attached.
    pub warehouse: Option<crate::warehouse::ShipRound>,
    /// What the operations loop observed of this iteration (`operations.rs`).
    pub operations: Option<crate::operations::OperationsRound>,
    /// What the tick desk's round did, on the cycles where one ran
    /// (`tick_desk.rs`): the replay of recorded market history and every
    /// label, model, fusion and future grown from it.
    pub tick: Option<crate::tick_desk::TickRound>,
    /// Posteriors handed to the engine whose key names no subject in its
    /// universe (R12-TICK-2085), counted and reported on the cycle line.
    pub tick_posteriors_without_subject: Vec<String>,
    /// What the cognition gate did (ADR 0214): whether the AI platform was
    /// lost, which due rounds it held and queued, and which held cycles it
    /// drained once the platform returned.
    pub cognition: crate::cognition::CognitionRound,
    /// A research sweep or operations pass that failed. Reported on the cycle
    /// line rather than stopping the node: both loops are advisory, and a
    /// node that stopped researching because a detector refused a reading
    /// would stop deciding for a reason that has nothing to do with deciding.
    pub side_failures: Vec<String>,
    /// Measured on a monotonic clock, so a wall-clock adjustment mid-cycle
    /// cannot invent or erase an overrun.
    pub elapsed: Duration,
    /// Whether the cycle took longer than the interval between cycles.
    ///
    /// Reported, never fatal, and never a reason to be unready: on this node it
    /// means the analysis was deeper than the schedule assumed, which is a
    /// capacity signal for an operator and not a fault in the node.
    pub overran_the_interval: bool,
}

impl StepOutcome {
    /// The problems the cycle recorded, as an operator would read them.
    ///
    /// The overrun is deliberately *not* folded in here, which is where this
    /// differs from the fast brain: there, exceeding the budget is the failure
    /// and belongs among the problems. Here it is a fact about the schedule.
    pub fn problems(&self) -> Vec<String> {
        self.report
            .problems()
            .into_iter()
            .map(|(stage, problem)| format!("{}: {problem}", stage.as_str()))
            .collect()
    }
}

/// Tell the forecast lattice whether the strategic service is up, from the
/// deep brain's own health surface (WORLD-9025).
///
/// The deep brain is where the weeks-to-years lane is answered, and until
/// 2026-10-11 the lattice's "strategic service" was a flag only tests set.
/// It was always up in every binary, so the backlog that an outage is meant
/// to accumulate could never accumulate in a running node. The service is
/// down whenever the AI platform is lost as ADR 0214 defines it
/// ([`crate::cognition::ai_platform_lost`]): failing cycle after cycle, or
/// halted by the kill switch. Strategic questions then wait in
/// the lattice's bounded backlog while every stage still runs, and they are
/// answered when the node recovers. *Warming*, meaning no cycle has
/// completed yet, does not count as an outage. Every node warms, and holding
/// its first strategic answers back a cycle would be a backlog nothing went
/// wrong to cause. *Stalled* and *stopping* no longer count either, since
/// ADR 0214: the loop that asks has just come back, so a stall it sees is a
/// clock that jumped — a tape's period, a suspended process — and not a node
/// that stopped; and stopping is set only after the loop ends. A probe still
/// reports both.
///
/// Returns what it set.
pub fn gate_strategic_service(platform: &mut Platform, status: &NodeStatus) -> bool {
    // The same predicate the cognitive loops are held on (ADR 0214), so the
    // lattice's strategic rows and the research backlog cannot disagree
    // about whether the AI platform is lost.
    let available = crate::cognition::ai_platform_lost(status).is_none();
    platform.lattice_mut().set_strategic_available(available);
    available
}

/// One pass: run a cycle and time it.
///
/// `now` is passed in rather than read here because everything downstream takes
/// a timestamp as a parameter, and that is what makes a session replayable. The
/// *duration* is measured separately, on [`std::time::Instant`], because what
/// is being reported is how long the machine actually took.
pub fn step(platform: &mut Platform, now: Timestamp, interval: Duration) -> StepOutcome {
    let began = std::time::Instant::now();
    let report = platform.run_cycle(now);
    let elapsed = monotonic(began);

    StepOutcome {
        overran_the_interval: elapsed > interval,
        report,
        elapsed,
        observed: 0,
        evolution: None,
        learning: None,
        discovery: None,
        refetch: None,
        source_alpha: None,
        scout_records: None,
        research: None,
        agency: None,
        warehouse: None,
        operations: None,
        tick: None,
        tick_posteriors_without_subject: Vec::new(),
        cognition: crate::cognition::CognitionRound::default(),
        side_failures: Vec::new(),
    }
}

/// The model references a learning round found past their own drift
/// threshold. One derivation for both readers — the research sweep, which
/// raises a gap per model, and the operations timeline — so the two cannot
/// disagree about which models drifted.
fn drifted_references(learning: Option<&crate::learning::LearningRound>) -> Vec<String> {
    learning
        .iter()
        .flat_map(|round| round.drift.iter())
        .filter(|d| d.above_threshold)
        .map(|d| d.reference.clone())
        .collect()
}

/// One research sweep on `cycle`'s cadence, with everything that rides on
/// it: the scout hand-off, the evolution trace, the ambient journal and the
/// agency's drafts.
///
/// A function rather than a block in the loop because it runs for the
/// cycle in hand and for each held cycle the backlog drains (ADR 0214), and
/// two copies would let a drained sweep skip its journal. What it records
/// is this sweep's round, never one an earlier call left on `outcome`: a
/// drained sweep followed by a current one that was not due must not
/// journal the drained round twice.
fn research_pass(
    platform: &mut Platform,
    mut evolution: Option<&mut crate::evolution::EvolutionEngine>,
    loops: &mut Loops<'_>,
    cycle: u64,
    now: Timestamp,
    outcome: &mut StepOutcome,
) {
    let Some(research) = loops.research.as_deref_mut() else {
        return;
    };
    research.note_drifted_models(drifted_references(outcome.learning.as_ref()));
    // The bounds are the discovery desk's; with no desk there are no
    // licensed sources and no eligible jurisdiction, so every admission is
    // refused by name — fail closed rather than research under a
    // jurisdiction nobody stated.
    let (licensed, eligible) = evolution
        .as_deref()
        .and_then(|engine| engine.discovery_desk())
        .map(|desk| {
            (
                desk.licensed_sources().clone(),
                desk.eligible_jurisdictions().clone(),
            )
        })
        .unwrap_or_default();
    let round = match research.maybe_sweep(platform, cycle, now, &licensed, &eligible) {
        Ok(round) => round,
        Err(error) => {
            outcome
                .side_failures
                .push(format!("research: {}", error.message()));
            None
        }
    };
    let Some(mut round) = round else {
        return;
    };
    // Every tick campaign the sweep concluded is admitted to the platform
    // it re-measured (R12-MODEL-1198), so the next LEARN folds it into the
    // microstructure model. Until this the deltas reached the ambient
    // journal and nothing else: the model the blueprint has LEARN update had
    // no production writer. A refusal — a venue no registered strategy
    // trades at, or a delta no newer than the one held — is said, not
    // swallowed; the delta is still journaled below.
    outcome.side_failures.extend(round.admit_deltas(platform));
    // Every fill-bias correction the sweep installed or withdrew is applied to
    // the platform's paper fill model (R12-EXPAND-6050), so the venue's later
    // paper fills are scored under the correction and a replay reproduces it.
    // Like the deltas above, the act waits here for the `&mut Platform` the
    // sweep did not hold.
    outcome
        .side_failures
        .extend(round.admit_fill_bias(platform, now));
    // Every request the sweep launched goes to the discovery desk as a scout
    // job, in rank order (R12-AMBIENT-9033); the desk's next pass looks for
    // evidence on what the sweep paid to ask about.
    if let Some(desk) = evolution
        .as_mut()
        .and_then(|engine| engine.discovery_desk_mut())
    {
        // Only the new-source queries are the desk's: the other kinds are
        // routed to their own handler, or refused with a reason
        // (R12-DATA-3105).
        let (to_desk, routed) = crate::acquisition_dispatch::dispatch(&round.scouted);
        desk.hand_off(&to_desk);
        round.dispatched = routed;
    }
    // The evolution round that preceded this sweep in the same gap rides on
    // the sweep record (R12-EXPAND-1117), so a reader of the research round
    // sees the challengers minted and the champion crowned that its research
    // followed, without opening the desk's own log.
    if let Some(evolution) = outcome.evolution.as_ref() {
        round.evolution = Some(crate::research::EvolutionTrace {
            subject: evolution.subject.clone(),
            proposed: evolution.proposed,
            registered: evolution.registered,
            challengers_minted: evolution.challenge.as_ref().map_or(0, |c| c.minted),
            crowned: evolution.challenge.as_ref().and_then(|c| c.crowned.clone()),
        });
    }
    if let Some(journal) = loops.ambient.as_deref_mut()
        && let Err(error) = journal.record(cycle, &round, now)
    {
        outcome
            .side_failures
            .push(format!("ambient journal: {}", error.message()));
    }
    // The attention finding the sweep composed, after the attention records
    // it cites (R12-AMBIENT-3027, ADR 0725): the router's scope is covered by
    // this finding, and a finding on a cycle line only is one nobody can
    // check against the events it names.
    if let Some(journal) = loops.ambient.as_deref_mut()
        && let Err(error) = journal.record_attention_finding(cycle, &round, now)
    {
        outcome
            .side_failures
            .push(format!("attention-finding journal: {}", error.message()));
    }
    // The experiment packs of this cycle, on the same journal
    // (R12-EXPAND-6035): a campaign's backtest and findings printed on a
    // cycle line and written nowhere are a result nobody can reopen.
    if let Some(journal) = loops.ambient.as_deref_mut()
        && let Err(error) = journal.record_experiment_packs(cycle, &round, now)
    {
        outcome
            .side_failures
            .push(format!("experiment-pack journal: {}", error.message()));
    }
    // The source scores of this cycle, on the same journal
    // (R12-EXPAND-6027): a score printed on a cycle line and written
    // nowhere is a figure nobody can check against its window.
    if let (Some(scores), Some(journal)) =
        (outcome.source_alpha.as_ref(), loops.ambient.as_deref_mut())
        && let Err(error) = journal.record_source_scores(cycle, scores, now)
    {
        outcome
            .side_failures
            .push(format!("source-score journal: {}", error.message()));
    }
    if let Some(agency) = loops.agency.as_deref_mut() {
        let shared = loops
            .ambient
            .as_deref()
            .and_then(|journal| journal.last_correlation().cloned());
        match agency.route(
            cycle,
            &round,
            shared.as_ref(),
            now,
            &platform.telemetry().metrics,
        ) {
            Ok(routed) => outcome.agency = Some(routed),
            Err(error) => outcome
                .side_failures
                .push(format!("ambient agency: {}", error.message())),
        }
    }
    outcome.research = Some(round);
}

/// One tick-desk round on `cycle`'s cadence. A function for the reason
/// [`research_pass`] is one: it runs for the cycle in hand and for each held
/// cycle the backlog drains.
fn tick_pass(
    desk: &mut crate::tick_desk::TickDesk,
    platform: &Platform,
    cycle: u64,
    now: Timestamp,
    outcome: &mut StepOutcome,
) {
    let world = platform.world();
    // R12-TICK-10121: price the grown worlds against what the platform holds,
    // and state each open position's venue split from the fills that built it.
    let positions = platform.positions_at_cost();
    match qip_twin::futures::book_weights(&positions, platform.equity()) {
        Ok(weights) => desk.set_portfolio_weights(weights),
        Err(error) => {
            desk.set_portfolio_weights(std::collections::BTreeMap::new());
            outcome
                .side_failures
                .push(format!("tick desk book: {}", error.message()));
        }
    }
    match platform.booked_desk_fills() {
        Ok(fills) => {
            desk.set_counterparty_splits(crate::tick_book::counterparty_splits(&positions, &fills))
        }
        Err(error) => {
            desk.set_counterparty_splits(std::collections::BTreeMap::new());
            outcome
                .side_failures
                .push(format!("tick desk counterparties: {}", error.message()));
        }
    }
    match desk.maybe_round_with_orders(
        world.graph(),
        cycle,
        now,
        platform.orders().orders(),
        platform.fill_scores(),
    ) {
        Ok(Some(round)) => outcome.tick = Some(round),
        Ok(None) => {}
        Err(error) => outcome
            .side_failures
            .push(format!("tick desk: {}", error.message())),
    }
}

/// A monotonic elapsed time as the platform's own [`Duration`].
///
/// Saturating rather than wrapping: a measurement that overflowed would report
/// a fast cycle, and a number that can be improved by taking longer is not a
/// measurement.
fn monotonic(began: std::time::Instant) -> Duration {
    Duration::from_nanos(i64::try_from(began.elapsed().as_nanos()).unwrap_or(i64::MAX))
}

// The watermark this module used to derive here — the last sequence of the
// log's records — is now `Platform::inherited_through`, and the move is not
// tidying. `Platform::new` appends the universe record as the log's first
// entry, so from the moment assembly returns, "the last record" is one this
// process wrote. Deriving the boundary out here read that record as
// inherited and the archive never sealed it: the first record of the chain,
// the one a replay needs before it can read a single cycle. Only the
// platform can answer, because only it holds the instant between opening the
// log and writing to it.

/// The records this process appended, as opposed to the ones it inherited.
///
/// The guard described in this module's header. Without it, a node with both a
/// file-backed log and a durable archive re-archives its entire history on
/// every restart.
///
/// Uses a partition rather than an index because the log may evict its oldest
/// records under a capacity bound: eviction removes from the front, so a
/// remembered *count* would drift while a remembered *sequence* stays correct.
pub fn appended_since(records: &[LogRecord], through: u64) -> &[LogRecord] {
    let start = records.partition_point(|record| record.sequence <= through);
    &records[start..]
}

/// `remaining` cut into slices of at most `tick`, in order; empty when nothing
/// remains. Their sum is `remaining`, so slicing never changes the cadence.
fn sleep_slices(remaining: Duration, tick: Duration) -> Vec<Duration> {
    let mut slices = Vec::new();
    let mut left = remaining;
    while left > Duration::ZERO {
        let slice = if left > tick { tick } else { left };
        slices.push(slice);
        left = left - slice;
    }
    slices
}

/// Wait out the rest of the cadence, returning early if asked to stop.
///
/// Returns how long it actually waited, so a test can assert the early return
/// happened rather than inferring it from a stopwatch.
///
/// The promise this makes is the one an operator relies on: a quiesce takes
/// effect within the cycle in flight plus [`QUIESCE_POLL`], and *not* within
/// the cycle interval — which at this node's cadence would be longer than the
/// termination grace period the Deployment grants.
pub fn wait(remaining: Duration, stop: &AtomicBool, poll: std::time::Duration) -> Duration {
    let began = std::time::Instant::now();
    if remaining <= Duration::ZERO {
        return Duration::ZERO;
    }
    let total = std::time::Duration::from_nanos(u64::try_from(remaining.as_nanos()).unwrap_or(0));

    while began.elapsed() < total {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let left = total.saturating_sub(began.elapsed());
        std::thread::sleep(poll.min(left));
    }
    monotonic(began)
}

/// What the run did, for the closing banner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSummary {
    pub stopped_because: Stop,
    pub cycles: u64,
    /// Cycles that did not traverse every stage of the loop.
    pub failed_cycles: u64,
    /// Cycles that took longer than the interval between cycles.
    pub overruns: u64,
    pub longest_cycle: Duration,
    /// Event records handed to the chain archive between cycles, before the
    /// shutdown flush ran at all.
    pub archived_while_running: usize,
}

/// Whether the loop should end, and why.
///
/// A function rather than three `if`s inside the loop because it is asked twice
/// per iteration — once before starting a cycle and once before waiting out the
/// cadence — and two copies of a stop condition is how a node ends up honouring
/// a bound in one place and ignoring it in the other.
///
/// The quiesce is checked first: when a node has been asked to stop and has
/// also hit a bound, the reason an operator wants to read is the one they
/// caused.
pub fn should_stop(
    config: &DeepBrainConfig,
    cycles: u64,
    elapsed: Duration,
    stop: &AtomicBool,
) -> Option<Stop> {
    if stop.load(Ordering::Relaxed) {
        return Some(Stop::Requested);
    }
    if config.max_cycles.is_some_and(|limit| cycles >= limit) {
        return Some(Stop::CycleLimit);
    }
    if config.max_runtime.is_some_and(|limit| elapsed >= limit) {
        return Some(Stop::TimeLimit);
    }
    None
}

/// Run until something says to stop.
///
/// The stop flag is read between cycles and again inside [`wait`], so a quiesce
/// takes effect within one cycle plus a poll interval and never mid-cycle.
/// The loops run in the gap after each cycle beside evolution: research and
/// operations. Both optional, so a test that drives the cycle alone passes
/// [`Loops::default`] and gets the node it always had.
#[derive(Debug, Default)]
pub struct Loops<'a> {
    pub research: Option<&'a mut crate::research::ResearchLoop>,
    pub operations: Option<&'a mut crate::operations::Operations>,
    /// The tick desk (`tick_desk.rs`). Advisory like research: a round that
    /// fails is a side failure on the cycle line, never a stopped node.
    pub tick: Option<&'a mut crate::tick_desk::TickDesk>,
    /// The breadth plan's permission register, re-read before each cycle so
    /// a revocation withdraws a created market at that cycle's review
    /// (`breadth.rs`, R12-EXEC-5081). A refused register is a side failure
    /// on the cycle line — after it has revoked every permission.
    pub permissions: Option<&'a mut crate::breadth::PermissionWatch>,
    /// Where each research sweep's signals and attention events are
    /// journaled (`ambient_journal.rs`). A sweep whose record cannot be
    /// written is a side failure on the cycle line, never a stopped node.
    pub ambient: Option<&'a mut crate::ambient_journal::AmbientJournal>,
    /// The ambient mesh's door to the agency (`ambient_agency.rs`,
    /// R12-AGENCY-7029): each activated attention event is promoted, guarded
    /// and drafted to an internal outbox. A sweep it cannot route is a side
    /// failure on the cycle line, never a stopped node.
    pub agency: Option<&'a mut crate::ambient_agency::AmbientAgency>,
    /// Streams each cycle's newly resolved outcomes to the research
    /// warehouse (`warehouse.rs`, R12-DATA-9054). Absent in every
    /// environment that names no warehouse; a send that fails is a side
    /// failure on the cycle line and the grades are offered again next
    /// cycle, never a stopped node.
    pub warehouse: Option<&'a mut crate::warehouse::OutcomeSink>,
    /// Ships the desk's ledger records to qip-ledgerd after each cycle, on
    /// the deep brain's own chain ([`DESK_CHAIN`]), and flushes what is
    /// pending at shutdown. A delivery that fails is retried by the shipper,
    /// never a stopped node; a shipper whose bookkeeping fails is a side
    /// failure on the cycle line.
    pub desk: Option<&'a mut qip_desk_ship::DeskShipper>,
    /// Where the rounds the cognition gate holds while the AI platform is
    /// lost wait, in order, until it returns (ADR 0214). Absent, the rounds
    /// are still held — the gate does not depend on there being somewhere to
    /// put them — and each held cycle is a side failure saying nothing was
    /// queued.
    pub backlog: Option<&'a mut crate::cognition::ResearchBacklog>,
    /// The scout bucket's records (R12-DATA-8014, decision 33.101): read and
    /// re-validated each cycle, and each valid record's manifest kept through
    /// the registry sink. Absent where no scout bucket is named.
    pub scout_records: Option<&'a crate::scout_records::ScoutBucketReader>,
}

/// The ledger chain the deep brain's desk books its fills on, and the producer
/// id it ships them under. Its own, not the fast brain's `desk`: two
/// processes on one chain fork the ledger and fence each other's producers.
pub const DESK_CHAIN: &str = "desk-deep";

/// How long the shutdown flush may wait for the desk's last batch.
const DESK_FLUSH_BUDGET: std::time::Duration = std::time::Duration::from_secs(5);

/// [`run_with`] and no research or operations loop.
#[allow(clippy::too_many_arguments)]
pub fn run(
    platform: &mut Platform,
    archive: &ChainArchive,
    config: &DeepBrainConfig,
    status: &Arc<Mutex<NodeStatus>>,
    stop: &Arc<AtomicBool>,
    clock: &Arc<dyn qip_core::Clock>,
    restored_through: u64,
    evolution: Option<&mut crate::evolution::EvolutionEngine>,
    on_cycle: impl FnMut(&StepOutcome),
) -> Result<RunSummary> {
    run_with(
        platform,
        archive,
        config,
        status,
        stop,
        clock,
        restored_through,
        evolution,
        Loops::default(),
        on_cycle,
    )
}

/// The run loop, with the research and operations loops attached.
#[allow(clippy::too_many_arguments)]
pub fn run_with(
    platform: &mut Platform,
    archive: &ChainArchive,
    config: &DeepBrainConfig,
    status: &Arc<Mutex<NodeStatus>>,
    stop: &Arc<AtomicBool>,
    clock: &Arc<dyn qip_core::Clock>,
    restored_through: u64,
    mut evolution: Option<&mut crate::evolution::EvolutionEngine>,
    mut loops: Loops<'_>,
    mut on_cycle: impl FnMut(&StepOutcome),
) -> Result<RunSummary> {
    let started = clock.now();
    let mut cycles = 0u64;
    let mut failed = 0u64;
    let mut overruns = 0u64;
    let mut longest = Duration::ZERO;
    let mut archived = 0usize;
    let mut since_archive = 0u64;

    // The four golden signals, with the cycle as this service's unit of work
    // (OBS-018). Into the platform's own registry, so they are scraped and
    // drained beside every series the cycle itself records.
    let golden = GoldenSignals::new(platform.telemetry().metrics.clone());

    let reason = loop {
        if let Some(reason) = should_stop(config, cycles, clock.now().since(started), stop) {
            break reason;
        }

        // The engine says when the cycle is, if its source owns time: a tape
        // is read one period per cycle on its own clock, because a tape read
        // on the wall clock is swallowed whole in one poll and nothing that
        // takes tape time — a horizon resolving — ever happens. A spent tape
        // ends the run rather than falling back to the wall clock and cycling
        // on an empty feed while looking busy.
        let owns_time = evolution
            .as_deref()
            .is_some_and(|engine| engine.owns_time());
        let now = match evolution.as_deref_mut() {
            Some(engine) if owns_time => match engine.advance() {
                Some(instant) => instant,
                None => break Stop::FeedExhausted,
            },
            _ => clock.now(),
        };
        set_status(status, |status| status.cycle_started(now));
        // The operations loop's series is the whole iteration — the cycle and
        // everything run in the gap after it — because the remediation it can
        // apply sheds gap work, and a shift the cycle alone caused would be
        // one shedding could not touch.
        let iteration_began = std::time::Instant::now();

        // Sense before thinking: the engine's adapter feeds the platform the
        // records this cycle will reason over, and tees bars for the search.
        let observed = match evolution.as_deref_mut() {
            Some(engine) => engine.sense(platform, now)?,
            None => 0,
        };
        // Scout records written by the scout job cross into the deep brain
        // here (R12-DATA-8014, ADR 0144 d4): re-validated on read and kept as
        // manifests through the registry sink. A bucket that cannot be read is
        // a side failure on this cycle line; a manifest the sink refuses is
        // the Knowledge Persistence breach `sense` also propagates.
        let scout_read = match (evolution.is_some(), loops.scout_records) {
            (true, Some(reader)) => Some(reader.read()),
            _ => None,
        };

        // One reading of the node's readiness for both outage gates, so the
        // strategic service and the cognitive loops cannot disagree about
        // whether the AI platform is lost (ADR 0214). A poisoned lock is read
        // through, as `set_status` writes through it: a panic in a health
        // handler must not decide that the platform is up.
        let lost = {
            let guard = status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            gate_strategic_service(platform, &guard);
            crate::cognition::ai_platform_lost(&guard)
        };
        let mut cognition = crate::cognition::CognitionRound {
            lost,
            ..crate::cognition::CognitionRound::default()
        };
        // Recovered: what the outage held is handed back before this cycle's
        // own rounds, oldest first, each to the loops it was held from. It is
        // read here and recorded drained only once its rounds have run (see
        // the end of the cycle), so a round that does not run stays held.
        let drained: Vec<crate::cognition::HeldWork> = if lost.is_none() {
            loops
                .backlog
                .as_deref()
                .map(|backlog| backlog.pending().cloned().collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        let revised = loops
            .permissions
            .as_deref_mut()
            .map(|watch| watch.refresh(platform));
        // Owner decision 33.317: the health body names the factory's state
        // as it stands after the refresh that may have installed or refused
        // it, not as it stood at start-up.
        set_status(status, |status| {
            crate::breadth::observe_factory(status, platform);
        });

        // The tick desk's fused beliefs, as the only thing they may be to
        // REASON: a reason to be less sure (ADR 0151 decision 3). Replaced each
        // cycle, so a desk that stops producing stops narrowing.
        hand_outside_priors(platform, loops.tick.as_deref())?;

        let mut outcome = step(platform, now, config.cycle_interval);
        outcome.observed = observed;
        if let Some(scout) = scout_read {
            match scout {
                Ok(read) => {
                    if let Some(engine) = evolution.as_deref_mut() {
                        outcome.scout_records = Some(engine.keep_scout_bucket(read)?);
                    }
                }
                Err(error) => outcome
                    .side_failures
                    .push(format!("scout records: {}", error.message())),
            }
        }
        if let Some(shipper) = loops.desk.as_deref_mut()
            && let Err(error) = shipper.ship(platform)
        {
            outcome
                .side_failures
                .push(format!("desk shipper: {}", error.message()));
        }
        if let Some(Err(error)) = revised {
            outcome
                .side_failures
                .push(format!("breadth permissions: {}", error.message()));
        }

        // A failed cycle is the one this loop already counts as failed: a
        // stage that did not run. An overrun is not one — on this node it is
        // a note about the schedule — and it is what saturation shows: the
        // share of the interval the cycle consumed, past one when it overran.
        // A zero interval is refused by `DeepBrainConfig::parse`; one that
        // reached here by another road stops the loop rather than charting a
        // division by zero.
        let cycle_millis = outcome.elapsed.as_secs_f64() * 1000.0;
        golden.finished(
            cycle_millis,
            if outcome.report.traversed_every_stage() {
                Outcome::Served
            } else {
                Outcome::Failed
            },
        );
        golden.saturation(cycle_millis, config.cycle_interval.as_secs_f64() * 1000.0)?;

        cycles += 1;

        // Search after thinking, on the engine's own cadence, in the gap
        // between cycles for the same reason the archive writes there: a
        // round's backtests are work the cycle's budget never promised.
        if let Some(engine) = evolution.as_deref_mut() {
            outcome.tick_posteriors_without_subject =
                hand_posteriors(engine, loops.tick.as_deref());
            // Held rounds first, on the cycle they were due, so each runs
            // exactly as it would have.
            for work in &drained {
                if work
                    .loops
                    .contains(&crate::cognition::CognitiveLoop::Search)
                    && let Some(round) = engine.maybe_turn(platform, work.cycle, now)?
                {
                    outcome.evolution = Some(round);
                }
                if work
                    .loops
                    .contains(&crate::cognition::CognitiveLoop::Learning)
                    && let Some(round) = engine.maybe_learn(platform, work.cycle, now)?
                {
                    outcome.learning = Some(round);
                }
            }
            if lost.is_none() {
                if let Some(round) = engine.maybe_turn(platform, cycles, now)? {
                    outcome.evolution = Some(round);
                }
                // After the search, on its own cadence. A model fitted from
                // this cycle's bars and a strategy searched over them describe
                // the same window, which is what makes the two rounds
                // comparable after the fact.
                if let Some(round) = engine.maybe_learn(platform, cycles, now)? {
                    outcome.learning = Some(round);
                }
            } else {
                // Lost: no search, no fit, no promotion. What was due waits.
                if engine.search_due(cycles) {
                    cognition
                        .held
                        .insert(crate::cognition::CognitiveLoop::Search);
                }
                if engine.learning_due(cycles) {
                    cognition
                        .held
                        .insert(crate::cognition::CognitiveLoop::Learning);
                }
            }
            // A third, independent cadence: discovery has no dependency on
            // whether a search or a fit ran this cycle, and gating it behind
            // either would make "no candidates are configured" and "the
            // search happened not to run" read alike.
            outcome.discovery = engine.maybe_discover(platform, cycles, now)?;
            // Re-verify what was referenced, on its own cadence, after the
            // poll that referenced it.
            outcome.refetch = engine.maybe_refetch(platform, cycles, now)?;
            // Each round on the log, so a replay reads back the scores the
            // desk produced (R12-EVID-8108). A refused write is a side
            // failure, not a stopped node: the round still happened.
            let (round, journaled) = engine.maybe_score_sources(platform, cycles, now);
            outcome.source_alpha = round;
            if let Err(error) = journaled {
                outcome
                    .side_failures
                    .push(format!("source alpha journal: {}", error.message()));
            }
        }
        // Research after discovery, so a source catalogued this cycle is
        // licensed for this sweep's admissions. The bounds are the discovery
        // desk's; with no desk there are no licensed sources and no eligible
        // jurisdiction, so every admission is refused by name — fail closed
        // rather than research under a jurisdiction nobody stated.
        let shed = loops
            .operations
            .as_deref()
            .is_some_and(|ops| ops.is_disabled("research"));
        if !shed && loops.research.is_some() {
            for work in &drained {
                if work
                    .loops
                    .contains(&crate::cognition::CognitiveLoop::Research)
                {
                    research_pass(
                        platform,
                        evolution.as_deref_mut(),
                        &mut loops,
                        work.cycle,
                        now,
                        &mut outcome,
                    );
                }
            }
            if lost.is_none() {
                research_pass(
                    platform,
                    evolution.as_deref_mut(),
                    &mut loops,
                    cycles,
                    now,
                    &mut outcome,
                );
            } else if loops
                .research
                .as_deref()
                .is_some_and(|research| research.due(cycles))
            {
                cognition
                    .held
                    .insert(crate::cognition::CognitiveLoop::Research);
            }
        }
        if let Some(sink) = loops.warehouse.as_deref_mut() {
            match sink.ship(platform.evaluations(), now) {
                Ok(round) => outcome.warehouse = Some(round),
                Err(error) => outcome
                    .side_failures
                    .push(format!("warehouse: {}", error.message())),
            }
        }
        if let Some(desk) = loops.tick.as_deref_mut() {
            for work in &drained {
                if work.loops.contains(&crate::cognition::CognitiveLoop::Tick) {
                    tick_pass(desk, platform, work.cycle, now, &mut outcome);
                }
            }
            if lost.is_none() {
                tick_pass(desk, platform, cycles, now, &mut outcome);
            } else if desk.due(cycles) {
                cognition.held.insert(crate::cognition::CognitiveLoop::Tick);
            }
            // What the market did against the world model reaches one paper-only
            // consumer per kind (R12-TICK-2084, ADR 0609): proposals to the
            // falsification book, investigations and challenges to the
            // research loop's acquisition candidates (charged to its budget at
            // the next ranked launch). Advisory like the desk: a refused
            // journal is a side note on the cycle line, never a stopped node.
            if let Err(error) = crate::tick_desk::dispatch_mismatches(
                desk,
                platform,
                loops.research.as_deref_mut(),
                now,
            ) {
                outcome
                    .side_failures
                    .push(format!("mismatch dispatch: {}", error.message()));
            }
        }
        // Lost: the rounds due on this cycle wait in the backlog. Refused or
        // unqueued, they are still not run — a full backlog is not a reason
        // to think while the platform is lost.
        if let Some(cause) = lost
            && !cognition.held.is_empty()
        {
            let work = crate::cognition::HeldWork {
                cycle: cycles,
                held_at: now,
                cause,
                loops: cognition.held.clone(),
            };
            match loops.backlog.as_deref_mut() {
                Some(backlog) => match backlog.hold(work) {
                    Ok(()) => cognition.queued = true,
                    Err(error) => outcome
                        .side_failures
                        .push(format!("research backlog: {}", error.message())),
                },
                None => outcome.side_failures.push(format!(
                    "research backlog: none is attached, so cycle {cycles}'s held rounds are \
                     not queued; they were not run either"
                )),
            }
        }
        // Each handed-back round is recorded drained once every loop it was
        // held from actually ran this cycle; the first that did not stops the
        // drain, so the backlog keeps its order and loses nothing.
        if let Some(backlog) = loops.backlog.as_deref_mut() {
            for work in &drained {
                let ran = work.loops.iter().all(|held| match held {
                    crate::cognition::CognitiveLoop::Search
                    | crate::cognition::CognitiveLoop::Learning => evolution.is_some(),
                    crate::cognition::CognitiveLoop::Research => !shed && loops.research.is_some(),
                    crate::cognition::CognitiveLoop::Tick => loops.tick.is_some(),
                });
                if !ran {
                    break;
                }
                match backlog.mark_drained(work.cycle, now) {
                    Ok(()) => cognition.drained.push(work.cycle),
                    Err(error) => {
                        outcome
                            .side_failures
                            .push(format!("research backlog: {}", error.message()));
                        break;
                    }
                }
            }
        }
        cognition.pending = loops
            .backlog
            .as_deref()
            .map_or(0, crate::cognition::ResearchBacklog::len);
        outcome.cognition = cognition;
        if let Some(operations) = loops.operations.as_deref_mut() {
            let drifted = drifted_references(outcome.learning.as_ref());
            let facts = crate::operations::IterationFacts {
                at: now,
                cycle: outcome.report.cycle,
                cycle_started_at: outcome.report.started_at,
                iteration_ms: monotonic(iteration_began).as_secs_f64() * 1000.0,
                problems: outcome.report.problems().len(),
                anomalies: outcome.research.as_ref().map(|r| r.anomalies),
                drifted: &drifted,
                package_promoted: outcome
                    .learning
                    .as_ref()
                    .and_then(|round| round.promotion.as_ref())
                    .is_some_and(|promotion| promotion.published().is_some()),
            };
            match operations.observe(platform, &facts) {
                Ok(round) => outcome.operations = Some(round),
                Err(error) => outcome
                    .side_failures
                    .push(format!("operations: {}", error.message())),
            }
        }
        if !outcome.report.traversed_every_stage() {
            failed += 1;
        }
        if outcome.overran_the_interval {
            overruns += 1;
        }
        if outcome.elapsed > longest {
            longest = outcome.elapsed;
        }

        // Archived in the gap between cycles rather than inside one, and by
        // default after every cycle. The reasoning is in
        // `config::DEFAULT_ARCHIVE_EVERY`: a store write is invisible against a
        // cycle measured in minutes, and what batching would risk losing is the
        // most expensive thing this node produces.
        since_archive += 1;
        let mut archived_now = 0usize;
        if config.archive_every > 0 && since_archive >= config.archive_every {
            since_archive = 0;
            archived_now = archive.absorb(appended_since(
                platform.event_log().records(),
                restored_through,
            ))?;
            archived += archived_now;
        }

        let record = CycleRecord {
            started_at: now,
            // On the clock the cycle started on. A tape cycle begins and ends
            // at one tape instant; `elapsed` below is the machine time.
            finished_at: if owns_time { now } else { clock.now() },
            elapsed: outcome.elapsed,
            traversed_every_stage: outcome.report.traversed_every_stage(),
            problems: outcome.problems(),
            archived: archived_now,
            halted: outcome.report.halted,
        };
        set_status(status, |status| status.cycle_finished(&record));

        on_cycle(&outcome);

        // The stop decision is taken *before* the wait rather than at the top
        // of the next iteration. At this node's cadence the difference is not
        // cosmetic: a run bounded at one cycle would otherwise sit through five
        // minutes of sleep it had already decided not to use, and an operator
        // watching a bounded run would conclude it had hung.
        if let Some(reason) = should_stop(config, cycles, clock.now().since(started), stop) {
            break reason;
        }

        // Hold the cadence rather than the gap: a cycle that took two minutes
        // out of a five-minute interval waits three, so the schedule does not
        // drift by the cost of the work. A cycle that outran its interval waits
        // not at all and the next one starts immediately.
        //
        // Not on a tape. The cadence is a schedule held against a live feed;
        // a tape's periods are its own, and waiting five wall-clock minutes
        // between two tape hours would make a thirteen-day tape a day's run
        // for no reason a reader of the log could reconstruct.
        //
        // Sliced so the desk's open orders are aged inside it (R12-GOV-6126
        // item 4, decision 33.522): an order unfilled past its time to live is
        // cancelled by `Platform::age_open_orders`, which the cycle's own
        // `work_sales` also does, but a cycle interval longer than half the
        // time to live would leave an order resting past it for as long as
        // the sleep lasts. Each slice is at most [`AGEING_TICK`], half the
        // shortest time to live, so no order outlives it by more than one tick.
        if !owns_time {
            let remaining = config.cycle_interval - outcome.elapsed;
            for slice in sleep_slices(remaining, AGEING_TICK) {
                wait(slice, stop, QUIESCE_POLL);
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                platform.age_open_orders(clock.now());
            }
        }
    };

    set_status(status, NodeStatus::stopping);
    // What is pending goes now, within a budget: an unreachable fabric costs
    // the budget and no more, and what it does not reach is re-queued from
    // the event log by the next start.
    if let Some(shipper) = loops.desk.as_deref_mut()
        && let Err(error) = shipper.flush(platform, DESK_FLUSH_BUDGET)
    {
        eprintln!(
            "qip-deepbrain: the desk shipper's final flush failed: {}",
            error.message()
        );
    }

    Ok(RunSummary {
        stopped_because: reason,
        cycles,
        failed_cycles: failed,
        overruns,
        longest_cycle: longest,
        archived_while_running: archived,
    })
}

/// Update the shared status, tolerating a poisoned lock.
///
/// A panic in a health handler must not take the run loop with it. The status
/// is a report, not a decision: losing an update makes the node look one cycle
/// behind, and abandoning a research run because a reporting lock was poisoned
/// would be the worse of the two outcomes.
fn set_status(status: &Arc<Mutex<NodeStatus>>, update: impl FnOnce(&mut NodeStatus)) {
    match status.lock() {
        Ok(mut guard) => update(&mut guard),
        Err(poisoned) => update(&mut poisoned.into_inner()),
    }
}

/// What the shutdown flush managed to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlushReport {
    /// Event records handed to the chain archive by this flush.
    pub archived: usize,
    /// Records this process appended that the flush did not reach.
    pub left_behind: usize,
    /// Whether an acknowledged write here survives this process.
    pub durable: bool,
    pub elapsed: Duration,
    /// The chain's own account of itself afterwards.
    pub chain: String,
}

impl FlushReport {
    pub fn describe(&self) -> String {
        let mut line = format!(
            "flushed {} event record(s) in {}ms; the chain is {}",
            self.archived,
            self.elapsed.as_millis(),
            self.chain
        );
        if self.left_behind > 0 {
            line.push_str(&format!(
                ". {} record(s) were left behind: the flush ran out of its budget",
                self.left_behind
            ));
        }
        if !self.durable {
            line.push_str(
                ". NOTHING HERE SURVIVES THIS PROCESS: the store is memory, so this flush \
                 rearranged what is about to be discarded",
            );
        }
        line
    }
}

/// Write what the node holds, bounded.
///
/// What is at stake on the way out is the event log: every conclusion the
/// cycles reached, sealed onto the archive's hash chain. It goes over in the
/// gaps between cycles and once more here, so a stop loses at most the cycle in
/// flight and a crash loses at most the archive interval.
///
/// Nothing else is at stake, and that is a decision rather than an omission.
/// The world model, the opportunity queue and every agent's working state are
/// *derived* — from the chain, from the universe and from the market — and a
/// half-restored world model is a description of a world that stopped being
/// true when the process died. Rebuilding is both cheaper to reason about and
/// the only version anybody can trust. There is never a partial cycle to
/// reconcile either, because [`run`] stops between cycles and never inside one.
///
/// Bounded by the work offered rather than by a timer: there is no thread here
/// to interrupt a blocking write, so the records are handed over in chunks and
/// the budget is checked between them. A flush that runs out says how much it
/// left rather than exiting as though it had finished.
pub fn flush(
    platform: &Platform,
    archive: &ChainArchive,
    durable: bool,
    budget: Duration,
    restored_through: u64,
) -> Result<FlushReport> {
    /// Records per chunk. Small enough that the budget is checked often, large
    /// enough that the check is not most of the cost.
    const CHUNK: usize = 256;

    let began = std::time::Instant::now();
    // Only what this process appended. See this module's header: the archive
    // resets its watermark on open, so handing it an inherited prefix would
    // seal the previous run's records a second time.
    let records = appended_since(platform.event_log().records(), restored_through);
    let mut archived = 0usize;
    let mut reached = 0usize;

    for chunk in records.chunks(CHUNK) {
        if monotonic(began) >= budget {
            break;
        }
        // `absorb` takes the whole slice and skips what it has already sealed,
        // so handing it a growing prefix is the same work split into pieces.
        reached += chunk.len();
        archived += archive.absorb(&records[..reached])?;
    }

    Ok(FlushReport {
        archived,
        left_behind: records.len().saturating_sub(reached),
        durable,
        elapsed: monotonic(began),
        chain: archive.describe(),
    })
}

/// Hand the tick desk's fused beliefs to REASON as outside priors, replacing
/// last cycle's (R12-TICK-2083). Pulled out of the run loop, like
/// [`hand_posteriors`], so a test can prove the hand-off: the desk measured
/// each reaction and computed the belief it implied, and with this call
/// deleted the beliefs were computed and dropped and nothing failed. A desk
/// absent leaves the platform's priors alone.
///
/// # Errors
///
/// Refuses a desk holding more priors than the platform bounds; the desk
/// ranks and caps them, so that is a defect in the producer.
pub fn hand_outside_priors(
    platform: &mut Platform,
    desk: Option<&crate::tick_desk::TickDesk>,
) -> qip_core::error::Result<()> {
    if let Some(desk) = desk {
        platform.set_outside_priors(desk.outside_priors().to_vec())?;
    }
    Ok(())
}

/// Hand the tick desk's last fused posteriors to the engine before its turn
/// (R12-TICK-2085). Pulled out of the run loop so a test can prove the
/// hand-off: with it deleted the engine searched at the neutral size on every
/// round and nothing failed. A desk absent leaves the engine's priors alone.
pub fn hand_posteriors(
    engine: &mut crate::evolution::EvolutionEngine,
    desk: Option<&crate::tick_desk::TickDesk>,
) -> Vec<String> {
    let Some(desk) = desk else {
        return Vec::new();
    };
    let posteriors = desk.posteriors().clone();
    let unmatched = engine.posteriors_naming_no_subject(&posteriors);
    engine.set_priors(posteriors);
    unmatched
}

#[cfg(test)]
mod tests {
    /// The ageing tick is half the shortest time to live, and a sleep is cut
    /// so no slice is longer than it and the slices sum to the whole.
    ///
    /// Mutations: make the tick the whole time to live (the first assertion
    /// fails); return the remaining time as one slice (the 100 s case has one
    /// slice, not four).
    #[test]
    fn the_ageing_tick_is_half_the_time_to_live_and_the_deep_brains_sleep_is_cut_to_it() {
        assert_eq!(
            AGEING_TICK.as_nanos() * 2,
            qip_execution_engine::conduct::DESK_ORDER_TTL.as_nanos()
        );
        assert_eq!(AGEING_TICK, Duration::from_secs(30));
        let slices = sleep_slices(Duration::from_secs(100), AGEING_TICK);
        assert_eq!(slices.len(), 4, "{slices:?}");
        assert!(slices.iter().all(|slice| *slice <= AGEING_TICK));
        assert_eq!(
            slices
                .iter()
                .fold(Duration::ZERO, |sum, slice| sum + *slice),
            Duration::from_secs(100)
        );
        assert!(sleep_slices(Duration::ZERO, AGEING_TICK).is_empty());
        assert_eq!(
            sleep_slices(Duration::from_millis(70), AGEING_TICK),
            vec![Duration::from_millis(70)],
            "a short sleep stays one slice"
        );
    }

    use super::*;
    use qip_core::{Clock, ManualClock};
    use qip_financial::universe::Universe;
    use qip_kernel::PlatformConfig;
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;
    use qip_storage::MemoryKeyValueStore;

    /// R12-TICK-2084: a round's routed mismatches reach their consumers — the
    /// proposal the platform's falsification book (charged and journaled), the
    /// investigation and the challenge the research loop's candidates — and are
    /// taken, not kept. Mutations: drop `admit_proposed_hypotheses` in
    /// `dispatch_mismatches` (admitted 0); drop the `admit_mismatch_candidates`
    /// call (no candidate accounted for); drop the `take` in
    /// `take_mismatch_routing` (the second dispatch re-sends).
    #[test]
    fn a_rounds_mismatches_reach_falsification_and_the_research_loops_candidates() {
        use qip_kernel::mismatch::{
            EvidenceChallenge, HypothesisStatus, MismatchRouting, ProposedHypothesis,
            ResearchQuestion,
        };
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let mut desk = crate::tick_desk::TickDesk::new(
            crate::tick_desk::TickDeskConfig::off(),
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
        );
        let mut research = crate::research::ResearchLoop::new(
            crate::research::ResearchConfig::default(),
            std::collections::BTreeMap::new(),
        )
        .expect("the research loop assembles");
        desk.seed_mismatch_routing(MismatchRouting {
            questions: vec![ResearchQuestion {
                event: "evt-a".into(),
                instrument: "AAA".into(),
                reason: "no reaction".into(),
                prior: 0.8,
            }],
            challenges: vec![EvidenceChallenge {
                event: "evt-b".into(),
                evidence_quality: 0.25,
                reason: "weak".into(),
                instruments: vec!["BBB".into()],
            }],
            proposals: vec![ProposedHypothesis {
                event: "evt-c".into(),
                instrument: "CCC".into(),
                expected_direction: 1.0,
                measured_bps: -12.0,
                status: HypothesisStatus::Proposed,
            }],
        });
        let done = crate::tick_desk::dispatch_mismatches(
            &mut desk,
            &mut platform,
            Some(&mut research),
            start(),
        )
        .expect("dispatches");
        assert_eq!(done.admission.admitted, 1);
        assert_eq!(platform.falsification().proposed().len(), 1);
        let c = done.candidates;
        assert_eq!(
            c.queued + c.unviable + c.refused + c.held,
            2,
            "a mismatch was not accounted for: {c:?}"
        );
        let again = crate::tick_desk::dispatch_mismatches(
            &mut desk,
            &mut platform,
            Some(&mut research),
            start(),
        )
        .expect("dispatches");
        assert_eq!(
            (again.admission.admitted, again.candidates.queued),
            (0, 0),
            "a round was dispatched twice"
        );
    }

    /// R12-TICK-2085: the run loop's hand-off replaces the engine's priors
    /// with the desk's posteriors, and leaves them alone when there is no
    /// desk. Mutation: delete the `set_priors` call in `hand_posteriors` and
    /// the stale prior survives the first hand-off.
    #[test]
    fn the_tick_desks_posteriors_replace_the_engines_priors_at_the_hand_off() {
        let mut engine = crate::evolution::EvolutionEngine::new(
            crate::evolution::EvolutionConfig::default(),
            Box::new(qip_market_ingestion::synthetic::SyntheticEnvironment::demo(
                start(),
                qip_market_ingestion::synthetic::EnvironmentConfig::default(),
            )),
            crate::evolution::CardProvenance::Synthetic,
            7,
            Universe::new(),
        )
        .expect("the engine assembles");
        let desk = crate::tick_desk::TickDesk::new(
            crate::tick_desk::TickDeskConfig::off(),
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
        );
        assert!(
            desk.posteriors().is_empty(),
            "the premise: a fresh desk believes nothing"
        );

        engine.set_priors(std::collections::BTreeMap::from([(
            "STALE".to_string(),
            1.0,
        )]));
        assert!(hand_posteriors(&mut engine, None).is_empty());
        assert_eq!(engine.priors().len(), 1, "no desk leaves the priors alone");

        assert!(hand_posteriors(&mut engine, Some(&desk)).is_empty());
        assert!(
            engine.priors().is_empty(),
            "the desk's posteriors replaced the stale prior"
        );
        // A posterior whose key names no subject is counted and reported
        // rather than silently changing no round (R12-TICK-2085).
        let unmatched = engine.posteriors_naming_no_subject(&std::collections::BTreeMap::from([(
            "ghost-subject".to_string(),
            0.7,
        )]));
        assert_eq!(unmatched, vec!["ghost-subject".to_string()]);
    }

    fn start() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    fn platform_with(config: PlatformConfig, clock: Arc<dyn Clock>) -> Platform {
        let context = qip_core::Context::new(clock, config.seed);
        let seed = config.seed;
        let _ = seed;
        Platform::new(
            config,
            context,
            Telemetry::silent(),
            Universe::new(),
            LimitSet::conservative_default(),
        )
        .expect("the platform assembles")
    }

    fn platform(clock: Arc<dyn Clock>) -> Platform {
        platform_with(PlatformConfig::default(), clock)
    }

    fn archive() -> ChainArchive {
        ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))
            .expect("an empty archive opens")
    }

    fn shared(config: &DeepBrainConfig) -> Arc<Mutex<NodeStatus>> {
        let roster = crate::roster::clear(start()).expect("the roster clears");
        Arc::new(Mutex::new(NodeStatus::opening(&roster, config, start())))
    }

    /// A configuration a test can run in well under a second.
    ///
    /// Built directly rather than parsed, because `parse` refuses a sub-second
    /// interval on purpose and this is the one context where a fast cadence is
    /// not a misconfiguration.
    fn brisk() -> DeepBrainConfig {
        DeepBrainConfig {
            cycle_interval: Duration::from_millis(1),
            ..DeepBrainConfig::default()
        }
    }

    fn log_directory(label: &str) -> std::path::PathBuf {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "qip-deepbrain-{label}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// WORLD-9025 on the binary's path: a node whose kill switch is tripped
    /// reports unready, so the lattice holds its strategic questions, and
    /// the cycle still traverses every stage. Execution is never what an
    /// outage stops. Recovered, the service is up again.
    ///
    /// Mutation: have `gate_strategic_service` always set `true`, and the
    /// halted node still answers strategic questions.
    #[test]
    fn a_halted_node_takes_the_strategic_service_down_and_every_stage_still_runs() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let status = shared(&brisk());
        let mut status = status.lock().expect("a fresh lock");
        assert!(
            gate_strategic_service(&mut platform, &status),
            "premise: a warming node is not an outage"
        );

        let record = |halted: bool| CycleRecord {
            started_at: start(),
            finished_at: start(),
            elapsed: Duration::ZERO,
            traversed_every_stage: true,
            problems: Vec::new(),
            archived: 0,
            halted,
        };
        status.cycle_finished(&record(true));
        assert!(!gate_strategic_service(&mut platform, &status));
        assert!(!platform.lattice().strategic_available());
        let outcome = step(&mut platform, start(), Duration::from_secs(300));
        assert!(
            outcome.report.traversed_every_stage(),
            "a strategic outage stopped the cycle"
        );

        status.cycle_finished(&record(false));
        assert!(gate_strategic_service(&mut platform, &status));
        assert!(platform.lattice().strategic_available());
    }

    /// A platform with two listed instruments and a month of calm daily
    /// bars, so the lattice has strategic questions to hold or to answer.
    fn platform_with_history(clock: Arc<dyn Clock>) -> Platform {
        use qip_core::{Decimal, dec};
        use qip_financial::asset_class::{InstrumentType, Sector};
        use qip_financial::object::FinancialObject;
        use qip_financial::quality::{DataQuality, Provenance};
        use qip_market::bar::{Bar, Interval};
        use qip_market_ingestion::adapter::SensedRecord;
        let object = |symbol: &str| qip_core::ObjectId::from_string(format!("obj-{symbol}"));
        let mut universe = Universe::new();
        for symbol in ["AAA", "BBB"] {
            universe
                .insert(
                    FinancialObject::builder(
                        object(symbol),
                        symbol,
                        InstrumentType::CommonStock,
                        qip_financial::costs::LiquidityProfile::listed(
                            Decimal::from_int(5_000_000),
                            3.0,
                        ),
                    )
                    .venue("XNYS")
                    .geography("US")
                    .sector(Sector::InformationTechnology)
                    .price(dec!("100"))
                    .provenance(Provenance::synthetic("test", start()))
                    .build(start())
                    .expect("the fixture instrument builds"),
                )
                .expect("the fixture instrument is admitted");
        }
        let config = PlatformConfig::default();
        let context = qip_core::Context::new(clock, config.seed);
        let mut platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            universe,
            LimitSet::conservative_default(),
        )
        .expect("the platform assembles");
        let mut bars = Vec::new();
        for symbol in ["AAA", "BBB"] {
            for i in 0..30_i64 {
                let close = Decimal::from_f64(if i % 2 == 0 { 100.2 } else { 99.8 })
                    .expect("a fixture close");
                let closes_at = start().saturating_add(Duration::from_days(i - 29));
                bars.push(SensedRecord::Bar(Box::new(Bar {
                    object_id: object(symbol),
                    venue: "XNYS".to_string(),
                    interval: Interval::Day,
                    open_time: closes_at.saturating_sub(Duration::from_days(1)),
                    open: close,
                    high: close,
                    low: close,
                    close,
                    volume: dec!("1000000"),
                    trade_count: 5_000,
                    vwap: None,
                    quality: DataQuality::default(),
                })));
            }
        }
        platform.observe(bars);
        platform
    }

    /// The lattice's last review the cycle journaled.
    fn last_lattice_review(platform: &Platform) -> qip_kernel::lattice_stage::LatticeReview {
        platform
            .event_log()
            .by_topic(qip_events::Topic::WorldModelUpdated)
            .into_iter()
            .filter(|e| {
                e.idempotency_key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("lattice:"))
            })
            .map(|e| {
                qip_streaming::envelope::StreamEnvelope::from_frame(e)
                    .and_then(|envelope| {
                        envelope.decode::<qip_kernel::lattice_stage::LatticeReview>()
                    })
                    .expect("a lattice review decodes")
                    .body
            })
            .next_back()
            .expect("the cycle journaled a lattice review")
    }

    /// R12-RES-10130 through the shipped run loop rather than the gate
    /// function: a node that is halted when the loop reaches its cycle takes
    /// the strategic service down, so the lattice's strategic questions wait
    /// in its bounded backlog while every stage still runs. AUDIT-4 found that
    /// deleting the gate's one call in `run_with` failed no test; this one.
    ///
    /// Mutation: delete the `gate_strategic_service` call in `run_with`.
    #[test]
    fn a_node_halted_when_its_loop_runs_queues_strategic_questions_and_runs_every_stage() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let config = DeepBrainConfig {
            max_cycles: Some(1),
            ..brisk()
        };

        // Premise: the same node, not halted, answers its strategic questions
        // on the same cycle, so a backlog below is the outage and nothing else.
        let mut healthy = platform_with_history(clock.clone());
        let summary = run(
            &mut healthy,
            &archive(),
            &config,
            &shared(&config),
            &Arc::new(AtomicBool::new(false)),
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(summary.cycles, 1);
        assert_eq!(
            last_lattice_review(&healthy).backlog,
            0,
            "premise: a healthy node queues nothing"
        );

        let mut platform = platform_with_history(clock.clone());
        let status = shared(&config);
        status
            .lock()
            .expect("a fresh lock")
            .cycle_finished(&CycleRecord {
                started_at: start(),
                finished_at: start(),
                elapsed: Duration::ZERO,
                traversed_every_stage: true,
                problems: Vec::new(),
                archived: 0,
                halted: true,
            });
        let mut traversed = Vec::new();
        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &Arc::new(AtomicBool::new(false)),
            &clock,
            0,
            None,
            |outcome| traversed.push(outcome.report.traversed_every_stage()),
        )
        .expect("the loop runs");
        assert_eq!(summary.cycles, 1);
        assert_eq!(
            traversed,
            vec![true],
            "a strategic outage stopped the cycle"
        );
        assert!(
            !platform.lattice().strategic_available(),
            "the run loop left the strategic service up through a halt"
        );
        let review = last_lattice_review(&platform);
        assert!(
            review.backlog > 0,
            "the halted node's strategic questions did not wait in the backlog: {review:?}"
        );
    }

    /// WORLD-9025: a node whose strategic service is running, then reports
    /// halted on its next pass, stops the service. The healthy pass is the
    /// premise that the service was up and answering strategic questions;
    /// the halted pass must take it down and leave the questions in the
    /// backlog. This is the running-to-stopped half the single-pass halted
    /// test does not show.
    ///
    /// Mutation: delete the `gate_strategic_service` call in `run_with` —
    /// the halted pass leaves `strategic_available` true and issues strategic
    /// forecasts.
    #[test]
    fn a_running_strategic_service_stops_when_the_node_is_halted_in_its_loop() {
        use qip_world_model::lattice::LatticeHorizon;

        let manual = Arc::new(ManualClock::new(start()));
        let clock: Arc<dyn Clock> = manual.clone();
        let config = DeepBrainConfig {
            max_cycles: Some(1),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));
        let mut platform = platform_with_history(clock.clone());

        let healthy = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(healthy.cycles, 1);
        assert!(
            platform.lattice().strategic_available(),
            "premise: a ready node runs the strategic service"
        );
        let review = last_lattice_review(&platform);
        assert!(
            review
                .issued
                .iter()
                .any(|f| LatticeHorizon::of(f.horizon).is_strategic()),
            "premise: the running service issued a strategic forecast: {review:?}"
        );

        status
            .lock()
            .expect("a fresh lock")
            .cycle_finished(&CycleRecord {
                started_at: clock.now(),
                finished_at: clock.now(),
                elapsed: Duration::ZERO,
                traversed_every_stage: true,
                problems: Vec::new(),
                archived: 0,
                halted: true,
            });
        // Past both strategic horizons, so the rows are due again and the
        // stopped service has questions to hold (the first pass already
        // answered the current slots).
        manual.set(clock.now().saturating_add(Duration::from_days(366)));
        let halted = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(halted.cycles, 1);
        assert!(
            !platform.lattice().strategic_available(),
            "a halted node left the running strategic service up"
        );
        let review = last_lattice_review(&platform);
        assert!(
            review.backlog > 0,
            "the halted node did not hold its strategic questions: {review:?}"
        );
        assert!(
            review
                .issued
                .iter()
                .all(|f| !LatticeHorizon::of(f.horizon).is_strategic()),
            "the halted node issued a strategic forecast after stopping the service"
        );
    }

    /// What one cycle of the cognition test produced, in the terms ADR 0214
    /// names.
    #[derive(Debug, Clone, PartialEq)]
    struct Thought {
        cycle: u64,
        lost: Option<crate::status::Unready>,
        searched: bool,
        learned: bool,
        researched: bool,
        ticked: bool,
        traversed: bool,
        cognition: crate::cognition::CognitionRound,
    }

    /// R12-RES-10130 on the binary's loop (ADR 0214): while the AI platform is
    /// lost — here the node's own status reports it halted, the mark a
    /// tripped kill switch leaves on a finished cycle — no loop that produces
    /// new cognition runs. The search,
    /// the learning round (and so any package promotion), the research sweep
    /// and the tick desk each produce nothing; what was due on each lost
    /// cycle is journaled to the research backlog in order; the decision
    /// cycle itself traverses every stage on what is installed; and when the
    /// node is ready again the backlog drains, oldest first, before the
    /// cycle's own rounds.
    ///
    /// The skeptic's refutation this answers: the strategic gate held only
    /// the lattice's rows while REASON's neighbours — research, tick and
    /// evolution — went on producing. Each is now asserted silent.
    ///
    /// Mutations (each run, each failed here, each restored by `cp` and
    /// checked with `cmp`): run `research_pass` for the cycle in hand while
    /// lost; drop the `backlog.hold(work)` enqueue; call `maybe_learn` in the
    /// lost branch, which is how a new package would be promoted while lost.
    #[test]
    fn while_the_ai_platform_is_lost_no_loop_produces_new_cognition_and_the_backlog_queues_in_order()
     {
        use crate::cognition::{BacklogDestination, BacklogRecord, CognitiveLoop, ResearchBacklog};
        use crate::status::Unready;
        use std::collections::{BTreeMap, BTreeSet};

        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(6),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let mut engine = crate::evolution::EvolutionEngine::new(
            crate::evolution::EvolutionConfig {
                every_cycles: 1,
                minimum_bars: 64,
                learning: crate::learning::LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..crate::learning::LearningConfig::default()
                },
                ..crate::evolution::EvolutionConfig::default()
            },
            Box::new(qip_market_ingestion::synthetic::SyntheticEnvironment::demo(
                start(),
                qip_market_ingestion::synthetic::EnvironmentConfig {
                    seed: 7,
                    step: Duration::from_mins(1),
                    ..qip_market_ingestion::synthetic::EnvironmentConfig::default()
                },
            )),
            crate::evolution::CardProvenance::Synthetic,
            7,
            Universe::new(),
        )
        .expect("the engine assembles");
        // History enough that a search and a fit are possible at all, so a
        // silent cycle below is the gate and not a want of bars.
        let mut fed = start();
        for _ in 0..600 {
            fed = fed.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, fed).expect("the adapter feeds");
        }
        let mut research = crate::research::ResearchLoop::new(
            crate::research::ResearchConfig::default(),
            BTreeMap::new(),
        )
        .expect("the research loop assembles");
        let mut tick_config = crate::tick_desk::TickDeskConfig::off();
        tick_config.every_cycles = 1;
        tick_config.granted = BTreeSet::from(["vendor-depth".to_string()]);
        let mut tick = crate::tick_desk::TickDesk::new(
            tick_config,
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
            Arc::new(qip_storage::blob::MemoryBlobStore::new()),
        );
        let mut backlog =
            ResearchBacklog::open(&BacklogDestination::InMemory).expect("an empty backlog opens");

        // Cycles 3 and 4 are lost: after cycles 2 and 3 the status folds in a
        // finished cycle marked halted, as the run loop folds in a cycle the
        // kill switch stopped, so the next cycle begins on a node whose own
        // readiness says halted. Each cycle's own finish then clears it, so
        // after 4 nothing is folded in and cycle 5 begins ready.
        let mut thoughts: Vec<Thought> = Vec::new();
        let summary = run_with(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            Some(&mut engine),
            Loops {
                research: Some(&mut research),
                tick: Some(&mut tick),
                backlog: Some(&mut backlog),
                scout_records: None,
                ..Loops::default()
            },
            |outcome| {
                let cycle = thoughts.len() as u64 + 1;
                thoughts.push(Thought {
                    cycle,
                    lost: outcome.cognition.lost,
                    searched: outcome.evolution.is_some(),
                    learned: outcome.learning.is_some(),
                    researched: outcome.research.is_some(),
                    ticked: outcome.tick.is_some(),
                    traversed: outcome.report.traversed_every_stage(),
                    cognition: outcome.cognition.clone(),
                });
                if cycle == 2 || cycle == 3 {
                    set_status(&status, |status| {
                        status.cycle_finished(&CycleRecord {
                            started_at: start(),
                            finished_at: start(),
                            elapsed: Duration::ZERO,
                            traversed_every_stage: true,
                            problems: Vec::new(),
                            archived: 0,
                            halted: true,
                        });
                    });
                }
            },
        )
        .expect("the loop runs");
        assert_eq!(summary.cycles, 6, "{thoughts:#?}");
        assert!(
            thoughts.iter().all(|t| t.traversed),
            "an AI-platform outage stopped the decision cycle: {thoughts:#?}"
        );

        // The premise: on a ready node every one of the four loops produces
        // something on the same cadence, so silence below is the gate.
        for healthy in &thoughts[..2] {
            assert_eq!(healthy.lost, None, "premise: {healthy:?}");
            assert!(
                healthy.searched && healthy.learned && healthy.researched && healthy.ticked,
                "premise: a ready cycle ran every cognitive loop: {healthy:?}"
            );
        }

        // Lost: nothing new, and the due rounds queued in order.
        let every = BTreeSet::from([
            CognitiveLoop::Search,
            CognitiveLoop::Learning,
            CognitiveLoop::Research,
            CognitiveLoop::Tick,
        ]);
        for (lost, pending) in thoughts[2..4].iter().zip([1usize, 2]) {
            assert_eq!(
                lost.lost,
                Some(Unready::Halted),
                "premise: the cycle began lost: {lost:?}"
            );
            assert!(
                !lost.researched,
                "the research loop swept while the AI platform was lost: {lost:?}"
            );
            assert!(
                !lost.learned,
                "a learning round ran — and could promote a package — while the AI platform \
                 was lost: {lost:?}"
            );
            assert!(
                !lost.searched,
                "the strategy search ran while the AI platform was lost: {lost:?}"
            );
            assert!(
                !lost.ticked,
                "the tick desk ran while the AI platform was lost: {lost:?}"
            );
            assert_eq!(lost.cognition.held, every, "{lost:?}");
            assert!(
                lost.cognition.queued,
                "the held rounds never reached the backlog: {lost:?}"
            );
            assert_eq!(lost.cognition.pending, pending, "{lost:?}");
        }

        // Recovered: drained oldest first, then the cycle's own rounds.
        let recovered = &thoughts[4];
        assert_eq!(recovered.lost, None, "{recovered:?}");
        assert_eq!(
            recovered.cognition.drained,
            vec![3, 4],
            "the backlog did not drain in the order it was held: {recovered:?}"
        );
        assert_eq!(recovered.cognition.pending, 0);
        assert!(
            recovered.searched && recovered.learned && recovered.researched && recovered.ticked,
            "{recovered:?}"
        );
        assert!(backlog.is_empty());

        // And the journal says the same, in order.
        let records = crate::cognition::records(backlog.log()).expect("the backlog decodes");
        let summary: Vec<(String, u64)> = records
            .iter()
            .map(|record| match record {
                BacklogRecord::Held { work } => ("held".to_string(), work.cycle),
                BacklogRecord::Refused { work, .. } => ("refused".to_string(), work.cycle),
                BacklogRecord::Drained { cycle, .. } => ("drained".to_string(), *cycle),
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                ("held".to_string(), 3),
                ("held".to_string(), 4),
                ("drained".to_string(), 3),
                ("drained".to_string(), 4),
            ],
            "the backlog journal is not the outage in order"
        );
        assert!(backlog.log().verify_chain().is_ok());
    }

    /// A held round that cannot run on recovery stays held. The drain was
    /// once journaled before the work ran, so a research round handed back to
    /// a node with no research loop attached (or research shed, or a later
    /// step failing) was recorded drained, gone from the backlog, and never
    /// run, and a restart replayed the journal to an empty backlog.
    ///
    /// Mutation: record a work drained whether or not its loops ran (`let ran
    /// = true`). The first assertion fails.
    #[test]
    fn a_held_round_that_cannot_run_on_recovery_stays_held_and_drains_when_it_can() {
        use crate::cognition::{BacklogDestination, CognitiveLoop, HeldWork, ResearchBacklog};
        use crate::status::Unready;
        use std::collections::{BTreeMap, BTreeSet};

        let mut backlog =
            ResearchBacklog::open(&BacklogDestination::InMemory).expect("an empty backlog opens");
        backlog
            .hold(HeldWork {
                cycle: 7,
                held_at: start(),
                cause: Unready::Halted,
                loops: BTreeSet::from([CognitiveLoop::Research]),
            })
            .expect("one round is held");
        assert_eq!(backlog.len(), 1, "premise: one held round waits");

        let run_once = |backlog: &mut ResearchBacklog,
                        research: Option<&mut crate::research::ResearchLoop>|
         -> Vec<u64> {
            let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
            let mut platform = platform(clock.clone());
            let config = DeepBrainConfig {
                max_cycles: Some(1),
                ..brisk()
            };
            let status = shared(&config);
            let stop = Arc::new(AtomicBool::new(false));
            let mut drained = Vec::new();
            run_with(
                &mut platform,
                &archive(),
                &config,
                &status,
                &stop,
                &clock,
                0,
                None,
                Loops {
                    research,
                    backlog: Some(backlog),
                    scout_records: None,
                    ..Loops::default()
                },
                |outcome| drained.extend(outcome.cognition.drained.iter().copied()),
            )
            .expect("the loop runs");
            drained
        };

        // Recovered, but no research loop is attached: the round cannot run.
        assert_eq!(
            run_once(&mut backlog, None),
            Vec::<u64>::new(),
            "a held research round was recorded drained on a node that could not run it"
        );
        assert_eq!(backlog.len(), 1, "the held round was lost without running");

        // With the loop back, it runs and only then leaves the backlog.
        let mut research = crate::research::ResearchLoop::new(
            crate::research::ResearchConfig::default(),
            BTreeMap::new(),
        )
        .expect("the research loop assembles");
        assert_eq!(run_once(&mut backlog, Some(&mut research)), vec![7]);
        assert!(backlog.is_empty());
    }

    #[test]
    fn one_step_runs_every_stage_of_a_cycle() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let outcome = step(&mut platform, start(), Duration::from_secs(300));

        assert!(
            outcome.report.traversed_every_stage(),
            "a cycle that skipped a stage is not a cycle"
        );
        assert_eq!(outcome.report.cycle, 1);
        assert!(
            !outcome.overran_the_interval,
            "a cycle with no data outran a five-minute interval"
        );
    }

    #[test]
    fn a_cycle_slower_than_the_interval_is_recorded_as_an_overrun_and_not_as_a_problem() {
        // The difference from the fast brain, asserted: there, exceeding the
        // budget belongs among the cycle's problems because it *is* the
        // failure. Here it is a note about the schedule.
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);

        // An interval of one nanosecond no cycle can meet, so what is being
        // tested is the reporting and not the speed of the test machine.
        let outcome = step(&mut platform, start(), Duration::from_nanos(1));
        assert!(
            outcome.overran_the_interval,
            "a cycle beat a one-nanosecond interval"
        );
        assert!(
            !outcome
                .problems()
                .iter()
                .any(|problem| problem.contains("interval")),
            "the overrun was filed as a problem with the cycle: {:?}",
            outcome.problems()
        );
    }

    #[test]
    fn the_loop_stops_itself_at_the_configured_cycle_count() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(3),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");

        assert_eq!(summary.stopped_because, Stop::CycleLimit);
        assert_eq!(summary.cycles, 3);
        assert_eq!(platform.cycle_count(), 3);
    }

    /// OBS-018 on this node: the loop records latency, traffic, errors and
    /// saturation for its unit of work, the cycle.
    ///
    /// The failures in the mix are cycles the platform refuses whole — asked
    /// to reason as of an instant before one it has already reasoned at — so
    /// no stage runs and the loop's own `failed_cycles` counts them. That is
    /// the count the error series is held to, so the two cannot drift.
    #[test]
    fn the_loop_records_the_four_golden_signals_and_counts_a_refused_cycle_as_an_error() {
        use qip_observability::metrics::{Labels, labels, names};

        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(
            start().saturating_add(Duration::from_secs(3600)),
        ));
        let mut platform = platform(clock.clone());
        let stop = Arc::new(AtomicBool::new(false));

        // The premise: nothing has run, so none of the four exists yet.
        let before = platform.telemetry().metrics.snapshot();
        assert_eq!(before.counter_total(names::SERVICE_REQUESTS), 0);
        assert!(
            before
                .gauge(names::SERVICE_SATURATION, &Labels::new())
                .is_none()
        );

        let config = DeepBrainConfig {
            max_cycles: Some(3),
            ..brisk()
        };
        let clean = run(
            &mut platform,
            &archive(),
            &config,
            &shared(&config),
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(clean.failed_cycles, 0, "the premise is three clean cycles");
        let served = platform.telemetry().metrics.snapshot();
        assert_eq!(served.counter_total(names::SERVICE_REQUESTS), 3);
        assert_eq!(
            served.counter_total(names::SERVICE_ERRORS),
            0,
            "a clean cycle was counted as an error"
        );

        // The loop is now handed a clock an hour behind the one it ran on —
        // a second clock, because a `ManualClock` never moves backwards — so
        // every cycle it asks for is refused.
        let behind: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let config = DeepBrainConfig {
            max_cycles: Some(2),
            ..brisk()
        };
        let refused = run(
            &mut platform,
            &archive(),
            &config,
            &shared(&config),
            &stop,
            &behind,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(
            refused.failed_cycles, 2,
            "the premise is two cycles the platform refused whole"
        );

        let after = platform.telemetry().metrics.snapshot();
        assert_eq!(after.counter_total(names::SERVICE_REQUESTS), 5, "traffic");
        assert_eq!(
            after.counter(names::SERVICE_ERRORS, &labels([("class", "service")])),
            2,
            "errors"
        );
        let latency = after
            .histogram(names::SERVICE_LATENCY_MS, &Labels::new())
            .expect("the latency histogram");
        assert_eq!(latency.count, 5, "latency");
        let saturation = after
            .gauge(names::SERVICE_SATURATION, &Labels::new())
            .expect("the saturation gauge");
        assert!(
            saturation > 0.0,
            "a cycle that took time consumed none of its interval: {saturation}"
        );
    }

    #[test]
    fn a_stop_request_ends_the_loop_after_the_cycle_in_flight_and_no_later() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = brisk();
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        // Asked to stop from inside the first cycle's callback, which is the
        // worst case: the request lands while a cycle is already running.
        let requester = stop.clone();
        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            move |_| requester.store(true, Ordering::Relaxed),
        )
        .expect("the loop runs");

        assert_eq!(summary.stopped_because, Stop::Requested);
        assert_eq!(summary.cycles, 1);
    }

    #[test]
    fn a_quiesce_during_the_wait_between_cycles_does_not_wait_out_the_cadence() {
        // The reason `wait` exists. At the deployed cadence an uninterruptible
        // sleep would make a stop request take five minutes to land, against a
        // 120-second termination grace period: the node would be killed asleep,
        // holding whatever it had not archived.
        let stop = AtomicBool::new(true);
        let waited = wait(
            Duration::from_secs(300),
            &stop,
            std::time::Duration::from_millis(1),
        );
        assert!(
            waited < Duration::from_secs(1),
            "a quiesced node waited {waited:?} of a five-minute cadence before noticing"
        );
    }

    #[test]
    fn a_wait_nobody_interrupts_lasts_as_long_as_it_was_asked_to() {
        // The premise of the test above: `wait` really does wait when it is not
        // asked to stop, so the early return there is the flag and not a
        // function that never sleeps.
        let stop = AtomicBool::new(false);
        let waited = wait(
            Duration::from_millis(40),
            &stop,
            std::time::Duration::from_millis(5),
        );
        assert!(
            waited >= Duration::from_millis(35),
            "an uninterrupted wait returned after {waited:?} of a 40ms cadence"
        );
    }

    #[test]
    fn a_cycle_that_outran_its_interval_is_followed_immediately_by_the_next_one() {
        let stop = AtomicBool::new(false);
        assert_eq!(
            wait(
                Duration::from_secs(-10),
                &stop,
                std::time::Duration::from_millis(1)
            ),
            Duration::ZERO,
            "a node already behind its cadence still slept"
        );
    }

    #[test]
    fn the_status_a_probe_reads_tracks_the_loop_rather_than_being_written_once() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(2),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");

        let guard = status.lock().expect("the status is readable");
        assert_eq!(guard.cycles(), 2);
        assert!(
            guard.is_stopping(),
            "a loop that has ended must say so, or a probe keeps reporting it ready"
        );
    }

    #[test]
    fn the_run_hands_records_to_the_archive_between_cycles_rather_than_only_at_the_end() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let archive = archive();
        let config = DeepBrainConfig {
            max_cycles: Some(2),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let summary = run(
            &mut platform,
            &archive,
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");

        assert!(
            summary.archived_while_running > 0,
            "nothing reached the archive during the run, so a crash would take every cycle"
        );
        assert!(archive.len().expect("the archive counts itself") > 0);
    }

    #[test]
    fn archiving_can_be_deferred_entirely_to_the_shutdown_flush() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let archive = archive();
        let config = DeepBrainConfig {
            max_cycles: Some(2),
            archive_every: 0,
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let summary = run(
            &mut platform,
            &archive,
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        assert_eq!(summary.archived_while_running, 0);

        let report =
            flush(&platform, &archive, true, Duration::from_secs(5), 0).expect("the flush runs");
        assert!(
            report.archived > 0,
            "two cycles produced no event record for the flush to seal"
        );
        assert_eq!(report.left_behind, 0);
    }

    #[test]
    fn a_flush_against_a_store_that_keeps_nothing_says_so_rather_than_reporting_success() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let _ = step(&mut platform, start(), Duration::from_secs(300));

        let report =
            flush(&platform, &archive(), false, Duration::from_secs(5), 0).expect("the flush runs");
        assert!(
            report.describe().contains("NOTHING HERE SURVIVES"),
            "the report reads as a success against a store that keeps nothing: {}",
            report.describe()
        );
    }

    #[test]
    fn flushing_twice_seals_each_record_once() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let archive = archive();
        for _ in 0..2 {
            let _ = step(&mut platform, start(), Duration::from_secs(300));
        }

        let first = flush(&platform, &archive, true, Duration::from_secs(5), 0).expect("flushes");
        assert!(first.archived > 0);
        let after = archive.len().expect("the archive counts itself");

        let second = flush(&platform, &archive, true, Duration::from_secs(5), 0).expect("flushes");
        assert_eq!(second.archived, 0, "the second flush re-sealed records");
        assert_eq!(archive.len().expect("counts"), after);
    }

    #[test]
    fn a_flush_that_runs_out_of_its_budget_says_how_much_it_left_behind() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        let _ = step(&mut platform, start(), Duration::from_secs(300));
        assert!(
            !platform.event_log().records().is_empty(),
            "the premise: the log holds something to leave behind"
        );

        // A budget of nothing, so the first chunk is never offered.
        let report = flush(&platform, &archive(), true, Duration::ZERO, 0).expect("the flush runs");
        assert_eq!(report.archived, 0);
        assert!(
            report.left_behind > 0 && report.describe().contains("left behind"),
            "an exhausted flush reported as though it had finished: {}",
            report.describe()
        );
    }

    #[test]
    fn the_watermark_of_a_log_that_started_empty_is_zero_so_everything_is_new() {
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock);
        assert_eq!(platform.inherited_through(), 0);

        // The premise, and the reason this test was rewritten: assembly is no
        // longer silent. `Platform::new` appends the universe record, so an
        // in-memory log is already non-empty here, and a watermark derived
        // from the log's last record would read 1 and quietly exclude that
        // record from everything the node hands over.
        assert!(
            !platform.event_log().records().is_empty(),
            "assembly wrote no record, so this test no longer distinguishes \
             the platform's watermark from a derived one"
        );

        let _ = step(&mut platform, start(), Duration::from_secs(300));
        let records = platform.event_log().records();
        assert_eq!(
            appended_since(records, platform.inherited_through()).len(),
            records.len(),
            "a node that inherited nothing must hand over everything it \
             appended, the universe record of its own assembly included"
        );
    }

    #[test]
    fn a_restarted_node_over_a_file_backed_log_does_not_archive_the_previous_run_a_second_time() {
        // The composition trap this module's header describes, exercised end to
        // end: the archive resets its watermark on open, the log does not reset
        // its sequences, and handing over the whole slice would seal the first
        // run's records again at fresh positions.
        let directory = log_directory("rearchive");
        let path = directory.join("events.jsonl");
        let store = Arc::new(MemoryKeyValueStore::default());

        let first_run_records = {
            let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
            let mut platform =
                platform_with(PlatformConfig::default().with_event_log_file(&path), clock);
            let inherited = platform.inherited_through();
            assert_eq!(inherited, 0, "the premise: the first run inherits nothing");

            let _ = step(&mut platform, start(), Duration::from_secs(300));
            let archive = ChainArchive::open(store.clone()).expect("the archive opens");
            let sealed = archive
                .absorb(appended_since(platform.event_log().records(), inherited))
                .expect("the first run archives");
            assert!(sealed > 0, "the premise: the first run sealed something");
            sealed
        };

        // A second process over the same file and the same store.
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform =
            platform_with(PlatformConfig::default().with_event_log_file(&path), clock);
        let inherited = platform.inherited_through();
        assert_eq!(
            inherited as usize, first_run_records,
            "the premise: the second process read the first run's log back"
        );
        // And the boundary is the first run's last record, not the second
        // run's own universe record, which assembly has already appended
        // above this line. Derived from the log instead, `inherited` would be
        // one higher and the second run would hand its own first record to
        // nobody.
        assert!(
            platform
                .event_log()
                .records()
                .last()
                .map_or(0, |r| r.sequence)
                > inherited,
            "assembly appended nothing, so this no longer distinguishes the \
             platform's watermark from a derived one"
        );

        let archive = ChainArchive::open(store.clone()).expect("the archive reopens");
        assert_eq!(
            archive.absorbed_through(),
            0,
            "the premise: a reopened archive has forgotten what it absorbed, which is why the \
             filtering below is needed at all"
        );

        let _ = step(&mut platform, start(), Duration::from_secs(300));
        let sealed = archive
            .absorb(appended_since(platform.event_log().records(), inherited))
            .expect("the second run archives");

        let total = archive.len().expect("the archive counts itself");
        assert_eq!(
            total,
            first_run_records + sealed,
            "the archive holds more entries than the two runs produced, so the first run's \
             records were sealed twice"
        );

        // And the guard is load-bearing: without it the whole history goes over
        // again.
        let unfiltered = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))
            .expect("a fresh archive opens");
        let would_seal = unfiltered
            .absorb(platform.event_log().records())
            .expect("an unfiltered hand-over");
        assert!(
            would_seal > sealed,
            "handing over the whole slice sealed no more than the filtered one, so this test \
             is not exercising the trap it describes"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_tape_drives_one_cycle_per_period_on_tape_time_and_ends_the_run_when_it_is_spent() {
        // Two properties, and the mutation each catches. A tape read on the
        // wall clock is swallowed whole in one poll — the loop would run its
        // twelve permitted cycles over an empty feed and stop on the cycle
        // bound, not on the tape. And a tape that did not own the platform's
        // clock would have the platform reasoning at assembly time while the
        // bars it absorbed were dated a day later.
        use qip_market_ingestion::tape::{SCHEMA_VERSION, Tape, TapeDocument, TapeObservation};

        let first = Timestamp::parse_rfc3339("2025-01-06T21:00:00Z").expect("an instant");
        let observations = (0..3_i64)
            .map(|day| {
                let at = first.saturating_add(Duration::from_days(day));
                TapeObservation {
                    object_id: "OBJ-TAPE".to_string(),
                    venue: "XNYS".to_string(),
                    at: at.to_rfc3339(),
                    known_at: at.saturating_add(Duration::from_mins(15)).to_rfc3339(),
                    open: qip_core::Decimal::from_int(100),
                    high: qip_core::Decimal::from_int(101),
                    low: qip_core::Decimal::from_int(99),
                    close: qip_core::Decimal::from_int(100),
                    volume: qip_core::Decimal::from_int(1_000),
                }
            })
            .collect();
        let tape = Tape::from_document(TapeDocument {
            schema_version: SCHEMA_VERSION,
            name: "node".to_string(),
            description: "a node-test tape".to_string(),
            interval: qip_market::bar::Interval::Day,
            observations,
            macro_releases: Vec::new(),
            alternative_data: Vec::new(),
            dividend_declarations: Vec::new(),
            listing_changes: Vec::new(),
        })
        .expect("the tape loads");
        assert_eq!(tape.periods(), 3, "the premise: three knowable instants");
        let feed = qip_market_ingestion::tape::TapeFeed::new(tape);
        let tape_clock = feed.clock();
        let assembled_at = tape_clock.now();

        // The platform on the tape's clock, the loop on a wall clock that
        // stands well after the tape — the shape `main` builds.
        let mut platform = platform(tape_clock.clone());
        let wall: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        assert!(
            start() > assembled_at,
            "the premise: the wall clock is after the tape, so wall time would swallow it"
        );
        let config = DeepBrainConfig {
            max_cycles: Some(12),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));
        let mut engine = crate::evolution::EvolutionEngine::new(
            crate::evolution::EvolutionConfig {
                every_cycles: 0,
                ..crate::evolution::EvolutionConfig::default()
            },
            Box::new(feed),
            crate::evolution::CardProvenance::Replayed,
            7,
            Universe::new(),
        )
        .expect("the engine assembles");

        let mut observed = 0usize;
        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &wall,
            0,
            Some(&mut engine),
            |outcome| observed += outcome.observed,
        )
        .expect("the loop runs");

        assert_eq!(
            summary.stopped_because,
            Stop::FeedExhausted,
            "the run did not end on the tape: {summary:?}"
        );
        assert_eq!(
            summary.cycles, 3,
            "one cycle per period, no more and no fewer"
        );
        assert_eq!(observed, 3, "each period fed exactly its one bar");
        assert_eq!(
            tape_clock.now().since(assembled_at),
            Duration::from_days(2),
            "the platform's clock did not follow the tape to its last period"
        );
    }

    #[test]
    fn the_cycle_drives_the_learning_desk_and_not_merely_the_search() {
        // The gap this closes was never that the model machinery was wrong. It
        // was that nothing called it: no running process built a registry,
        // fitted anything, or recorded a drift score, so the drift branch of
        // `decision_eligibility` could not fire. A desk wired to the engine but
        // not reached by the cycle would be the same gap one layer further in,
        // so this drives it through `run` rather than through the engine.
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(12),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let mut engine = crate::evolution::EvolutionEngine::new(
            crate::evolution::EvolutionConfig {
                // The search off, the learning on: this test is about the
                // second loop, and a failing search would otherwise be able to
                // produce the same silence.
                every_cycles: 0,
                learning: crate::learning::LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..crate::learning::LearningConfig::default()
                },
                ..crate::evolution::EvolutionConfig::default()
            },
            Box::new(qip_market_ingestion::synthetic::SyntheticEnvironment::demo(
                start(),
                qip_market_ingestion::synthetic::EnvironmentConfig {
                    seed: 7,
                    step: Duration::from_mins(1),
                    ..qip_market_ingestion::synthetic::EnvironmentConfig::default()
                },
            )),
            crate::evolution::CardProvenance::Synthetic,
            7,
            Universe::new(),
        )
        .expect("the engine assembles");

        // Feed the engine enough history that a fit is possible at all. The
        // manual clock the loop runs on does not advance, so the adapter would
        // otherwise produce nothing and this test would pass for want of data
        // rather than fail for want of wiring.
        let mut fed = start();
        for _ in 0..600 {
            fed = fed.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, fed).expect("the adapter feeds");
        }

        let mut learned = 0usize;
        let mut registered = 0usize;
        run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            Some(&mut engine),
            |outcome| {
                if let Some(round) = &outcome.learning {
                    learned += 1;
                    if round.registration.is_some() {
                        registered += 1;
                    }
                }
            },
        )
        .expect("the loop runs");

        // The premise: the search really was off, so nothing here can be
        // attributed to it.
        assert_eq!(
            engine.stats().rounds,
            0,
            "the search ran, so a learning round could be riding on its cadence"
        );
        assert!(
            learned > 0,
            "twelve cycles produced no learning round at all; the cycle is not driving the desk"
        );
        assert!(
            registered > 0,
            "{learned} learning round(s) ran and none fitted a model, so nothing reached the \
             registry"
        );
        assert_eq!(
            engine.learning_stats().rounds as usize,
            learned,
            "the desk and the cycle disagree about how many rounds ran"
        );
    }

    #[test]
    fn a_replay_the_door_refuses_is_a_learning_outcome_and_the_node_keeps_cycling() {
        // The defect this pins: the deep brain opened a replay as
        // `Restricted`, the campaign's door refused the stream as neither
        // admitted nor generated, `maybe_learn` propagated the refusal with
        // `?`, and `run` returned out of its loop on the first due learning
        // round — a fact about one subject stopped the process. The refusal
        // is now the round's outcome, on the round line and counted, and the
        // loop goes on to its bound.
        //
        // Mutated by making `maybe_learn` return `Err` for
        // `Assembly::RefusedAtDoor` again — confirmed `run` then returns an
        // error on the first cycle and this fails, then restored.
        use qip_market_ingestion::adapter::DataAdapter;
        use qip_market_ingestion::replay::ReplayAdapter;
        use qip_market_ingestion::synthetic::{EnvironmentConfig, SyntheticEnvironment};
        use qip_observability::metrics::{labels, names};

        // A recording of the synthetic exchange, replayed with no
        // `# recorded-from:` declaration: `Restricted`, and admitted by
        // nobody.
        let mut environment = SyntheticEnvironment::demo(
            start(),
            EnvironmentConfig {
                seed: 7,
                step: Duration::from_mins(1),
                ..EnvironmentConfig::default()
            },
        );
        let mut records = Vec::new();
        let mut at = start();
        for _ in 0..100 {
            at = at.saturating_add(Duration::from_mins(1));
            records.extend(environment.poll(at).expect("the exchange polls"));
        }
        let replay = ReplayAdapter::from_records("replay", records);
        assert_eq!(
            replay.licensing(),
            qip_financial::quality::LicensingClass::Restricted,
            "premise: an undeclared replay is restricted, so the door must refuse it"
        );

        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(at));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(3),
            ..brisk()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));
        let mut engine = crate::evolution::EvolutionEngine::new(
            crate::evolution::EvolutionConfig {
                every_cycles: 0,
                learning: crate::learning::LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..crate::learning::LearningConfig::default()
                },
                ..crate::evolution::EvolutionConfig::default()
            },
            Box::new(replay),
            crate::evolution::CardProvenance::Replayed,
            7,
            Universe::new(),
        )
        .expect("the engine assembles");

        let mut refused = Vec::new();
        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            Some(&mut engine),
            |outcome| {
                if let Some(round) = &outcome.learning {
                    refused.push(round.refused_by_door.clone());
                }
            },
        )
        .expect("a door refusal must not stop the node loop");

        assert_eq!(summary.stopped_because, Stop::CycleLimit);
        assert_eq!(summary.cycles, 3, "the node did not keep cycling");
        // Premise: the learning desk was due and history was deep enough,
        // so a round ran every cycle and each was the door's refusal.
        assert_eq!(refused.len(), 3, "a learning round did not run every cycle");
        for reason in &refused {
            let reason = reason
                .as_deref()
                .expect("the round's outcome is the door's refusal, not a fit");
            assert!(
                reason.contains("holds no admission for it"),
                "the outcome does not name the door: {reason}"
            );
        }
        assert_eq!(engine.learning_stats().refused_at_door, 3);
        assert_eq!(
            platform.telemetry().metrics.snapshot().counter(
                names::RESEARCH_CAMPAIGNS_REFUSED,
                &labels([("gate", crate::campaign::GATE_DOOR)])
            ),
            3,
            "each refusal is counted"
        );
        assert!(
            platform.reference_ledger().is_empty(),
            "a refused stream must reference nothing"
        );
    }

    #[test]
    fn a_bounded_run_exits_when_its_last_cycle_lands_rather_than_sleeping_out_the_cadence() {
        // At the deployed cadence the difference between deciding before the
        // wait and deciding after it is five minutes of a run that had already
        // finished. Asserted with a wall clock because the defect is a sleep,
        // and a sleep is invisible to a manual clock.
        let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
        let mut platform = platform(clock.clone());
        let config = DeepBrainConfig {
            max_cycles: Some(1),
            // The deployed cadence, so this is the real number and not a
            // shortened stand-in for it.
            cycle_interval: Duration::from_secs(300),
            ..DeepBrainConfig::default()
        };
        let status = shared(&config);
        let stop = Arc::new(AtomicBool::new(false));

        let began = std::time::Instant::now();
        let summary = run(
            &mut platform,
            &archive(),
            &config,
            &status,
            &stop,
            &clock,
            0,
            None,
            |_| {},
        )
        .expect("the loop runs");
        let took = began.elapsed();

        assert_eq!(summary.cycles, 1);
        assert_eq!(summary.stopped_because, Stop::CycleLimit);
        assert!(
            took < std::time::Duration::from_secs(30),
            "a one-cycle run took {took:?}; it waited out a cadence it had already decided \
             not to use"
        );
    }

    #[test]
    fn a_quiesce_outranks_a_bound_so_the_reason_reported_is_the_one_somebody_caused() {
        let config = DeepBrainConfig {
            max_cycles: Some(1),
            ..DeepBrainConfig::default()
        };
        let quiesced = AtomicBool::new(true);
        assert_eq!(
            should_stop(&config, 5, Duration::ZERO, &quiesced),
            Some(Stop::Requested),
            "a node that was asked to stop reported a bound instead"
        );

        let running = AtomicBool::new(false);
        assert_eq!(
            should_stop(&config, 1, Duration::ZERO, &running),
            Some(Stop::CycleLimit)
        );
        assert_eq!(
            should_stop(&config, 0, Duration::ZERO, &running),
            None,
            "a node inside every bound was told to stop"
        );
    }

    #[test]
    fn a_run_with_no_bounds_at_all_only_ends_when_it_is_asked_to() {
        // The deployed case: this node stays up until something stops it, so
        // nothing but a quiesce may end the loop.
        let unbounded = DeepBrainConfig::default();
        let running = AtomicBool::new(false);
        assert_eq!(
            should_stop(&unbounded, 10_000, Duration::from_days(30), &running),
            None,
            "an unbounded node stopped itself after enough cycles or enough time"
        );
    }

    #[test]
    fn every_way_the_loop_can_end_says_why_in_words_an_operator_can_read() {
        for stop in [Stop::CycleLimit, Stop::TimeLimit, Stop::Requested] {
            assert!(
                stop.as_str().len() > 10,
                "{stop:?} has no readable reason attached"
            );
        }
    }
}
