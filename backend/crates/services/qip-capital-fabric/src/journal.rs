//! The fabric journal: every wallet, corridor, destination and gate decision
//! as a record in the hash-chained event log, so that the state of the
//! control can be rebuilt from the log alone.
//!
//! `rules/10-product-direction.md` requires every decision to be reproducible
//! from the event log, and `architecture/00-boundaries.md` forbids a second
//! source of truth for a fact the log already holds. Before this module the
//! fabric's controls were deterministic — every entry point takes the clock
//! as an argument — but their decisions lived only in the process that made
//! them: a corridor's `history` was a `Vec` in memory, a gate's veto was a
//! return value, and a wallet's halt was an alert. An operator asked "why
//! was that transfer refused on Tuesday" had nothing to replay.
//!
//! # A record is the command and its outcome, not the state
//!
//! Each [`FabricRecord`] carries the inputs of one decision — the
//! [`FabricCommand`] exactly as the caller supplied it, clock included — and
//! the [`FabricOutcome`] the control produced. It does not carry the
//! resulting state. [`crate::replay`] rebuilds the state by *re-executing*
//! the command against the state the previous records built, and refuses a
//! record whose recorded outcome disagrees with what the control computes.
//! That is stronger than replaying a snapshot: a record that has a valid
//! hash and says "admitted" where the seven checks say "vetoed" is refused,
//! rather than trusted because its chain verified.
//!
//! # Refusals are recorded, not swallowed
//!
//! A corridor edge the lifecycle table refuses, a wallet assembled from a
//! stale observation, a gate veto — each is an [`Outcome::Refused`] in the
//! log with the control's own message. A journal that recorded only what
//! was admitted could say what the platform did and not what it declined,
//! and the second is the number that says whether the controls are
//! calibrated or merely shut.
//!
//! # The journal writes first and commits second
//!
//! [`FabricJournal::decide`] executes the command on a scratch copy of the
//! state, appends the record, and only then adopts the new state. A full or
//! duplicate-id log therefore leaves the live state exactly where it was:
//! the platform never holds a decision the log does not, which is the seam
//! at which "bill what ran" would otherwise break.
//!
//! # What this does not do
//!
//! Nothing here moves capital, and the journal is a `FabricJournal` and not
//! a transfer engine: an admitted gate assessment is recorded as an
//! [`crate::gate::Approved`], which carries no way to execute (ADR 0021).
//! The journal keeps no clock — every timestamp is the one inside the
//! command — and mints event ids from a seeded [`IdGenerator`], so two
//! journals given the same seed and the same commands write byte-identical
//! records.

use crate::corridor::{Corridor, CorridorCaps, CorridorId, CorridorStage};
use crate::custody::{CorridorKind, CustodyClass};
use crate::destination::{
    Approver, DestinationKey, DestinationRegistry, DestinationStatus, SignatureRecord,
};
use crate::gate::{Approved, CorridorFunding, Vetoed};
use crate::location::CapitalLocation;
use crate::tolerance::ToleranceSchedule;
use crate::wallet::{
    Divergence, HoldingObservation, LedgerView, ReconciliationOutcome, VenueAsset, Wallet,
};
use qip_core::error::{Error, Result};
use qip_core::ids::IdGenerator;
use qip_core::{CorrelationId, Duration, EventId, Lineage, Timestamp};
use qip_events::log::LogRecord;
use qip_events::{Envelope, EventBody, EventLog, Topic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The producer name every fabric record carries in its lineage.
///
/// The topic is shared with nothing else today, but a topic is not a claim
/// of authorship; a replay reads only records whose producer is this one,
/// so another crate that later writes `compliance.evaluated` cannot be
/// decoded as a fabric decision by mistake.
pub const PRODUCER: &str = "capital-fabric";

/// The outcome of one command: applied, with what the control produced, or
/// refused, with the control's own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome<T> {
    /// The control accepted the command and produced this.
    Applied(T),
    /// The control refused, and this is why.
    Refused(String),
}

impl<T> Outcome<T> {
    /// Whether the command was refused.
    pub fn is_refused(&self) -> bool {
        matches!(self, Self::Refused(_))
    }
}

/// One change to the destination allowlist (§38.4), as its inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DestinationAction {
    /// Add a candidate.
    Propose {
        key: DestinationKey,
        by: Approver,
        at: Timestamp,
    },
    /// Record the out-of-band verification.
    Verify {
        key: DestinationKey,
        by: Approver,
        at: Timestamp,
    },
    /// Record that a hardware-key signature covers it.
    RecordSignature {
        key: DestinationKey,
        signature: SignatureRecord,
    },
    /// Withdraw it permanently.
    Revoke {
        key: DestinationKey,
        by: Approver,
        at: Timestamp,
    },
}

impl DestinationAction {
    /// The destination the action is about.
    pub fn key(&self) -> &DestinationKey {
        match self {
            Self::Propose { key, .. }
            | Self::Verify { key, .. }
            | Self::RecordSignature { key, .. }
            | Self::Revoke { key, .. } => key,
        }
    }

    /// When the action happened, on the caller's clock.
    pub fn at(&self) -> Timestamp {
        match self {
            Self::Propose { at, .. } | Self::Verify { at, .. } | Self::Revoke { at, .. } => *at,
            Self::RecordSignature { signature, .. } => signature.signed_at,
        }
    }
}

/// One step of a corridor's life (§37.1), as its inputs.
///
/// Every variant maps to exactly one method on [`Corridor`], with the same
/// arguments, so a replay calls the same code the live decision did and the
/// lifecycle table is consulted once, in one place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum CorridorAction {
    /// [`Corridor::propose`].
    Propose {
        id: CorridorId,
        source: CapitalLocation,
        source_class: CustodyClass,
        kind: CorridorKind,
        destination: DestinationKey,
        caps: CorridorCaps,
        purpose: String,
        by: Approver,
        at: Timestamp,
    },
    /// One step on a corridor that already exists.
    ///
    /// A separate arm from `Propose` rather than one flat list, so that the
    /// dispatch over an existing corridor has no proposal to account for: a
    /// step names a corridor the log has already proposed, and a proposal
    /// names one it has not.
    Step { id: CorridorId, step: CorridorStep },
}

impl CorridorAction {
    /// The corridor the action is about.
    pub fn id(&self) -> &CorridorId {
        match self {
            Self::Propose { id, .. } | Self::Step { id, .. } => id,
        }
    }

    /// When the action happened, on the caller's clock.
    pub fn at(&self) -> Timestamp {
        match self {
            Self::Propose { at, .. } => *at,
            Self::Step { step, .. } => step.at(),
        }
    }
}

/// One step of an existing corridor's life, as the arguments of the
/// [`Corridor`] method it maps to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum CorridorStep {
    /// [`Corridor::review`].
    Review { by: Approver, at: Timestamp },
    /// [`Corridor::record_signature`].
    RecordSignature { signature: SignatureRecord },
    /// [`Corridor::begin_delay`].
    BeginDelay { now: Timestamp },
    /// [`Corridor::activate`].
    Activate { now: Timestamp },
    /// [`Corridor::suspend`].
    Suspend {
        by: Option<Approver>,
        reason: String,
        at: Timestamp,
    },
    /// [`Corridor::reactivate`].
    Reactivate { by: Approver, now: Timestamp },
    /// [`Corridor::revoke`].
    Revoke {
        by: Approver,
        reason: String,
        at: Timestamp,
    },
    /// [`Corridor::tighten_caps`].
    TightenCaps {
        caps: CorridorCaps,
        by: Approver,
        at: Timestamp,
    },
    /// [`Corridor::loosen_caps`].
    LoosenCaps {
        caps: CorridorCaps,
        signature: SignatureRecord,
        now: Timestamp,
    },
}

impl CorridorStep {
    /// When the step happened, on the caller's clock.
    pub fn at(&self) -> Timestamp {
        match self {
            Self::Review { at, .. }
            | Self::Suspend { at, .. }
            | Self::Revoke { at, .. }
            | Self::TightenCaps { at, .. } => *at,
            Self::BeginDelay { now }
            | Self::Activate { now }
            | Self::Reactivate { now, .. }
            | Self::LoosenCaps { now, .. } => *now,
            Self::RecordSignature { signature } => signature.signed_at,
        }
    }

    /// Take the step on `corridor`, through the one method it maps to.
    fn apply(&self, corridor: &mut Corridor) -> Result<()> {
        match self {
            Self::Review { by, at } => corridor.review(by.clone(), *at),
            Self::RecordSignature { signature } => corridor.record_signature(signature.clone()),
            Self::BeginDelay { now } => corridor.begin_delay(*now).map(|_| ()),
            Self::Activate { now } => corridor.activate(*now),
            Self::Suspend { by, reason, at } => corridor.suspend(by.clone(), reason.clone(), *at),
            Self::Reactivate { by, now } => corridor.reactivate(by.clone(), *now),
            Self::Revoke { by, reason, at } => corridor.revoke(by.clone(), reason.clone(), *at),
            Self::TightenCaps { caps, by, at } => {
                corridor.tighten_caps(caps.clone(), by.clone(), *at)
            }
            Self::LoosenCaps {
                caps,
                signature,
                now,
            } => corridor
                .loosen_caps(caps.clone(), signature.clone(), *now)
                .map(|_| ()),
        }
    }
}

/// Where a corridor stands after an applied action.
///
/// The stage and the delay's end are the two facts the gate reads; recording
/// them beside the action lets a replay refuse a record whose action the
/// lifecycle table would have taken somewhere else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorridorStanding {
    /// The stage the corridor is in after the action.
    pub stage: CorridorStage,
    /// When its current delay ends, if one is or was running.
    pub activation_at: Option<Timestamp>,
}

/// One wallet decision (§38.3), as its inputs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum WalletCommand {
    /// [`Wallet::assemble`]: the balances the venues reported and the
    /// balances the ledger booked, exactly as handed over. This is where a
    /// ledger balance enters the fabric's record; the wallet itself books
    /// nothing, and a journal that replayed credits into it would be the
    /// write path §38.1 keeps out of this platform.
    Assemble {
        observations: Vec<HoldingObservation>,
        ledger_views: Vec<LedgerView>,
        freshness: Duration,
        now: Timestamp,
    },
    /// [`Wallet::reconcile`] against this tolerance schedule, at this instant.
    ///
    /// The schedule rather than the evaluated numbers, because the numbers
    /// depend on the balances in the wallet the previous record assembled. A
    /// record carrying the evaluated tolerances would be a second claim about
    /// a figure the replay recomputes, and the two would disagree the first
    /// time the formula changed.
    Reconcile {
        tolerances: ToleranceSchedule,
        at: Timestamp,
    },
}

impl WalletCommand {
    /// When the command was issued, on the caller's clock.
    pub fn at(&self) -> Timestamp {
        match self {
            Self::Assemble { now, .. } => *now,
            Self::Reconcile { at, .. } => *at,
        }
    }
}

/// What a wallet command produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WalletOutcome {
    /// Assembled: the venue-assets it now holds evidence about, in order.
    Assembled { venue_assets: Vec<VenueAsset> },
    /// Reconciled: one outcome per venue-asset, in order. A halt is in here
    /// as a halt; the alert is part of the record.
    Reconciled {
        outcomes: Vec<ReconciliationOutcome>,
    },
}

pub use crate::gate_command::GateCommand;

/// What the gate said.
///
/// The admitted arm is boxed. An [`Approved`] carries the intent, the
/// signature reference and §37.4's three attestations, and a [`Vetoed`] is a
/// check and a sentence; leaving the two inline would make every veto record
/// as large as the largest admission. `Box` is transparent to serde, so the
/// record on the log is unchanged by it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdict {
    /// All seven checks passed. The record carries no way to execute.
    Admitted(Box<Approved>),
    /// A check refused, and the record names it.
    Vetoed(Vetoed),
}

/// One gate assessment as the rebuilt state keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateAssessment {
    /// The corridor the intent was assessed against.
    pub corridor: CorridorId,
    /// What the gate said.
    pub verdict: GateVerdict,
}

/// Any command the fabric journals.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "subject", rename_all = "snake_case")]
pub enum FabricCommand {
    Destination(DestinationAction),
    Corridor(CorridorAction),
    Wallet(WalletCommand),
    Gate(GateCommand),
}

impl FabricCommand {
    /// Decode a command an operator declared as JSON. The declaration's door:
    /// `GateCommand` decodes nowhere else outside the log's replay, so a gate
    /// command cannot be built from JSON by a caller that is not the
    /// declaration (R12-RISK-1043).
    pub fn from_declaration(value: serde_json::Value) -> serde_json::Result<Self> {
        let _door = crate::decode_door::Door::open();
        serde_json::from_value(value)
    }

    /// When the command was issued, on the caller's clock.
    pub fn at(&self) -> Timestamp {
        match self {
            Self::Destination(action) => action.at(),
            Self::Corridor(action) => action.at(),
            Self::Wallet(command) => command.at(),
            Self::Gate(command) => command.now(),
        }
    }
}

/// What a command produced, by subject.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "subject", content = "outcome", rename_all = "snake_case")]
pub enum FabricOutcome {
    /// The destination's status after the action.
    Destination(Outcome<DestinationStatus>),
    /// The corridor's standing after the action.
    Corridor(Outcome<CorridorStanding>),
    /// What the wallet produced.
    Wallet(Outcome<WalletOutcome>),
    /// What the gate said, or why the assessment could not be made at all.
    Gate(Outcome<GateVerdict>),
}

impl FabricOutcome {
    /// Whether the command was refused before or by the control.
    ///
    /// A gate veto is *not* a refused command: the assessment ran and its
    /// verdict is a veto. The refused gate outcome is the one where the
    /// assessment could not run, because the corridor named does not exist.
    pub fn is_refused(&self) -> bool {
        match self {
            Self::Destination(outcome) => outcome.is_refused(),
            Self::Corridor(outcome) => outcome.is_refused(),
            Self::Wallet(outcome) => outcome.is_refused(),
            Self::Gate(outcome) => outcome.is_refused(),
        }
    }
}

/// One fabric decision as written to the event log: the command and what
/// came of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FabricRecord {
    /// The inputs, exactly as supplied.
    pub command: FabricCommand,
    /// What the control produced from them.
    pub outcome: FabricOutcome,
}

impl EventBody for FabricRecord {
    /// Every fabric record is a deterministic control's evaluation — an
    /// allowlist, a lifecycle table, reconciliation arithmetic, the seven
    /// checks — which is what `compliance.evaluated` names. The topic sits
    /// in the Decide group, so the log never evicts one to make room and
    /// refuses the append instead; a fabric decision that could be dropped
    /// from the working set would be a decision nobody could replay.
    const TOPIC: Topic = Topic::ComplianceEvaluated;
    /// Three since ADR 0051 bound §37.4's other two enforcement points to what
    /// they agreed to.
    ///
    /// Each bump names a fact an older record does not carry, and the reading
    /// a missing fact must never be given:
    ///
    /// * **Version 1** has no `funding` field on a [`GateCommand`]. Assessing
    ///   it as though the corridor had been permitted is that reading.
    /// * **Version 2** has attestation references whose meaning has changed
    ///   under it. A version 2 `transfer_gate` reference is a filing note and
    ///   a version 2 `custody_policy` reference is a hand-written version
    ///   string; neither is checked against anything, because nothing checked
    ///   them when it was written. Replaying one under this build re-runs the
    ///   control, and the control now asks a question the record was never
    ///   made to answer: the reference would be compared against an
    ///   [`crate::assessment::AssessmentId`] and a
    ///   [`crate::custody::PolicyFingerprint`] and would not match. The record
    ///   would be refused — but refused as a *veto the control produced*,
    ///   which reads in the log as a movement the gate declined rather than as
    ///   a record this build cannot judge. Those are different findings, and
    ///   an operator acting on the first would go looking for an attestor who
    ///   disagreed. Refusing by version says the true thing.
    ///
    /// Nothing is deployed and no sealed version 2 record exists, so there is
    /// nothing to migrate; see ADR 0051.
    ///
    /// The refusal is [`crate::replay::replay`]'s own, by version, and
    /// deliberately not left to serde. `AnyEvent::decode` guards only against
    /// a version *newer* than this constant, so what refused a version 1
    /// record before that check was the absence of `#[serde(default)]` on
    /// `funding` and of a `Default` for [`CorridorFunding`] — an outcome that
    /// held for a reason nobody had written down and that adding either line
    /// would have reversed in silence. A version 2 record has no such
    /// accident to lean on at all: every field still deserialises, and only
    /// the explicit check refuses it. Do not remove it, and do not add either
    /// of those two lines, without reading
    /// `a_fabric_record_written_under_the_old_schema_is_refused_by_name`.
    ///
    /// **Version 4** is §38.3's tolerance formula. A version 3
    /// [`WalletCommand::Reconcile`] carries one constant per *asset*; this
    /// build's [`crate::tolerance::ToleranceSchedule`] carries a class, a dust
    /// floor and an interval rate per *venue-asset*. Both halves matter. A
    /// version 3 record cannot be decoded into the new shape at all, so serde
    /// would refuse it — but for the reason that a map key changed, not for
    /// the reason that matters, which is that the recorded outcome was reached
    /// under a rule this build no longer applies. Re-running a version 3
    /// reconciliation under version 4 would judge a delta against a different
    /// number and could turn a recorded halt into a clean book, or the
    /// reverse. Refusing by version says the true thing.
    const SCHEMA_VERSION: u32 = 4;
}

/// Everything the fabric's controls have decided, rebuilt from records.
///
/// Every field is either a `BTreeMap` or a `Vec` in record order, so two
/// replays of the same records are equal and render identically.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FabricState {
    destinations: DestinationRegistry,
    corridors: BTreeMap<CorridorId, Corridor>,
    wallet: Option<Wallet>,
    reconciliations: BTreeMap<VenueAsset, ReconciliationOutcome>,
    drift: BTreeMap<VenueAsset, DriftStreak>,
    assessments: Vec<GateAssessment>,
}

/// How long a venue-asset has been diverging inside its tolerance, and which
/// way.
///
/// §38.3: "A persistent non-zero delta inside tolerance is a modelling defect
/// and opens a ticket." A single pass cannot tell a rounding artefact from a
/// model that is quietly wrong; a run of passes leaning the same way can.
/// Without this, a tolerance wide enough to absorb a real divergence produces
/// an outcome per pass that each look benign in isolation and are a standing
/// disagreement in aggregate — which is the exact failure a tolerance
/// introduces, and the reason it must be recorded and not just applied.
///
/// Rebuilt from the records like everything else in [`FabricState`], so the
/// streak a replay reports is the streak the log holds rather than a counter
/// some process kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DriftStreak {
    /// Which way every pass in the streak ran.
    pub direction: Divergence,
    /// How many consecutive reconciliations diverged this way inside
    /// tolerance. Reset to one by a divergence the other way, and cleared
    /// entirely by an exact agreement or a halt — a halt is already the
    /// loudest finding this venue-asset can produce and does not also need a
    /// drift ticket.
    pub passes: u32,
    /// When the streak started.
    pub since: Timestamp,
    /// The most recent delta in it.
    pub latest_delta: qip_core::Decimal,
}

impl DriftStreak {
    /// How many same-direction passes make a streak worth a ticket.
    ///
    /// Three rather than two: two consecutive passes is the shortest run that
    /// can happen by chance on a book that settles between cycles, and a
    /// threshold that fires on chance is a ticket nobody reads. Three is a
    /// judgement, and it is stated here as one so that changing it is a change
    /// to a named rule rather than to a literal in a condition.
    pub const TICKET_AFTER_PASSES: u32 = 3;

    /// Whether this streak has reached the length §38.3 opens a ticket on.
    pub fn opens_a_ticket(&self) -> bool {
        self.passes >= Self::TICKET_AFTER_PASSES
    }
}

impl FabricState {
    /// Nothing decided yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The allowlist as the records built it.
    pub fn destinations(&self) -> &DestinationRegistry {
        &self.destinations
    }

    /// Every corridor, by name.
    pub fn corridors(&self) -> &BTreeMap<CorridorId, Corridor> {
        &self.corridors
    }

    /// One corridor, if a record proposed it.
    pub fn corridor(&self, id: &CorridorId) -> Option<&Corridor> {
        self.corridors.get(id)
    }

    /// The wallet as last assembled, if one has been.
    pub fn wallet(&self) -> Option<&Wallet> {
        self.wallet.as_ref()
    }

    /// The latest reconciliation outcome per venue-asset.
    pub fn reconciliations(&self) -> &BTreeMap<VenueAsset, ReconciliationOutcome> {
        &self.reconciliations
    }

    /// Every venue-asset currently diverging inside its tolerance, with how
    /// long it has been doing so.
    ///
    /// A venue-asset is absent once it agrees exactly or halts.
    pub fn drift(&self) -> &BTreeMap<VenueAsset, DriftStreak> {
        &self.drift
    }

    /// The venue-assets whose drift has run long enough to be §38.3's
    /// modelling defect, in stable order.
    ///
    /// The ticket the section asks for, as a query over the log's own state
    /// rather than a side effect somebody has to remember to wire.
    pub fn drift_tickets(&self) -> BTreeMap<&VenueAsset, &DriftStreak> {
        self.drift
            .iter()
            .filter(|(_, streak)| streak.opens_a_ticket())
            .collect()
    }

    /// Every gate assessment, in record order.
    pub fn assessments(&self) -> &[GateAssessment] {
        &self.assessments
    }

    /// Run a wallet command against this state. The one public door into
    /// `execute`: a gate command run here would be assessed without being
    /// journaled, so it is not offered.
    pub fn apply_wallet(&mut self, command: WalletCommand) -> FabricRecord {
        self.execute(FabricCommand::Wallet(command))
    }

    /// Run a command against this state and produce the record of it.
    ///
    /// Infallible by design: a command the control refuses is an
    /// [`Outcome::Refused`] in the returned record, not an error, because
    /// the refusal is a decision and belongs in the log. The state changes
    /// only when the outcome is applied.
    pub(crate) fn execute(&mut self, command: FabricCommand) -> FabricRecord {
        let outcome = match &command {
            FabricCommand::Destination(action) => {
                FabricOutcome::Destination(self.execute_destination(action))
            }
            FabricCommand::Corridor(action) => {
                FabricOutcome::Corridor(self.execute_corridor(action))
            }
            FabricCommand::Wallet(wallet) => FabricOutcome::Wallet(self.execute_wallet(wallet)),
            FabricCommand::Gate(gate) => FabricOutcome::Gate(self.execute_gate(gate)),
        };
        FabricRecord { command, outcome }
    }

    fn execute_destination(&mut self, action: &DestinationAction) -> Outcome<DestinationStatus> {
        // On a scratch copy, so a refused action leaves the registry as it was
        // even if a registry method ever mutated before refusing.
        let mut registry = self.destinations.clone();
        let applied = match action {
            DestinationAction::Propose { key, by, at } => {
                registry.propose(key.clone(), by.clone(), *at)
            }
            DestinationAction::Verify { key, by, at } => registry.verify(key, by.clone(), *at),
            DestinationAction::RecordSignature { key, signature } => {
                registry.record_signature(key, signature.clone())
            }
            DestinationAction::Revoke { key, by, at } => registry.revoke(key, by.clone(), *at),
        };
        if let Err(err) = applied {
            return Outcome::Refused(err.message().to_string());
        }
        let Some(record) = registry.get(action.key()) else {
            // Unreachable through the registry's own API, which never removes
            // an entry; stated as a refusal rather than a panic so a future
            // registry that did remove one is caught here.
            return Outcome::Refused(format!(
                "destination {} is not in the registry after the action was applied",
                action.key()
            ));
        };
        let status = record.status.clone();
        self.destinations = registry;
        Outcome::Applied(status)
    }

    fn execute_corridor(&mut self, action: &CorridorAction) -> Outcome<CorridorStanding> {
        let id = action.id();
        let applied: Result<Corridor> = match action {
            CorridorAction::Propose {
                id,
                source,
                source_class,
                kind,
                destination,
                caps,
                purpose,
                by,
                at,
            } => {
                if self.corridors.contains_key(id) {
                    return Outcome::Refused(format!(
                        "corridor {id} is already proposed; a corridor is proposed once, and a \
                         second proposal under the same name would let a replay confuse the two"
                    ));
                }
                Corridor::propose(
                    id.clone(),
                    source.clone(),
                    *source_class,
                    *kind,
                    destination.clone(),
                    caps.clone(),
                    purpose.clone(),
                    by.clone(),
                    *at,
                )
            }
            CorridorAction::Step { id, step } => {
                let Some(existing) = self.corridors.get(id) else {
                    return Outcome::Refused(format!(
                        "corridor {id} has never been proposed; propose it before acting on it"
                    ));
                };
                // On a scratch copy, so a refused edge leaves the live corridor
                // untouched whatever the method did before refusing.
                let mut corridor = existing.clone();
                step.apply(&mut corridor).map(|()| corridor)
            }
        };
        match applied {
            Ok(corridor) => {
                let standing = CorridorStanding {
                    stage: corridor.stage(),
                    activation_at: corridor.activation_at(),
                };
                self.corridors.insert(id.clone(), corridor);
                Outcome::Applied(standing)
            }
            Err(err) => Outcome::Refused(err.message().to_string()),
        }
    }

    fn execute_wallet(&mut self, command: &WalletCommand) -> Outcome<WalletOutcome> {
        match command {
            WalletCommand::Assemble {
                observations,
                ledger_views,
                freshness,
                now,
            } => {
                match Wallet::assemble(observations.clone(), ledger_views.clone(), *freshness, *now)
                {
                    Ok(wallet) => {
                        let venue_assets = wallet.venue_assets().cloned().collect();
                        self.wallet = Some(wallet);
                        Outcome::Applied(WalletOutcome::Assembled { venue_assets })
                    }
                    Err(err) => Outcome::Refused(err.message().to_string()),
                }
            }
            WalletCommand::Reconcile { tolerances, at } => {
                let Some(wallet) = &self.wallet else {
                    return Outcome::Refused(format!(
                        "no wallet has been assembled as of {at}; assemble one from \
                         observations and ledger views before reconciling"
                    ));
                };
                if wallet.as_of() > *at {
                    return Outcome::Refused(format!(
                        "the wallet was assembled as of {} and the reconciliation is dated {at}; \
                         a reconciliation cannot predate the evidence it judges",
                        wallet.as_of()
                    ));
                }
                match wallet.reconcile(tolerances) {
                    Ok(outcomes) => {
                        for outcome in &outcomes {
                            let key = outcome.venue_asset();
                            self.record_drift(&key, outcome, *at);
                            self.reconciliations.insert(key, outcome.clone());
                        }
                        Outcome::Applied(WalletOutcome::Reconciled { outcomes })
                    }
                    Err(err) => Outcome::Refused(err.message().to_string()),
                }
            }
        }
    }

    /// Advance, restart or clear a venue-asset's drift streak from one pass's
    /// outcome.
    ///
    /// Only [`ReconciliationOutcome::WithinTolerance`] extends a streak. An
    /// exact agreement clears it, because the disagreement has gone; a halt
    /// clears it too, because the venue-asset is already stopped and a drift
    /// ticket beside a halt is a second, quieter claim about a fact the halt
    /// states loudly. A divergence that changes direction restarts at one —
    /// a book that alternates surplus and shortfall is noise, and counting it
    /// as persistence would make the ticket fire on exactly the case §38.3
    /// does not mean.
    fn record_drift(&mut self, key: &VenueAsset, outcome: &ReconciliationOutcome, at: Timestamp) {
        let ReconciliationOutcome::WithinTolerance {
            delta, direction, ..
        } = outcome
        else {
            self.drift.remove(key);
            return;
        };
        let streak = match self.drift.get(key) {
            Some(previous) if previous.direction == *direction => DriftStreak {
                direction: *direction,
                passes: previous.passes.saturating_add(1),
                since: previous.since,
                latest_delta: *delta,
            },
            _ => DriftStreak {
                direction: *direction,
                passes: 1,
                since: at,
                latest_delta: *delta,
            },
        };
        self.drift.insert(key.clone(), streak);
    }

    fn execute_gate(&mut self, command: &GateCommand) -> Outcome<GateVerdict> {
        let Some(corridor) = self.corridors.get(command.corridor()) else {
            return Outcome::Refused(format!(
                "corridor {} has never been proposed, so there is nothing to assess the intent \
                 against; an intent is assessed only against a corridor the log knows",
                command.corridor()
            ));
        };
        let verdict = command.assess(corridor, &self.destinations);
        self.assessments.push(GateAssessment {
            corridor: command.corridor().clone(),
            verdict: verdict.clone(),
        });
        Outcome::Applied(verdict)
    }
}

/// The platform's own reading, handed to [`FabricJournal::decide_gate`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateReading {
    /// Whether the platform's ledger reads as lagging.
    pub ledger_lagging: bool,
    /// The corridor's ruling as the layer that sets corridor policy derives
    /// it, for a corridor the journal knows.
    pub derived_funding: Option<CorridorFunding>,
}

/// The journal: a [`FabricState`] and the [`EventLog`] that is its only
/// record.
#[derive(Debug)]
pub struct FabricJournal {
    log: EventLog,
    ids: IdGenerator,
    lineage: Lineage,
    state: FabricState,
}

impl FabricJournal {
    /// A journal writing to a fresh in-memory log, minting ids from `seed`.
    ///
    /// Two journals built with the same seed and given the same commands
    /// write byte-identical records; that is what lets a replayed run be
    /// diffed against the original.
    pub fn new(seed: u64, correlation: CorrelationId) -> Self {
        Self {
            log: EventLog::in_memory(),
            ids: IdGenerator::new(seed),
            lineage: Lineage::root(correlation, PRODUCER),
            state: FabricState::new(),
        }
    }

    /// A journal resuming an existing log — the composition root's
    /// file-backed one, or one another topic already writes to.
    ///
    /// The state is rebuilt by [`crate::replay::replay_from`] over everything
    /// the log holds, so a log with a broken chain or a lying record refuses
    /// to be resumed rather than being written after. The id generator is
    /// moved onto a branch the inherited log names, for the reason
    /// [`IdGenerator::diverge`] gives.
    ///
    /// # The log's own anchor, not genesis
    ///
    /// Until 2026-09-21 this replayed `log.records()` from genesis and
    /// refused any span whose sequences were not contiguous from one. That
    /// made the event log's snapshot window unusable: the roll lifts
    /// replaceable records out of the retained index, so a log holding any
    /// fabric record could not be resumed once one book snapshot had aged
    /// past ninety days, and the window shipped with no production caller
    /// because of it.
    ///
    /// The fix is not to relax the contiguity rule but to give it something
    /// to stand on. [`EventLog::retained_anchor`] is the log's own account of
    /// where its span begins and how many records it spent, and the replay
    /// re-anchors across a gap only while the sequences missing stay inside
    /// that count. Taking the head's word instead would have resumed a
    /// truncated ledger without a murmur, and a ledger quietly missing
    /// history is worse than a process that refuses to start: the second
    /// stops, the first trades.
    pub fn resume(log: EventLog, seed: u64, correlation: CorrelationId) -> Result<Self> {
        let replayed = crate::replay::replay_from(log.records(), &log.retained_anchor())?;
        let ids = IdGenerator::new(seed);
        // Off the stream the writer of this log drew from, onto a branch
        // named by the log's own monotonic count. This was
        // `ids.advance(log.last_sequence())`: one raw draw per record, where
        // an id consumes two, so a resumed run's first id was the id of a
        // record half-way up the log whenever it was stamped with that
        // record's instant, and the log refused the append — the fabric
        // stopped writing on restart. The kernel made the same count and
        // round 2 replaced it with `IdGenerator::diverge`, whose doc says why
        // no draw count can be right: a writer may mint ids that never
        // became records, and the log does not say how many.
        //
        // `last_sequence` rather than anything the retained span holds, for
        // the reason the count was chosen before: a rolled log retains fewer
        // records than its chain minted, and a label read off the retained
        // records would differ between a rolled log and its unrolled twin.
        // A fresh log (sequence zero) branches nothing, so a journal built
        // over an empty log mints exactly what `new` does.
        let written = log.last_sequence();
        if written > 0 {
            ids.diverge(&format!("{PRODUCER}:resumed:{written}"));
        }
        Ok(Self {
            log,
            ids,
            lineage: Lineage::root(correlation, PRODUCER),
            state: replayed.state,
        })
    }

    /// Execute a command, write its record, and only then adopt the result.
    ///
    /// The order is the guarantee: the log is appended before the live state
    /// moves, so a log that refuses the append (full of audit records, or
    /// handed a duplicate id) leaves the state exactly where it was. The
    /// alternative — state first, record second — is a platform that can
    /// hold a decision the log does not, which is the seam at which
    /// "bill what ran" breaks.
    pub fn decide(&mut self, command: FabricCommand) -> Result<FabricRecord> {
        if let FabricCommand::Gate(_) = &command {
            return Err(Error::denied(
                "a gate command is journaled through FabricJournal::decide_gate, which takes the \
                 platform's own reading of the corridor ruling and the ledger; FabricJournal::decide \
                 takes every other command, because a gate command decided here would be assessed \
                 against a ruling nobody derived",
            ));
        }
        self.decide_unchecked(command)
    }

    /// Journal a gate command (R12-RISK-1043).
    ///
    /// Applies what `Platform::decide_fabric` used to apply before calling a
    /// public `decide`, so a caller holding the journal cannot skip it: the
    /// ledger-lag flag is the platform's reading and is raised here, and the
    /// ruling the command states on a corridor the journal knows is compared
    /// with `reading.derived_funding` and refused when they differ. A known
    /// corridor with no derived ruling is refused too, rather than assessed
    /// against whatever the command states.
    pub fn decide_gate(
        &mut self,
        mut command: FabricCommand,
        reading: &GateReading,
    ) -> Result<FabricRecord> {
        let FabricCommand::Gate(gate) = &mut command else {
            return Err(Error::invalid(
                "decide_gate takes a gate command; every other command goes through decide",
            ));
        };
        if reading.ledger_lagging {
            gate.raise_ledger_lag();
        }
        let gate = &*gate;
        if self.state.corridor(gate.corridor()).is_some() {
            let Some(derived) = &reading.derived_funding else {
                return Err(Error::denied(format!(
                    "corridor {} is known to the journal and the reading carries no derived \
                     ruling for it; take the ruling from Platform::corridor_funding",
                    gate.corridor()
                )));
            };
            if gate.funding() != derived {
                return Err(Error::denied(format!(
                    "the gate command for corridor {} states the corridor is {} at {} and the \
                     layer that sets corridor policy derives {} at {}; take the ruling from \
                     Platform::corridor_funding rather than stating one, because a corridor \
                     assessed against a ruling nobody derived is a control measuring itself",
                    gate.corridor(),
                    gate.funding().standing(),
                    gate.funding().permitted(),
                    derived.standing(),
                    derived.permitted()
                )));
            }
        }
        self.decide_unchecked(command)
    }

    /// Rebuild a journal from the fabric records in `log`, deciding each
    /// recorded command again and refusing when the state reached is not the
    /// one the log's own replay holds. The kernel's resume: a recorded gate
    /// command was checked when it was written, and its funding was written
    /// down so that a policy that has since changed does not re-decide it, so
    /// it is not checked against today's ruling here.
    pub fn rebuild_from(log: &EventLog, seed: u64, correlation: CorrelationId) -> Result<Self> {
        let mut fabric = Self::new(seed, correlation);
        let mut recorded = Vec::new();
        for record in log.records() {
            if record.event.topic == FabricRecord::TOPIC
                && record.event.lineage.producer == PRODUCER
            {
                recorded.push(crate::replay::decode_record(record)?.body);
            }
        }
        if recorded.is_empty() {
            return Ok(fabric);
        }
        let replayed = crate::replay::replay_from(log.records(), &log.retained_anchor())?;
        for record in recorded {
            fabric.decide_unchecked(record.command)?;
        }
        if *fabric.state() != replayed.state {
            return Err(Error::invalid(
                "the fabric journal decided the log's commands again and arrived at a state the \
                 log's replay does not hold; the log was written by something other than this \
                 kernel's controls",
            ));
        }
        Ok(fabric)
    }

    fn decide_unchecked(&mut self, command: FabricCommand) -> Result<FabricRecord> {
        let at = command.at();
        let mut next = self.state.clone();
        let record = next.execute(command);
        let event_id: EventId = self.ids.generate(at);
        // The journal keeps no clock, so `recorded_at` is the command's own
        // instant: a wall-clock recorded_at would make two runs of the same
        // commands hash differently, and the point of the journal is that
        // they do not.
        let envelope = Envelope::new(event_id, at, at, self.lineage.clone(), record.clone());
        self.log.append(&envelope.erase()?)?;
        self.state = next;
        Ok(record)
    }

    /// The live state.
    pub fn state(&self) -> &FabricState {
        &self.state
    }

    /// The log itself, for its own chain verification and statistics.
    pub fn log(&self) -> &EventLog {
        &self.log
    }

    /// Every record written, oldest first.
    pub fn records(&self) -> &[LogRecord] {
        self.log.records()
    }

    /// Give the log back, for a composition root that owns it.
    pub fn into_log(self) -> EventLog {
        self.log
    }
}
