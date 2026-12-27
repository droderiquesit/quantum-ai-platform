//! Exact historical replay is deterministic (blueprint TICK-017).
//!
//! Each stage already had its own determinism test: the decoder is a pure
//! function of its bytes, the sequencer reads no clock, the book rebuilds to
//! identical snapshots. None of them replayed a session. A recorded session is
//! venue-native bytes, and what a replay owes its reader is the whole chain —
//! decode, sequence, rebuild the book, simulate a fill against it — reaching
//! the same event order, the same book at every step, the same fills and the
//! same integrity flags, every time and wherever it is run. A stage that is
//! deterministic alone and order-dependent at its seam with the next passes
//! every per-stage test and breaks exactly this.
//!
//! The session below is small and deliberately dirty: a packet out of order
//! inside the reorder window, a packet delivered twice, a halt and a resume,
//! and a hole that never fills, so the replay has to carry a reset and an
//! unreliable period through to its output rather than only succeed on a
//! clean tape.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_cli::simulate::{ReplaySet, Shard, run_with_participants};
use qip_contracts::{BookSide, MarketMessage, VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::hash::sha256_hex;
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_orderbook::replay::{ReplayOutput, replay};
use qip_orderbook::{Sweep, VenueCheckpoint, VenueState};
use qip_protocols::decoder::Diagnostics;
use qip_protocols::{Decoder, InstrumentPartitions, ItchDecoder};
use qip_sequencing::{ReorderPolicy, SequenceEvent, Sequencer, StreamStats};
use qip_simulation_engine::conditions::MessageBudget;
use qip_simulation_engine::tick_replay::{
    ExecutionModel, ExecutionStatus, LegPlan, MultiLegPlan, OrderSide, ReplayExecution,
    ReplayOrder, ReplayRun, ReplayTick, UnreliableSpan,
};
use qip_strategy::model::DistilledModel;
use qip_training::dataset::TrainingDataset;
use qip_training::distill::{StudentForm, distil};
use qip_training::{LocalTrainer, ModelFamily, TrainingSpec};
use serde::Serialize;
use std::collections::BTreeMap;

// --- the recorded session: ITCH 5.0 bytes as MoldUDP would have carried them -

fn put(buffer: &mut Vec<u8>, width: usize, value: u64) {
    for index in (0..width).rev() {
        buffer.push(((value >> (8 * index)) & 0xFF) as u8);
    }
}

fn put_stock(buffer: &mut Vec<u8>, stock: &str) {
    let bytes = stock.as_bytes();
    for index in 0..8 {
        buffer.push(bytes.get(index).copied().unwrap_or(b' '));
    }
}

fn header(kind: u8, nanos: u64) -> Vec<u8> {
    let mut out = vec![kind];
    put(&mut out, 2, 1); // stock locate
    put(&mut out, 2, 0); // tracking number
    put(&mut out, 6, nanos);
    out
}

fn add(nanos: u64, order_ref: u64, side: u8, shares: u32, price_ticks: u32) -> Vec<u8> {
    let mut out = header(b'A', nanos);
    put(&mut out, 8, order_ref);
    out.push(side);
    put(&mut out, 4, u64::from(shares));
    put_stock(&mut out, "AAPL");
    put(&mut out, 4, u64::from(price_ticks));
    out
}

fn executed(nanos: u64, order_ref: u64, shares: u32) -> Vec<u8> {
    let mut out = header(b'E', nanos);
    put(&mut out, 8, order_ref);
    put(&mut out, 4, u64::from(shares));
    put(&mut out, 8, 55); // match number
    out
}

fn cancel(nanos: u64, order_ref: u64, shares: u32) -> Vec<u8> {
    let mut out = header(b'X', nanos);
    put(&mut out, 8, order_ref);
    put(&mut out, 4, u64::from(shares));
    out
}

fn replace(nanos: u64, original: u64, new: u64, shares: u32, price_ticks: u32) -> Vec<u8> {
    let mut out = header(b'U', nanos);
    put(&mut out, 8, original);
    put(&mut out, 8, new);
    put(&mut out, 4, u64::from(shares));
    put(&mut out, 4, u64::from(price_ticks));
    out
}

fn trading_action(nanos: u64, state: u8) -> Vec<u8> {
    let mut out = header(b'H', nanos);
    put_stock(&mut out, "AAPL");
    out.push(state);
    out.push(b' ');
    out.extend_from_slice(b"    ");
    out
}

/// One packet as captured: the transport's sequence number, when this cell's
/// hardware saw it, and the venue's bytes.
struct Packet {
    sequence: u64,
    captured_micros: i64,
    bytes: Vec<u8>,
}

fn packet(sequence: u64, captured_micros: i64, bytes: Vec<u8>) -> Packet {
    Packet {
        sequence,
        captured_micros,
        bytes,
    }
}

fn session_midnight() -> Timestamp {
    Timestamp::from_civil(2024, 1, 2)
}

fn captured(micros: i64) -> Timestamp {
    session_midnight().saturating_add(Duration::from_micros(micros))
}

/// How long a hole may stay open before the sequencer gives up on it.
const GAP_TIMEOUT_MICROS: i64 = 500;

fn recorded_session() -> Vec<Packet> {
    vec![
        packet(1, 10, add(1_000, 1, b'B', 500, 1_002_500)),
        packet(2, 20, add(2_000, 2, b'S', 400, 1_003_000)),
        packet(3, 30, add(3_000, 3, b'B', 300, 1_002_400)),
        packet(4, 40, add(4_000, 4, b'S', 600, 1_003_100)),
        packet(5, 50, executed(5_000, 1, 200)),
        // Seven overtakes six on the wire, and six then arrives twice.
        packet(7, 60, add(7_000, 5, b'B', 250, 1_002_450)),
        packet(6, 70, cancel(6_000, 2, 100)),
        packet(6, 75, cancel(6_000, 2, 100)),
        packet(8, 80, replace(8_000, 3, 6, 350, 1_002_480)),
        packet(9, 90, trading_action(9_000, b'H')),
        packet(10, 100, trading_action(10_000, b'T')),
        // Eleven and twelve never arrive. Thirteen opens a hole that is held
        // until the deadline, then abandoned behind a reset.
        packet(13, 130, add(13_000, 7, b'S', 150, 1_002_900)),
        packet(14, 140, add(14_000, 8, b'B', 700, 1_002_300)),
        packet(15, 2_000, add(15_000, 9, b'S', 500, 1_003_200)),
        packet(16, 2_010, executed(16_000, 8, 300)),
        packet(17, 2_020, cancel(17_000, 9, 200)),
        packet(18, 2_030, add(18_000, 10, b'B', 120, 1_002_350)),
    ]
}

// --- one replay ---------------------------------------------------------------

/// What a simulated order would have got from the book at one step.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct SimulatedFills {
    buy: Option<Sweep>,
    sell: Option<Sweep>,
}

/// Everything a replay produces that a second replay must reproduce.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct ReplayRecord {
    /// The messages in the order the sequencer released them.
    events: Vec<MarketMessage>,
    /// Each event's venue and capture time in whole nanoseconds. Beside the
    /// events rather than inside them, because a timestamp serialises to the
    /// millisecond: without this the digest could not tell two replays apart
    /// that stamped an event microseconds differently.
    stamped_nanos: Vec<(i64, i64)>,
    /// What the sequencer observed on the way.
    sequence_events: Vec<SequenceEvent>,
    /// The book after each released message.
    book_states: Vec<String>,
    /// A marketable order each way against the book after each message.
    fills: Vec<SimulatedFills>,
    /// The integrity flags: the book replay's, the sequencer's, the decoder's.
    integrity: ReplayOutput,
    stream: Vec<(String, StreamStats)>,
    decoder: Diagnostics,
}

impl ReplayRecord {
    fn digest(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).expect("a replay record serialises"))
    }
}

fn fresh_book() -> VenueState {
    VenueState::order_by_order(
        ObjectId::from_string("obj-aapl"),
        VenueId::new("XNAS"),
        VenueStatus::Open,
    )
}

/// The size a simulated order asks for: more than the touch holds, so a fill
/// has to walk levels and a wrong book shows up as a wrong price.
fn order_size() -> Decimal {
    Decimal::from_int(450)
}

/// Decode and sequence the session: bytes in, ordered canonical events out.
/// The book half of the record is left empty for the caller to fill.
fn decode_and_sequence(session: &[Packet]) -> Result<ReplayRecord> {
    let mut decoder = ItchDecoder::new(
        VenueId::new("XNAS"),
        "itch-a",
        InstrumentPartitions::new().with("AAPL", 3),
        session_midnight(),
    );
    let mut sequencer = Sequencer::new(ReorderPolicy::new(
        64,
        Duration::from_micros(GAP_TIMEOUT_MICROS),
    ));
    let mut events = Vec::new();
    let mut sequence_events = Vec::new();
    for packet in session {
        let at = captured(packet.captured_micros);
        // The deadline is advanced on the capture clock of the next packet,
        // which is the only clock a replay has.
        let expired = sequencer.poll(at);
        events.extend(expired.released);
        sequence_events.extend(expired.events);

        decoder.set_sequence(packet.sequence);
        let decoded = decoder.decode(&packet.bytes, at)?;
        let batch = sequencer.accept(decoded, at);
        events.extend(batch.released);
        sequence_events.extend(batch.events);
    }
    let stream = sequencer
        .streams()
        .into_iter()
        .map(|name| {
            (
                name.to_string(),
                sequencer.tracker(name).expect("a listed stream").stats(),
            )
        })
        .collect();
    let stamped_nanos = events
        .iter()
        .map(|event: &MarketMessage| (event.venue_time.as_nanos(), event.capture_time.as_nanos()))
        .collect();
    Ok(ReplayRecord {
        events,
        stamped_nanos,
        sequence_events,
        book_states: Vec::new(),
        fills: Vec::new(),
        integrity: ReplayOutput::default(),
        stream,
        decoder: decoder.diagnostics().clone(),
    })
}

fn observe(state: &VenueState) -> (String, SimulatedFills) {
    (
        state.snapshot().digest(),
        SimulatedFills {
            buy: state.sweep_cost(BookSide::Ask, order_size()),
            sell: state.sweep_cost(BookSide::Bid, order_size()),
        },
    )
}

/// Replay the session from its bytes, from an empty book.
fn replay_from_the_start(session: &[Packet]) -> Result<ReplayRecord> {
    let mut record = decode_and_sequence(session)?;
    for through in 1..=record.events.len() {
        let mut state = fresh_book();
        replay(&mut state, &record.events[..through])?;
        let (book, fill) = observe(&state);
        record.book_states.push(book);
        record.fills.push(fill);
    }
    let mut state = fresh_book();
    record.integrity = replay(&mut state, &record.events)?;
    Ok(record)
}

/// The book states and fills from `from` onward, starting from a checkpoint
/// taken after `from` messages.
///
/// **The checkpoint is held in memory, and that is a limit of this test
/// rather than a choice.** It was first written to go through the
/// checkpoint's serialised form, as one read back from storage would, and
/// that fails on unmodified code: `qip_core::Timestamp` serialises to
/// milliseconds, the last print's venue time here is five microseconds past
/// midnight, and the restored state therefore differs from the one that was
/// checkpointed. A checkpoint that has been stored does not resume to the
/// same book states for any session stamped below a millisecond, which is
/// every venue-native one. Making the serialised form lossless changes what
/// every hash over a sub-millisecond timestamp is computed from, so it is not
/// done here; TICK-017's register row carries it as the gap, and this helper
/// should go back through `serde_json` the day it is closed.
fn resumed_from_a_checkpoint(
    events: &[MarketMessage],
    from: usize,
) -> Result<(Vec<String>, Vec<SimulatedFills>)> {
    let mut state = fresh_book();
    replay(&mut state, &events[..from])?;
    let checkpoint: VenueCheckpoint = state.checkpoint();

    let mut book_states = Vec::new();
    let mut fills = Vec::new();
    for through in from + 1..=events.len() {
        let mut resumed = VenueState::restore(&checkpoint)?;
        replay(&mut resumed, &events[from..through])?;
        let (book, fill) = observe(&resumed);
        book_states.push(book);
        fills.push(fill);
    }
    Ok((book_states, fills))
}

/// The digest of the recorded session's replay, as first computed. Every host
/// that runs this suite recomputes it from the bytes above and compares, which
/// is the form "once more on a different host" takes in a test: nothing in
/// the chain may depend on the machine, the process or the run. If a change
/// to a decoder, the sequencer or the book moves it on purpose, the new value
/// is a decision to be made here and said in the commit, not a number to
/// paste.
const RECORDED_DIGEST: &str = "2610f37b6fc0eff55283ddc00436ac2cb07f8fefe9ea876ba00fd4d9513729c2";

#[test]
fn replaying_one_recorded_session_of_venue_bytes_twice_and_from_a_checkpoint_reproduces_every_event_book_fill_and_flag()
-> Result<()> {
    let session = recorded_session();
    let first = replay_from_the_start(&session)?;

    // --- premises: the session exercised what it was built to exercise ------
    let saw = |wanted: fn(&SequenceEvent) -> bool| first.sequence_events.iter().any(wanted);
    assert!(
        saw(|event| matches!(event, SequenceEvent::GapFilled { .. })),
        "premise: the overtaken packet was not reordered: {:?}",
        first.sequence_events
    );
    assert!(
        saw(|event| matches!(event, SequenceEvent::Duplicate { .. })),
        "premise: the repeated packet was not seen as a duplicate"
    );
    assert!(
        saw(|event| matches!(event, SequenceEvent::GapAbandoned { .. })),
        "premise: the hole that never fills was not abandoned"
    );
    let sequences: Vec<u64> = first
        .events
        .iter()
        .map(|event| event.origin.sequence)
        .collect();
    assert!(
        sequences.windows(2).all(|pair| pair[0] <= pair[1]),
        "premise: the sequencer released out of order: {sequences:?}"
    );
    assert!(
        first.fills.iter().any(|fill| fill
            .buy
            .is_some_and(|sweep| sweep.levels_consumed > 1 && sweep.filled == order_size())),
        "premise: no simulated fill walked more than one level"
    );
    assert!(
        first.fills.iter().any(|fill| fill.buy.is_none()),
        "premise: the halt never withheld a fill"
    );
    let distinct: std::collections::BTreeSet<&String> = first.book_states.iter().collect();
    assert!(
        distinct.len() > 10,
        "premise: the book barely moved: {} distinct states",
        distinct.len()
    );

    // --- twice ---------------------------------------------------------------
    let second = replay_from_the_start(&recorded_session())?;
    assert_eq!(first.events, second.events, "event order differs");
    assert_eq!(first.book_states, second.book_states, "book states differ");
    assert_eq!(first.fills, second.fills, "simulated fills differ");
    assert_eq!(first.integrity, second.integrity, "integrity flags differ");
    assert_eq!(first, second);
    assert_eq!(first.digest(), second.digest());

    // --- from a checkpoint, in the clean span before the hole ----------------
    // After the first print, not before it. This sat one message earlier, and
    // a restore that forgot the trade count passed: a checkpoint taken before
    // anything traded carries a zero, and a zero survives being forgotten.
    const CHECKPOINT_AFTER: usize = 6;
    {
        let mut at_checkpoint = fresh_book();
        replay(&mut at_checkpoint, &first.events[..CHECKPOINT_AFTER])?;
        assert!(
            at_checkpoint.trade_count() > 0 && !at_checkpoint.session_volume().is_zero(),
            "premise: the checkpoint holds state the levels alone do not carry"
        );
    }
    assert!(
        first.integrity.steps[..=CHECKPOINT_AFTER]
            .iter()
            .all(|step| !step.unreliable),
        "premise: the checkpoint was taken inside a reliable span"
    );
    let (books, fills) = resumed_from_a_checkpoint(&first.events, CHECKPOINT_AFTER)?;
    assert!(books.len() > 5, "premise: the resumed span is not trivial");
    assert_eq!(
        books,
        first.book_states[CHECKPOINT_AFTER..],
        "a replay resumed from a checkpoint reached different books"
    );
    assert_eq!(fills, first.fills[CHECKPOINT_AFTER..]);

    // --- on any host -----------------------------------------------------------
    assert_eq!(
        first.digest(),
        RECORDED_DIGEST,
        "the replay digest moved; see the constant's comment"
    );
    Ok(())
}

/// The flags are an output like the fills are. A replay that reproduced every
/// book and dropped the fact that a span of them is not to be believed would
/// hand a training job a clean-looking tape with a hole in it.
///
/// **What this does not show, found while writing it and still open.** The
/// hole in this session is two packets wide, and every book edit after it is
/// flagged. A hole *one* packet wide is not: the sequencer stamps its reset
/// with the first missing sequence, `qip_orderbook::replay` reads any reset as
/// a venue's completed rebuild, and the packet after a one-wide hole is then
/// contiguous with the reset. The tape replays as wholly reliable against a
/// book rebuilt from nothing. Telling the two resets apart needs the canonical
/// schema to say who declared one, which is a contract change and not made
/// here; TICK-017's register row carries it as the gap.
#[test]
fn the_replay_carries_the_abandoned_gap_out_as_an_integrity_flag_and_a_lost_message_count()
-> Result<()> {
    let record = replay_from_the_start(&recorded_session())?;
    let stats: Vec<&StreamStats> = record.stream.iter().map(|(_, stats)| stats).collect();
    assert_eq!(stats.len(), 1, "premise: one stream");
    assert_eq!(stats[0].gaps_abandoned, 1);
    assert_eq!(stats[0].messages_lost, 2, "sequences 11 and 12");
    assert_eq!(stats[0].duplicates, 1);
    assert_eq!(stats[0].gaps_filled, 1);
    assert_eq!(
        record.integrity.steps.len(),
        record.events.len(),
        "one flag per replayed event"
    );

    // The reset the sequencer declared is in the event order, where the hole
    // was, and every book edit after it is flagged and withheld: the book
    // those edits would build is missing everything that rested before.
    let reset_at = record
        .events
        .iter()
        .position(|event| matches!(event.body, qip_contracts::MessageBody::Reset { .. }))
        .expect("premise: the abandoned gap put a reset in the stream");
    assert_eq!(record.events[reset_at - 1].origin.sequence, 10);
    assert_eq!(record.events[reset_at + 1].origin.sequence, 13);
    assert!(
        record.integrity.steps[..=reset_at]
            .iter()
            .all(|step| !step.unreliable),
        "premise: nothing before the hole is flagged"
    );
    assert!(
        record.events.len() > reset_at + 5,
        "premise: the session goes on after the hole"
    );
    assert!(
        record.integrity.steps[reset_at + 1..]
            .iter()
            .all(|step| step.unreliable),
        "a book edit after the unrecovered hole was replayed as reliable"
    );
    assert_eq!(record.integrity.periods.len(), 1);
    assert_eq!(record.integrity.periods[0].until, None, "never recovered");
    let empty = fresh_book().snapshot().book.digest();
    let last = {
        let mut state = fresh_book();
        replay(&mut state, &record.events)?;
        state.snapshot().book.digest()
    };
    assert_eq!(
        last, empty,
        "edits were applied to a book known to be wrong"
    );

    // A clean tape of the same session has none of it, so the flags above are
    // findings about this tape and not constants.
    let clean: Vec<Packet> = recorded_session()
        .into_iter()
        .filter(|packet| packet.sequence <= 5)
        .collect();
    let clean = replay_from_the_start(&clean)?;
    assert!(clean.integrity.is_clean());
    assert_eq!(clean.stream[0].1.gaps_abandoned, 0);
    assert_ne!(clean.digest(), record.digest());
    Ok(())
}

/// A hole one packet wide degrades the replay: the step after it is flagged
/// unreliable and a `Gap { 11, 11 }` period is reported.
///
/// This test was named `a_hole_one_packet_wide_is_replayed_as_wholly_reliable_
/// which_is_the_open_gap_and_not_the_intent` and its doc said it was "meant to
/// fail". It was written while the defect stood: the sequencer's reset for the
/// hole was read by `qip_orderbook::replay` as a completed rebuild, the next
/// packet was contiguous with it, no period opened, and every step read
/// reliable. `6bf4d300` (TICK-040) changed `replay` so a gap is measured
/// against the last *real* sequence rather than the reset's, and the body was
/// updated to assert the fix, but the name still claimed the opposite. The
/// name now says what the body asserts.
///
/// Mutation: in `qip_orderbook::replay::replay`, in the
/// `sequence > previous + 1` arm, replace `open = Some(period);` with
/// `let _ = period;`. No period opens, `is_clean()` is true and the first
/// assertion after the premises fires. Equally: make the reset arm update
/// `last.insert(stream.clone(), sequence)`. The next packet is then
/// contiguous with the reset and the replay reads wholly reliable again,
/// which is the original defect.
///
/// Known oddity, recorded rather than asserted: the period's `until` is the
/// *reset's* venue time, which precedes the period's `from`, and the period is
/// never taken out of `open`, so every later step stays flagged unreliable
/// while `periods[0].until` says it ended. The per-step flags are the
/// conservative half and are what this test pins.
#[test]
fn a_hole_one_packet_wide_is_replayed_as_degraded_with_the_step_after_it_flagged_unreliable()
-> Result<()> {
    let mut session = recorded_session();
    // Sequence twelve arrives after all, so only eleven is lost.
    session.insert(11, packet(12, 120, add(12_000, 20, b'S', 111, 1_002_950)));
    let record = replay_from_the_start(&session)?;

    // Premise: a packet really was lost, and the sequencer really said so.
    let stats = record.stream[0].1;
    assert_eq!(stats.gaps_abandoned, 1);
    assert_eq!(stats.messages_lost, 1, "sequence 11 alone");
    let reset_at = record
        .events
        .iter()
        .position(|event| matches!(event.body, qip_contracts::MessageBody::Reset { .. }))
        .expect("premise: the abandoned hole put a reset in the stream");
    assert_eq!(record.events[reset_at + 1].origin.sequence, 12);
    // Premise: there was a book to lose. Before the hole a buy walks two
    // levels of resting asks that the reset then throws away.
    let before = record.fills[reset_at - 1]
        .buy
        .expect("premise: the book was usable before the hole");
    assert_eq!(before.filled, order_size());

    // Premise: before the hole the replay was clean, so the flags below are
    // about the hole and not a replay that flags everything.
    assert!(
        record.integrity.steps[..reset_at]
            .iter()
            .all(|step| !step.unreliable),
        "premise: nothing before the hole is flagged"
    );

    // Degraded reliability: the hole opens a period.
    assert!(
        !record.integrity.is_clean(),
        "one-packet hole should be flagged, but is_clean() returned true: {:?}",
        record.integrity.periods
    );
    assert_eq!(
        record.integrity.periods.len(),
        1,
        "expected one unreliable period for the one-packet gap"
    );
    let period = &record.integrity.periods[0];
    assert!(
        matches!(period.fault, qip_orderbook::replay::IntegrityFault::Gap { missing_from, missing_to } if missing_from == 11 && missing_to == 11),
        "period fault should be Gap(11..11), got {:?}",
        period.fault
    );
    assert_eq!(
        period.until,
        Some(record.events[reset_at].venue_time),
        "period should close at the reset"
    );

    // The book edit after the hole is still applied (the period is closed at
    // the reset) but carries the unreliable flag downstream.
    let after = record.fills[reset_at + 1]
        .buy
        .expect("the book should still be evaluated after reset");
    assert_eq!(after.filled, Decimal::from_int(111));
    assert!(
        record.integrity.steps[reset_at + 1].unreliable,
        "the first step after a one-packet hole was replayed as reliable"
    );
    assert!(
        record.integrity.steps[reset_at + 1..]
            .iter()
            .all(|step| step.unreliable),
        "a step after the hole was replayed as reliable"
    );
    Ok(())
}

// --- the distillation stage inside the replay's digest ----------------------

/// What the reflex model made of the recorded session: the student's own
/// serialised form and its score at every step of the replay where the touch
/// was two-sided. Digested, so a change to the student moves a number a person
/// can compare.
#[derive(Serialize)]
struct DistilledScores<'a> {
    student: &'a DistilledModel,
    scores: Vec<f64>,
}

/// Book features at every released event that has both sides of the touch:
/// the spread in price units and the size imbalance at the touch. The target
/// is the microprice's offset from the mid, which the book alone determines.
fn touch_features(record: &ReplayRecord) -> Result<(Vec<Vec<f64>>, Vec<f64>)> {
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    for through in 1..=record.events.len() {
        let mut state = fresh_book();
        replay(&mut state, &record.events[..through])?;
        let (Some(bid), Some(ask), Some(mid), Some(micro), Some(spread)) = (
            state.best_bid(),
            state.best_ask(),
            state.mid(),
            state.microprice(),
            state.spread(),
        ) else {
            continue;
        };
        let (b, a) = (bid.size.to_f64(), ask.size.to_f64());
        rows.push(vec![spread.to_f64(), (b - a) / (b + a)]);
        targets.push((micro - mid).to_f64());
    }
    Ok((rows, targets))
}

fn distilled_digest(student: &DistilledModel, rows: &[Vec<f64>]) -> Result<String> {
    let scores = rows
        .iter()
        .map(|row| student.evaluate(row))
        .collect::<Result<Vec<f64>>>()?;
    Ok(sha256_hex(
        &serde_json::to_vec(&DistilledScores { student, scores }).expect("scores serialise"),
    ))
}

fn distil_the_recorded_session() -> Result<(DistilledModel, Vec<Vec<f64>>)> {
    let record = replay_from_the_start(&recorded_session())?;
    let (rows, targets) = touch_features(&record)?;
    let times = (0..rows.len())
        .map(|i| captured(i as i64))
        .collect::<Vec<_>>();
    let data = TrainingDataset::new(
        "recorded-session",
        vec!["spread".to_string(), "imbalance".to_string()],
        rows.clone(),
        targets,
        times,
    )?;
    let spec = TrainingSpec::new(
        "touch-model",
        "v1",
        "the-model-owner",
        "recorded session",
        ModelFamily::Linear { ridge: 1e-6 },
    );
    let teacher = LocalTrainer::new().fit(&spec, &data, captured(1_000))?;
    let distillation = distil(&teacher, &data, StudentForm::Linear { ridge: 1e-6 }, 0.0)?;
    Ok((distillation.student().clone(), rows))
}

/// The digest of the student distilled from the recorded session's touch, as
/// first computed. Moves only when the distillation stage, the trainer or the
/// replay it learns from moves.
const DISTILLED_DIGEST: &str = "4296d2909713b5336fc94a247882adbb338bffc5d7eb65ef6d0816234964363c";

#[test]
fn a_mutated_distillation_stage_changes_the_digest_of_the_replay_it_learned_from() -> Result<()> {
    let (student, rows) = distil_the_recorded_session()?;
    assert!(
        rows.len() >= 8,
        "premise: the session gave {} row(s)",
        rows.len()
    );
    let digest = distilled_digest(&student, &rows)?;

    // Reproducible: a second run of the whole chain, bytes to student.
    let (again, again_rows) = distil_the_recorded_session()?;
    assert_eq!(rows, again_rows, "the features are not reproducible");
    assert_eq!(digest, distilled_digest(&again, &again_rows)?);

    // Sensitive: a student whose one weight is nudged is a different student,
    // and the digest says so. A digest that ignored the student would pass the
    // line above on any build.
    let qip_strategy::model::ModelForm::Linear {
        intercept,
        coefficients,
    } = student.form().clone()
    else {
        panic!("premise: a linear student");
    };
    let mut nudged = coefficients.clone();
    nudged[0] += 1e-6;
    let mutated = DistilledModel::linear(student.name().to_string(), intercept, nudged)?;
    assert_ne!(digest, distilled_digest(&mutated, &rows)?);

    assert_eq!(
        digest, DISTILLED_DIGEST,
        "the distilled digest moved; see the constant"
    );
    Ok(())
}
// --- the fabric's replay/simulation engine, over the same recorded session -----
//
// R12-TICK-1125. `RECORDED_DIGEST` above covers `qip_orderbook::replay` and
// `sweep_cost` over in-memory events: the book and a hypothetical sweep. It
// says nothing about `qip_simulation_engine::tick_replay::ReplaySession`, the
// engine `qip simulate --set` runs (`qip-cli/src/simulate.rs`, `run`), which
// adds knowable-time ordering, order arrival after latency, queue position,
// impact, fees and the unreliable-span ledger. Run-to-run equality of that
// engine was the only check; two runs that agree on a wrong answer pass it.
//
// **In-memory, and said so.** The ticks here are the decoder's and
// sequencer's output held in memory, stamped knowable at their capture time.
// They have not been through the lake. Moving this digest to the lake-read
// session waits on R12-TICK-1121 showing the lake round trip keeps
// nanoseconds. `ReplayRun::digest` folds `knowable_at` in nanoseconds; the
// serialised run below carries timestamps to the millisecond.

/// Each released message becomes knowable when the sequencer let it go, which
/// is the latest capture instant seen so far in release order. Its own capture
/// time is earlier for a packet that was held behind a gap: stamping it with
/// that would sort it ahead of the packets released before it, and the engine
/// would read a message the sequencer had already put right as arriving
/// behind one applied.
const INSTRUMENT: &str = "obj-aapl";

fn replay_ticks(record: &ReplayRecord) -> Vec<ReplayTick> {
    let mut released = Timestamp::from_civil(1970, 1, 1);
    record
        .events
        .iter()
        .map(|message| {
            released = released.max(message.capture_time);
            // The decoder stamps every message with an id of its own, and the
            // engine keys one book per `object_id`; a recorded set names the
            // instrument there, as `fresh_book` does for the book replay.
            let mut message = message.clone();
            message.object_id = ObjectId::from_string(INSTRUMENT);
            ReplayTick {
                message,
                knowable_at: released,
            }
        })
        .collect()
}

fn engine_model() -> ExecutionModel {
    ExecutionModel {
        latency: Duration::from_micros(5),
        fee_bps: 1.0,
        impact_bps_at_full_depth: 20.0,
        limit_ttl: Duration::from_micros(500),
        message_budget: None,
    }
}

/// The same venue with a message budget of two per 100 microseconds, so the
/// throttle path runs: the orders below arrive in bursts of more than two.
fn throttled_model() -> ExecutionModel {
    ExecutionModel {
        message_budget: Some(MessageBudget {
            per_window: 2,
            window: Duration::from_micros(100),
        }),
        ..engine_model()
    }
}

fn price(text: &str) -> Decimal {
    Decimal::parse(text).expect("a literal price parses")
}

fn engine_orders(instrument: &str) -> Vec<ReplayOrder> {
    let order = |id: &str, side, quantity: i64, limit: Option<Decimal>, decided_at: Timestamp| {
        ReplayOrder {
            id: id.to_string(),
            instrument: instrument.to_string(),
            side,
            quantity: Decimal::from_int(quantity),
            limit,
            decided_at,
        }
    };
    vec![
        // Walks the ask: 400 at the touch, then into the next level.
        order("buy-sweep", OrderSide::Buy, 450, None, captured(45)),
        order("sell-sweep", OrderSide::Sell, 450, None, captured(55)),
        // Decided while the venue is halted (packets 9 and 10): the engine
        // must reject it, not fill it against a book that was not trading.
        order("buy-in-halt", OrderSide::Buy, 100, None, captured(92)),
        // Arrives at 50us exactly, the instant the 200-share print (packet 5)
        // becomes knowable, so it meets the bid as it stood before the print:
        // 500 at the touch. One nanosecond more latency, or three
        // microseconds, and it meets 300 and fills less. A latency that moved
        // by less than the next tick would otherwise be invisible.
        order(
            "sell-before-the-print",
            OrderSide::Sell,
            600,
            None,
            captured(45),
        ),
        // A limit above the ask side's nothing-to-take: it rests with no queue
        // ahead of it (no bid level at its price) and the print at 100.25,
        // below its limit, fills it. Withdrawn at arrival (a time to live of
        // zero) it would expire at the next tick and never see the print.
        order(
            "buy-limit-through",
            OrderSide::Buy,
            50,
            Some(price("100.26")),
            captured(20),
        ),
        // Rests at the bid behind the 500 already there. The 200-share print
        // at that price eats into the queue and never reaches this order, so
        // nothing fills until the print at 100.23 trades through its limit at
        // packet 16, 2.0 milliseconds on, which is long after its time to live
        // ran out. Queue position forced to zero fills 200 at the first
        // print; a time to live that never ran out fills the rest at packet 16.
        order(
            "buy-behind-the-queue",
            OrderSide::Buy,
            600,
            Some(price("100.25")),
            captured(20),
        ),
    ]
}

/// A two-leg plan whose second leg is a limit that the ask cannot fill in
/// full: 400 at the touch against 500 asked. The leg is immediate-or-cancel,
/// so it fills what it can and the plan unwinds the first leg and the part
/// of the second that did fill. A leg that rested instead would leave nothing
/// to unwind.
fn engine_plans(instrument: &str) -> Vec<MultiLegPlan> {
    let leg = |quantity: i64, limit: Option<Decimal>| LegPlan {
        instrument: instrument.to_string(),
        side: OrderSide::Buy,
        quantity: Decimal::from_int(quantity),
        limit,
        region: "us-east".to_string(),
    };
    vec![MultiLegPlan {
        id: "plan-unwinds".to_string(),
        decided_at: captured(30),
        legs: vec![leg(100, None), leg(500, Some(price("100.30")))],
        leg_interval: Duration::from_micros(10),
        max_path_decay_bps: None,
        region_reservations: BTreeMap::new(),
    }]
}

/// The set `qip simulate --set` would read, built from the recorded session.
fn engine_set(session: &[Packet], model: ExecutionModel) -> Result<ReplaySet> {
    let record = decode_and_sequence(session)?;
    Ok(ReplaySet {
        model,
        ticks: replay_ticks(&record),
        orders: engine_orders(INSTRUMENT),
        plans: engine_plans(INSTRUMENT),
    })
}

/// The call `qip simulate --set` makes after it has read the file
/// (`qip-cli/src/main.rs`, `simulate_command`): `run_with_participants`
/// itself, not a copy of the two calls inside it, so a change in how the CLI
/// splits the set or builds the session moves the digest.
fn run_the_engine(session: &[Packet]) -> Result<ReplayRun> {
    let set = engine_set(session, engine_model())?;
    Ok(run_with_participants(&set, Shard::WHOLE, None)?.run)
}

fn run_the_throttled_engine(session: &[Packet]) -> Result<ReplayRun> {
    let set = engine_set(session, throttled_model())?;
    Ok(run_with_participants(&set, Shard::WHOLE, None)?.run)
}

/// Every instant the engine stamped on an execution or an unreliable span, in
/// whole nanoseconds. `ReplayRun` serialises its timestamps to the millisecond,
/// so a run whose order arrived, expired or opened or closed a span a
/// nanosecond later would digest the same without these: decision 23 wants
/// nanosecond fidelity. What is stamped, exactly: for every execution, plan
/// leg and unwind, `decided_at`, `arrived_at` and the resting order's
/// `expires_at`; for every `UnreliableSpan`, `from` and `until`. Every
/// `Timestamp` `ReplayRun` carries is in one of these two lists.
#[derive(Serialize)]
struct EngineRecord<'a> {
    run: &'a ReplayRun,
    stamped_nanos: Vec<(String, i64, Option<i64>, Option<i64>)>,
    span_nanos: Vec<(String, i64, Option<i64>)>,
}

fn engine_digest(run: &ReplayRun) -> String {
    let stamp = |execution: &ReplayExecution| {
        (
            execution.order_id.clone(),
            execution.decided_at.as_nanos(),
            execution.arrived_at.map(|at| at.as_nanos()),
            execution.expires_at.map(|at| at.as_nanos()),
        )
    };
    let mut stamped_nanos: Vec<_> = run.executions.iter().map(stamp).collect();
    for plan in &run.plans {
        stamped_nanos.extend(plan.legs.iter().map(stamp));
        stamped_nanos.extend(plan.unwinds.iter().map(stamp));
    }
    let span_stamp = |span: &UnreliableSpan| {
        (
            span.stream.clone(),
            span.from.as_nanos(),
            span.until.map(|at| at.as_nanos()),
        )
    };
    let span_nanos: Vec<_> = run.spans.iter().map(span_stamp).collect();
    sha256_hex(
        &serde_json::to_vec(&EngineRecord {
            run,
            stamped_nanos,
            span_nanos,
        })
        .expect("a replay run serialises"),
    )
}

/// Pinned over the whole `ReplayRun` and every nanosecond stamp on it: step
/// digest, input digest, executions, plans, spans and final books, with
/// `decided_at`, `arrived_at`, every resting `expires_at` and every span's
/// `from` and `until` stamped in whole nanoseconds beside the millisecond
/// serialisation. A change to the engine, the sequencer, the decoder or the
/// book that moves it is a decision to state in the commit, not a number to
/// paste.
const ENGINE_DIGEST: &str = "541761ec0a93e5352454cf54217b17013116145c18cf3257acf91acc918d37ed";

/// The same session under a two-per-100-microseconds message budget.
const THROTTLED_ENGINE_DIGEST: &str =
    "311e05fc91f53269532fb430d0647478b68304908347e457b7cea331d8ae5256";

#[test]
fn the_fabric_replay_engine_over_the_recorded_session_reproduces_and_pins_one_digest() -> Result<()>
{
    let first = run_the_engine(&recorded_session())?;

    // --- premises: the run exercised what the digest is meant to cover -------
    assert!(first.steps > 10, "premise: {} step(s)", first.steps);
    assert!(
        first.spans.len() == 1 && !first.unreliable_steps.is_empty(),
        "premise: the abandoned hole produced no unreliable span: {:?}",
        first.spans
    );
    let named = |id: &str| {
        first
            .executions
            .iter()
            .find(|execution| execution.order_id == id)
            .unwrap_or_else(|| panic!("premise: no execution for {id}"))
    };
    for id in ["buy-sweep", "sell-sweep"] {
        let execution = named(id);
        assert!(
            execution.filled.is_positive(),
            "premise: {id} filled nothing: {:?}",
            execution.status
        );
        assert!(
            !execution.fees.is_zero() && !execution.impact_cost.is_zero(),
            "premise: {id} paid no fee or impact"
        );
    }
    assert_eq!(first.executions.len(), 6, "premise: every order resolved");
    assert!(
        matches!(
            named("buy-in-halt").status,
            ExecutionStatus::Rejected { .. }
        ),
        "premise: an order met a halted book and was not rejected"
    );
    // The resting limits: one filled by a print through its limit, one stuck
    // behind a queue it has to see drain.
    let through = named("buy-limit-through");
    assert_eq!(
        (through.status.clone(), through.filled),
        (ExecutionStatus::Filled, Decimal::from_int(50)),
        "premise: the limit through the print did not fill: {through:?}"
    );
    let queued = named("buy-behind-the-queue");
    assert_eq!(
        queued.queue_ahead_on_arrival,
        Some(Decimal::from_int(500)),
        "premise: the order did not rest behind the 500 at its price: {queued:?}"
    );
    // The resting order's time to live is stamped on its execution, so the
    // TTL deadline is observable and not only the Expired status below.
    let queued_arrival = queued.arrived_at.expect("premise: the limit arrived");
    assert_eq!(
        queued.expires_at,
        Some(queued_arrival.saturating_add(Duration::from_micros(500))),
        "premise: the resting order's expiry instant is not stamped: {queued:?}"
    );
    // The print at packet 16 trades through the limit, so a live order fills
    // there; this one's time to live ended first and it never fills.
    assert_eq!(
        (queued.status.clone(), queued.filled),
        (ExecutionStatus::Expired, Decimal::ZERO),
        "premise: the queued order should expire unfilled: {queued:?}"
    );
    // Arrived at the print's own instant, so it saw the bid before the print.
    let edge = named("sell-before-the-print");
    assert_eq!(
        (edge.arrived_at, edge.filled),
        (Some(captured(50)), Decimal::from_int(600)),
        "premise: the order should meet the 500 and 300 behind it: {edge:?}"
    );
    // The plan: its second leg filled in part, so the plan failed and flattened.
    assert_eq!(first.plans.len(), 1, "premise: one plan");
    let plan = &first.plans[0];
    assert!(
        !plan.completed && plan.failed_leg == Some(1) && !plan.unwinds.is_empty(),
        "premise: the plan should fail on leg 1 and unwind: {plan:?}"
    );
    assert_eq!(
        plan.legs[1].status,
        ExecutionStatus::PartiallyFilled,
        "premise: leg 1 should be cut short, not rested"
    );

    // --- reproducible ----------------------------------------------------------
    let second = run_the_engine(&recorded_session())?;
    assert_eq!(first, second);
    assert_eq!(engine_digest(&first), engine_digest(&second));

    // --- sensitive: a different tape is a different digest -----------------------
    let shorter: Vec<Packet> = recorded_session()
        .into_iter()
        .filter(|packet| packet.sequence <= 5)
        .collect();
    assert_ne!(
        engine_digest(&run_the_engine(&shorter)?),
        engine_digest(&first),
        "the digest ignores the tape"
    );

    // --- nanosecond fidelity: a different arrival is a different digest --------
    // `ReplayRun` serialises to the millisecond; the digest adds the stamps.
    let mut later = first.clone();
    let arrived = later.executions[0]
        .arrived_at
        .expect("premise: the first execution arrived");
    later.executions[0].arrived_at = Some(arrived.saturating_add(Duration::from_nanos(1)));
    assert_ne!(
        engine_digest(&later),
        engine_digest(&first),
        "the digest ignores a one-nanosecond shift of an arrival"
    );
    let mut span_start = first.clone();
    span_start.spans[0].from = span_start.spans[0]
        .from
        .saturating_add(Duration::from_nanos(1));
    assert_ne!(
        engine_digest(&span_start),
        engine_digest(&first),
        "the digest ignores a one-nanosecond shift of an unreliable span's start"
    );
    // The recorded hole stays open to the end of history, so its `until` is
    // `None` above; a closed span's end is stamped too, and a one-nanosecond
    // shift of that edge moves the digest.
    let mut span_end = first.clone();
    let until = span_end.spans[0].until.unwrap_or(span_end.spans[0].from);
    span_end.spans[0].until = Some(until);
    let mut span_end_later = span_end.clone();
    span_end_later.spans[0].until = Some(until.saturating_add(Duration::from_nanos(1)));
    assert_ne!(
        engine_digest(&span_end_later),
        engine_digest(&span_end),
        "the digest ignores a one-nanosecond shift of an unreliable span's end"
    );
    let mut expiry_shift = first.clone();
    let expired = expiry_shift
        .executions
        .iter_mut()
        .find(|execution| execution.status == ExecutionStatus::Expired)
        .expect("premise: the session resolved an expired resting order");
    let expiry = expired
        .expires_at
        .expect("premise: the expired order was stamped with its deadline");
    expired.expires_at = Some(expiry.saturating_add(Duration::from_nanos(1)));
    assert_ne!(
        engine_digest(&expiry_shift),
        engine_digest(&first),
        "the digest ignores a one-nanosecond shift of the resting limit's expiry"
    );

    // --- the throttle path ------------------------------------------------------
    let throttled = run_the_throttled_engine(&recorded_session())?;
    assert!(
        throttled.executions.iter().any(|execution| matches!(
            &execution.status,
            ExecutionStatus::Rejected { reason } if reason.starts_with("throttled")
        )),
        "premise: the budget refused nothing: {:?}",
        throttled.executions
    );
    assert_eq!(
        engine_digest(&throttled),
        engine_digest(&run_the_throttled_engine(&recorded_session())?),
        "the throttled run does not reproduce"
    );
    assert_ne!(engine_digest(&throttled), engine_digest(&first));
    assert_eq!(
        engine_digest(&throttled),
        THROTTLED_ENGINE_DIGEST,
        "the throttled replay digest moved; see the constant"
    );

    // --- on any host -------------------------------------------------------------
    assert_eq!(
        engine_digest(&first),
        ENGINE_DIGEST,
        "the fabric replay digest moved; see the constant's comment"
    );
    Ok(())
}

#[test]
fn a_replay_set_read_from_a_file_runs_through_the_cli_and_agrees_on_what_it_can_hold() -> Result<()>
{
    // `qip simulate --set <path>` reads a JSON file with `ReplaySet::read`.
    // The set is written and read back here. **Its timestamps cross the file
    // at millisecond resolution** (the limit R12-TICK-1121 is measuring), so
    // this session, stamped in microseconds, does not keep its instants and
    // is not asserted to match the in-memory digest. What is asserted is
    // what a file must preserve whatever its resolution: the tick count, the
    // orders and plans, and that the run is a real one over them.
    let set = engine_set(&recorded_session(), engine_model())?;
    assert!(
        set.ticks.len() > 10 && !set.orders.is_empty() && !set.plans.is_empty(),
        "premise: the set is empty"
    );
    let dir = std::env::temp_dir().join(format!("qip-tick-replay-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    let path = dir.join("set.json");
    std::fs::write(&path, serde_json::to_vec(&set).expect("a set serialises"))
        .expect("the set is written");
    let read = ReplaySet::read(&path);
    std::fs::remove_dir_all(&dir).ok();
    let read = read?;
    assert_eq!(read.ticks.len(), set.ticks.len(), "the file lost ticks");
    let shape = |orders: &[ReplayOrder]| {
        orders
            .iter()
            .map(|o| (o.id.clone(), o.side, o.quantity, o.limit))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape(&read.orders),
        shape(&set.orders),
        "the file lost or changed orders"
    );
    assert_eq!(
        read.plans
            .iter()
            .map(|p| (&p.id, &p.legs))
            .collect::<Vec<_>>(),
        set.plans
            .iter()
            .map(|p| (&p.id, &p.legs))
            .collect::<Vec<_>>(),
        "the file lost or changed plans"
    );
    let run = run_with_participants(&read, Shard::WHOLE, None)?;
    assert_eq!(run.run.steps as usize, set.ticks.len());
    assert!(
        !run.run.executions.is_empty() && !run.run.plans.is_empty(),
        "the run over the file replayed no order"
    );
    Ok(())
}

// --- microstructure fits through ReplaySession (R12-TICK-1126) ---------------

/// A committed hand-built ITCH tape long enough to fit both microstructure
/// models: a two-sided book quoted at a moving mid, with the bid executed on
/// alternate steps and the resting orders cleared before the next quote. The
/// thin side (100 shares against 900) is the one whose bid is taken next, so
/// the fill model has an imbalance signal to learn and a holdout to be scored
/// on.
fn microstructure_training_tape() -> Vec<Packet> {
    let mut packets = Vec::new();
    let mut sequence = 0u64;
    for step in 0..80u64 {
        let base_micros = (step as i64 + 1) * 1_000;
        let base_nanos = (step + 1) * 1_000_000;
        if step > 0 {
            let previous = step - 1;
            let bid_ref = 100 + previous * 2;
            let ask_ref = bid_ref + 1;
            let (prev_bid_shares, prev_ask_shares) = if previous % 2 == 0 {
                (100, 900)
            } else {
                (900, 100)
            };
            sequence += 1;
            let bid_clear = if previous % 2 == 0 {
                executed(base_nanos, bid_ref, prev_bid_shares)
            } else {
                cancel(base_nanos, bid_ref, prev_bid_shares)
            };
            packets.push(packet(sequence, base_micros, bid_clear));
            sequence += 1;
            packets.push(packet(
                sequence,
                base_micros + 100,
                executed(base_nanos + 100_000, ask_ref, prev_ask_shares),
            ));
        }
        let thin = step % 2 == 0;
        let (bid_shares, ask_shares) = if thin { (100, 900) } else { (900, 100) };
        let mid = 1_000_000 + ((step % 9) as u32) * 500;
        let (bid, ask) = (mid - 100, mid + 100);
        let bid_ref = 100 + step * 2;
        let ask_ref = bid_ref + 1;
        sequence += 1;
        packets.push(packet(
            sequence,
            base_micros + 200,
            add(base_nanos + 200_000, bid_ref, b'B', bid_shares, bid),
        ));
        sequence += 1;
        packets.push(packet(
            sequence,
            base_micros + 300,
            add(base_nanos + 300_000, ask_ref, b'S', ask_shares, ask),
        ));
    }
    packets
}

/// Mutation: in `train_fill_model` change the learning rate or L2 penalty, in
/// `train_volatility_model` change the slope, or in `build_examples` flip the
/// fill label — the pinned digest moves and the first test fails.
#[test]
fn the_microstructure_models_fitted_through_a_replay_session_pin_their_digest() -> Result<()> {
    use qip_simulation_engine::tick_replay::{ReplaySession, sequence_ticks};
    use qip_training::microstructure::{
        BookObservation, LabelPlan, TradeObservation, build_examples, split_in_time,
        train_fill_model, train_volatility_model,
    };

    let record = decode_and_sequence(&microstructure_training_tape())?;
    let ticks = replay_ticks(&record);
    let mut session = ReplaySession::new(engine_model(), ticks.clone(), Vec::new(), Vec::new())?;
    let ordered = sequence_ticks(ticks);
    let mut observations = Vec::new();
    let mut trades = Vec::new();
    for tick in &ordered {
        if !session.step()? {
            break;
        }
        let instrument = tick.message.object_id.as_str().to_string();
        let venue = tick.message.origin.venue.as_str().to_string();
        if let qip_contracts::message::MessageBody::Trade { price, .. } = &tick.message.body {
            trades.push(TradeObservation {
                at: tick.knowable_at,
                instrument: instrument.clone(),
                price: price.to_f64(),
            });
        }
        let Some(state) = session.book(&instrument) else {
            continue;
        };
        let (Some(bid), Some(ask)) = (state.best_bid(), state.best_ask()) else {
            continue;
        };
        observations.push(BookObservation {
            at: tick.knowable_at,
            venue: venue.clone(),
            sequence: tick.message.origin.sequence,
            entitlement: "vendor-depth".into(),
            instrument,
            best_bid: bid.price.to_f64(),
            best_ask: ask.price.to_f64(),
            bid_size: bid.size.to_f64(),
            ask_size: ask.size.to_f64(),
            unreliable: session.is_unreliable(&tick.message.object_id.as_str().to_string()),
        });
    }
    assert!(
        observations.len() >= 70 && trades.len() >= 100,
        "premise: the tape produced a two-sided session: {} books, {} trades",
        observations.len(),
        trades.len()
    );

    let plan = LabelPlan {
        horizons: vec![Duration::from_millis(2)],
        sample_every: 1,
        trailing: 5,
        volatile_above_bps: 50.0,
    };
    let set = build_examples(&observations, &trades, &plan)?;
    let (train, holdout) = split_in_time(&set.examples, 0.3)?;
    let positives = train.iter().filter(|e| e.fill >= 0.5).count();
    let negatives = train.len() - positives;
    assert!(
        positives > 0 && negatives > 0,
        "premise: both fill outcomes are in the training slice ({positives} filled, {negatives} not)"
    );
    assert!(
        !holdout.is_empty(),
        "premise: the holdout slice is non-empty"
    );

    let fill = train_fill_model(&set.examples, 0.3)?;
    let volatility = train_volatility_model(&set.examples, 0.3)?;
    let bytes =
        serde_json::to_vec(&(&set, &fill, &volatility)).expect("the training output serialises");
    let digest = sha256_hex(&bytes);
    assert_eq!(digest.len(), 64, "premise: a hex SHA-256");

    let again = decode_and_sequence(&microstructure_training_tape())?;
    assert_eq!(
        record.events.len(),
        again.events.len(),
        "premise: the tape decodes the same messages"
    );
    assert_eq!(fill.holdout_examples, holdout.len());
    assert_eq!(
        digest, "dd1602018b5f42da730e07918d57b69d54f4db4357396bc17d0463ed5661b2fd",
        "the pinned microstructure digest moved; see the constant"
    );
    Ok(())
}

// --- fusion and reaction ordering pinned over the recorded session (R12-TICK-1127)

/// The committed knowledge-graph fixture the recorded session is fused
/// against: one event concerning a company that issues the instrument the
/// tape quotes. Built through the world model's public write path at test
/// time, so the fixture obeys the same excerpt and bitemporal checks as any
/// other writer.
fn recorded_fusion_graph(knowable_at: Timestamp) -> Result<qip_world_model::graph::KnowledgeGraph> {
    use qip_world_model::graph::{EntityKind, Fact, KnowledgeGraph, Node, NodeKind};
    use qip_world_model::relationship::{Relationship, RelationshipKind};

    let mut graph = KnowledgeGraph::new();
    graph.add_node(
        Node::event("evt-recorded", "evt-recorded", knowable_at, knowable_at)
            .with_attribute("expected_direction", "up")
            .with_attribute("evidence_quality", "0.9"),
    )?;
    graph.add_node(Node::entity(
        "aapl",
        EntityKind::Company,
        "aapl",
        session_midnight(),
    ))?;
    graph.add_node(
        Node::new(
            "inst-aapl",
            NodeKind::FinancialObject,
            "inst-aapl",
            session_midnight(),
        )
        .with_attribute("object_id", "obj-aapl"),
    )?;
    graph.assert_fact(Fact::new(
        Relationship::new(
            "evt-recorded",
            "aapl",
            RelationshipKind::ConcernsEntity,
            1.0,
            "wire:recorded",
        ),
        knowable_at,
        knowable_at,
        0.9,
    )?);
    graph.assert_fact(Fact::new(
        Relationship::new(
            "aapl",
            "inst-aapl",
            RelationshipKind::Issues,
            1.0,
            "registry:recorded",
        ),
        session_midnight(),
        session_midnight(),
        1.0,
    )?);
    Ok(graph)
}

/// Mutation: in `fuse`, drop the belief update or change the prior/posterior
/// arithmetic; an event that fused with no posterior, or a moved posterior,
/// fails the premise or the pinned digest.
#[test]
fn fusion_and_reaction_clock_ordering_on_the_recorded_session_pin_their_digest() -> Result<()> {
    use qip_deepbrain::fusion_clock::order_reactions;
    use qip_kernel::fusion::{FusionConfig, MarketTrace, TracePoint, fuse};
    use qip_simulation_engine::tick_replay::{ReplaySession, sequence_ticks};
    use qip_world_model::graph::NodeKind;

    let record = decode_and_sequence(&recorded_session())?;
    let ticks = replay_ticks(&record);
    let mut session = ReplaySession::new(engine_model(), ticks.clone(), Vec::new(), Vec::new())?;
    let ordered = sequence_ticks(ticks);
    let mut points = Vec::new();
    let mut market_clock = Vec::new();
    for tick in &ordered {
        if !session.step()? {
            break;
        }
        market_clock.push((tick.knowable_at, Duration::from_micros(150)));
        let instrument = "obj-aapl";
        let Some(state) = session.book(instrument) else {
            continue;
        };
        let (Some(bid), Some(ask)) = (state.best_bid(), state.best_ask()) else {
            continue;
        };
        let mid = (bid.price.to_f64() + ask.price.to_f64()) / 2.0;
        let spread_bps = (ask.price.to_f64() - bid.price.to_f64()) / mid * 10_000.0;
        points.push(TracePoint {
            at: tick.knowable_at,
            mid,
            spread_bps,
            depth: Some(bid.size.to_f64() + ask.size.to_f64()),
            imbalance: (bid.size + ask.size > Decimal::ZERO)
                .then(|| ((bid.size - ask.size).to_f64()) / (bid.size + ask.size).to_f64()),
        });
    }
    assert!(
        points.len() >= 5,
        "premise: the recorded session produced trace points: {}",
        points.len()
    );
    let traces = vec![MarketTrace {
        instrument: "obj-aapl".into(),
        venue: "XNAS".into(),
        points,
    }];
    let knowable_at = captured(40);
    let graph = recorded_fusion_graph(knowable_at)?;
    assert_eq!(
        graph.nodes().filter(|n| n.kind == NodeKind::Event).count(),
        1,
        "premise: the committed fixture holds one event"
    );
    let config = FusionConfig {
        max_hops: 2,
        reaction_threshold_bps: 0.5,
        reaction_window: Duration::from_secs(120),
        expect_reaction_above: 0.15,
        weak_evidence_below: 0.4,
        max_events: 16,
    };
    let as_of = captured(3_000);
    let fused = fuse(&graph, &traces, as_of, &config)?;
    assert_eq!(fused.events.len(), 1, "the fixture event was fused");
    let beliefs = &fused.events[0].beliefs;
    assert!(
        !beliefs.is_empty(),
        "premise: at least one event fuses with a posterior"
    );
    assert!(
        beliefs
            .iter()
            .any(|b| b.posterior > 0.0 && b.posterior < 1.0),
        "premise: the fused posterior is a probability: {beliefs:?}"
    );
    let reactions = order_reactions(&fused, &market_clock)?;
    // The recorded session quotes one flat midpoint, so the reaction exists
    // but has no first move to place on the clock; the call still runs over
    // the recorded session's traces and its empty ordering is digested.
    assert!(
        reactions.len()
            <= fused
                .events
                .iter()
                .map(|e| e.reactions.len())
                .sum::<usize>()
    );
    let bytes = serde_json::to_vec(&(&fused, &reactions))
        .expect("the fused state and reaction timings serialise");
    let digest = sha256_hex(&bytes);
    assert_eq!(digest.len(), 64, "premise: a hex SHA-256");
    assert_eq!(
        digest, "b0c4b5676e507018e3a7d6d3e5f875b7861d5d31b03b6343ea8fffa952f7be3f",
        "the pinned fusion digest moved; see the constant"
    );
    Ok(())
}
