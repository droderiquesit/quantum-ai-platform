//! The degradation envelope a reflex cell declares for every input it depends
//! on, refused at assembly if any input has none (R12-RES-8026).
//!
//! # The failure this prevents
//!
//! A cell's behaviour as an input ages was spread across four places: the
//! payload slots' time to live, [`CellConfig::max_staleness`],
//! [`CellConfig::max_clock_skew`], the venue-health quarantine, and the
//! multipliers in `qip_contracts::degradation`. Nothing stated, per input,
//! *both* when it stops being trusted and what that does to size, and nothing
//! refused a cell that depended on an input whose loss had never been
//! decided. A dependency nobody wrote a row for behaves however the code
//! around it happens to fall, which is a decision made by omission.
//!
//! [`DegradationEnvelope::for_cell`] derives the table from the cell's own
//! configuration and from the contract's multipliers — it restates neither —
//! and [`DegradationEnvelope::new`] refuses it unless every input the cell
//! reads has exactly one row with a usable bound and multipliers that only
//! ever narrow. [`crate::cell::Cell::new`] calls it, so a configuration that
//! leaves an input without an envelope never becomes a cell.
//!
//! # Ingestion is a row, and a different kind of row
//!
//! Ingestion has no capability-level narrowing in a cell. It is refused
//! outright, at two seams, each stricter than a table multiplier would be —
//! a multiplier would still trade the book at a fraction of its size:
//!
//! - a book awaiting a snapshot after a sequence gap is refused, per book,
//!   under the `stale_book` gate ([`crate::cell::GATE_STALE_BOOK`]);
//! - a venue whose feed has been silent past [`CellConfig::max_staleness`]
//!   has every order bound for it refused under `silent_feed`
//!   ([`crate::cell::GATE_SILENT_FEED`]). A silence resets no book, so an
//!   aged book is never refused under `stale_book`.
//!
//! Until 2026-11-30 this paragraph, and the row, said a book older than
//! `max_staleness` was refused under `stale_book`, which no code did
//! (R12-RES-8026, round 8).
//! Leaving it out of the table would make that choice invisible, and the
//! next reader would take the gap for an oversight. So it has a row whose
//! bound is [`FreshnessBound::PerBook`], naming both gates and the silence
//! bound, and whose multipliers are one, and a
//! table that omits it, or states it as an ordinary age, is refused with a
//! message saying where its envelope actually lives.
//!
//! # What is not a dependency of a cell
//!
//! Counterfactual scoring never ships and §6.2 gives its loss no trading
//! impact; the self-model is the centre's alone; custody has no reading in a
//! cell. A row for any of them would declare behaviour nothing exercises, so
//! one is refused the way an unknown venue's quote limits are.

use crate::cell::CellConfig;
use qip_contracts::degradation::{Capability, DegradationState, Freshness, StrategyClass};
use qip_contracts::policy::PolicyItem;
use qip_core::{Decimal, Duration, Error, Result};
use std::collections::{BTreeMap, BTreeSet};

/// When a row's input stops reading fresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreshnessBound {
    /// The input reads stale once it is older than this. The payload slot's
    /// time to live for the three policy-fed rows; the silence a venue feed
    /// is allowed for [`Capability::Feed`].
    Age(Duration),
    /// How far ahead of the cell's clock a venue may stamp a message before
    /// [`Capability::Clock`] reads that venue as skewed.
    Lead(Duration),
    /// How long a venue quarantined for rejecting orders stays withdrawn
    /// before it is tried again — the interval over which
    /// [`Capability::VenueSession`] reads narrowed.
    Quarantine(Duration),
    /// Refused outright rather than sized down, at the two seams a cell
    /// refuses market data on. Only [`Capability::Ingestion`] has this bound.
    ///
    /// A book awaiting a snapshot after a sequence gap is refused under
    /// `on_sequence_gap`, whatever its age. A venue whose feed has been
    /// silent for longer than `silent_after` has every order bound for it
    /// refused under `on_silent_feed`, and its books are not reset: a silence
    /// leaves the book standing at the age of the silence. The two are
    /// different facts — a book the cell knows to be wrong, and a feed it
    /// cannot hear — and a row naming one gate for both stated a refusal no
    /// code made.
    PerBook {
        /// The gate a book is refused under while it awaits a snapshot after
        /// a sequence gap: [`crate::cell::GATE_STALE_BOOK`].
        on_sequence_gap: &'static str,
        /// The silence past which a venue's orders are refused:
        /// [`CellConfig::max_staleness`].
        silent_after: Duration,
        /// The gate that refusal is made under:
        /// [`crate::cell::GATE_SILENT_FEED`].
        on_silent_feed: &'static str,
    },
    /// The node judges the journal spool's heartbeat and occupancy and hands
    /// the cell the reading (`crate::pressure`); the cell reads no clock for
    /// [`Capability::Ledger`] and has no duration of its own to state.
    SpoolReading,
    /// The node judges the spool writer's heartbeat against this bound and
    /// halts new exposure past it (`PressureGauge`, ADR 0100 §6), stated by
    /// the node through `CellConfig::with_journal_heartbeat`. The bound the
    /// node's committed configuration runs under; until 2026-11-29 the row
    /// said only `SpoolReading`, with no duration.
    SpoolHeartbeat(Duration),
    /// The node judges the venue's custody statements by their age in
    /// statement periods and hands the cell the reading (ADR 0242); the cell
    /// reads no clock for [`Capability::Custody`].
    StatementReading,
    /// The cell keeps the custody watch itself (ADR 0242,
    /// `CellConfig::with_custody_watch`) and ages custody against the newest
    /// statement: stale past `stale_after`, unavailable past
    /// `unavailable_after` — [`crate::custody::STALE_AFTER_PERIODS`] and
    /// [`crate::custody::UNAVAILABLE_AFTER_PERIODS`] statement periods, read
    /// by `CustodyWatch::freshness`. Stated here because this is the bound
    /// the node's committed configuration runs under (`pass::arm_custody_watch`),
    /// and until 2026-11-29 the row said only that someone else judged it.
    StatementPeriods {
        stale_after: Duration,
        unavailable_after: Duration,
    },
    /// Judged by agreement, not by age: on every reconcile the cell compares
    /// the fills it confirmed with the venue's drop-copy account
    /// (`DropCopyReconciler::reconcile`), and the first disagreement halts
    /// it. **The code enforces no age bound and this row invents none.** A
    /// channel that goes silent while nothing fills halts nothing. One that
    /// is silent when the cell confirms a fill halts the cell on the next
    /// reconcile, as a fill unknown to the venue. Only
    /// [`Capability::DropCopy`] has this bound, and it is the one row
    /// [`DegradationEnvelope::new`] admits with no duration: it states the
    /// judgement the cell makes rather than deferring to one stated
    /// nowhere.
    Agreement,
    /// Derived from the policy-fed rows, so it ages as they do; the duration
    /// is the shortest of their times to live, the instant the first of them
    /// can go stale and the fabric row with it.
    DerivedFromPayload(Duration),
}

impl FreshnessBound {
    /// The duration this bound states, where it states one.
    pub const fn duration(&self) -> Option<Duration> {
        match self {
            Self::Age(bound)
            | Self::Lead(bound)
            | Self::Quarantine(bound)
            | Self::DerivedFromPayload(bound)
            | Self::SpoolHeartbeat(bound) => Some(*bound),
            Self::StatementPeriods { stale_after, .. } => Some(*stale_after),
            Self::PerBook { silent_after, .. } => Some(*silent_after),
            Self::SpoolReading | Self::StatementReading | Self::Agreement => None,
        }
    }
}

/// What a degraded input stops, beyond the size it narrows (R12-RES-8026).
///
/// A row's multipliers say what a stale or lost input does to size; this says
/// what it switches off. Until 2026-11-29 the table stated only the first, so
/// the episodic-memory row read "changes nothing" while the pass refused every
/// situational-recognition strategy on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pause {
    /// Strategies of this class do not evaluate (`DegradationState::pauses`,
    /// refused under `degradation_pause` in `Cell::work`).
    Strategies(StrategyClass),
    /// The arbitrage desk opens no cycle, since a cycle depends on the order
    /// two venues' prices stood in (`DegradationState::pauses_cross_venue_ordering`,
    /// refused under `GATE_CLOCK_SKEW`).
    CrossVenueOrdering,
}

/// What a cell does, beyond sizing, refusing and pausing, when an input
/// fails: the actions it takes against the exposure it already has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// The kill switch trips and the cell sends nothing until a person
    /// releases it; a halted cell's resting orders are mass-cancelled
    /// (`Cell::withdraw_expired`).
    Halt,
    /// Every order resting at the failed venue is withdrawn
    /// (`Cell::withdraw_expired` through `stranded_at_failed_venues`,
    /// journaled as `Decision::VenueWithdrawn`), on a cell that is otherwise
    /// running.
    WithdrawResting,
    /// A position held at the venue whose feed went silent is offset once
    /// per silence at a venue still heard (`apply_feed_loss_playbook`,
    /// journaled as `Decision::Hedged`), or refused under
    /// `GATE_FEED_LOSS_PLAYBOOK` when none can take it. Only under
    /// `FeedLossPlaybook::Hedge`.
    HedgeBlindPosition,
}

/// What each input's failure makes the cell do, stated per input and from
/// the cell's configuration, independently of the code that does it, so
/// `tests/venue_failure.rs` can drive the cell and compare.
///
/// - Feed: a venue silent past `max_staleness` has its resting orders
///   withdrawn, and under `FeedLossPlaybook::Hedge` its positions offset.
/// - Clock: a venue skewed past `max_clock_skew` is withheld like a silent
///   one, so its resting orders are withdrawn; it is not hedged, because
///   the playbook answers silence only.
/// - Venue session: a quarantined venue's resting orders are withdrawn;
///   not hedged, for the same reason.
/// - Drop copy: a disagreement halts the cell.
///
/// Ingestion's refusals are on its [`FreshnessBound::PerBook`] row. The
/// silence its `silent_feed` gate refuses on is the Feed row's input, and
/// the actions taken on it are stated there rather than twice.
pub const fn declared_actions(
    capability: Capability,
    playbook: crate::cell::FeedLossPlaybook,
) -> &'static [Action] {
    match capability {
        Capability::Feed => match playbook {
            crate::cell::FeedLossPlaybook::Hedge => {
                &[Action::WithdrawResting, Action::HedgeBlindPosition]
            }
            crate::cell::FeedLossPlaybook::Withdraw => &[Action::WithdrawResting],
        },
        Capability::Clock | Capability::VenueSession => &[Action::WithdrawResting],
        Capability::DropCopy => &[Action::Halt],
        Capability::Ingestion
        | Capability::CausalGraph
        | Capability::EpisodicMemory
        | Capability::BeliefState
        | Capability::CounterfactualScoring
        | Capability::SelfModel
        | Capability::Ledger
        | Capability::Custody
        | Capability::Fabric => &[],
    }
}

/// One input's envelope: when it stops being trusted, what its partial and
/// total loss do to the size of a pass, what it pauses, and what the cell
/// does about exposure it already holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvelopeRow {
    pub bound: FreshnessBound,
    /// The multiplier while the row reads [`Freshness::Stale`].
    pub stale: Decimal,
    /// The multiplier while the row reads [`Freshness::Unavailable`].
    pub unavailable: Decimal,
    /// What the pass pauses while this input reads anything but fresh, stale
    /// and lost alike ([`declared_pauses`]).
    pub pauses: &'static [Pause],
    /// Whether those pauses hold on every pass, because the cell never
    /// observes this input and the contract reads an unobserved row as
    /// unavailable. True only for ingestion: its envelope is the two outright
    /// refusals its [`FreshnessBound::PerBook`] names, so `Cell::narrowing`
    /// records no ingestion row, and
    /// event-driven and prediction-market strategies stay paused. The pause
    /// is stated rather than lifted by inventing an ingestion reading.
    pub pauses_every_pass: bool,
    /// What the cell does about exposure already held when this input fails
    /// ([`declared_actions`]).
    pub actions: &'static [Action],
}

/// What each input pauses while it reads anything but fresh, stated per input
/// and independently of the contract functions that implement the pauses,
/// so a change to either that leaves the other behind fails
/// `tests/degradation_envelope.rs`.
pub const fn declared_pauses(capability: Capability) -> &'static [Pause] {
    match capability {
        Capability::Ingestion => &[
            Pause::Strategies(StrategyClass::EventDriven),
            Pause::Strategies(StrategyClass::PredictionMarket),
        ],
        Capability::EpisodicMemory => &[Pause::Strategies(StrategyClass::SituationalRecognition)],
        Capability::Clock => &[Pause::CrossVenueOrdering],
        Capability::CausalGraph
        | Capability::BeliefState
        | Capability::CounterfactualScoring
        | Capability::SelfModel
        | Capability::Ledger
        | Capability::Custody
        | Capability::Fabric
        | Capability::Feed
        | Capability::VenueSession
        | Capability::DropCopy => &[],
    }
}

/// What the cell does with a policy payload slot as it ages or goes absent,
/// stated from the accessor that reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotReading {
    /// Read only while fresh; stale or absent reads as none, and the slot's
    /// consumer does nothing on it (`Cell::cycle_whitelist`,
    /// `Cell::compiled_plan`).
    FreshOnly,
    /// Unproduced narrows nothing; produced and stale names nothing, so it
    /// cannot widen (`Cell::opportunity_manifest`).
    FreshOrNamesNothing,
    /// Read as the centre last served it, whatever its freshness, because a
    /// stale value is still the last thing the centre signed and refusing
    /// outside it is the safe direction; absent reads as none.
    AsServed,
}

/// One payload slot's envelope: its time to live, what the cell does with it
/// past that, and what its stale and absent readings do to the size of a
/// pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRow {
    /// The slot's own time to live (`PolicyItem::time_to_live`).
    pub bound: Duration,
    pub reading: SlotReading,
    /// The pass's sizing multiplier while this slot alone reads stale.
    pub stale: Decimal,
    /// The pass's sizing multiplier while this slot alone is absent.
    pub unavailable: Decimal,
}

/// Every input a cell reads, with its envelope; validated at construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DegradationEnvelope {
    rows: BTreeMap<Capability, EnvelopeRow>,
    slots: BTreeMap<PolicyItem, SlotRow>,
}

impl DegradationEnvelope {
    /// The inputs a cell assembled from `config` depends on.
    ///
    /// The ledger only with the journal wire and the venue session only with
    /// venue health: a cell without either has no reading of that input,
    /// records no row for it in [`crate::cell::Cell::narrowing`], and a row
    /// here would be an envelope for a number nobody computes.
    pub fn dependencies_of(config: &CellConfig) -> BTreeSet<Capability> {
        let mut required: BTreeSet<Capability> = [
            Capability::Ingestion,
            Capability::CausalGraph,
            Capability::EpisodicMemory,
            Capability::BeliefState,
            Capability::Fabric,
            Capability::Feed,
            Capability::Clock,
        ]
        .into_iter()
        .collect();
        if config.journal_wire {
            required.insert(Capability::Ledger);
        }
        if config.custody_statements {
            required.insert(Capability::Custody);
        }
        if config.venue_health.is_some() {
            required.insert(Capability::VenueSession);
        }
        if config.drop_copy_reconciled {
            required.insert(Capability::DropCopy);
        }
        required
    }

    /// The rows `config` and the contract's table imply, before validation.
    ///
    /// Exposed so a test can remove one and watch [`Self::new`] refuse; the
    /// only production path is [`Self::for_cell`].
    pub fn rows_for(config: &CellConfig) -> BTreeMap<Capability, EnvelopeRow> {
        let mut rows = BTreeMap::new();
        let mut shortest_payload_ttl: Option<Duration> = None;
        for capability in [
            Capability::CausalGraph,
            Capability::EpisodicMemory,
            Capability::BeliefState,
        ] {
            let Some(ttl) = PolicyItem::all()
                .into_iter()
                .find(|item| item.capability() == Some(capability))
                .map(|item| item.time_to_live())
            else {
                // No payload slot feeds this row: no bound can be stated, so
                // no row is written and `new` refuses the table by name.
                continue;
            };
            shortest_payload_ttl = Some(shortest_payload_ttl.map_or(ttl, |held| held.min(ttl)));
            rows.insert(
                capability,
                EnvelopeRow {
                    bound: FreshnessBound::Age(ttl),
                    stale: cognitive(capability, Freshness::Stale),
                    unavailable: cognitive(capability, Freshness::Unavailable),
                    pauses: declared_pauses(capability),
                    pauses_every_pass: false,
                    actions: declared_actions(capability, config.feed_loss_playbook),
                },
            );
        }
        if let Some(ttl) = shortest_payload_ttl {
            rows.insert(
                Capability::Fabric,
                dependency(
                    Capability::Fabric,
                    FreshnessBound::DerivedFromPayload(ttl),
                    config,
                ),
            );
        }
        rows.insert(
            Capability::Ingestion,
            EnvelopeRow {
                bound: FreshnessBound::PerBook {
                    on_sequence_gap: crate::cell::GATE_STALE_BOOK,
                    silent_after: config.max_staleness,
                    on_silent_feed: crate::cell::GATE_SILENT_FEED,
                },
                // One, because the table does not size on it: both gates
                // refuse whole.
                stale: Decimal::ONE,
                unavailable: Decimal::ONE,
                pauses: declared_pauses(Capability::Ingestion),
                // The cell never observes ingestion as a capability, so the
                // contract reads it as unavailable and its pauses are in force
                // on every pass.
                pauses_every_pass: true,
                actions: declared_actions(Capability::Ingestion, config.feed_loss_playbook),
            },
        );
        rows.insert(
            Capability::Feed,
            dependency(
                Capability::Feed,
                FreshnessBound::Age(config.max_staleness),
                config,
            ),
        );
        rows.insert(
            Capability::Clock,
            dependency(
                Capability::Clock,
                FreshnessBound::Lead(config.max_clock_skew),
                config,
            ),
        );
        if config.journal_wire {
            // The stale multiplier states ADR 0100 §6's half, which is the
            // contract's row too; a node may hand a narrower reading, and the
            // pass sizes by the reading itself (`Narrowing::new` refuses one
            // above one), so this is the declared default and never wider.
            rows.insert(
                Capability::Ledger,
                dependency(
                    Capability::Ledger,
                    config
                        .journal_heartbeat_bound
                        .map_or(FreshnessBound::SpoolReading, FreshnessBound::SpoolHeartbeat),
                    config,
                ),
            );
        }
        if config.custody_statements {
            let bound = match config
                .custody_statement_period
                .or(config.custody_reading_period)
            {
                Some(period) => FreshnessBound::StatementPeriods {
                    stale_after: Duration::from_nanos(
                        period
                            .as_nanos()
                            .saturating_mul(crate::custody::STALE_AFTER_PERIODS),
                    ),
                    unavailable_after: Duration::from_nanos(
                        period
                            .as_nanos()
                            .saturating_mul(crate::custody::UNAVAILABLE_AFTER_PERIODS),
                    ),
                },
                None => FreshnessBound::StatementReading,
            };
            rows.insert(
                Capability::Custody,
                dependency(Capability::Custody, bound, config),
            );
        }
        if let Some(policy) = config.venue_health {
            rows.insert(
                Capability::VenueSession,
                dependency(
                    Capability::VenueSession,
                    FreshnessBound::Quarantine(policy.quarantine_for),
                    config,
                ),
            );
        }
        if config.drop_copy_reconciled {
            rows.insert(
                Capability::DropCopy,
                dependency(Capability::DropCopy, FreshnessBound::Agreement, config),
            );
        }
        rows
    }

    /// The envelope of a cell assembled from `config`, or the reason it has
    /// none.
    pub fn for_cell(config: &CellConfig) -> Result<Self> {
        Self::new(&Self::dependencies_of(config), Self::rows_for(config))?
            .with_slots(&Self::slot_dependencies(), Self::slot_rows())
    }

    /// The payload slots a cell reads beside the three capability-bearing
    /// ones: [`crate::cell::PAYLOAD_READS`], the list the cell's accessors are
    /// held to by `tests/degradation_envelope.rs`, which scans the cell's
    /// source for every slot it names. Kept apart from [`Self::slot_rows`] on
    /// purpose: a slot the cell starts reading enters this list, and if no
    /// row states what the cell does with it [`Self::with_slots`] refuses the
    /// cell by the slot's name.
    pub fn slot_dependencies() -> BTreeSet<PolicyItem> {
        crate::cell::PAYLOAD_READS.into_iter().collect()
    }

    /// A row for every slot whose reading this crate states, before
    /// validation. A slot with no stated reading has no row, so a cell that
    /// starts reading it is refused rather than given a default.
    pub fn slot_rows() -> BTreeMap<PolicyItem, SlotRow> {
        PolicyItem::all()
            .into_iter()
            .filter_map(|item| {
                slot_reading(item).map(|reading| {
                    (
                        item,
                        SlotRow {
                            bound: item.time_to_live(),
                            reading,
                            stale: slot_multiplier(item, Freshness::Stale),
                            unavailable: slot_multiplier(item, Freshness::Unavailable),
                        },
                    )
                })
            })
            .collect()
    }

    /// Validate the payload-slot half of the table against the slots a cell
    /// reads: every read slot has exactly one row, no row is for a slot the
    /// cell does not read, no row is for a capability-bearing slot (those are
    /// capability rows), and every bound is positive. Refused, never repaired,
    /// for the reasons [`Self::new`] gives.
    pub fn with_slots(
        mut self,
        required: &BTreeSet<PolicyItem>,
        slots: BTreeMap<PolicyItem, SlotRow>,
    ) -> Result<Self> {
        for item in required {
            if !slots.contains_key(item) {
                return Err(Error::invalid(format!(
                    "the cell reads the policy slot {} and its degradation table has no row for \
                     it; state what the cell does with it as it ages or goes absent before \
                     reading it",
                    item.as_str()
                )));
            }
        }
        for (item, row) in &slots {
            if !required.contains(item) {
                return Err(Error::invalid(format!(
                    "the degradation table has a row for the policy slot {}, which this cell \
                     does not read; remove it or read the slot",
                    item.as_str()
                )));
            }
            if item.capability().is_some() {
                return Err(Error::invalid(format!(
                    "the policy slot {} narrows a capability and is stated as that capability's \
                     row, not as a slot row",
                    item.as_str()
                )));
            }
            if row.bound <= Duration::ZERO {
                return Err(Error::invalid(format!(
                    "the policy slot {} has a time to live of {} ms, under which it is never \
                     fresh; state a positive bound",
                    item.as_str(),
                    row.bound.as_millis()
                )));
            }
            if row.stale > Decimal::ONE
                || row.unavailable.is_negative()
                || row.unavailable > row.stale
            {
                return Err(Error::invalid(format!(
                    "the policy slot {} sizes a stale reading at {} and an absent one at {}; \
                     state 0 <= unavailable <= stale <= 1",
                    item.as_str(),
                    row.stale,
                    row.unavailable
                )));
            }
        }
        self.slots = slots;
        Ok(self)
    }

    /// The row for one payload slot, if the cell reads it.
    pub fn slot(&self, item: PolicyItem) -> Option<&SlotRow> {
        self.slots.get(&item)
    }

    /// Every payload-slot row, in [`PolicyItem`] order.
    pub fn slots(&self) -> &BTreeMap<PolicyItem, SlotRow> {
        &self.slots
    }

    /// Validate a table against the inputs a cell depends on.
    ///
    /// Refused, never repaired: a missing row is not given a default, a row
    /// for an input nobody reads is not dropped, and a multiplier out of
    /// range is not clamped. Each would let the table say something the cell
    /// does not do.
    pub fn new(
        required: &BTreeSet<Capability>,
        rows: BTreeMap<Capability, EnvelopeRow>,
    ) -> Result<Self> {
        for capability in required {
            if rows.contains_key(capability) {
                continue;
            }
            return Err(if *capability == Capability::Ingestion {
                Error::invalid(
                    "the degradation table has no row for ingestion; a cell refuses ingestion per \
                     book, under the stale_book gate while a book awaits a snapshot after a \
                     sequence gap, and per venue under the silent_feed gate once its feed is \
                     silent past max_staleness, both stricter than any table multiplier — state \
                     that as a PerBook row rather than omitting it, so the choice is visible",
                )
            } else {
                Error::invalid(format!(
                    "the cell depends on {} and its degradation table has no row for it; state \
                     how the cell behaves as {} ages or disappears — a freshness bound and a \
                     stale and unavailable multiplier — rather than leaving its loss undecided",
                    capability.as_str(),
                    capability.as_str()
                ))
            });
        }
        for (capability, row) in &rows {
            if !required.contains(capability) {
                return Err(Error::invalid(format!(
                    "the degradation table has a row for {}, which this cell does not read; a \
                     row nothing exercises declares behaviour the cell does not have, so remove \
                     it or configure the reading it describes",
                    capability.as_str()
                )));
            }
            let per_book = matches!(row.bound, FreshnessBound::PerBook { .. });
            if (*capability == Capability::Ingestion) != per_book {
                return Err(Error::invalid(format!(
                    "the degradation row for {} has a per-book bound only ingestion may have, or \
                     ingestion has another; ingestion is refused outright under the stale_book \
                     and silent_feed gates and every other row narrows the whole cell, so state \
                     each as what it is",
                    capability.as_str()
                )));
            }
            // A row that states no duration declares when its input stops
            // being trusted only by deferring to a judgement written down
            // nowhere the table can show, and a reader cannot check the cell
            // against it (R12-RES-8026, decision 26 of 2026-11-29). No
            // committed configuration builds one: the node states the spool
            // heartbeat and the custody period. Refused rather than admitted,
            // so a wiring that drifts back to a bare wire stops here.
            // The drop copy's bound is agreement, which is the judgement the
            // cell makes and is stated; it has no age to check. Every other
            // row without a duration is still refused.
            let agreement =
                *capability == Capability::DropCopy && row.bound == FreshnessBound::Agreement;
            match row.bound.duration() {
                Some(duration) if duration <= Duration::ZERO => {
                    return Err(Error::invalid(format!(
                        "the degradation row for {} has a freshness bound of {} ms, under which \
                         the input is never fresh; state a positive bound",
                        capability.as_str(),
                        duration.as_millis()
                    )));
                }
                Some(_) => {}
                None if agreement => {}
                None => {
                    return Err(Error::invalid(format!(
                        "the degradation row for {} states no freshness bound ({:?}); state the \
                         duration the node judges it by (CellConfig::with_journal_heartbeat, \
                         with_custody_statements or with_custody_watch) rather than leaving its \
                         age undecided",
                        capability.as_str(),
                        row.bound
                    )));
                }
            }
            if let FreshnessBound::StatementPeriods {
                stale_after,
                unavailable_after,
            } = row.bound
                && unavailable_after <= stale_after
            {
                return Err(Error::invalid(format!(
                    "the degradation row for {} reads custody unavailable at {} ms, no later \
                     than it reads stale at {} ms; a lost reading must follow a stale one",
                    capability.as_str(),
                    unavailable_after.as_millis(),
                    stale_after.as_millis()
                )));
            }
            if row.stale > Decimal::ONE
                || row.unavailable.is_negative()
                || row.unavailable > row.stale
            {
                return Err(Error::invalid(format!(
                    "the degradation row for {} sizes a stale input at {} and a lost one at {}; \
                     a multiplier above one widens and a total loss narrowing less than a partial \
                     one rewards the worse case, so state 0 <= unavailable <= stale <= 1",
                    capability.as_str(),
                    row.stale,
                    row.unavailable
                )));
            }
        }
        Ok(Self {
            rows,
            slots: BTreeMap::new(),
        })
    }

    /// The row for one input, if the cell depends on it.
    pub fn row(&self, capability: Capability) -> Option<&EnvelopeRow> {
        self.rows.get(&capability)
    }

    /// Every row, in [`Capability`] order.
    pub fn rows(&self) -> &BTreeMap<Capability, EnvelopeRow> {
        &self.rows
    }

    /// What one row does to size, given what the cell observed of it.
    ///
    /// Unobserved and fresh are one: a row the cell has not measured scales
    /// nothing, for the reason [`Capability::dependencies`] gives. A row this
    /// table does not hold narrows to nothing — unreachable for a validated
    /// table over a cell's own dependencies, and zero rather than one so that
    /// a caller asking about an input the cell never declared cannot size at
    /// full on it.
    pub fn multiplier(&self, capability: Capability, observed: Option<Freshness>) -> Decimal {
        let Some(row) = self.rows.get(&capability) else {
            return Decimal::ZERO;
        };
        match observed {
            None | Some(Freshness::Fresh) => Decimal::ONE,
            Some(Freshness::Stale) => row.stale,
            Some(Freshness::Unavailable) => row.unavailable,
        }
    }
}

/// What the cell does with `item` as it ages or goes absent, from the
/// accessor that reads it; `None` for a slot no accessor of this crate states
/// a reading for — `RegimeState` and `RiskEnvelope`, which no cell reads —
/// and for the three capability-bearing slots, which are capability rows.
const fn slot_reading(item: PolicyItem) -> Option<SlotReading> {
    match item {
        PolicyItem::CycleWhitelist | PolicyItem::CompiledPlan | PolicyItem::Books => {
            Some(SlotReading::FreshOnly)
        }
        PolicyItem::OpportunityDefinitions => Some(SlotReading::FreshOrNamesNothing),
        PolicyItem::InventoryTargets
        | PolicyItem::Dispositions
        | PolicyItem::AcceptableBuilds
        | PolicyItem::VenueCredentials
        | PolicyItem::AdversaryProfiles
        | PolicyItem::CapitalGrants
        | PolicyItem::TrainedModels
        | PolicyItem::FeasibilityConstraints => Some(SlotReading::AsServed),
        PolicyItem::RegimeState
        | PolicyItem::RiskEnvelope
        | PolicyItem::BeliefPriors
        | PolicyItem::EpisodicDigest
        | PolicyItem::CausalDigest => None,
    }
}

/// What a slot's reading alone does to the pass's size: the contract's own
/// sizing with the slot's capability, if it has one, narrowed — the mapping
/// `PolicyPayload::narrowing` applies. A slot with no capability narrows no
/// capability, so the pass's size is untouched by it and its consequence is
/// its consumer's ([`SlotReading`]), as `PolicyItem::capability` states.
fn slot_multiplier(item: PolicyItem, freshness: Freshness) -> Decimal {
    let mut state = DegradationState::fully_available();
    if let Some(capability) = item.capability() {
        state.observe(capability, freshness);
    }
    state.sizing_multiplier()
}

/// A cognitive row's multiplier, read from the contract's own sizing with
/// that row alone narrowed, so this table cannot drift from what sizes.
fn cognitive(capability: Capability, freshness: Freshness) -> Decimal {
    let mut state = DegradationState::fully_available();
    state.observe(capability, freshness);
    state.sizing_multiplier()
}

/// A dependency row, with both multipliers read from the contract's table.
fn dependency(capability: Capability, bound: FreshnessBound, config: &CellConfig) -> EnvelopeRow {
    let at = |freshness: Freshness| {
        let mut state = DegradationState::fully_available();
        state.observe(capability, freshness);
        state.dependency_row_multiplier(capability)
    };
    EnvelopeRow {
        bound,
        stale: at(Freshness::Stale),
        unavailable: at(Freshness::Unavailable),
        pauses: declared_pauses(capability),
        pauses_every_pass: false,
        actions: declared_actions(capability, config.feed_loss_playbook),
    }
}
