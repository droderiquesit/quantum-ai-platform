//! The order management system.
//!
//! Every order goes through [`OrderManager::submit`], and that method is where
//! the platform's safety controls converge. In order:
//!
//! 1. The order must be well formed and trace to a proposal and a hypothesis.
//! 2. If the instrument has a [`crate::feasibility::VenueFeasibility`]
//!    installed through [`OrderManager::with_instrument_feasibility`], or
//!    failing that the destination venue has one installed through
//!    [`OrderManager::with_venue_feasibility`], the order
//!    must sit on its lot and tick grids and clear its minimums. This is
//!    `qip-edge`'s feasibility gate mirrored onto the central path: an
//!    off-lot or below-minimum order is a strategy that does not know the
//!    venue's grid, and it is refused here rather than allowed to ride a
//!    profitable strategy's order through pre-trade risk and out to a venue
//!    that would reject it, or silently trade a size nobody reasoned about.
//!    It reports through [`RefusalReason::Infeasible`], which names the venue
//!    and the gate in fields of their own. It reported through
//!    [`RefusalReason::Malformed`] with the gate written into the detail text
//!    as `infeasible (<gate>):` until ADR 0062's follow-on, and
//!    [`RefusalReason::feasibility_gate`] recovered the gate by parsing that
//!    prefix back out of a sentence written for a person — the exact defect
//!    ADR 0061 had already named one level up, where a rule tally keyed on a
//!    refusal's wording fragments the moment the wording changes. A sentence
//!    is not a key.
//! 3. The kill switch must not be tripped for its scope.
//! 4. The autonomy level must permit execution at all.
//! 5. The venue must not have been withdrawn on feasibility evidence
//!    through [`OrderManager::withdraw_venue`] — blueprint §12.3's fourth
//!    row. Checked against the broker's name whether or not the broker is
//!    simulated, because the simulated broker is the only one the kernel
//!    constructs and its `is_available` is always true; a withdrawal that
//!    lived inside the live-venue arm below would be a control that could
//!    never fire on this platform. After the kill switch and the autonomy
//!    gate on purpose, so a halted platform still reports the halt.
//! 6. A live venue additionally requires a live autonomy level *and* an
//!    available venue. Neither implies the other.
//! 7. Pre-trade risk must approve it, against the state it would produce.
//!
//! Every one of those is a refusal path, and each records why. A rejected
//! order that left no trace is indistinguishable from one that was never sent,
//! and the difference matters when reconstructing why a position was not put on.
//!
//! The ordering is deliberate: feasibility runs right after well-formedness
//! because it is the cheapest question with a venue-specific answer — the
//! same reasoning §18.1 gives for putting the edge crate's feasibility gate
//! ahead of its profitability filter — the kill switch is checked before the
//! autonomy level so that a stopped platform stays stopped even if the level
//! is misconfigured, and risk runs last so that its expensive projection is
//! not computed for an order that was never going to be sent.

use crate::broker::Broker;
use crate::conduct::{
    ConductPolicy, ConductWatch, DESK_ORDER_TTL, DeskRateLimits, GATE_COORDINATED_DRAFTS,
    GATE_MARKING_THE_CLOSE,
};
use crate::feasibility::{self, VenueFeasibility};
use crate::market_creation::{LadderAdmission, PricingRule};
use crate::order::{Fill, Order, OrderState, OrderType, Side};
use crate::session::{RecordedInstruction, RecordedSession, SealOutcome, SessionRecorder};
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::ids::OrderId;
use qip_core::time::{Duration, Timestamp};
use qip_risk::gate::DeterministicGate;
use qip_risk::limits::{LimitBreach, RiskState};
use qip_risk_engine::autonomy::{AutonomyController, AutonomyLevel};
use qip_risk_engine::pretrade::{PreTradeChecker, PreTradeDecision, ProposedOrder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Why an order was refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum RefusalReason {
    /// The order was not well formed: it does not validate, or it traces to
    /// no proposal and no hypothesis.
    ///
    /// A feasibility veto used to arrive here too, with the gate written into
    /// `detail` as an `infeasible (<gate>):` prefix. It has its own variant
    /// now — see [`Self::Infeasible`].
    Malformed { detail: String },
    /// The venue named cannot express the order: it is off the lot or tick
    /// grid, or below a minimum the venue states.
    ///
    /// Added by ADR 0062's follow-on, replacing the `infeasible (<gate>):`
    /// prefix on [`Self::Malformed`]. Two facts were being carried in a
    /// sentence and are now carried in fields:
    ///
    /// * `gate` is one of the `crate::feasibility::GATE_*` literals, the same
    ///   vocabulary the edge plane charts its own vetoes under, and it is the
    ///   label `qip-kernel`'s `gate_of` puts on `qip_orders_refused_total`.
    ///   Reading it out of the detail text worked until somebody reworded the
    ///   detail text, and the platform has already been bitten once by
    ///   attribution parsed from prose (ADR 0061 §1).
    /// * `venue` is [`crate::broker::Broker::name`] as `submit` saw it — the
    ///   same string the accepted path puts on `SubmissionResult::venue`, so
    ///   a refusal and a fill on one order can never be charged to different
    ///   venues. Blueprint §12.3's fourth row is keyed on it, and until this
    ///   variant existed the kernel had to re-read the broker's name at the
    ///   capture site because the refusal itself did not say where the order
    ///   had been going.
    ///
    /// Additive on the wire: the tag is `infeasible`, and a
    /// [`SubmissionResult`] serialised before this variant existed still
    /// decodes, as the `malformed` it was written as.
    Infeasible {
        venue: String,
        gate: String,
        detail: String,
    },
    /// The kill switch is tripped.
    Halted { scope: String, detail: String },
    /// The autonomy level does not permit execution.
    AutonomyTooLow {
        level: AutonomyLevel,
        required: AutonomyLevel,
    },
    /// A live venue was selected below a live autonomy level.
    LiveVenueBelowLiveAutonomy { level: AutonomyLevel, venue: String },
    /// The venue cannot be reached.
    VenueUnavailable { venue: String, detail: String },
    /// Pre-trade risk refused it.
    RiskRejected {
        reasons: Vec<String>,
        /// The blocking breaches exactly as `LimitSet::check` produced them,
        /// so the rule that refused is a name the checker wrote and never a
        /// word parsed back out of `reasons`. `reasons` is a sentence for a
        /// person; a rule tally keyed on it would fragment the moment the
        /// sentence was reworded, which is the same failure `gate_of` in
        /// `qip-kernel` already guards against one level up.
        ///
        /// Empty for a refusal that attributes to no rule: the checker
        /// rejects a state naming an unevaluated figure before any limit is
        /// weighed, and `blocking()` is then empty. Such a refusal must not
        /// be charged to a rule, and the blueprint §12.3 rows that count by
        /// rule leave it out rather than file it under a name nobody wrote.
        /// Defaulted so a record serialised before the field existed reads
        /// back.
        #[serde(default)]
        breaches: Vec<LimitBreach>,
    },
    /// The venue refused it.
    VenueRejected { detail: String },
    /// The order would continue a place-and-cancel pattern on one side of
    /// one book (R12-GOV-6126): the desk withdrew most of what it recently
    /// placed there unfilled. Refused before the broker is asked, on the
    /// same arithmetic the cell refuses the pattern with, because each such
    /// order is within every per-order limit and only the pattern is not.
    /// Additive on the wire, as [`Self::Infeasible`] was.
    Conduct { venue: String, detail: String },
    /// The order would trade against a working order of the desk's own on
    /// the other side of the same instrument at the same venue (R12-GOV-6126,
    /// ADR 0472): a wash trade, which moves no beneficial ownership and
    /// prints volume nobody traded. The cell refuses the same pattern under
    /// `self_trade` at its send seam; until this existed the desk's order
    /// manager — the one seam a desk order reaches a broker through —
    /// refused nothing of the kind. Refused, not netted or withdrawn: the
    /// resting order is the desk's earlier decision and stays its own.
    /// Additive on the wire, as [`Self::Conduct`] was.
    SelfTrade {
        venue: String,
        resting_order: String,
        detail: String,
    },
}

impl RefusalReason {
    pub fn describe(&self) -> String {
        match self {
            Self::Malformed { detail } => format!("malformed: {detail}"),
            // Byte-for-byte the sentence the `Malformed` arm produced for a
            // feasibility veto before this variant existed, and deliberately
            // so: this string is what `Platform::capture_submission` writes
            // into the `Action::Rejected` record, and the hash-chained log
            // holds refusals written on both sides of the change. An operator
            // reading the log for a venue's vetoes must find one vocabulary
            // there, not two. Nothing parses it — the fields above are what
            // code reads now, which is the whole point of the variant.
            Self::Infeasible { gate, detail, .. } => {
                format!("malformed: infeasible ({gate}): {detail}")
            }
            Self::Halted { scope, detail } => {
                format!("trading is halted for {scope}: {detail}")
            }
            Self::AutonomyTooLow { level, required } => {
                format!("the autonomy level is {level}, and execution needs at least {required}")
            }
            Self::LiveVenueBelowLiveAutonomy { level, venue } => format!(
                "{venue} is a live venue and the autonomy level is {level}; live trading is disabled"
            ),
            Self::VenueUnavailable { venue, detail } => {
                format!("{venue} is unavailable: {detail}")
            }
            Self::RiskRejected { reasons, .. } => {
                format!("risk refused: {}", reasons.join("; "))
            }
            Self::VenueRejected { detail } => format!("the venue refused: {detail}"),
            Self::Conduct { venue, detail } => {
                format!("market conduct refused it at {venue}: {detail}")
            }
            Self::SelfTrade { venue, detail, .. } => {
                format!("market conduct refused it at {venue} as a self-trade: {detail}")
            }
        }
    }

    /// The rules this refusal is attributed to, by the name each rule was
    /// configured under — `order-notional`, `expected-shortfall` — and never
    /// by a word read out of the refusal's sentence.
    ///
    /// The name rather than the kind, because two limits can share a kind
    /// (`MaxAxisWeight` on `sector` and on `country`) and a regret tally that
    /// merged them would propose loosening a bound that did not refuse
    /// anything. The set is bounded: a `RiskRejected` name comes from the
    /// boot-frozen `LimitSet` through the breach the checker wrote, and a
    /// feasibility veto names one of the four `feasibility::GATE_*` constants
    /// through [`Self::feasibility_gate`], which since ADR 0062's follow-on
    /// reads [`Self::Infeasible`]'s own `gate` field and resolves it against
    /// those four constants. It used to read a prefix off the refusal's
    /// sentence; a name a tally is kept under is a key, and a key parsed out
    /// of prose is one rewording away from fragmenting.
    ///
    /// Two rules on one refusal are two names, sorted and deduplicated, so a
    /// path refused by both counts for each. Every other refusal — halted,
    /// autonomy, venue — is a posture and not a rule, and attributes to none.
    ///
    /// **A breach whose `observed` or `bound` is not a finite number
    /// attributes to nothing either** (code review MEDIUM-2). `Limit::assess`
    /// files that breach at `Severity::Critical` through its `Uncomparable`
    /// arm precisely because no comparison was made — the rule did not
    /// measure the book and say no, arithmetic produced a number nobody
    /// could read — and ADR 0061 §1 already says a refusal on an unevaluated
    /// figure "carries no breach and is charged to nobody". That sentence
    /// was true only of the checker's own pre-limit rejection (empty
    /// `breaches`, the `unevaluated` case below); a `LimitBreach` the
    /// checker *did* write with a non-finite reading reached here anyway,
    /// which fired `qip_rule_fired_total` for a rule that made no comparison,
    /// ended a standing dormancy episode on a figure nobody measured, and let
    /// `RiskState::ratio`'s infinity on non-positive equity "fire" every
    /// ratio limit on a zero-equity book at once — the twin then scoring
    /// evidence that says a limit is too tight when what actually happened
    /// is that the book had no equity to divide by.
    pub fn rule_names(&self) -> Vec<String> {
        match self {
            Self::RiskRejected { breaches, .. } => breaches
                .iter()
                .filter(|breach| breach.observed.is_finite() && breach.bound.is_finite())
                .map(|breach| breach.limit_name.clone())
                .collect::<BTreeSet<String>>()
                .into_iter()
                .collect(),
            Self::Infeasible { .. } => self
                .feasibility_gate()
                .map(|gate| vec![gate.to_string()])
                .unwrap_or_default(),
            // An order that does not validate is charged to no rule: there is
            // no bound in the limit set it could propose anything about, and
            // §12.3's per-rule rows would be counting order-validation
            // failures under a name nobody configured.
            // A conduct refusal is a pattern, not a bound in the limit set.
            Self::Malformed { .. }
            | Self::Conduct { .. }
            | Self::SelfTrade { .. }
            | Self::Halted { .. }
            | Self::AutonomyTooLow { .. }
            | Self::LiveVenueBelowLiveAutonomy { .. }
            | Self::VenueUnavailable { .. }
            | Self::VenueRejected { .. } => Vec::new(),
        }
    }

    /// Whether the refusal is a safety control rather than a transient fault.
    ///
    /// Distinguished because a safety refusal must never be retried
    /// automatically, and a transient one may be. Neither `Malformed` nor
    /// `Infeasible` is a safety control, by the reasoning the single
    /// `Malformed` arm carried before the two were split: the order itself
    /// needs to change, not the platform's posture, so there is nothing here
    /// for an automatic retry to trip over.
    pub const fn is_safety_control(&self) -> bool {
        matches!(
            self,
            Self::Halted { .. }
                | Self::AutonomyTooLow { .. }
                | Self::LiveVenueBelowLiveAutonomy { .. }
                | Self::RiskRejected { .. }
        )
    }

    /// Whether this refusal is a judgment about the order — its shape or
    /// its risk — rather than about the platform's or a venue's posture.
    ///
    /// A code-review finding on ADR 0062: `Platform::capture_submission`
    /// queued *every* refusal, including [`Self::VenueUnavailable`], for the
    /// twin to price, and ADR 0055's `counterfactual_sizing_multiplier`
    /// groups what the twin priced by instrument alone, with no gate filter.
    /// Once a venue is withdrawn, every further order routed there is
    /// refused this way, every cycle, for as long as it stays withdrawn —
    /// and each one is a refusal the venue's own reachability made, not one
    /// a control decided by judging the order. Ten such refusals, easily
    /// reached within a cycle or two of a withdrawal, would flood that
    /// instrument's declined-score sample with evidence that has nothing to
    /// do with whether the order was well sized, and could halve its sizing
    /// confidence for a reason no rule found.
    ///
    /// [`Self::Malformed`] (the order traced to no hypothesis),
    /// [`Self::Infeasible`] (the order's own shape — off its lot or tick
    /// grid, or below a minimum) and [`Self::RiskRejected`] (a control
    /// weighed the book and said no) are judgments about *this* order and
    /// stay evidence. [`Self::Halted`], [`Self::AutonomyTooLow`],
    /// [`Self::LiveVenueBelowLiveAutonomy`], [`Self::VenueUnavailable`] and
    /// [`Self::VenueRejected`] are about the platform's posture or a
    /// venue's state — the same order submitted a moment earlier or later,
    /// or to a different venue, could have drawn any of the five for
    /// reasons that have nothing to do with its size — and none of them
    /// reach the queue [`Self::rule_names`]'s doc comment already calls
    /// "not a rule": a posture is not sizing evidence either.
    ///
    /// `Infeasible` is named here explicitly because splitting it out of
    /// `Malformed` is exactly the change that could have dropped it: this is
    /// a `matches!` and not an exhaustive match, so a new variant is admitted
    /// to no arm and returns `false` without the compiler saying anything. A
    /// feasibility veto was sizing evidence before the split and is sizing
    /// evidence after it; `only_a_judgment_about_the_order_itself_is_sizing_
    /// evidence` holds every variant to its side.
    pub const fn is_sizing_evidence(&self) -> bool {
        matches!(
            self,
            Self::Malformed { .. } | Self::Infeasible { .. } | Self::RiskRejected { .. }
        )
    }

    /// The `feasibility_*` gate literal this refusal names, if it is a
    /// feasibility veto rather than any other refusal.
    ///
    /// Read from [`Self::Infeasible`]'s own `gate` field, and still resolved
    /// *against* the four constants rather than returned as it was found: the
    /// answer is a metric label value and an attribution key, so its
    /// cardinality must be the gate constants' and not whatever string a
    /// decoded record happens to carry. A `gate` that matches none of the
    /// four is no gate — the refusal charts under `order-validation` like any
    /// other malformation and attributes to no rule — which is the same
    /// fail-closed answer the prefix match gave a sentence it did not
    /// recognise.
    ///
    /// It read that prefix out of `detail` until ADR 0062's follow-on. The
    /// prefix was exact, so it was never wrong; it was a key recovered from a
    /// sentence written for a person, and the day somebody improved the
    /// sentence the key would have gone silently missing — the kernel would
    /// have charted every off-lot order under `order-validation` again, and
    /// §12.3's fourth row would have stopped seeing a venue's refusals
    /// without a single test failing.
    pub fn feasibility_gate(&self) -> Option<&'static str> {
        let Self::Infeasible { gate, .. } = self else {
            return None;
        };
        [
            feasibility::GATE_MINIMUM_QUANTITY,
            feasibility::GATE_MINIMUM_NOTIONAL,
            feasibility::GATE_LOT,
            feasibility::GATE_TICK,
        ]
        .into_iter()
        .find(|known| known == gate)
    }
}

/// What [`OrderManager::work_sales`] filled on one open order (ADR 0424).
#[derive(Clone, Debug, PartialEq)]
pub struct WorkedOrder {
    pub order_id: OrderId,
    pub object_id: qip_core::ObjectId,
    pub side: Side,
    /// The order's arrival price, which a worked fill's slippage is
    /// measured against as the order's first fill was.
    pub arrival_price: Decimal,
    pub venue: String,
    /// Only the fills this working produced, not the order's earlier ones.
    pub fills: Vec<Fill>,
}

/// What happened to a submission.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubmissionResult {
    pub order_id: OrderId,
    pub at: Timestamp,
    pub accepted: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub refusal: Option<RefusalReason>,
    pub fills: Vec<Fill>,
    /// The venue it went to, if it went anywhere.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub venue: Option<String>,
    /// Whether the fills came from a simulated venue.
    pub simulated: bool,
    /// If the order was resized by risk, what it was resized to.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reduced_to: Option<Decimal>,
    /// Where the venue and the order disagreed about what happened.
    ///
    /// A venue that reports a fill the order refuses — an over-fill, a fill on
    /// a closed order — puts the book out of step with reality. Discarding
    /// that refusal is how the divergence becomes invisible, so it is carried
    /// here and counted on the manager instead.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub reconciliation_breaks: Vec<String>,
    /// Why the cost router determined the pre-trade check this order met,
    /// copied from the [`DeterministicGate`] [`OrderManager::submit`]
    /// demanded (R12-RISK-3022). Before the gate was demanded here the
    /// kernel asked the router first and kept the routing beside the call,
    /// so a second submission site written without asking it compiled and
    /// ran the limits just as well, and nothing recorded which decision the
    /// check belonged to. Empty only on a record written before the field.
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub routed: String,
}

impl SubmissionResult {
    pub fn filled_quantity(&self) -> Decimal {
        self.fills
            .iter()
            .map(|fill| fill.quantity)
            .fold(Decimal::ZERO, |a, b| a + b)
    }
}

/// Manages the order lifecycle.
#[derive(Debug)]
pub struct OrderManager {
    orders: BTreeMap<String, Order>,
    checker: PreTradeChecker,
    /// Submissions that were refused, kept so a missing position can be
    /// explained.
    refusals: Vec<SubmissionResult>,
    /// Every venue/book disagreement seen, so a monitor can halt on one.
    reconciliation_breaks: Vec<String>,
    /// Feasibility grids by venue name, keyed on [`Broker::name`]. A venue
    /// with no entry is checked for nothing here — see
    /// `crate::feasibility`'s module comment for why that is the honest
    /// answer rather than a gap.
    feasibility: BTreeMap<String, VenueFeasibility>,
    /// Feasibility grids by instrument, keyed on the order's `object_id`, and
    /// consulted ahead of the venue's. A lot and a tick are facts about the
    /// instrument's listing, which is where a reference catalogue states
    /// them; a venue-wide grid is the coarser statement for a venue whose
    /// instruments all share one.
    instrument_feasibility: BTreeMap<String, VenueFeasibility>,
    /// The instruments this manager will take an order for, keyed on the exact
    /// string an order's `object_id` renders to. `None` is a manager
    /// assembled without a universe (a test or a demonstration), which takes
    /// any id; the platform always installs one, so on the desk an instrument
    /// outside the universe is refused before a gate, a venue or a position
    /// can see it. Held here, not only checked by the caller, because every
    /// desk order passes this manager and a check in one caller guards one
    /// door.
    known_instruments: Option<BTreeSet<String>>,
    /// Venues withdrawn on feasibility evidence, keyed on [`Broker::name`].
    /// A subtractive set: a name here is refused at step 5 of
    /// [`Self::submit`], and nothing in this manager reads it to admit
    /// anything. Written only through [`Self::withdraw_venue`] and
    /// [`Self::reinstate_venue`], which the kernel calls after it has
    /// journaled the decision; the set is a cache of the event log, not a
    /// second source of truth.
    withdrawn_venues: BTreeSet<String>,
    /// §34.4's recorded sessions: what the desk instructed at each venue and
    /// what the venue answered, bounded and sealed a pass at a time. The
    /// simulated rung of the venue promotion ladder is judged on a replay of
    /// these, and before they existed nothing in any binary could construct
    /// the evidence that rung asks for.
    sessions: SessionRecorder,
    /// Every accepted order still open, keyed by id, with the exposure axes
    /// it was checked on, so its unfilled remainder is charged to the same
    /// buckets when a later order is checked. Only the caller knows an
    /// instrument's axes, and it states them for the order it submits and no
    /// other. Pruned at every submit, so it is bounded by the open orders and
    /// is the index the pre-trade check walks instead of every order ever
    /// sent.
    working_axes: BTreeMap<String, BTreeMap<String, String>>,
    /// The venue each accepted-and-open order is working at, keyed and
    /// pruned exactly as [`Self::working_axes`] is, so the self-trade check
    /// (ADR 0472) walks the open orders and never every order ever sent —
    /// the scaling probe that caught `working_exposure` scanning
    /// `self.orders` would catch this too.
    working_venues: BTreeMap<String, String>,
    /// The desk's own place-and-cancel record, per venue, instrument and
    /// side (R12-GOV-6126). Always on, with the cell's default policy: a
    /// conduct check an operator could leave unconfigured would be one the
    /// desk is not held to. Fed by [`Self::submit`] on every accepted order
    /// and by [`Self::cancel`] on every order the desk withdraws with
    /// nothing filled, and by nothing else — a kill switch's
    /// [`Self::cancel_scope`] is an event the desk did not choose, and
    /// counting it would convict the desk of a pattern it never ran.
    conduct: ConductWatch,
    /// How long an accepted order may rest unfilled before the desk cancels
    /// it: [`DESK_ORDER_TTL`] unless shortened by [`Self::with_order_ttl`]
    /// (decision 33.433).
    order_ttl: Duration,
    /// When each accepted-and-open order was accepted, keyed and pruned as
    /// [`Self::working_axes`] is, so the expiry walks the open orders and
    /// never every order ever sent. A partial fill does not move it.
    accepted_at: BTreeMap<String, Timestamp>,
    sequence: u64,
}

/// What [`OrderManager::close_check`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseCheck {
    /// The venue declares no close, so there is nothing to mark. Reported as
    /// such and never as a pass: a check that passes for want of anything to
    /// check reads as protection.
    NotApplicable,
    /// The venue declares a close and `at` is outside its window.
    Clear,
    /// The venue declares a close and `at` falls inside its window.
    Refused(String),
}

/// An order the desk cancelled because it rested unfilled past its time to
/// live, and what the venue said to the cancel.
#[derive(Clone, Debug)]
pub struct ExpiredOrder {
    pub order_id: OrderId,
    pub cancelled: Result<()>,
}

/// One order proposed in a batch, with the axes and counterparty a submission
/// of it would carry.
#[derive(Clone, Debug)]
pub struct Draft {
    pub order: Order,
    pub axes: BTreeMap<String, String>,
    pub counterparty: Option<String>,
}

impl OrderManager {
    /// The limit set every order submitted here is checked against.
    ///
    /// Read-only. Since ADR 0405 this can be tighter than the operator's
    /// ceiling, and a surface that reported the ceiling as what refused an
    /// order would name a bound the order was inside.
    pub fn limits_in_force(&self) -> &qip_risk::limits::LimitSet {
        self.checker.limits()
    }

    pub fn new(checker: PreTradeChecker) -> Self {
        Self {
            orders: BTreeMap::new(),
            checker,
            refusals: Vec::new(),
            reconciliation_breaks: Vec::new(),
            feasibility: BTreeMap::new(),
            instrument_feasibility: BTreeMap::new(),
            known_instruments: None,
            withdrawn_venues: BTreeSet::new(),
            sessions: SessionRecorder::default(),
            working_axes: BTreeMap::new(),
            working_venues: BTreeMap::new(),
            conduct: ConductWatch::new(ConductPolicy::default()),
            order_ttl: DESK_ORDER_TTL,
            accepted_at: BTreeMap::new(),
            sequence: 0,
        }
    }

    /// Shorten the time an accepted order may rest unfilled (R12-GOV-6126,
    /// decision 33.433). Longer than [`DESK_ORDER_TTL`] is refused, naming the
    /// decision, and so is a non-positive one: a time to live that cannot
    /// elapse is no expiry.
    pub fn with_order_ttl(mut self, ttl: Duration) -> Result<Self> {
        if ttl <= Duration::ZERO {
            return Err(Error::invalid(
                "an order time to live must be positive; zero cancels every order as it is accepted",
            ));
        }
        if ttl > DESK_ORDER_TTL {
            return Err(Error::invalid(format!(
                "an order time to live of {} s is longer than the {} s owner decision 33.433 \
                 allows a desk order to rest unfilled; shorten it, it is not widened",
                ttl.as_millis() / 1_000,
                DESK_ORDER_TTL.as_millis() / 1_000
            )));
        }
        self.order_ttl = ttl;
        Ok(self)
    }

    /// Replace the desk's rate limits (R12-GOV-6126, quote stuffing). The
    /// default is always in force; this states a different one.
    pub fn with_desk_rate_limits(mut self, rates: DeskRateLimits) -> Self {
        self.conduct = ConductWatch::with_rate_limits(ConductPolicy::default(), rates);
        self
    }

    /// Cancel every open order at `broker`'s venue that has rested unfilled
    /// for the time to live, through [`Self::cancel`] (R12-GOV-6126, decision
    /// 33.433). The boundary is inclusive: an order accepted at `t` is
    /// cancelled at `t + ttl`, and not a moment before. A partial fill does
    /// not reset the clock; what is left of a partly filled order is
    /// cancelled on the same schedule. [`Self::submit`] and
    /// [`Self::work_sales`] call this, so a desk that keeps sending ages its
    /// book; a caller may also call it on its own tick.
    pub fn expire_unfilled(&mut self, broker: &mut dyn Broker, at: Timestamp) -> Vec<ExpiredOrder> {
        let orders = &self.orders;
        self.accepted_at
            .retain(|id, _| orders.get(id).is_some_and(|order| order.state.is_open()));
        let venue = broker.name().to_string();
        let ttl = self.order_ttl;
        let due: Vec<String> = self
            .accepted_at
            .iter()
            .filter(|(id, accepted)| {
                at.since(**accepted) >= ttl
                    && self
                        .working_venues
                        .get(id.as_str())
                        .is_some_and(|v| *v == venue)
            })
            .map(|(id, _)| id.clone())
            .collect();
        due.into_iter()
            .map(|id| {
                let order_id = OrderId::from_string(id);
                let cancelled = self.cancel(
                    &order_id,
                    broker,
                    format!(
                        "unfilled after {} s (owner decision 33.433)",
                        ttl.as_millis() / 1_000
                    ),
                    at,
                );
                ExpiredOrder {
                    order_id,
                    cancelled,
                }
            })
            .collect()
    }

    /// Whether `at` falls in a close `broker`'s venue declares
    /// (R12-GOV-6126, marking the close).
    pub fn close_check(&self, broker: &dyn Broker, at: Timestamp) -> CloseCheck {
        match broker.close_window() {
            None => CloseCheck::NotApplicable,
            Some(window) if window.contains(at) => CloseCheck::Refused(format!(
                "{} declares a close and this order is timed into its closing window; an order \
                 sent there is marking the close, so it is refused until the window has passed",
                broker.name()
            )),
            Some(_) => CloseCheck::Clear,
        }
    }

    /// Seal the recorded session at every venue this pass touched.
    ///
    /// Called by the composition at the end of the stage that issued the
    /// orders, because that is what delimits a session: a session is the
    /// traffic of one pass, and a boundary drawn anywhere else would be a
    /// boundary nobody could reproduce from the record.
    pub fn close_sessions(&mut self, at: Timestamp) -> Vec<(String, SealOutcome)> {
        self.sessions.close_all(at)
    }

    /// The sealed sessions at one venue, oldest first.
    pub fn sessions(&self, venue: &str) -> Vec<&RecordedSession> {
        self.sessions.sessions(venue)
    }

    /// Refuse every further order bound for `venue`, until it is reinstated.
    ///
    /// Idempotent: withdrawing a withdrawn venue changes nothing, so a
    /// resumed set and a fresh finding cannot disagree about the state.
    pub fn withdraw_venue(&mut self, venue: impl Into<String>) {
        self.withdrawn_venues.insert(venue.into());
    }

    /// Admit orders to `venue` again. `true` if it was withdrawn.
    ///
    /// The most this can do is remove a name from a subtractive set: an
    /// order to the reinstated venue still walks every other gate in
    /// [`Self::submit`], and a venue the broker is not configured for is
    /// not made reachable by not being withdrawn.
    pub fn reinstate_venue(&mut self, venue: &str) -> bool {
        self.withdrawn_venues.remove(venue)
    }

    /// Whether `venue` is currently withdrawn.
    pub fn is_withdrawn(&self, venue: &str) -> bool {
        self.withdrawn_venues.contains(venue)
    }

    /// The venues currently withdrawn, in name order.
    pub fn withdrawn_venues(&self) -> &BTreeSet<String> {
        &self.withdrawn_venues
    }

    /// Install the lot/tick/minimum grid for one instrument, keyed on the
    /// exact string its `object_id` renders to.
    ///
    /// Takes precedence over [`OrderManager::with_venue_feasibility`] for
    /// that instrument, because the instrument's own record is the more
    /// specific claim: a venue-wide lot of one is true of most of an equity
    /// venue and false of the board lot a particular listing states, and the
    /// order that would be wrong is the one in that listing.
    #[must_use]
    pub fn with_instrument_feasibility(
        mut self,
        object_id: impl Into<String>,
        model: VenueFeasibility,
    ) -> Self {
        self.instrument_feasibility.insert(object_id.into(), model);
        self
    }

    /// Restrict this manager to the instruments of one universe.
    ///
    /// An order for any other `object_id` is refused as malformed before it
    /// reaches a gate, a venue or the book. Before this existed an order for
    /// an instrument the platform held no record of was risk-checked against a
    /// book with no figures for it, filled at its own arrival price and booked
    /// as a position.
    #[must_use]
    pub fn with_known_instruments<I, S>(mut self, instruments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.known_instruments = Some(instruments.into_iter().map(Into::into).collect());
        self
    }

    /// The grid installed for one instrument, if any — so the stage that
    /// sizes a leg can express it in whole lots before this manager judges
    /// it, from the same grid, rather than from a second copy of the lot.
    pub fn instrument_feasibility(&self, object_id: &str) -> Option<&VenueFeasibility> {
        self.instrument_feasibility.get(object_id)
    }

    /// Install the lot/tick/minimum grid for one venue, keyed on the exact
    /// string a [`Broker::name`] returns.
    ///
    /// Opt in per venue rather than a single default: a grid guessed at for a
    /// venue nobody has modelled is a rounding rule wearing a refusal's
    /// clothes, and this platform refuses only what it actually knows.
    #[must_use]
    pub fn with_venue_feasibility(
        mut self,
        venue: impl Into<String>,
        model: VenueFeasibility,
    ) -> Self {
        self.feasibility.insert(venue.into(), model);
        self
    }

    /// Every venue/book disagreement recorded since assembly.
    ///
    /// Non-empty means the platform's positions may not match the venue's, and
    /// nothing downstream should be trusted until it is reconciled.
    pub fn reconciliation_breaks(&self) -> &[String] {
        &self.reconciliation_breaks
    }

    pub fn order(&self, order_id: &OrderId) -> Option<&Order> {
        self.orders.get(order_id.as_str())
    }

    pub fn orders(&self) -> impl Iterator<Item = &Order> {
        self.orders.values()
    }

    pub fn open_orders(&self) -> Vec<&Order> {
        self.orders
            .values()
            .filter(|order| order.state.is_open())
            .collect()
    }

    pub fn refusals(&self) -> &[SubmissionResult] {
        &self.refusals
    }

    /// Refusals that were safety controls rather than transient faults.
    pub fn safety_refusals(&self) -> Vec<&SubmissionResult> {
        self.refusals
            .iter()
            .filter(|result| {
                result
                    .refusal
                    .as_ref()
                    .is_some_and(RefusalReason::is_safety_control)
            })
            .collect()
    }

    /// Every fill recorded, across all orders.
    pub fn fills(&self) -> Vec<&Fill> {
        self.orders
            .values()
            .flat_map(|order| order.fills.iter())
            .collect()
    }

    /// Whether any fill in the system came from a real venue.
    ///
    /// The question a reconciliation asks, answered from the fills themselves
    /// rather than from configuration — because configuration is exactly what
    /// gets confused between a test and a deployment.
    pub fn has_live_fills(&self) -> bool {
        self.fills().iter().any(|fill| !fill.simulated)
    }

    /// Submit an order. The single path to a venue.
    ///
    /// A `counterparty` the caller can name becomes one more exposure axis on
    /// the projected state, under [`qip_risk::limits::COUNTERPARTY_AXIS`], so
    /// `LimitKind::MaxCounterpartyExposure` reads the same running per-bucket
    /// counter the sector and country caps read. `None` adds no axis and makes
    /// no claim: a caller that cannot say who is on the other side must not
    /// have one invented for it, because the cap would then bind against a
    /// name nobody chose.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        &mut self,
        gate: &DeterministicGate,
        mut order: Order,
        broker: &mut dyn Broker,
        autonomy: &AutonomyController,
        risk_state: &RiskState,
        mut axes: BTreeMap<String, String>,
        counterparty: Option<String>,
        at: Timestamp,
    ) -> SubmissionResult {
        // Decision 33.433: an order the desk left resting past its time to
        // live is cancelled here, on the seam every desk order passes, before
        // anything else is judged. Cancelling reduces what rests, so it is
        // done whether or not this order is then refused.
        self.expire_unfilled(broker, at);
        let refuse = |order: &Order, reason: RefusalReason| SubmissionResult {
            order_id: order.order_id.clone(),
            at,
            accepted: false,
            refusal: Some(reason),
            fills: Vec::new(),
            venue: None,
            simulated: broker.is_simulated(),
            reduced_to: None,
            reconciliation_breaks: Vec::new(),
            routed: gate.rationale().to_string(),
        };

        // 0. An order id this manager already holds is a replay, not a new
        //    order. Without this the second submission passed every gate,
        //    filled again at the venue, and `orders.insert` overwrote the
        //    first order's record with the second's — a doubled position
        //    whose ledger showed one order. Refused without `record_refusal`,
        //    which would overwrite the original's state with `Rejected`.
        if self.orders.contains_key(order.order_id.as_str()) {
            let result = refuse(
                &order,
                RefusalReason::Malformed {
                    detail: format!(
                        "order {} was already submitted; a replayed order id has no second \
                         financial effect — mint a new order for a new intent",
                        order.order_id.as_str()
                    ),
                },
            );
            self.refusals.push(result.clone());
            return result;
        }

        // 1. Well formed, and traceable.
        if let Err(error) = order.validate() {
            let result = refuse(
                &order,
                RefusalReason::Malformed {
                    detail: error.message().to_string(),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 1b. An instrument outside the universe this manager was given.
        //     Fails closed: an unknown id is never read as an equity with no
        //     limits to breach.
        if let Some(known) = &self.known_instruments
            && !known.contains(order.object_id.as_str())
        {
            let result = refuse(
                &order,
                RefusalReason::Malformed {
                    detail: format!(
                        "instrument {} is not in the universe this desk was assembled \
                         with; an order for it has no fill, position or posting",
                        order.object_id.as_str()
                    ),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 2. Feasibility, before anything spends effort on an order that
        //    cannot be expressed at this venue at all. Opt in per instrument,
        //    then per venue: an instrument with no grid at a venue with no
        //    grid is checked for nothing, which mirrors `qip-edge`'s stated
        //    behaviour for a venue it has not modelled either.
        if let Some(model) = self
            .instrument_feasibility
            .get(order.object_id.as_str())
            .or_else(|| self.feasibility.get(broker.name()))
            && let Err(infeasible) = feasibility::assess(model, &order)
        {
            let result = refuse(
                &order,
                RefusalReason::Infeasible {
                    // The broker's name, not the order's idea of where it was
                    // going: this is the string `SubmissionResult::venue`
                    // carries on the accepted path a few lines down, and one
                    // order's refusal and one order's fill charged to
                    // different venues would make §12.3's fourth row count
                    // refusals at a venue that never saw the order.
                    venue: broker.name().to_string(),
                    gate: infeasible.gate.to_string(),
                    detail: infeasible.reason,
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 3. The kill switch, checked first among the safety controls so a
        //    stopped platform stays stopped even if the autonomy level is
        //    misconfigured.
        if autonomy.kill_switch().is_halted(&order.scope) {
            let detail = autonomy
                .kill_switch()
                .global_trip()
                .or_else(|| autonomy.kill_switch().scoped_trip(&order.scope))
                .map(|trip| format!("{} ({})", trip.reason, trip.tripped_by))
                .unwrap_or_else(|| "no reason recorded".to_string());
            let result = refuse(
                &order,
                RefusalReason::Halted {
                    scope: order.scope.clone(),
                    detail,
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 4. Execution must be permitted at all.
        let level = autonomy.level();
        if !level.executes() {
            let result = refuse(
                &order,
                RefusalReason::AutonomyTooLow {
                    level,
                    required: AutonomyLevel::PaperTrading,
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 5. A venue withdrawn on feasibility evidence refuses every order,
        //    simulated or not — see the module doc for why this cannot live
        //    in the live-venue arm below. Reported through the same
        //    `VenueUnavailable` reason an unreachable live venue uses, so
        //    the kernel's `gate_of` charts both under `venue-availability`
        //    and no new label value appears. Feasibility ran at step 2, so a
        //    withdrawn venue's further infeasible orders still reach the
        //    kernel's window, which keeps its denominator honest.
        if self.withdrawn_venues.contains(broker.name()) {
            let result = refuse(
                &order,
                RefusalReason::VenueUnavailable {
                    venue: broker.name().to_string(),
                    detail: "withdrawn on feasibility evidence; reinstatement needs two \
                             operator signatures"
                        .to_string(),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 6. A live venue needs a live level *and* an available venue. Neither
        //    implies the other, and treating either as sufficient is how an
        //    order reaches a market nobody intended it to reach.
        if !broker.is_simulated() {
            if !level.is_live() {
                let result = refuse(
                    &order,
                    RefusalReason::LiveVenueBelowLiveAutonomy {
                        level,
                        venue: broker.name().to_string(),
                    },
                );
                self.record_refusal(order, at, result.clone());
                return result;
            }
            if !broker.is_available() {
                let result = refuse(
                    &order,
                    RefusalReason::VenueUnavailable {
                        venue: broker.name().to_string(),
                        detail: broker.requirement(),
                    },
                );
                self.record_refusal(order, at, result.clone());
                return result;
            }
        }

        // 6b. Conduct (R12-GOV-6126): an order that would continue a
        //     place-and-cancel pattern on this side of this book is refused
        //     before risk spends a check on it and before any broker is
        //     asked. Keyed on the broker's name, as every venue fact here is.
        let book_side = book_side_of(order.side);
        let conduct_venue = qip_contracts::venue::VenueId::new(broker.name());
        if let Some(detail) = self
            .conduct
            .refusal(&conduct_venue, &order.object_id, book_side, at)
        {
            let result = refuse(
                &order,
                RefusalReason::Conduct {
                    venue: broker.name().to_string(),
                    detail,
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 6c. Self-trade (R12-GOV-6126, ADR 0472): an order that would trade
        //     against a working order of the desk's own on the other side of
        //     this instrument at this venue is a wash trade, refused before
        //     risk and before any broker — the cell's `self_trade` gate, on
        //     the desk's seam. Keyed on the broker's name, as 6b is.
        if let Some(resting) = self.resting_opposite(&*broker, &order) {
            let result = refuse(
                &order,
                RefusalReason::SelfTrade {
                    venue: broker.name().to_string(),
                    resting_order: resting.clone(),
                    detail: format!(
                        "order {resting} of the desk's own is working on the other side of {} \
                         at {}; a {} now would trade with it, so the order is refused until \
                         that one fills, expires or is cancelled",
                        order.object_id.as_str(),
                        broker.name(),
                        order.side.as_str()
                    ),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 6d. Momentum ignition (R12-GOV-6126, owner decision 13 of
        //     2026-11-29): after a run of the desk's own marketable orders
        //     on one side of this book inside the conduct window, an order
        //     the other way that raises exposure is refused before risk and
        //     before any broker. Only an order that raises exposure is
        //     asked about, so a reducing order — a kill switch's or a
        //     drawdown's unwind — is never refused here. The window is read
        //     first, so the position walk runs only when a run stands.
        if let Some(detail) =
            self.conduct
                .ignition_refusal(&conduct_venue, &order.object_id, book_side, at)
            && self.raises_exposure(&order)
        {
            let result = refuse(
                &order,
                RefusalReason::Conduct {
                    venue: broker.name().to_string(),
                    detail,
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 6e. Quote stuffing (R12-GOV-6126): the desk's own message rate and
        //     order-to-fill ratio at this venue, judged before the broker is
        //     asked and before risk spends a check. The gate that fired is
        //     named in the refusal's detail.
        if let Some((gate_name, detail)) = self.conduct.quote_stuffing_refusal(&conduct_venue, at) {
            let result = refuse(
                &order,
                RefusalReason::Conduct {
                    venue: broker.name().to_string(),
                    detail: format!("[gate {gate_name}] {detail}"),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 6f. Marking the close (R12-GOV-6126): where the venue declares a
        //     close, an order timed into its window is refused. A venue that
        //     declares none has nothing to mark, and `close_check` says so.
        if let CloseCheck::Refused(detail) = self.close_check(&*broker, at) {
            let result = refuse(
                &order,
                RefusalReason::Conduct {
                    venue: broker.name().to_string(),
                    detail: format!("[gate {GATE_MARKING_THE_CLOSE}] {detail}"),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }

        // 7. Pre-trade risk, against the state the order would produce.
        if let Some(counterparty) = counterparty {
            axes.insert(
                qip_risk::limits::COUNTERPARTY_AXIS.to_string(),
                counterparty,
            );
        }
        let proposed = ProposedOrder {
            object_id: order.object_id.clone(),
            quantity: order.quantity * Decimal::from_int(i64::from(order.side.sign())),
            reference_price: order.arrival_price,
            axes,
            scope: order.scope.clone(),
        };
        // `risk_state` is the book the caller built from fills. The orders
        // this manager has sent and the venue has not yet filled are in no
        // fill, so without them two orders each inside the gross headroom
        // were each approved against the same headroom and could fill past
        // the ceiling together. Their remainders are charged here, where the
        // only record of them lives, rather than trusted to every caller.
        let working = self.working_exposure();
        let check = match self
            .checker
            .check_with_working(&proposed, risk_state, &working, at)
        {
            Ok(check) => check,
            Err(error) => {
                let result = refuse(
                    &order,
                    RefusalReason::Malformed {
                        detail: error.message().to_string(),
                    },
                );
                self.record_refusal(order, at, result.clone());
                return result;
            }
        };

        let mut reduced_to = None;
        match &check.decision {
            PreTradeDecision::Rejected { reasons } => {
                // The breaches are carried beside the sentence, not derived
                // from it: `post_trade_check` is the checker's own record of
                // which limits bound, and it used to be dropped here — so the
                // kernel could count that pre-trade risk refused, but not
                // which rule did.
                let result = refuse(
                    &order,
                    RefusalReason::RiskRejected {
                        reasons: reasons.clone(),
                        breaches: check
                            .post_trade_check
                            .blocking()
                            .into_iter()
                            .cloned()
                            .collect(),
                    },
                );
                self.record_refusal(order, at, result.clone());
                return result;
            }
            PreTradeDecision::Reduced {
                permitted_quantity, ..
            } => {
                let permitted = permitted_quantity.abs();
                order.quantity = permitted;
                reduced_to = Some(permitted);
            }
            PreTradeDecision::Approved => {}
        }

        // Cleared. Send it.
        if order
            .transition(OrderState::RiskApproved { at }, at)
            .is_err()
        {
            let result = refuse(
                &order,
                RefusalReason::Malformed {
                    detail: format!("order is already {}", order.state.as_str()),
                },
            );
            self.record_refusal(order, at, result.clone());
            return result;
        }
        // Every refused transition and every refused fill is recorded. The
        // state machine says these cannot happen from here; a break that
        // "cannot happen" and is discarded is one nobody ever finds out about.
        let mut breaks: Vec<String> = Vec::new();
        if let Err(error) = order.transition(
            OrderState::Working {
                at,
                venue: broker.name().to_string(),
            },
            at,
        ) {
            breaks.push(format!(
                "order {} could not be marked working: {}",
                order.order_id.as_str(),
                error.message()
            ));
        }

        // The desk's half of §34.4's recorded session, written before the
        // venue is asked and from the order rather than from any answer. The
        // two halves are only evidence because they were recorded
        // independently; a quantity read back out of a fill would make the
        // reconciliation a tautology.
        self.sessions.instruct(RecordedInstruction {
            order_id: order.order_id.clone(),
            object_id: order.object_id.clone(),
            side: order.side,
            quantity: order.quantity,
            venue: broker.name().to_string(),
            at,
        });

        // The order and its message are the desk's whether the venue accepts
        // them or not: a venue counts what arrived.
        self.conduct.message_sent(&conduct_venue, at);
        self.conduct.order_sent(&conduct_venue, at);
        match broker.submit(&order, at) {
            Ok(fills) => {
                for fill in &fills {
                    // A broker that reported the wrong simulation flag would
                    // let a paper fill be counted as real; the OMS does not
                    // take the broker's word for it.
                    let mut fill = fill.clone();
                    fill.simulated = broker.is_simulated();
                    let quantity = fill.quantity;
                    // The venue's half, recorded *before* `apply_fill` has
                    // had a chance to reject it. Recording the accepted set
                    // instead would leave the replay unable to find an
                    // overfill at all, so every session would reconcile
                    // perfectly forever — zero breaks on the strength of the
                    // breaks having been discarded first.
                    self.sessions.answer(broker.name(), fill.clone(), at);
                    if let Err(error) = order.apply_fill(fill) {
                        breaks.push(format!(
                            "venue {} reported a fill of {} on order {} that the order refused: {}",
                            broker.name(),
                            quantity,
                            order.order_id.as_str(),
                            error.message()
                        ));
                    }
                }
                // ADR 0285: a desk fill is the other side of a layering
                // pattern on this instrument, at any venue. The requote it
                // is read against is recorded by `Self::replace` (ADR 0526),
                // not here: a submission is a placement, never a requote.
                if !order.fills.is_empty() {
                    self.conduct.filled(&order.object_id, book_side, at);
                    self.conduct.fill_received(&conduct_venue, at);
                }
                self.reconciliation_breaks.extend(breaks.iter().cloned());
                let result = SubmissionResult {
                    order_id: order.order_id.clone(),
                    at,
                    accepted: true,
                    refusal: None,
                    fills: order.fills.clone(),
                    venue: Some(broker.name().to_string()),
                    simulated: broker.is_simulated(),
                    reduced_to,
                    reconciliation_breaks: breaks,
                    routed: gate.rationale().to_string(),
                };
                if order.state.is_open() {
                    self.accepted_at
                        .insert(order.order_id.as_str().to_string(), at);
                    self.working_axes
                        .insert(order.order_id.as_str().to_string(), proposed.axes);
                    self.working_venues.insert(
                        order.order_id.as_str().to_string(),
                        broker.name().to_string(),
                    );
                }
                self.conduct
                    .placed(&conduct_venue, &order.object_id, book_side, at);
                // The run the momentum-ignition arm reads: an order that
                // takes rather than rests (every type but a limit, as
                // `rests_in_a_book` says) and traded. A marketable order the
                // venue left unfilled moved no price, so it is no run.
                if counts_in_a_run(&order.order_type) && !order.fills.is_empty() {
                    self.conduct
                        .placed_marketable(&conduct_venue, &order.object_id, book_side, at);
                }
                self.orders
                    .insert(order.order_id.as_str().to_string(), order);
                result
            }
            Err(error) => {
                if let Err(transition) = order.transition(
                    OrderState::Rejected {
                        at,
                        reason: error.message().to_string(),
                    },
                    at,
                ) {
                    breaks.push(format!(
                        "order {} could not be marked rejected: {}",
                        order.order_id.as_str(),
                        transition.message()
                    ));
                }
                self.reconciliation_breaks.extend(breaks.iter().cloned());
                let result = SubmissionResult {
                    order_id: order.order_id.clone(),
                    at,
                    accepted: false,
                    refusal: Some(RefusalReason::VenueRejected {
                        detail: error.message().to_string(),
                    }),
                    fills: Vec::new(),
                    venue: Some(broker.name().to_string()),
                    simulated: broker.is_simulated(),
                    reduced_to,
                    reconciliation_breaks: breaks,
                    routed: gate.rationale().to_string(),
                };
                self.orders
                    .insert(order.order_id.as_str().to_string(), order);
                self.refusals.push(result.clone());
                result
            }
        }
    }

    /// Submit a batch of drafts, refusing every pair that would cross or wash
    /// each other before either exists at the venue (R12-GOV-6126, the
    /// coordinated-draft check). Two drafts for one instrument on opposite
    /// sides cross when the buy is priced at or above the sale, and a draft
    /// with no price of its own (a market order, a scheduled type) crosses
    /// any opposite draft: a price nobody here sees is read restrictively.
    /// Both drafts of a pair are refused, under the `coordinated_drafts` gate,
    /// naming the other; the rest are submitted in order through
    /// [`Self::submit`]. [`Self::submit`] alone judges a draft against orders
    /// already working (6c), which catches the second of a pair only after the
    /// first has gone out; this is the check that sees them together.
    ///
    /// Results come back in the drafts' order.
    #[allow(clippy::too_many_arguments)]
    pub fn submit_batch(
        &mut self,
        gate: &DeterministicGate,
        drafts: Vec<Draft>,
        broker: &mut dyn Broker,
        autonomy: &AutonomyController,
        risk_state: &RiskState,
        at: Timestamp,
    ) -> Vec<SubmissionResult> {
        let crossed = crossing_drafts(&drafts.iter().map(|draft| &draft.order).collect::<Vec<_>>());
        let mut results = Vec::with_capacity(drafts.len());
        for (index, draft) in drafts.into_iter().enumerate() {
            let Some(other) = crossed.get(&index).copied() else {
                results.push(self.submit(
                    gate,
                    draft.order,
                    broker,
                    autonomy,
                    risk_state,
                    draft.axes,
                    draft.counterparty,
                    at,
                ));
                continue;
            };
            let order = draft.order;
            let result = SubmissionResult {
                order_id: order.order_id.clone(),
                at,
                accepted: false,
                refusal: Some(RefusalReason::Conduct {
                    venue: broker.name().to_string(),
                    detail: format!(
                        "[gate {GATE_COORDINATED_DRAFTS}] this {} of {} would cross draft {other} \
                         of the same batch, the other way; the two would trade with or wash each \
                         other, so neither is sent",
                        order.side.as_str(),
                        order.object_id.as_str()
                    ),
                }),
                fills: Vec::new(),
                venue: None,
                simulated: broker.is_simulated(),
                reduced_to: None,
                reconciliation_breaks: Vec::new(),
                routed: gate.rationale().to_string(),
            };
            self.record_refusal(order, at, result.clone());
            results.push(result);
        }
        results
    }

    /// Work the unfilled remainder of every open sale, up to the long
    /// `held` names for its instrument, at the venue that accepted it
    /// (ADR 0424). Returns what each worked order filled, in order-id order.
    ///
    /// The simulated venue fills a fraction of an order on submission and
    /// the rest stayed open and unworked, so a sale of a whole long left
    /// four tenths of it for ever and no desk position on the default venue
    /// reached flat. Only a sale is worked, and only down to flat: working a
    /// remainder skips the pre-trade check the order passed when it was
    /// submitted, which is sound for a fill that reduces exposure and not
    /// for one that adds it. A purchase's remainder, and the part of a sale
    /// that would open or extend a short, stay open as before.
    ///
    /// The kill switch and the autonomy level are checked as on submission,
    /// and a withdrawn or non-simulated venue works nothing, so a stopped
    /// platform does not trade an order it accepted before it stopped, and
    /// no remainder reaches a venue the paper ceiling forbids.
    pub fn work_sales(
        &mut self,
        broker: &mut dyn Broker,
        autonomy: &AutonomyController,
        held: &BTreeMap<String, Decimal>,
        at: Timestamp,
    ) -> Vec<WorkedOrder> {
        let mut worked = Vec::new();
        // Decision 33.433, on the per-pass path as well as the per-order one.
        self.expire_unfilled(broker, at);
        if !broker.is_simulated()
            || self.is_withdrawn(broker.name())
            || !autonomy.level().executes()
        {
            return worked;
        }
        let candidates: Vec<String> = self
            .working_axes
            .keys()
            .filter(|id| {
                self.orders.get(id.as_str()).is_some_and(|order| {
                    order.state.is_open()
                        && matches!(order.side, Side::Sell)
                        && order.remaining_quantity().is_positive()
                })
            })
            .cloned()
            .collect();
        // What each sale may still take off, shared across the open sales in
        // one instrument so two of them cannot together sell past flat.
        let mut long: BTreeMap<String, Decimal> = held
            .iter()
            .filter(|(_, quantity)| quantity.is_positive())
            .map(|(instrument, quantity)| (instrument.clone(), *quantity))
            .collect();
        for id in candidates {
            let Some(mut order) = self.orders.remove(id.as_str()) else {
                continue;
            };
            let room = long
                .get(order.object_id.as_str())
                .copied()
                .unwrap_or(Decimal::ZERO);
            let quantity = order.remaining_quantity().min(room);
            if autonomy.kill_switch().is_halted(&order.scope) || !quantity.is_positive() {
                self.orders.insert(id, order);
                continue;
            }
            let fills = match broker.work(&order, quantity, at) {
                Ok(fills) => fills,
                Err(error) => {
                    self.reconciliation_breaks.push(format!(
                        "venue {} could not work order {}: {}",
                        broker.name(),
                        order.order_id.as_str(),
                        error.message()
                    ));
                    self.orders.insert(id, order);
                    continue;
                }
            };
            let mut accepted = Vec::new();
            for fill in fills {
                let mut fill = fill;
                fill.simulated = broker.is_simulated();
                self.sessions.answer(broker.name(), fill.clone(), at);
                match order.apply_fill(fill.clone()) {
                    Ok(()) => {
                        if let Some(left) = long.get_mut(order.object_id.as_str()) {
                            *left = (*left - fill.quantity).max(Decimal::ZERO);
                        }
                        accepted.push(fill);
                    }
                    Err(error) => self.reconciliation_breaks.push(format!(
                        "venue {} reported a worked fill of {} on order {} that the order \
                         refused: {}",
                        broker.name(),
                        fill.quantity,
                        order.order_id.as_str(),
                        error.message()
                    )),
                }
            }
            if !accepted.is_empty() {
                self.conduct
                    .filled(&order.object_id, book_side_of(order.side), at);
                worked.push(WorkedOrder {
                    order_id: order.order_id.clone(),
                    object_id: order.object_id.clone(),
                    side: order.side,
                    arrival_price: order.arrival_price,
                    venue: broker.name().to_string(),
                    fills: accepted,
                });
            }
            self.orders.insert(id, order);
        }
        worked
    }

    /// Reprice a working limit order: the desk's requote (ADR 0526).
    ///
    /// A requote is the withdrawal of `order_id` and the submission of
    /// `replacement` on the same side of the same instrument, and it is
    /// recorded as both, so the conduct watch reads it the way the cell's
    /// `Cell::record_replacement` makes it read one there:
    ///
    /// - the withdrawal is the desk's own choice, counted as unfilled when
    ///   nothing of the order traded (R12-GOV-6126);
    /// - an unfilled requote is also recorded on the layering arm,
    ///   `ConductWatch::requoted`, as away from the touch only when it moved
    ///   the limit further behind `touch` (ADR 0285 decision 5). Until this
    ///   path existed the desk's half of that arm had nothing to read and
    ///   could not fire;
    /// - the replacement goes through [`Self::submit`] whole, so every gate a
    ///   new order meets — the kill switch, autonomy, the conduct gate that
    ///   now holds this requote, pre-trade risk — it meets.
    ///
    /// `touch` is the best price on the side the order rests at, as the
    /// caller's book shows it: the best bid for a buy, the best ask for a
    /// sale. `None` is a desk that cannot see the touch, and its requote is
    /// not counted as away — the cell's rule for a cell holding no book
    /// (ADR 0285 decision 4), because a requote nobody could judge is not
    /// evidence of a pattern.
    ///
    /// Refused before anything is withdrawn when the pair is not a requote:
    /// a different instrument or side is a new order, not a reprice, and a
    /// non-limit order has no price to move. Once the original is withdrawn
    /// a refused replacement leaves the desk with neither order resting,
    /// which is the restrictive outcome and the one a gate refusing it chose.
    #[allow(clippy::too_many_arguments)]
    pub fn replace(
        &mut self,
        gate: &DeterministicGate,
        order_id: &OrderId,
        replacement: Order,
        touch: Option<Decimal>,
        broker: &mut dyn Broker,
        autonomy: &AutonomyController,
        risk_state: &RiskState,
        axes: BTreeMap<String, String>,
        counterparty: Option<String>,
        at: Timestamp,
    ) -> Result<SubmissionResult> {
        let Some(original) = self.orders.get(order_id.as_str()) else {
            return Err(Error::not_found(format!(
                "no order {} to requote; submit a new order instead",
                order_id.as_str()
            )));
        };
        if replacement.object_id != original.object_id || replacement.side != original.side {
            return Err(Error::invalid(format!(
                "order {} is a {} of {}; a replacement for another instrument or side is a new \
                 order, not a requote — cancel and submit it",
                order_id.as_str(),
                original.side.as_str(),
                original.object_id.as_str()
            )));
        }
        let (OrderType::Limit { price: from }, OrderType::Limit { price: to }) =
            (&original.order_type, &replacement.order_type)
        else {
            return Err(Error::invalid(format!(
                "a requote moves a limit, and order {} or its replacement has none; cancel and \
                 submit instead",
                order_id.as_str()
            )));
        };
        let (from, to) = (*from, *to);
        let unfilled = original.filled_quantity().is_zero();
        let (object_id, side) = (original.object_id.clone(), original.side);

        self.withdraw(
            order_id,
            broker,
            "requoted by the desk".to_string(),
            at,
            true,
        )?;
        if unfilled {
            self.conduct.requoted(
                &qip_contracts::venue::VenueId::new(broker.name()),
                &object_id,
                book_side_of(side),
                requote_moved_away(side, from, to, touch),
                at,
            );
        }
        Ok(self.submit(
            gate,
            replacement,
            broker,
            autonomy,
            risk_state,
            axes,
            counterparty,
            at,
        ))
    }

    /// Cancel a working order: the desk's own withdrawal, which the conduct
    /// watch counts when nothing of the order traded.
    pub fn cancel(
        &mut self,
        order_id: &OrderId,
        broker: &mut dyn Broker,
        reason: impl Into<String>,
        at: Timestamp,
    ) -> Result<()> {
        self.withdraw(order_id, broker, reason.into(), at, true)
    }

    /// The withdrawal both [`Self::cancel`] and [`Self::cancel_scope`] make.
    /// `chosen` says whether the desk chose it: only a chosen withdrawal is
    /// evidence of a place-and-cancel pattern, and a kill switch's sweep is
    /// an event the desk did not choose (R12-GOV-6126).
    fn withdraw(
        &mut self,
        order_id: &OrderId,
        broker: &mut dyn Broker,
        reason: String,
        at: Timestamp,
        chosen: bool,
    ) -> Result<()> {
        let Some(order) = self.orders.get_mut(order_id.as_str()) else {
            return Err(Error::not_found(format!("no order {}", order_id.as_str())));
        };
        if !order.state.is_open() {
            return Err(Error::invalid(format!(
                "order {} is {} and cannot be cancelled",
                order_id.as_str(),
                order.state.as_str()
            )));
        }
        broker.cancel(order, at)?;
        order.transition(OrderState::Cancelled { at, reason }, at)?;
        // A cancellation is a message to the venue, chosen or not (a kill
        // switch's sweep still arrives as one).
        self.conduct
            .message_sent(&qip_contracts::venue::VenueId::new(broker.name()), at);
        // The desk's own withdrawal, with nothing of it traded: the event
        // the place-and-cancel pattern is made of (R12-GOV-6126).
        if chosen && order.filled_quantity().is_zero() {
            self.conduct.cancelled_unfilled(
                &qip_contracts::venue::VenueId::new(broker.name()),
                &order.object_id,
                book_side_of(order.side),
                at,
            );
        }
        Ok(())
    }

    /// Cancel every open order in a scope, for a kill switch.
    ///
    /// Returns the ids cancelled and the ones that could not be, because a
    /// halt that silently left orders working would be worse than no halt.
    pub fn cancel_scope(
        &mut self,
        scope: &str,
        broker: &mut dyn Broker,
        reason: impl Into<String>,
        at: Timestamp,
    ) -> (Vec<OrderId>, Vec<(OrderId, String)>) {
        let reason = reason.into();
        let targets: Vec<OrderId> = self
            .orders
            .values()
            .filter(|order| order.state.is_open() && order.scope == scope)
            .map(|order| order.order_id.clone())
            .collect();

        let mut cancelled = Vec::new();
        let mut failed = Vec::new();
        for order_id in targets {
            match self.withdraw(&order_id, broker, reason.clone(), at, false) {
                Ok(()) => cancelled.push(order_id),
                Err(error) => failed.push((order_id, error.message().to_string())),
            }
        }
        (cancelled, failed)
    }

    /// Measure resting `rule`'s ladder for `product` at `venue` against the
    /// desk's limits, and mint the only verdict
    /// [`crate::market_creation::MarketFactory::seed`] will rest it on.
    ///
    /// A seeded ladder is orders at a venue: every bid can buy and every ask
    /// can sell. Each side is checked as one order of its whole size, the bid
    /// side as a buy at the best bid and the ask side as a sale at the
    /// deepest ask — the highest price either side rests at, so neither is
    /// measured below the notional it can trade — on the book plus every
    /// order already working, exactly as [`Self::submit`] checks an order.
    /// The kill switch and the autonomy level are asked first, as `submit`
    /// asks them: a halted desk or one at observation rests nothing.
    ///
    /// Refused whole, never reduced: a ladder sized down by a limit is a
    /// pricing rule nobody published.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_ladder(
        &mut self,
        gate: &DeterministicGate,
        product: &str,
        venue: &str,
        rule: &PricingRule,
        scope: &str,
        autonomy: &AutonomyController,
        risk_state: &RiskState,
        at: Timestamp,
    ) -> Result<LadderAdmission> {
        if autonomy.kill_switch().is_halted(scope) {
            return Err(Error::denied(format!(
                "the kill switch is tripped for {scope}; no ladder is rested for {product}"
            )));
        }
        if !autonomy.level().executes() {
            return Err(Error::denied(format!(
                "the desk is at {} and rests nothing; no ladder is rested for {product}",
                autonomy.level().as_str()
            )));
        }
        let size = rule.ask_quantity()?;
        let sides = [
            (size, rule.top_bid(), "bid"),
            (-size, rule.deepest_ask()?, "ask"),
        ];
        let working = self.working_exposure();
        let axes = BTreeMap::from([(
            qip_risk::limits::COUNTERPARTY_AXIS.to_string(),
            venue.to_string(),
        )]);
        for (quantity, price, side) in sides {
            let proposed = ProposedOrder {
                object_id: qip_core::ObjectId::from_string(product),
                quantity,
                reference_price: price,
                axes: axes.clone(),
                scope: scope.to_string(),
            };
            let check = self
                .checker
                .check_with_working(&proposed, risk_state, &working, at)?;
            if !check.decision.is_approved() {
                return Err(Error::denied(format!(
                    "the {side} side of the ladder for {product} at {venue} — {} at up to {price} \
                     — is {}; nothing was rested",
                    quantity.abs(),
                    check.decision.describe()
                )));
            }
        }
        Ok(LadderAdmission {
            product: product.to_string(),
            venue: venue.to_string(),
            rule: rule.clone(),
            routed: gate.rationale().to_string(),
        })
    }

    /// The unfilled remainder of every open order, as the pre-trade check
    /// charges it.
    ///
    /// Priced at the larger of a limit order's limit and its arrival price —
    /// a sale may fill above its limit, so the limit alone can understate it
    /// — and at the arrival price otherwise, the price the order itself was
    /// checked at.
    /// Also forgets every order that is no longer open, which is what keeps
    /// the index bounded by the open orders.
    /// The id of a working order of the desk's own that `order` would
    /// trade against at `broker`: open, same instrument, other side, with
    /// something left to fill, on a side whose remainder the venue keeps
    /// working (ADR 0472). The first by id, so the refusal names the same
    /// resting order on every replay.
    ///
    /// A market order's remainder is excluded by [`rests_in_a_book`]: it
    /// takes liquidity and never rests where another order could take it,
    /// and two aggressive orders of the desk's own each take resting
    /// liquidity rather than each other. Counted, every partly filled
    /// market order refused the desk's next opposite order on the
    /// instrument, which is how a desk with a margin call was kept from
    /// buying again after it had sold its way out.
    ///
    /// The last condition is [`Broker::works_remainder`]. The simulated
    /// venue never works a purchase's remainder (ADR 0424), so that
    /// remainder stays open here and rests nowhere. Counted, it refused
    /// every later sale of the instrument at that venue, and the desk could
    /// never sell a partly filled purchase.
    ///
    /// Any opposite working order counts, whatever either limit price is.
    /// A price test would need the venue's matching rules to say whether two
    /// limits cross, and a guess at them is a wash trade let through on the
    /// strength of a model nobody checked; the cell refuses on the same
    /// broad terms (`Cell::would_self_trade`).
    fn resting_opposite(&mut self, broker: &dyn Broker, order: &Order) -> Option<String> {
        let venue = broker.name();
        let orders = &self.orders;
        self.working_venues
            .retain(|id, _| orders.get(id).is_some_and(|order| order.state.is_open()));
        self.working_venues
            .iter()
            .find(|(id, at)| {
                at.as_str() == venue
                    && orders.get(id.as_str()).is_some_and(|working| {
                        working.object_id == order.object_id
                            && working.side != order.side
                            && rests_in_a_book(&working.order_type)
                            && broker.works_remainder(working.side)
                            && working.remaining_quantity().is_positive()
                    })
            })
            .map(|(id, _)| id.clone())
    }

    /// Whether `order` raises the desk's exposure in its instrument rather
    /// than only reducing it: anything but an order against a filled
    /// position on the other side, no larger than that position.
    ///
    /// Read from fills, because an unfilled order is not a position. An
    /// order that crosses zero raises exposure on the new side and counts
    /// as raising, which is the restrictive reading.
    fn raises_exposure(&self, order: &Order) -> bool {
        let position: Decimal = self
            .orders
            .values()
            .filter(|held| held.object_id == order.object_id)
            .map(|held| held.filled_quantity() * Decimal::from_int(i64::from(held.side.sign())))
            .sum();
        let signed = order.quantity * Decimal::from_int(i64::from(order.side.sign()));
        let reduces = (position.is_positive() && signed.is_negative()
            || position.is_negative() && signed.is_positive())
            && signed.abs() <= position.abs();
        !reduces
    }

    fn working_exposure(&mut self) -> Vec<ProposedOrder> {
        // Walks the accepted-and-open index, never `self.orders`: that map
        // holds every order ever sent, and a scan of it per submit made each
        // submission cost more the longer the desk had run — the acceptance
        // suite's scaling probe caught it at 5x per order for 5x the history.
        let orders = &self.orders;
        self.working_axes
            .retain(|id, _| orders.get(id).is_some_and(|order| order.state.is_open()));
        self.working_axes
            .iter()
            .filter_map(|(id, axes)| {
                let order = orders.get(id)?;
                let remaining = order.remaining_quantity();
                if !remaining.is_positive() {
                    return None;
                }
                let price = match order.order_type {
                    OrderType::Limit { price } => price.max(order.arrival_price),
                    _ => order.arrival_price,
                };
                Some(ProposedOrder {
                    object_id: order.object_id.clone(),
                    quantity: remaining * Decimal::from_int(i64::from(order.side.sign())),
                    reference_price: price,
                    axes: axes.clone(),
                    scope: order.scope.clone(),
                })
            })
            .collect()
    }

    /// Move the id counter to at least `seen`, so ids minted from here on
    /// continue past ids a previous process already used. Never moves it
    /// backwards: lowering the counter would re-issue an id this process has
    /// already handed out.
    ///
    /// Without this every process counts from one, and `ord-1` names a
    /// different order after each restart, so the ledger's chain correlation
    /// (a hash of cell, session and order id) names two orders at once.
    pub fn resume_order_sequence(&mut self, seen: u64) {
        self.sequence = self.sequence.max(seen);
    }

    /// A fresh order id, deterministic across a replay.
    pub fn next_order_id(&mut self, prefix: &str) -> OrderId {
        self.sequence += 1;
        OrderId::from_string(format!("{prefix}-{}", self.sequence))
    }

    fn record_refusal(&mut self, order: Order, at: Timestamp, result: SubmissionResult) {
        let mut order = order;
        if let Some(reason) = &result.refusal {
            let _ = order.transition(
                OrderState::Rejected {
                    at,
                    reason: reason.describe(),
                },
                at,
            );
        }
        self.orders
            .insert(order.order_id.as_str().to_string(), order);
        self.refusals.push(result);
    }
}

/// Choose an order type for a given size relative to available liquidity.
///
/// A market order in an illiquid name is how a small position becomes a large
/// loss, so anything above a few percent of daily volume is worked rather than
/// taken.
///
/// # Why a non-finite participation is refused rather than answered
///
/// This returned [`OrderType::Market`] — the one type that accepts whatever
/// price the market gives — for a participation that was `NaN` or infinite,
/// because the guard `!participation.is_finite()` sat in the same arm as
/// `participation <= 0.01`. A participation is `size / daily_volume`, so it
/// is `NaN` exactly when the volume is zero or could not be measured: the
/// illiquid case this function exists to work rather than take. Answering the
/// unmeasurable case with the most aggressive type is failing open at the one
/// seam whose whole purpose is failing closed.
///
/// A non-positive participation is refused on the same reasoning rather than
/// clamped to the market arm: an order that is zero or a negative share of
/// daily volume is a caller that computed something wrong, and a value
/// silently corrected here is that bug surviving into a fill.
///
/// `participation` is a ratio and not money, so it is `f64` by the statistics
/// rule rather than by an exception to the `Decimal` one.
pub fn order_type_for(participation: f64, window_minutes: u32) -> Result<OrderType> {
    if !participation.is_finite() || participation <= 0.0 {
        return Err(Error::invalid(format!(
            "participation {participation} is not a positive finite share of daily volume, so no \
             order type can be chosen for it; measure the volume, or refuse the order rather than \
             taking the market's price for a size nobody sized"
        )));
    }
    Ok(if participation <= 0.01 {
        OrderType::Market
    } else if participation <= 0.05 {
        OrderType::TimeWeighted {
            minutes: window_minutes,
        }
    } else if participation <= 0.15 {
        OrderType::VolumeWeighted {
            minutes: window_minutes,
        }
    } else {
        // Beyond fifteen percent of a day's volume, the order sets the price
        // rather than taking it, and a fixed participation rate is the only
        // sensible way to work it.
        OrderType::Participation { rate: 0.10 }
    })
}

/// Whether an order of this type leaves a remainder resting in a book, where
/// a later order of the desk's own could trade with it (ADR 0472). Every
/// type but a market order is counted. A limit order rests. The scheduled
/// and participation types are worked as child orders whose prices nobody
/// here sees, and counting them costs only a refusal, while missing them
/// would let a wash trade through.
const fn rests_in_a_book(order_type: &OrderType) -> bool {
    !matches!(order_type, OrderType::Market)
}

/// Which orders of a batch would trade with or wash each other, by position:
/// each crossing order maps to the first order it crosses. The one check
/// [`OrderManager::submit_batch`] and the kernel's ACT stage both run (decision
/// 33.522), so a pair the desk would refuse as a batch is a pair the cycle
/// refuses as its own legs. Pure: it reads the orders and nothing else.
pub fn crossing_drafts(orders: &[&Order]) -> BTreeMap<usize, usize> {
    let mut crossed: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, a) in orders.iter().enumerate() {
        for (j, b) in orders.iter().enumerate().skip(i + 1) {
            if drafts_cross(a, b) {
                crossed.entry(i).or_insert(j);
                crossed.entry(j).or_insert(i);
            }
        }
    }
    crossed
}

/// Whether two drafts would trade with or wash each other: one instrument,
/// opposite sides, and prices that meet. A draft with no price of its own
/// meets any price.
fn drafts_cross(a: &Order, b: &Order) -> bool {
    if a.object_id != b.object_id || a.side == b.side {
        return false;
    }
    let price = |order: &Order| match order.order_type {
        OrderType::Limit { price } => Some(price),
        _ => None,
    };
    let (buy, sale) = if a.side == Side::Buy { (a, b) } else { (b, a) };
    match (price(buy), price(sale)) {
        (Some(bid), Some(ask)) => bid >= ask,
        _ => true,
    }
}

/// Whether an order of this type that traded on submission took liquidity,
/// and so counts in a momentum-ignition run (R12-GOV-6126). A market order
/// does. So does a limit order that traded the moment it was sent: a resting
/// order cannot fill on arrival, so a limit that did was marketable, however
/// [`rests_in_a_book`] treats the remainder it might leave. The scheduled
/// types are worked as child orders whose prices nobody here sees and stay
/// out, as before.
const fn counts_in_a_run(order_type: &OrderType) -> bool {
    matches!(order_type, OrderType::Market | OrderType::Limit { .. })
}

/// The book an order takes from, in the cell's vocabulary: a buy lifts the
/// ask, a sale hits the bid. One mapping, so the desk's conduct key and the
/// cell's name the same side of the same book.
const fn book_side_of(side: Side) -> qip_contracts::message::BookSide {
    match side {
        Side::Buy => qip_contracts::message::BookSide::Ask,
        Side::Sell => qip_contracts::message::BookSide::Bid,
    }
}

/// Whether a requote of a `side` order from `from` to `to` moved it further
/// behind `touch`, the best price on the side it rests at (ADR 0285
/// decision 4, the cell's rule in `Cell::requote_moved_away`). A buy rests
/// on the bid: away is lower than before and below the best bid. A sale
/// rests on the ask: away is higher than before and above the best ask. No
/// touch is no judgement, and no judgement is not away.
fn requote_moved_away(side: Side, from: Decimal, to: Decimal, touch: Option<Decimal>) -> bool {
    touch.is_some_and(|touch| match side {
        Side::Buy => to < from && to < touch,
        Side::Sell => to > from && to > touch,
    })
}
