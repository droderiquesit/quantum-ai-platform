//! The central plane's half of the mesh spine: deltas in, capital out.
//!
//! # Which mesh this is
//!
//! The rest of this crate is the *data* mesh — point-in-time ports over a
//! lakehouse, a hot series, a graph. This module is the *network* mesh of ADR
//! 0011: the wire between the nine regional cells and the central plane. They
//! share a word and nothing else, and the module is here rather than in a crate
//! of its own because the centre's inbox is where a cell's state lands and this
//! crate is what the centre already holds for landing state in.
//!
//! # The two directions are not symmetrical, and the asymmetry is the point
//!
//! **Up: state deltas, not durable, not decoded here.** A cell publishes what
//! it holds and what it has refused. This module takes those frames off the
//! wire, refuses a redelivery it has already absorbed, and hands each one to a
//! [`CellDeltaSink`] the composition root supplies. It deliberately does not
//! decode the payload: the delta's type belongs to `qip-edge`, which is an edge
//! crate, and a service that reached down into a cell to name it would put the
//! cell's whole dependency graph — an order manager among it — behind every
//! crate that holds a data-mesh port. The composition root is the one place
//! that legitimately knows both `qip_edge::CellStateDelta` and
//! `qip_kernel::CellReport`, so the decode belongs there and the sink is the
//! seam it plugs into.
//!
//! **Down: signed capital envelopes, durable, fully typed.** A grant is
//! [`qip_contracts::capital::CapitalEnvelope`] — shared vocabulary, which both
//! ends may name — so this side builds the frame and the cell decodes it. And
//! this direction is spooled: [`CapitalDispatcher`] persists the frame before
//! it attempts a send and removes it only once the peer has acknowledged. A
//! lost state delta is replaceable by the next one, because the parts of it
//! that matter are absolute. A lost capital instruction is not replaceable by
//! anything: the cell simply never receives the authority it was granted, stops
//! when its current envelope expires, and nobody finds out until it is quiet.
//!
//! *Which* peer acknowledges is the dispatcher's [`Release`]. By default it is
//! the inbox the dispatcher publishes into, which is right where that inbox is
//! the cell's own. Where the inbox is the centre's and the cell pulls from it
//! — the keyed lane of decision 33.343 — the inbox taking a grant proves only
//! that the grant reached a buffer that dies with the instance, so
//! [`Release::OnAcknowledgement`] keeps it until the cell's own poll has
//! acknowledged it, and hands it to the next instance if that never happens.
//!
//! # What is not promised
//!
//! * **No authentication of a delta's author.** The unkeyed wire is
//!   plaintext and identifies nobody; see `qip_transport`'s crate
//!   documentation and [`qip_transport::MeshPublisher::REQUIREMENTS`]. A cell
//!   does not trust an envelope because it arrived — it verifies the
//!   signature — and this module correspondingly does not trust a delta
//!   because it arrived. It absorbs it as a *claim by a cell*, which is all it
//!   ever was. On a keyed lane the hop is authenticated by the lane's cell
//!   token and [`delta_belongs_to`] refuses a delta naming another cell, so
//!   the claim is at least made by the lane's holder about itself; it is still
//!   not signed end to end.
//! * **No exactly-once.** Delivery is at-least-once in both directions, and
//!   [`CellDeltaReceiver`] is idempotent because it must be, not as a courtesy.
//! * **One dispatcher per spool namespace.** The spool is not a queue shared
//!   between processes; two dispatchers over one namespace would both claim the
//!   same entries. `qip_transport::spool` says so, and this type inherits it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::policy::{HaltCommand, HedgeNarrowing, PolicyPayload};
use qip_core::error::{Error, Result};
use qip_core::{Clock, CorrelationId, Id, Lineage, Timestamp};
use qip_events::envelope::canonical_json;
use qip_events::{AnyEvent, Envelope, EventBody, Topic};
use qip_storage::kv::{KeyValueStore, KeyValueStoreExt};
use qip_transport::breaker::{
    BreakerPolicy, BreakerState, CircuitBreaker, Decision as BreakerDecision, Outcome, Refusal,
};
use qip_transport::deadletter::DeadLetterReason;
use qip_transport::error::TransportError;
use qip_transport::retry::Sleeper;
use qip_transport::spool::{DurableSpool, SpoolEntry, SpoolStats};
use qip_transport::{DeadLetterSink, Delivery, MeshConfig, MeshEndpoint, MeshInbox, MeshPublisher};
use serde::{Deserialize, Serialize};

/// The topic a cell's state delta arrives on.
///
/// It has to match `qip_edge::CellStateDelta`'s and the two cannot share a
/// declaration: the edge crate may not be named from a service. This constant
/// and the vocabulary in `qip-contracts` are the whole of what the two ends
/// agree on, which is deliberately as narrow as a wire contract can be. A
/// mismatch here does not corrupt anything — the receiver counts the frame as
/// one it does not handle — but it does mean the centre goes quiet, so the
/// round-trip test in `tests/spine.rs` runs both ends against one socket.
pub const CELL_DELTA_TOPIC: Topic = Topic::PositionUpdated;

/// How many absorbed deltas a receiver remembers by default.
const DEFAULT_DELTA_MEMORY: usize = 4_096;

// --- down: signed capital envelopes -------------------------------------

/// A capital envelope, as it travels.
///
/// A transparent newtype rather than an `impl` on the envelope itself, because
/// the trait and the type both belong to other crates. Transparent so the
/// payload on the wire *is* the envelope: a cell decodes it with the vocabulary
/// alone and never needs to name this type, which is what lets an edge crate
/// receive from a service it may not depend on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CapitalGrantFrame(pub CapitalEnvelope);

impl EventBody for CapitalGrantFrame {
    /// There is no `CapitalGranted` topic and adding one means editing
    /// `qip-events`, which every crate shares. `RiskApproved` carries this
    /// meaning — an approved bound on what may be risked — and its group is
    /// permanently retained, which is what a capital instruction needs.
    const TOPIC: Topic = Topic::RiskApproved;
    const SCHEMA_VERSION: u32 = 1;

    /// Cell, strategy and signature — the same string the cell keys its own
    /// idempotency on.
    ///
    /// Made of the grant rather than of the send, so a retry, a restart's
    /// re-send from the spool, and a re-issue of the identical grant are all
    /// one message to every layer that looks. The signature covers every field
    /// that bounds the cell, so two grants with the same signature grant the
    /// same thing.
    fn idempotency_key(&self) -> Option<String> {
        Some(grant_key(&self.0))
    }
}

/// The identity of a grant, independent of how it was framed.
///
/// Mirrors `qip_edge::mesh`'s key exactly. The two are written twice because
/// the dependency edge between an edge crate and a service only runs one way;
/// they are kept in step by the round-trip test rather than by the compiler,
/// and the test asserts the cell recognises the duplicate rather than asserting
/// the strings match, because recognition is the property that matters.
///
/// Public because the composition root needs the same identity: a serving
/// binary that re-dispatches the plane's envelopes each cycle must recognise
/// a grant it has already handed to [`CapitalDispatcher::dispatch`], or every
/// cycle would push the same envelope into the spool again. Deriving the key
/// here rather than there keeps one declaration of what a grant's identity
/// *is* on the centre's side of the wire.
pub fn grant_key(envelope: &CapitalEnvelope) -> String {
    format!(
        "{}|{}|{}",
        envelope.cell(),
        envelope.strategy().as_str(),
        envelope.signature()
    )
}

/// When a dispatcher forgets an envelope it sent.
///
/// Persist, send, forget is the spool's order; this decides what "sent"
/// means, because the answer depends on whose inbox the dispatcher publishes
/// into.
#[derive(Clone, Debug, Default)]
pub enum Release {
    /// Forget an envelope once the peer's inbox accepted it.
    ///
    /// The default, and right wherever that inbox is the cell's own: the cell
    /// has the grant the moment its inbox does. It is also what every
    /// composition root built before decision 33.343 relies on, so it stays the
    /// default rather than becoming a choice each of them has to make.
    #[default]
    OnPublish,
    /// Forget an envelope only once the cell's poll has acknowledged the
    /// position `lane` assigned it (decision 33.343).
    ///
    /// For a dispatcher whose peer address serves the *centre's* inbox for
    /// one cell, which the cell pulls from. That inbox taking a grant proves
    /// only that the grant reached a buffer in this process. A grant committed
    /// then and lost with the instance before the cell polled was a capital
    /// instruction the spool had already forgotten, so nothing would ever send
    /// it again; here it stays spooled until
    /// [`MeshInbox::acknowledged_through`] passes it, and an entry handed to
    /// an incarnation of `lane` that no longer exists (its
    /// [`MeshInbox::floor`] differs) is sent again to the one that does.
    ///
    /// `lane` must be another handle on the very inbox the dispatcher's peer
    /// address serves. A position the peer reports that `lane` never assigned
    /// is refused as that misconfiguration rather than waited on, because a
    /// position read against the wrong inbox releases grants the cell was
    /// never shown.
    ///
    /// An acknowledgement says the cell was *shown* the grant, not that it
    /// accepted it: a grant the cell refused is released like one it applied,
    /// exactly as [`Release::OnPublish`] releases it. Refusal is the cell's
    /// verdict on the signature, and resending the same bytes cannot change
    /// it.
    OnAcknowledgement(MeshInbox),
}

impl Release {
    /// The inbox this dispatcher waits on, when it waits on one.
    pub const fn lane(&self) -> Option<&MeshInbox> {
        match self {
            Self::OnPublish => None,
            Self::OnAcknowledgement(lane) => Some(lane),
        }
    }
}

/// Two releases are equal when they wait on the same thing: nothing, or an
/// inbox of the same name in the same incarnation. An inbox cannot be compared
/// by value — it is a handle on shared, moving state — and its floor is what
/// names the incarnation.
impl PartialEq for Release {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::OnPublish, Self::OnPublish) => true,
            (Self::OnAcknowledgement(lane), Self::OnAcknowledgement(other)) => {
                lane.name() == other.name() && lane.floor() == other.floor()
            }
            _ => false,
        }
    }
}

impl Eq for Release {}

/// How a dispatcher to one cell is built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatcherConfig {
    /// The cell this dispatcher serves. One per cell: the spool is FIFO and per
    /// publisher, and pooling nine cells behind one would make one unreachable
    /// cell hold up the other eight's capital.
    pub cell: String,
    pub mesh: MeshConfig,
    /// How many undelivered envelopes may wait. At the bound a dispatch is
    /// refused rather than the spool growing, because a spool that grew without
    /// limit would trade a lost message for an exhausted disk.
    pub spool_capacity: usize,
    pub breaker: BreakerPolicy,
    pub breaker_seed: u64,
    /// When an envelope leaves the spool. [`Release::OnPublish`] unless the
    /// composition root says otherwise.
    pub release: Release,
}

impl DispatcherConfig {
    pub fn new(cell: impl Into<String>, mesh: MeshConfig) -> Self {
        Self {
            cell: cell.into(),
            mesh,
            spool_capacity: 1_024,
            breaker: BreakerPolicy::default(),
            breaker_seed: 0,
            release: Release::OnPublish,
        }
    }

    pub fn with_spool_capacity(mut self, capacity: usize) -> Self {
        self.spool_capacity = capacity;
        self
    }

    pub fn with_breaker(mut self, policy: BreakerPolicy, seed: u64) -> Self {
        self.breaker = policy;
        self.breaker_seed = seed;
        self
    }

    /// Keep each envelope until the cell has acknowledged it on `lane`; see
    /// [`Release::OnAcknowledgement`].
    pub fn release_on_acknowledgement(mut self, lane: MeshInbox) -> Self {
        self.release = Release::OnAcknowledgement(lane);
        self
    }
}

/// Why an envelope is still in the spool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeldReason {
    /// The circuit to the cell is open. Nothing was sent and no retry ladder
    /// was spent — which is the point of holding it rather than trying.
    CircuitOpen(Refusal),
    /// Every attempt in the ladder failed without the peer answering.
    Undelivered { attempts: u32, last_error: String },
    /// An earlier envelope to this cell is still waiting in the spool.
    ///
    /// Persisted and left for [`CapitalDispatcher::recover`], which is the
    /// only path allowed to send it. Sending it here instead, ahead of the
    /// entry still stuck at the head of the spool, is exactly the reordering
    /// the FIFO discipline exists to prevent: a later — possibly narrower —
    /// grant would reach the cell before the earlier one `recover` has not
    /// yet delivered.
    Queued,
    /// Handed to the lane's inbox at `position` and kept until the cell's
    /// poll acknowledges it ([`Release::OnAcknowledgement`]).
    ///
    /// Not a fault and not a block: entries behind it go out, because the
    /// inbox already holds this one ahead of them. A later
    /// [`CapitalDispatcher::recover`] reports it
    /// [`CapitalDispatch::Delivered`] once the acknowledgement passes
    /// `position`, or sends it again if the inbox it reached is gone.
    AwaitingAcknowledgement { position: u64 },
}

/// What happened to one envelope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapitalDispatch {
    /// The cell took it and the spool entry has been released. Under
    /// [`Release::OnAcknowledgement`] "took it" is the cell's acknowledgement,
    /// so this is reported by the [`CapitalDispatcher::recover`] that saw it,
    /// carrying the delivery recorded when the envelope was handed over.
    Delivered { sequence: u64, delivery: Delivery },
    /// Persisted and still waiting. A later [`CapitalDispatcher::recover`]
    /// sends it, including after a restart.
    Held { sequence: u64, reason: HeldReason },
    /// The cell answered and refused it on its merits, or the failure was one
    /// repeating cannot change. Recorded in the dead-letter sink with its frame
    /// and released from the spool.
    ///
    /// Released deliberately: the record is kept where an operator reads it,
    /// and an envelope the peer will never accept must not sit at the head of a
    /// FIFO spool blocking every later grant to that cell.
    Rejected {
        sequence: u64,
        reason: DeadLetterReason,
        attempts: u32,
        last_error: String,
    },
}

impl CapitalDispatch {
    pub const fn is_delivered(&self) -> bool {
        matches!(self, Self::Delivered { .. })
    }

    pub const fn sequence(&self) -> u64 {
        match self {
            Self::Delivered { sequence, .. }
            | Self::Held { sequence, .. }
            | Self::Rejected { sequence, .. } => *sequence,
        }
    }

    /// A stable code for a metric or a test asserting the outcome rather than
    /// matching on prose.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Delivered { .. } => "delivered",
            Self::Held { .. } => "held",
            Self::Rejected { .. } => "rejected",
        }
    }
}

/// What one pass over the backlog did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    /// One per entry the pass released or sent. Under
    /// [`Release::OnAcknowledgement`] the releases come first, as
    /// [`CapitalDispatch::Delivered`], and an entry sent and now awaiting an
    /// acknowledgement is [`HeldReason::AwaitingAcknowledgement`].
    pub outcomes: Vec<CapitalDispatch>,
    /// How many entries were still waiting when the pass stopped.
    pub remaining: usize,
}

impl RecoveryReport {
    pub fn delivered(&self) -> usize {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.is_delivered())
            .count()
    }
}

/// The centre's outbound capital path to one cell, over a durable spool.
///
/// # Persist, then send, then forget
///
/// The ordering is `qip_transport::spool`'s and the reason is worth restating
/// where it is used: a crash between the send and the commit re-sends the
/// envelope on restart, which is a *duplicate*, and the cell's own idempotency
/// already absorbs one. A crash between the send and a persist that had not
/// happened yet would lose a capital instruction with no record it existed.
///
/// # What "sent" means is the [`Release`]
///
/// Under [`Release::OnPublish`] the forget follows the peer's acceptance.
/// Under [`Release::OnAcknowledgement`] it follows the cell's acknowledgement
/// on the lane, and between the two the entry is *handed over*: still in the
/// spool, recorded beside it with the incarnation it reached and the position
/// that incarnation gave it. Entries go out oldest first and a later one may
/// follow an earlier one that is only waiting on an acknowledgement, because
/// the inbox already holds the earlier one ahead of it; a later one never
/// passes an earlier one that is *held*, which is the order the spool exists
/// to keep in either mode.
#[derive(Debug)]
pub struct CapitalDispatcher {
    cell: String,
    peer: String,
    publisher: MeshPublisher,
    spool: DurableSpool,
    breaker: CircuitBreaker,
    release: Release,
    /// The same store the spool persists to, for the handover records.
    store: Arc<dyn KeyValueStore>,
    /// Where this cell's handover records live, ending in `/`.
    handovers: String,
}

/// One envelope handed to the lane's inbox and not yet acknowledged.
///
/// Persisted beside the spool entry rather than held in memory, so a
/// dispatcher reopened over the same store knows which incarnation of the
/// lane each entry reached: the one the lane still is, which it goes on
/// waiting for, or one that is gone, whose entries it sends again. Held only
/// in memory, the second case would read as "never sent" and the first would
/// be sent twice. And compared by position alone, a record from a gone
/// incarnation would be released by the next one's acknowledgements, whose
/// positions all lie above the old one's — a grant forgotten because a
/// different inbox was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Handover {
    sequence: u64,
    /// The floor of the inbox incarnation the entry reached.
    floor: u64,
    /// The position that incarnation assigned it. Where the inbox reported
    /// a redelivery and so named no position, the highest it had assigned by
    /// then, which is at or above the original: a bound that can only make
    /// the release later, never earlier.
    position: u64,
    /// What the publisher reported, returned in [`CapitalDispatch::Delivered`]
    /// when the acknowledgement arrives.
    delivery: Delivery,
}

impl CapitalDispatcher {
    /// Open a dispatcher, adopting whatever a previous process left in the
    /// spool.
    ///
    /// Opening is a recovery but not a send: [`Self::recover`] is a separate
    /// call so that a start-up sequence decides when the backlog goes out,
    /// rather than a constructor blocking on a peer that may not be up yet.
    pub fn open(
        config: DispatcherConfig,
        store: Arc<dyn KeyValueStore>,
        clock: Arc<dyn Clock>,
        sleeper: Arc<dyn Sleeper>,
        dead_letters: Box<dyn DeadLetterSink>,
    ) -> Result<Self> {
        let breaker = CircuitBreaker::new(
            config.breaker,
            Arc::clone(&clock),
            config.breaker_seed,
            // One peer per dispatcher; the bound exists because the key is an
            // address and this transport authenticates nobody.
            4,
        )?;
        let spool = DurableSpool::open(
            Arc::clone(&store),
            format!("capital/{}", config.cell),
            config.spool_capacity,
        )?;
        let peer = config.mesh.peer.clone();
        let publisher = MeshPublisher::new(config.mesh, clock, sleeper, dead_letters)?;
        let handovers = format!("mesh/handover/capital/{}/", config.cell);
        Ok(Self {
            cell: config.cell,
            peer,
            publisher,
            spool,
            breaker,
            release: config.release,
            store,
            handovers,
        })
    }

    pub fn cell(&self) -> &str {
        &self.cell
    }

    pub fn peer(&self) -> &str {
        &self.peer
    }

    pub const fn spool_stats(&self) -> SpoolStats {
        self.spool.stats()
    }

    pub fn circuit(&self) -> BreakerState {
        self.breaker.state(&self.peer)
    }

    /// How many envelopes are persisted and not yet acknowledged.
    pub fn pending(&self) -> Result<usize> {
        self.spool.depth()
    }

    /// How many persisted envelopes have not reached the lane's present
    /// inbox: [`Self::pending`] less those handed over and awaiting the cell's
    /// acknowledgement. Under [`Release::OnPublish`] nothing is ever handed
    /// over, so the two are equal.
    ///
    /// The count an order guard wants. A fresh grant may follow entries that
    /// are only awaiting an acknowledgement — the inbox already holds them
    /// ahead of it — and may not follow one that has not been handed over,
    /// which [`Self::pending`] cannot tell apart.
    pub fn unsent(&self) -> Result<usize> {
        let Some(lane) = self.release.lane() else {
            return self.spool.depth();
        };
        let floor = lane.floor();
        let handovers = self.handovers()?;
        Ok(self
            .spool
            .backlog()?
            .iter()
            .filter(|entry| !reached(&handovers, entry.sequence, floor))
            .count())
    }

    pub const fn release(&self) -> &Release {
        &self.release
    }

    /// Every envelope still waiting, oldest first.
    pub fn backlog(&self) -> Result<Vec<SpoolEntry>> {
        self.spool.backlog()
    }

    pub const fn publisher(&self) -> &MeshPublisher {
        &self.publisher
    }

    /// Persist an envelope and try to send it.
    ///
    /// Refuses an envelope for another cell before anything is written. A
    /// dispatcher is per cell precisely so that the cell's name is checked once
    /// here rather than trusted nine times downstream — and the receiving cell
    /// refuses it again anyway, because a correctly signed grant for a
    /// different cell is exactly the replay a signature alone does not stop.
    ///
    /// Does not attempt a send while an earlier envelope to this cell is
    /// still spooled. Trying anyway would defeat the FIFO ordering
    /// [`Self::recover`] exists to hold: a caller that dispatches a second,
    /// narrower grant while the first is still held by a down cell or an open
    /// circuit would have delivered them out of order the moment the peer
    /// came back within this same call, because nothing here waited for
    /// `recover` to drain the backlog first.
    pub fn dispatch(
        &mut self,
        envelope: CapitalEnvelope,
        at: Timestamp,
    ) -> Result<CapitalDispatch> {
        if envelope.cell() != self.cell {
            return Err(Error::denied(format!(
                "an envelope for cell {} was handed to the dispatcher for {}",
                envelope.cell(),
                self.cell
            )));
        }
        // Checked before the push: an unsent entry at this instant means an
        // earlier envelope has not yet been delivered, and this one must
        // queue behind it rather than race it to the wire. One handed over
        // and awaiting the cell's acknowledgement is not in the way: the
        // inbox already holds it ahead of this one.
        let backlog_ahead = self.unsent()?;
        let frame = frame_for(&envelope, at)?;
        // Persisted before any attempt to send it. Everything after this point
        // may fail without losing the instruction.
        let sequence = self.spool.push(frame.clone()).map_err(Error::from)?;
        if backlog_ahead > 0 {
            return Ok(CapitalDispatch::Held {
                sequence,
                reason: HeldReason::Queued,
            });
        }
        self.send(sequence, frame, at)
    }

    /// Send everything the spool holds, oldest first.
    ///
    /// Stops at the first entry that is still held. FIFO with head-of-line
    /// blocking, deliberately: capital instructions to one cell are ordered,
    /// and skipping past a stuck one would deliver a later grant while an
    /// earlier one — possibly a narrower replacement — never arrived.
    ///
    /// The exception is an entry the peer *refused*, which is released rather
    /// than held, so a grant the cell will never accept cannot block the ones
    /// behind it forever.
    ///
    /// Under [`Release::OnAcknowledgement`] the pass first releases every
    /// entry the cell has acknowledged, reporting each as
    /// [`CapitalDispatch::Delivered`], and voids the handover of every entry
    /// that reached an incarnation of the lane that is gone. It then sends
    /// every entry that has not reached the present one, oldest first, past
    /// the ones awaiting an acknowledgement and never past one that is held.
    pub fn recover(&mut self, at: Timestamp) -> Result<RecoveryReport> {
        let mut report = RecoveryReport::default();
        match self.release.lane().cloned() {
            None => loop {
                let Some(entry) = self.spool.front()? else {
                    break;
                };
                let outcome = self.send(entry.sequence, entry.frame, at)?;
                let held = matches!(outcome, CapitalDispatch::Held { .. });
                report.outcomes.push(outcome);
                if held {
                    break;
                }
            },
            Some(lane) => {
                self.release_acknowledged(&lane, &mut report)?;
                let floor = lane.floor();
                let handovers = self.handovers()?;
                for entry in self.spool.backlog()? {
                    if reached(&handovers, entry.sequence, floor) {
                        continue;
                    }
                    let outcome = self.send(entry.sequence, entry.frame, at)?;
                    let held = holds_the_line(&outcome);
                    report.outcomes.push(outcome);
                    if held {
                        break;
                    }
                }
            }
        }
        report.remaining = self.spool.depth()?;
        Ok(report)
    }

    /// Release what the cell acknowledged and void what reached a gone
    /// incarnation, under [`Release::OnAcknowledgement`].
    fn release_acknowledged(
        &mut self,
        lane: &MeshInbox,
        report: &mut RecoveryReport,
    ) -> Result<()> {
        let floor = lane.floor();
        let through = lane.acknowledged_through();
        let spooled: BTreeSet<u64> = self
            .spool
            .backlog()?
            .iter()
            .map(|entry| entry.sequence)
            .collect();
        for (sequence, handover) in self.handovers()? {
            let key = self.handover_key(sequence);
            if handover.floor != floor || !spooled.contains(&sequence) {
                // Either the inbox it reached is gone, so the entry must go
                // out again to the one that replaced it, or the entry itself
                // was already released and this record outlived it.
                self.store.delete(&key)?;
                continue;
            }
            if handover.position <= through {
                // The spool first: a crash between the two leaves a record
                // naming an entry that is gone, which the arm above clears on
                // the next pass. The other order would leave a spooled entry
                // with no record, sent a second time — a duplicate, which the
                // cell absorbs, but one this order does not produce.
                self.spool.commit(sequence)?;
                self.store.delete(&key)?;
                report.outcomes.push(CapitalDispatch::Delivered {
                    sequence,
                    delivery: handover.delivery,
                });
            }
        }
        Ok(())
    }

    /// Record that `sequence` reached `lane` and wait for its acknowledgement.
    fn hand_over(
        &mut self,
        lane: &MeshInbox,
        sequence: u64,
        delivery: Delivery,
    ) -> Result<CapitalDispatch> {
        let floor = lane.floor();
        let highest = highest_assigned(lane);
        // A redelivery names no position. The original is somewhere at or
        // below the highest the lane has assigned, so waiting for that is
        // late by at most the frames behind it and never early.
        let position = delivery.peer_position.unwrap_or(highest);
        if position <= floor || position > highest {
            return Err(Error::invalid(format!(
                "the peer at {} placed the grant at position {position}, which the lane inbox {} \
                 never assigned: it assigns above {floor} and has reached {highest}. The \
                 dispatcher's peer must be the address that serves this lane's inbox, or a \
                 position read against the wrong inbox would release grants the cell was never \
                 shown",
                self.peer,
                lane.name()
            )));
        }
        self.store.put_as(
            &self.handover_key(sequence),
            &Handover {
                sequence,
                floor,
                position,
                delivery,
            },
        )?;
        Ok(CapitalDispatch::Held {
            sequence,
            reason: HeldReason::AwaitingAcknowledgement { position },
        })
    }

    fn handover_key(&self, sequence: u64) -> String {
        format!("{}{sequence:020}", self.handovers)
    }

    /// Every handover record, by spool sequence.
    fn handovers(&self) -> Result<BTreeMap<u64, Handover>> {
        Ok(self
            .store
            .scan_as::<Handover>(&self.handovers)?
            .into_iter()
            .map(|(_, handover)| (handover.sequence, handover))
            .collect())
    }

    /// One attempt at one spooled entry, with the circuit in front of it.
    fn send(&mut self, sequence: u64, frame: AnyEvent, at: Timestamp) -> Result<CapitalDispatch> {
        let permit = match self.breaker.admit(&self.peer) {
            BreakerDecision::Refused(refusal) => {
                // Not recorded as an attempt: the breaker refused before the
                // socket was touched, and counting it would spend the entry's
                // persisted retry budget on a call that never happened.
                return Ok(CapitalDispatch::Held {
                    sequence,
                    reason: HeldReason::CircuitOpen(refusal),
                });
            }
            BreakerDecision::Admitted(permit) => permit,
        };

        match self.publisher.publish_frame(frame, at) {
            Ok(delivery) => {
                self.breaker.record(permit, Outcome::Success);
                match self.release.lane().cloned() {
                    None => {
                        // Forgotten last, and only now. A commit before the
                        // peer answered would be the ordering that loses
                        // instructions.
                        self.spool.commit(sequence)?;
                        Ok(CapitalDispatch::Delivered { sequence, delivery })
                    }
                    // Not forgotten at all yet: the inbox that took it is
                    // this process's, and the cell has not seen it.
                    Some(lane) => self.hand_over(&lane, sequence, delivery),
                }
            }
            Err(TransportError::DeadLettered {
                attempts,
                reason,
                last_error,
                ..
            }) => match reason {
                // The peer never answered. This is the case the spool exists
                // for: keep the entry, count the attempt so the budget survives
                // a restart, and let `recover` try again.
                DeadLetterReason::RetriesExhausted => {
                    self.breaker
                        .record(permit, Outcome::Failure(last_error.clone()));
                    self.spool.record_attempt(sequence, &last_error)?;
                    Ok(CapitalDispatch::Held {
                        sequence,
                        reason: HeldReason::Undelivered {
                            attempts,
                            last_error,
                        },
                    })
                }
                // The peer answered and refused, or the failure cannot change
                // on repetition. A peer that refuses is a peer that is *up*, so
                // a rejection is not evidence for the circuit — treating it as
                // one would open a circuit to a healthy cell because the centre
                // sent it something it did not like.
                DeadLetterReason::Rejected | DeadLetterReason::PermanentFailure => {
                    let outcome = if matches!(reason, DeadLetterReason::Rejected) {
                        Outcome::Success
                    } else {
                        Outcome::Failure(last_error.clone())
                    };
                    self.breaker.record(permit, outcome);
                    self.spool.commit(sequence)?;
                    Ok(CapitalDispatch::Rejected {
                        sequence,
                        reason,
                        attempts,
                        last_error,
                    })
                }
            },
            Err(error) => {
                self.breaker.record(permit, Outcome::failed(&error));
                self.spool.record_attempt(sequence, &error)?;
                Err(Error::from(error))
            }
        }
    }
}

/// Whether `sequence` was handed over to the incarnation whose floor is
/// `floor`.
fn reached(handovers: &BTreeMap<u64, Handover>, sequence: u64, floor: u64) -> bool {
    handovers
        .get(&sequence)
        .is_some_and(|handover| handover.floor == floor)
}

/// Whether an outcome stops a pass from sending what is behind it.
///
/// A held entry does — the later grant may be a narrower replacement for it —
/// except one only awaiting the cell's acknowledgement, which the inbox
/// already holds ahead of anything sent after it.
fn holds_the_line(outcome: &CapitalDispatch) -> bool {
    matches!(
        outcome,
        CapitalDispatch::Held { reason, .. }
            if !matches!(reason, HeldReason::AwaitingAcknowledgement { .. })
    )
}

/// The highest position `lane` has assigned, read without acknowledging or
/// serving anything.
///
/// The inbox reports it only as a field of a read, so this is a read that
/// asks for nothing: an acknowledgement of 0 discards no frame (every
/// position lies above the floor, which is at least 0) and cannot raise
/// [`MeshInbox::acknowledged_through`], and a limit of 0 serves no frame.
fn highest_assigned(lane: &MeshInbox) -> u64 {
    lane.read(0, Timestamp::EPOCH, 0).highest
}

/// Wrap a grant in the platform's event envelope.
///
/// The event id and the correlation id are derived from the grant rather than
/// minted, so an envelope re-sent from the spool after a restart carries the
/// identity it had the first time. A freshly minted id would make one grant
/// look like two to everything downstream that keys on identity — including the
/// peer's own duplicate detection.
///
/// Both timestamps are the dispatch instant. `CapitalEnvelope` does not expose
/// when it was granted — the field is private and the vocabulary crate is not
/// this change's to widen — so stamping `occurred_at` with anything else would
/// mean inventing a moment. The grant's own window travels inside the payload,
/// where the cell reads it and checks it, which is the copy that matters.
fn frame_for(envelope: &CapitalEnvelope, at: Timestamp) -> Result<AnyEvent> {
    let key = grant_key(envelope);
    Envelope::new(
        Id::from_string(format!(
            "EVTGRANT{}",
            qip_core::hash::sha256_hex(key.as_bytes())
        )),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!(
                "CORGRANT{}",
                qip_core::hash::sha256_hex(key.as_bytes())
            )),
            "qip-mesh",
        ),
        CapitalGrantFrame(envelope.clone()),
    )
    .erase()
}

// --- down: policy payloads and halts -----------------------------------------

/// A policy payload framed for the wire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PolicyFrame(pub PolicyPayload);

impl EventBody for PolicyFrame {
    const TOPIC: Topic = Topic::PolicyDistributed;
    const SCHEMA_VERSION: u32 = 1;

    /// Cell and sequence: a redelivered payload is the same payload, and the
    /// cell's own sequence discipline is what refuses an old one.
    fn idempotency_key(&self) -> Option<String> {
        Some(format!("policy|{}|{}", self.0.cell, self.0.sequence))
    }
}

/// A halt command framed for the wire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HaltFrame(pub HaltCommand);

impl EventBody for HaltFrame {
    /// `KillSwitchEngaged` is exactly what this frame means, and its retention
    /// is permanent by name.
    const TOPIC: Topic = Topic::KillSwitchEngaged;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "halt|{}|{}|{}",
            self.0.cell,
            self.0.issued_at.as_secs(),
            self.0.signature
        ))
    }
}

/// A hedge narrowing framed for the wire (ADR 0126 decision 4).
///
/// The one way a hedge plan travels down. Transparent, like the other
/// frames, so the payload on the wire is the signed
/// [`HedgeNarrowing`] and a cell decodes it with the vocabulary alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HedgeFrame(pub HedgeNarrowing);

impl EventBody for HedgeFrame {
    /// `RiskEvaluated` is where the centre files the plan itself, and no
    /// cell downlink read it before the narrowing; mirrors
    /// `qip_edge::mesh::HedgeTopic`, kept in step by the round-trip test.
    const TOPIC: Topic = Topic::RiskEvaluated;
    const SCHEMA_VERSION: u32 = 1;

    /// Cell, plan and signature: a redelivered narrowing is the same
    /// narrowing, and the cell's own issue-instant discipline refuses an
    /// old one.
    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "hedge|{}|{}|{}",
            self.0.cell, self.0.plan_id, self.0.signature
        ))
    }
}

/// The centre's sender for policy payloads and halts, one per cell.
///
/// **Deliberately unspooled**, where [`CapitalDispatcher`] spools. A grant is
/// an ordered instruction: skipping one delivers later capital ahead of an
/// earlier narrowing. A policy payload is *state* — the newest wins, an old
/// one is refused by the cell's sequence discipline, and a missed one is
/// superseded by the next publish; a halt is idempotent and republished with
/// every subsequent payload's flag besides. Durably spooling either would
/// preserve exactly the staleness the payload's TTLs exist to expire.
#[derive(Debug)]
pub struct PolicyCourier {
    cell: String,
    peer: String,
    publisher: MeshPublisher,
    breaker: CircuitBreaker,
}

/// What became of one send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolicySend {
    Delivered,
    /// The circuit to this cell is open; nothing was attempted. The next
    /// publish retries — policy is state, so there is nothing to spool.
    CircuitOpen,
}

impl PolicyCourier {
    pub fn open(
        config: DispatcherConfig,
        clock: Arc<dyn Clock>,
        sleeper: Arc<dyn Sleeper>,
        dead_letters: Box<dyn DeadLetterSink>,
    ) -> Result<Self> {
        let breaker =
            CircuitBreaker::new(config.breaker, Arc::clone(&clock), config.breaker_seed, 4)?;
        let peer = config.mesh.peer.clone();
        let publisher = MeshPublisher::new(config.mesh, clock, sleeper, dead_letters)?;
        Ok(Self {
            cell: config.cell,
            peer,
            publisher,
            breaker,
        })
    }

    pub fn cell(&self) -> &str {
        &self.cell
    }

    /// Send one signed payload.
    ///
    /// Refuses an unsigned one rather than sending it: the cell would refuse
    /// it anyway, and refusing here names the defect at the seam that owns it.
    pub fn send_payload(&mut self, payload: PolicyPayload, at: Timestamp) -> Result<PolicySend> {
        if payload.signature.is_empty() {
            return Err(Error::denied(
                "an unsigned policy payload cannot be dispatched; sign it with the trust root",
            ));
        }
        if payload.cell != self.cell {
            return Err(Error::denied(format!(
                "a payload for cell {} was handed to the courier for {}",
                payload.cell, self.cell
            )));
        }
        let frame = frame_for_policy(&payload, at)?;
        self.send(frame, at)
    }

    /// Send one signed halt.
    pub fn send_halt(&mut self, halt: HaltCommand, at: Timestamp) -> Result<PolicySend> {
        if halt.signature.is_empty() {
            return Err(Error::denied(
                "an unsigned halt cannot be dispatched; sign it with the trust root",
            ));
        }
        if halt.cell != self.cell {
            return Err(Error::denied(format!(
                "a halt for cell {} was handed to the courier for {}",
                halt.cell, self.cell
            )));
        }
        let frame = frame_for_halt(&halt, at)?;
        self.send(frame, at)
    }

    /// Send one signed hedge narrowing.
    ///
    /// Unspooled for the reason a payload is: a narrowing is state with a
    /// deadline, the newest wins at the cell, and one spooled through an
    /// outage would arrive to be refused as past its deadline or behind a
    /// newer plan. Refuses an unsigned one, one for another cell, and one
    /// [`HedgeNarrowing::check`] refuses, at the seam that owns the defect.
    pub fn send_hedge(&mut self, narrowing: HedgeNarrowing, at: Timestamp) -> Result<PolicySend> {
        if narrowing.signature.is_empty() {
            return Err(Error::denied(
                "an unsigned hedge narrowing cannot be dispatched; sign it under the envelope \
                 key",
            ));
        }
        if narrowing.cell != self.cell {
            return Err(Error::denied(format!(
                "a hedge narrowing for cell {} was handed to the courier for {}",
                narrowing.cell, self.cell
            )));
        }
        narrowing.check()?;
        let frame = frame_for_hedge(&narrowing, at)?;
        self.send(frame, at)
    }

    fn send(&mut self, frame: AnyEvent, at: Timestamp) -> Result<PolicySend> {
        let permit = match self.breaker.admit(&self.peer) {
            BreakerDecision::Refused(_) => return Ok(PolicySend::CircuitOpen),
            BreakerDecision::Admitted(permit) => permit,
        };
        match self.publisher.publish_frame(frame, at) {
            Ok(_) => {
                self.breaker.record(permit, Outcome::Success);
                Ok(PolicySend::Delivered)
            }
            Err(error) => {
                self.breaker.record(permit, Outcome::failed(&error));
                Err(Error::from(error))
            }
        }
    }
}

fn frame_for_policy(payload: &PolicyPayload, at: Timestamp) -> Result<AnyEvent> {
    let key = format!("policy|{}|{}", payload.cell, payload.sequence);
    Envelope::new(
        Id::from_string(format!(
            "EVTPOLICY{}",
            qip_core::hash::sha256_hex(key.as_bytes())
        )),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!(
                "CORPOLICY{}",
                qip_core::hash::sha256_hex(key.as_bytes())
            )),
            "qip-mesh",
        ),
        PolicyFrame(payload.clone()),
    )
    .erase()
}

fn frame_for_hedge(narrowing: &HedgeNarrowing, at: Timestamp) -> Result<AnyEvent> {
    let key = format!(
        "hedge|{}|{}|{}",
        narrowing.cell, narrowing.plan_id, narrowing.signature
    );
    Envelope::new(
        Id::from_string(format!(
            "EVTHEDGE{}",
            qip_core::hash::sha256_hex(key.as_bytes())
        )),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!(
                "CORHEDGE{}",
                qip_core::hash::sha256_hex(key.as_bytes())
            )),
            "qip-mesh",
        ),
        HedgeFrame(narrowing.clone()),
    )
    .erase()
}

fn frame_for_halt(halt: &HaltCommand, at: Timestamp) -> Result<AnyEvent> {
    let key = format!("halt|{}|{}", halt.cell, halt.signature);
    Envelope::new(
        Id::from_string(format!(
            "EVTHALT{}",
            qip_core::hash::sha256_hex(key.as_bytes())
        )),
        at,
        at,
        Lineage::root(
            CorrelationId::from_string(format!(
                "CORHALT{}",
                qip_core::hash::sha256_hex(key.as_bytes())
            )),
            "qip-mesh",
        ),
        HaltFrame(halt.clone()),
    )
    .erase()
}

// --- up: cell state deltas ----------------------------------------------

/// Refuse `frame` unless it is a cell delta naming `lane_cell`, the cell whose
/// lane it was published on (decision 33.343).
///
/// For a peer serving every cell on one port. There a lane's cell token is
/// what authenticated the hop, and the token is bound to one cell; a delta
/// naming any other cell would be filed under that other cell by the centre,
/// which is one cell writing another's standing. Decoded here, before the
/// frame reaches the delta inbox, because that inbox is shared by every cell
/// and the receiver behind it files a delta by what it says about itself.
///
/// A frame that does not decode as a delta at all is refused too, rather than
/// waved through for the receiver to ignore. A lane carries its own cell's
/// deltas and nothing else, the receiver would only count anything else and
/// drop it, and an inbox every cell shares is room one lane should not be
/// able to fill with frames nobody reads. The cell's name is compared
/// exactly: a name that differs only in case or spacing is another cell's
/// name.
pub fn delta_belongs_to(lane_cell: &str, frame: &AnyEvent) -> Result<()> {
    let decoded = crate::delta::decode_cell_delta(frame).map_err(|error| {
        Error::denied(format!(
            "a frame published on {lane_cell}'s lane is not a cell delta the centre can file \
             under a cell ({}); a lane carries its own cell's deltas and nothing else",
            error.message()
        ))
    })?;
    if decoded.standing.cell != lane_cell {
        return Err(Error::denied(format!(
            "a delta naming cell {} was published on {lane_cell}'s lane; the lane's token binds \
             it to {lane_cell}, so the delta is refused before it reaches the inbox every cell \
             shares",
            decoded.standing.cell
        )));
    }
    Ok(())
}

/// Where an absorbed delta goes.
///
/// Takes the erased frame rather than a decoded report, because the decoded
/// type belongs to `qip-edge` and this crate may not name it — see the module
/// documentation. The composition root implements this over
/// `AnyEvent::decode::<CellStateDelta>()` and hands the result to
/// `qip_kernel::Platform::ingest_cell_report`.
///
/// Returning `Err` stops the drain at that frame rather than skipping it. That
/// is head-of-line blocking and it is the safe direction: a delta the centre
/// could not absorb is a hole in its view of a cell, and continuing past it
/// would leave the hole invisible while the cursor moved on.
pub trait CellDeltaSink: std::fmt::Debug {
    fn absorb(&mut self, frame: &AnyEvent) -> Result<()>;
}

/// Counters for the receiving side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiverStats {
    pub drains: u64,
    /// Frames handed to the sink and accepted.
    pub absorbed: u64,
    /// Frames recognised as ones this receiver has already absorbed. Non-zero
    /// is the at-least-once guarantee being visible, not a fault.
    pub duplicates: u64,
    /// Frames on the inbox that were not cell deltas.
    pub ignored: u64,
    /// Frames refused because their payload no longer matched its hash.
    pub corrupt: u64,
    /// Times a sink refused a frame and stopped the drain.
    pub halts: u64,
    /// Keys forgotten because the memory filled. Past this, a redelivery is
    /// absorbed again and the sink's own idempotency is the only thing left.
    pub forgotten_keys: u64,
}

/// Why a drain stopped early.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrainHalt {
    /// The inbox position of the frame that was not absorbed. The cursor stays
    /// behind it, so the next drain offers it again.
    pub position: u64,
    pub key: String,
    pub reason: String,
}

/// What one drain did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrainReport {
    pub absorbed: usize,
    pub duplicates: Vec<String>,
    pub ignored: usize,
    pub corrupt: Vec<String>,
    pub halted: Option<DrainHalt>,
    /// How many frames the inbox still holds. Includes the ones this drain
    /// absorbed: the inbox discards up to an acknowledged position on the
    /// *next* read, so they are still there until then. A number that pretended
    /// otherwise would report a backlog that has not been read yet.
    pub remaining: usize,
}

impl DrainReport {
    pub fn is_clean(&self) -> bool {
        self.halted.is_none() && self.corrupt.is_empty()
    }
}

/// The centre's inbox for cell state deltas, and the idempotent read over it.
///
/// The inbox and the endpoint are `qip-transport`'s; what this adds is the
/// consumer half the transport documentation insists on — "every consumer of
/// this transport must be idempotent; that is the precondition for using it at
/// all". The inbox detects a duplicate within its own window and this detects
/// one past it, keyed on the frame's idempotency key, which for a cell delta is
/// the cell and its own sequence.
#[derive(Debug)]
pub struct CellDeltaReceiver {
    endpoint: MeshEndpoint,
    cursor: u64,
    absorbed: BTreeSet<String>,
    absorbed_order: VecDeque<String>,
    memory: usize,
    stats: ReceiverStats,
}

impl CellDeltaReceiver {
    /// An inbox holding at most `capacity` frames, detecting duplicates within
    /// `dedup_window` keys on arrival and `memory` keys on absorption.
    ///
    /// Two windows rather than one because they answer different questions. The
    /// inbox's window stops a *retry* from being queued twice; this one stops a
    /// *redelivery* — a poll repeated after a lost response, a receiver rebuilt
    /// after a restart — from being absorbed twice. The second outlives the
    /// first, so it is the larger by default.
    pub fn new(
        name: impl Into<String>,
        capacity: usize,
        dedup_window: usize,
        memory: usize,
    ) -> Result<Self> {
        if memory == 0 {
            return Err(Error::invalid(
                "a receiver that remembers nothing treats every redelivery as new, which is the \
                 duplicate the memory exists to absorb",
            ));
        }
        Ok(Self {
            endpoint: MeshEndpoint::new(MeshInbox::new(name, capacity, dedup_window)?),
            cursor: 0,
            absorbed: BTreeSet::new(),
            absorbed_order: VecDeque::new(),
            memory,
            stats: ReceiverStats::default(),
        })
    }

    /// A receiver with the default absorption memory.
    pub fn with_defaults(name: impl Into<String>, capacity: usize) -> Result<Self> {
        Self::new(name, capacity, capacity.max(1), DEFAULT_DELTA_MEMORY)
    }

    /// The endpoint whatever serves HTTP hands requests to.
    pub const fn endpoint(&self) -> &MeshEndpoint {
        &self.endpoint
    }

    pub fn inbox(&self) -> &MeshInbox {
        self.endpoint.inbox()
    }

    pub const fn stats(&self) -> ReceiverStats {
        self.stats
    }

    /// How far this receiver has absorbed. Positions at or below it are
    /// discarded by the inbox on the next drain.
    pub const fn cursor(&self) -> u64 {
        self.cursor
    }

    /// Take everything the inbox held at or before `until` to the sink.
    ///
    /// The cursor advances only past frames the sink accepted, so a process
    /// that dies mid-drain re-offers the frames it had not finished with. That
    /// is the at-least-once read, and it is why absorption is keyed and not
    /// merely counted.
    pub fn drain(
        &mut self,
        until: Timestamp,
        limit: usize,
        sink: &mut dyn CellDeltaSink,
    ) -> Result<DrainReport> {
        self.stats.drains += 1;
        let response = self.inbox().read(self.cursor, until, limit.max(1));
        let mut report = DrainReport::default();

        for entry in response.frames {
            let key = entry.frame.dedup_key();

            if entry.frame.topic != CELL_DELTA_TOPIC {
                self.stats.ignored += 1;
                report.ignored += 1;
                self.cursor = entry.position;
                continue;
            }

            // Re-checked here as well as at the publishing endpoint, because
            // this is where the frame changes hands. It is not authentication
            // and does not pretend to be — it catches corruption and a naive
            // edit, and stops nobody who can also run SHA-256.
            if qip_core::hash::sha256_hex(canonical_json(&entry.frame.payload).as_bytes())
                != entry.frame.payload_hash
            {
                self.stats.corrupt += 1;
                report.corrupt.push(key);
                self.cursor = entry.position;
                continue;
            }

            if self.absorbed.contains(&key) {
                self.stats.duplicates += 1;
                report.duplicates.push(key);
                self.cursor = entry.position;
                continue;
            }

            match sink.absorb(&entry.frame) {
                Ok(()) => {
                    self.remember(key);
                    self.stats.absorbed += 1;
                    report.absorbed += 1;
                    self.cursor = entry.position;
                }
                Err(error) => {
                    self.stats.halts += 1;
                    report.halted = Some(DrainHalt {
                        position: entry.position,
                        key,
                        reason: error.message().to_string(),
                    });
                    break;
                }
            }
        }

        report.remaining = self.inbox().depth();
        Ok(report)
    }

    fn remember(&mut self, key: String) {
        self.absorbed.insert(key.clone());
        self.absorbed_order.push_back(key);
        while self.absorbed_order.len() > self.memory {
            if let Some(oldest) = self.absorbed_order.pop_front() {
                self.absorbed.remove(&oldest);
                self.stats.forgotten_keys += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // In a test the assertion is the deliverable; the workspace denies this for
    // production code, where a panic on the capital path would be a bug.
    #![allow(clippy::panic_in_result_fn)]

    use super::*;
    use qip_contracts::signal::StrategyId;
    use qip_contracts::venue::VenueId;
    use qip_core::Decimal;

    fn envelope(cell: &str, signature: &str) -> Result<CapitalEnvelope> {
        CapitalEnvelope::new(
            StrategyId::new("mean-reversion-1"),
            cell,
            Decimal::from_int(1_000_000),
            Decimal::from_int(100_000),
            Decimal::from_int(50_000),
            vec![VenueId::new("XLON")],
            Timestamp::from_secs(1_000),
            Timestamp::from_secs(5_000),
            "alice@example.com",
            signature,
        )
    }

    #[test]
    fn a_grant_frame_carries_the_envelope_itself_rather_than_a_wrapper_around_it() -> Result<()> {
        // The transparency is load bearing: an edge cell decodes this payload
        // with the shared vocabulary alone, because it may not name the type
        // this side used to send it.
        let grant = envelope("london-1", "abc123")?;
        let frame = frame_for(&grant, Timestamp::from_secs(1_100))?;
        let decoded: CapitalEnvelope = serde_json::from_value(frame.payload.clone())
            .map_err(|error| Error::schema(error.to_string()))?;
        assert_eq!(decoded, grant);
        assert_eq!(frame.topic, Topic::RiskApproved);
        Ok(())
    }

    #[test]
    fn one_grant_produces_one_identity_however_often_it_is_framed() -> Result<()> {
        // A re-send from the spool after a restart must look like the same
        // message, or the peer's duplicate detection has nothing to detect.
        let grant = envelope("london-1", "abc123")?;
        let first = frame_for(&grant, Timestamp::from_secs(1_100))?;
        let second = frame_for(&grant, Timestamp::from_secs(9_900))?;
        assert_eq!(first.event_id, second.event_id);
        assert_eq!(first.dedup_key(), second.dedup_key());
        assert_ne!(
            first.recorded_at, second.recorded_at,
            "the dispatch time is the one thing that legitimately differs"
        );
        Ok(())
    }
}
