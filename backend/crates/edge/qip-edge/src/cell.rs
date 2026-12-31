//! The cell: one region's hot execution path, assembled.
//!
//! Bytes arrive on a feed and leave as orders, without a network hop to the
//! central plane anywhere in between. That is the whole point of the cell and
//! the reason every safety property here has to be local: there is nobody to
//! ask.
//!
//! What makes it safe is that the cell never decides *how much* it may risk.
//! It receives a [`crate::VerifiedEnvelope`] — signed, bounded, venue-scoped,
//! expiring — and the worst it can do while cut off is spend an amount
//! somebody already approved, for as long as the envelope has left to run.

use crate::arbitrage::{ArbitrageDesk, EdgeRefresh};
use crate::conduct::{ConductPolicy, ConductWatch};
use crate::custody::{CustodyStatement, CustodyWatch};
use crate::decomposition::{Decomposition, DecompositionPolicy, LegSize};
use crate::dispersion::{DispersionPolicy, DispersionVerdict, FillTimes, ReleaseSchedule};
use crate::dropcopy::{CellFill, Discrepancy, DropCopyFill, DropCopyReconciler};
use crate::envelope::VerifiedEnvelope;
use crate::feasibility::{self, VenueModel};
use crate::hedge::{self, GATE_HEDGE_FRAME, GATE_HEDGE_TARGET, VerifiedHedge};
use crate::journal::{Decision, Journal, Mirror};
use crate::mesh::{CellStateDelta, DeltaOrder, DeltaRefusal, StrategyUtilisation};
use crate::mirror::MirrorArrangement;
use crate::passive::{self, PassiveChoice, PassiveOutcome, WholeReason};
use crate::policy::{VerifiedHalt, VerifiedPolicy};
use crate::pressure::{Exhaustion, JournalPressure};
use crate::quoting::{Admission, Depletion, MessageKind, QuoteBudget, RateLimits};
use crate::realised_loss::{Booking, Leg as RealisedLeg, RealisedLedger, Unpriced};
use crate::region::RegionOutlook;
use crate::reservation::RegionTable;
use crate::resume::{ResumeDiscipline, VenueAccount};
use crate::seam::CellLiquidity;
use crate::settlement::{self, GATE_SETTLEMENT, SettlementTerms};
use crate::telemetry::{AdversaryPostureLabel, CellMetrics, RegionShareOutcome};
use qip_arbitrage::liquidity::LiquiditySource;
use qip_arbitrage::scan::{Opportunity, RejectionStage};
use qip_contracts::FeatureVector;
use qip_contracts::action::{Ground, Justification};
use qip_contracts::capital::{CapitalAdmission, Utilisation};
use qip_contracts::degradation::{Capability, DegradationState, Freshness, StrategyClass};
use qip_contracts::intent::{Contributor, CycleLeg, Intent, NetIntent, net, netting_ratio};
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::opportunity_token::{
    ExecutionPolicy, LegSide, OpportunityToken, OpportunityTokenFields, TokenLeg, TokenLineage,
    UnwindPolicy,
};
use qip_contracts::policy::Dispositions;
use qip_contracts::regional_episode::{EpisodeKind, EpisodeLineage, RegionalEpisode};
use qip_contracts::signal::{Signal, SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueClass, VenueId, VenueStatus};
use qip_contracts::wire::RefusedLeg;
use qip_core::error::{Error, Result};
use qip_core::{Currency, Decimal, Duration, ObjectId, Timestamp};
use qip_observability::critical_paths::LEDGER_LAG_CEILING_RECORDS;
// LegGroup imported to make saga coordinators reachable from production cell
// code. See [`Saga::ArbitrageCycleBreak`] — the cell's cross-leg flows are
// documented as explicit sagas (FABRIC-079). This import documents that the
// cell is aware of [`LegGroup`] as a coordination primitive for multi-leg sagas.
#[allow(unused_imports)]
use qip_execution_engine::multileg::LegGroup;
use qip_feature_dag::definition::FeatureDefinition;
use qip_feature_dag::engine::FeatureEngine;
use qip_financial::TransactionCostModel;
use qip_orderbook::venue::VenueState;
use qip_orderbook::{BookCondition, BookView};
use qip_protocols::registry::{FeedKey, ProtocolRegistry};
use qip_risk_engine::autonomy::{AutonomyController, AutonomyLevel};
use qip_routing::extension::{
    ExtensionVerdict, HedgeExtension, MirrorExtension, PathExtensions, check as check_extension,
};
use qip_routing::health::{HealthPolicy, HealthTracker, HealthVerdict};
use qip_routing::mirror::Direction;
use qip_routing::path::{
    Composition, CompositionEdge, ExecutionPath, MirrorFacts, PathAssignment, PathEndpoint,
    PathPolicy, RegionId,
};
use qip_routing::pathcycle::{CycleRouter, RepresentationClasses, VenueRegions};
use qip_sequencing::tracker::{ReorderPolicy, SequenceEvent, SequencedBatch, Sequencer};
use qip_strategy::compile::CompiledStrategy;
use qip_strategy::program::{Node, Op, Program};
use qip_strategy::runtime::StrategyRuntime;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Saga patterns: explicit documentation of multi-step compensation flows.
///
/// A saga is a sequence of local transactions where if any step fails, the
/// system either refuses to continue (fail-closed) or executes compensating
/// transactions to undo the failed step and all preceding ones. This enum
/// documents the sagas the cell implements:
///
/// - **ArbitrageCycleBreak**: One leg of a multi-leg arbitrage cycle is refused
///   after an earlier leg has already been sent to the gateway. The cell cannot
///   send a compensating order because it has no way to cancel a filled leg
///   (see [`crate::multileg::LegGroup`]). Instead, it journals the break,
///   halts with a kill switch, and waits for operator review. This is the
///   compensation: halt the system until human decision has been made about
///   how to handle the unintended position. The halt is atomic: the next pass
///   sends nothing until the cell is manually resumed.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Saga {
    /// A cycle leg was refused after preceding legs went out.
    /// The cell has halted; the unintended position is held until reviewed.
    ArbitrageCycleBreak {
        cycle_id: String,
        legs_sent: usize,
        legs_total: usize,
    },
}

/// The policy payload slots this cell reads beside the three that narrow a
/// capability (`belief_priors`, `episodic_digest`, `causal_digest`, read
/// through `PolicyPayload::narrowing`), each through the accessor that states
/// what it does with the slot as it ages (R12-RES-8026).
///
/// `DegradationEnvelope::for_cell` requires a row for every slot named here,
/// so a slot added to this list with no stated reading stops `Cell::new`;
/// `tests/degradation_envelope.rs` scans this crate's source for every slot
/// it names, so a slot read and left off this list fails there. Together the
/// two mean a new read cannot reach a pass without an envelope.
/// `regime_state` and `risk_envelope` are absent because nothing in this
/// crate reads them.
pub const PAYLOAD_READS: [qip_contracts::policy::PolicyItem; 12] = [
    qip_contracts::policy::PolicyItem::TrainedModels,
    qip_contracts::policy::PolicyItem::CompiledPlan,
    qip_contracts::policy::PolicyItem::CapitalGrants,
    qip_contracts::policy::PolicyItem::CycleWhitelist,
    qip_contracts::policy::PolicyItem::InventoryTargets,
    qip_contracts::policy::PolicyItem::FeasibilityConstraints,
    qip_contracts::policy::PolicyItem::AdversaryProfiles,
    qip_contracts::policy::PolicyItem::Dispositions,
    qip_contracts::policy::PolicyItem::OpportunityDefinitions,
    qip_contracts::policy::PolicyItem::AcceptableBuilds,
    qip_contracts::policy::PolicyItem::Books,
    qip_contracts::policy::PolicyItem::VenueCredentials,
];

/// The gate a cell refuses under when the gateway it was handed is not a
/// simulated venue.
///
/// A constant rather than a bare literal at each of the two sites, because a
/// test that named the gate as its own string would still pass if one site
/// were reworded, and the two sites are the pass gate and the send gate for
/// the same fact. `qip_edge_refusals_total{gate="live_venue"}` is the series.
pub const GATE_LIVE_VENUE: &str = "live_venue";

/// The gate `Cell::send` refuses under when the installed
/// [`qip_execution_engine::modes::ModeGate`] has not enabled the order's
/// execution mode at its venue (EXEC-020). A constant, like its neighbours,
/// so the label set stays bounded by source text.
pub const GATE_MODE_DISABLED: &str = "mode_disabled";

/// The gate a cell refuses a found cycle under when blueprint §30.2's path
/// router assigns it no execution path (ADR 0068).
///
/// A refusal, not a default. §30.2's eight rows each carry a coordination
/// mechanism and a latency budget that differ by three orders of magnitude,
/// so a cycle routed under the nearest row rather than its own is a cycle
/// sized for one process and executed over minutes. A cycle the table has no
/// row for is one the cell cannot say how it would execute, and a cell that
/// cannot say that sends nothing.
///
/// A literal like every other gate name, refused through [`Cell::refuse`] and
/// therefore counted at the one pass-time recording site rather than a new
/// one, so `qip_edge_refusals_total{gate}` gains a value and no seam.
pub const GATE_PATH_ROUTER: &str = "path_router";

/// The gate a cell refuses a routed cycle under when blueprint §33.1's
/// extension for the assigned path does not hold (§31.1, §33.1).
///
/// Distinct from [`GATE_PATH_ROUTER`] on purpose, and the distinction is the
/// operational one: the router gate says the platform cannot say **how** it
/// would execute this cycle, and this one says it knows how and the
/// conditions that path needs are not met right now. The first is a
/// configuration or a whitelist problem and does not change between passes;
/// the second is a market or an inventory fact and may be true on the next
/// pass. An operator reading one series for both would be unable to tell a
/// mis-configured cell from a cell correctly waiting for its band.
///
/// A literal like every other gate name, refused through [`Cell::refuse`] and
/// therefore counted at the one pass-time recording site rather than a new
/// one, so `qip_edge_refusals_total{gate}` gains a value and no seam.
pub const GATE_PATH_EXTENSION: &str = "path_extension";

/// What the two routing gates made of one found cycle.
///
/// Three arms rather than a `Result`, because a refusal from §30.2's router
/// and a refusal from §33.1's extension are charted under different gates and
/// the second still carries the assignment that was made — see
/// [`GATE_PATH_EXTENSION`] for why an operator needs to tell them apart.
enum RoutedOutcome {
    Assigned(PathAssignment, ExtensionVerdict),
    RouterRefused(Error),
    ExtensionRefused(PathAssignment, Error),
    /// A mirror edge of this cycle reaches a region that has gone dark, so
    /// §36.3 suspends the mirror rather than routing it. An arm of its own
    /// rather than a router refusal: the router would have assigned this
    /// cycle a path, and the reason it did not is in another region.
    RegionDark(Error),
}

/// A local book this cell could hedge one mirror edge's local leg in
/// (blueprint §30.2's row 4, §33.1's path-4 check).
///
/// Built only by [`Cell::local_hedges_for`], and read by the two callers that
/// ask the two halves of the same question: the router, which needs to know a
/// hedge exists before it will assign path 4, and the extension, which needs
/// to know it is deep enough before the cycle may go. One value serves both,
/// so a cycle cannot be assigned on one reading of the books and gated on
/// another.
struct LocalHedge {
    /// Named for the refusal message and for the operator who has to go and
    /// look at the book that was too thin.
    venue: VenueId,
    /// What the hedge book would fill at [`Self::required`], swept this pass.
    depth: Decimal,
    /// The first leg's size, which is what §33.1 measures the depth against.
    required: Decimal,
}

/// The chain entry for an assignment, written from the two places that make
/// one so the record is identical whichever gate ran next.
fn path_assigned(cycle_id: &str, assignment: &PathAssignment) -> Decision {
    Decision::CyclePathAssigned {
        cycle_id: cycle_id.to_string(),
        path: assignment.assigned().number(),
        path_name: assignment.assigned().as_str().to_string(),
        eligible: assignment
            .eligible()
            .iter()
            .map(|path| path.as_str().to_string())
            .collect(),
        rationale: assignment.rationale().to_string(),
    }
}
/// The gate a cell refuses under when a venue's message budget cannot fund
/// what the pass wants to send (§29.2).
///
/// A constant for the same reason as [`GATE_LIVE_VENUE`], and for one more:
/// it too is recorded at two seams. The placement seam goes through
/// [`Cell::refuse`] like every other pass gate; the withdrawal seam is
/// [`Cell::withdraw_expired`], which has no [`WorkReport`] to push a refusal
/// onto and records the series directly. `qip_edge_refusals_total{gate=\"quote_budget\"}`
/// is therefore the sum of a refused quote and a cancel the budget could not
/// fund, which are the same fact about the same bucket seen from the two
/// sides that matter.
pub const GATE_QUOTE_BUDGET: &str = "quote_budget";

/// The gate an order is refused under when it would continue the cell's own
/// place-and-cancel pattern on one side of one book ([`crate::conduct`]).
/// Refused through [`Cell::refuse`] in `place_net`, before the order exists,
/// so the label needs no second enumeration.
pub const GATE_CONDUCT_SPOOFING: &str = "conduct_spoofing";

/// The gate an intent is refused under when two venues the cell reaches
/// serve mids for the same instrument further apart than
/// [`CellConfig::cross_source_tolerance`].
///
/// A poisoned or manipulated feed is a book that looks healthy on its own:
/// sequenced, fresh, two-sided. Every per-book check admits it. What gives
/// it away is a second source for the same instrument, and with two
/// sources the cell cannot tell which is lying — so it trades on neither
/// until they agree, which is the fail-closed reading. With one source there
/// is nothing to compare and nothing is refused; that is a limit of what
/// the cell can know, stated here so nobody reads it as a pass. Directional
/// intents only: an arbitrage cycle is priced from the disagreement and is
/// bounded by its own scanner and net-edge rules. Refused through
/// [`Cell::refuse`], so the label needs no second enumeration.
pub const GATE_CROSS_SOURCE: &str = "cross_source";

/// What a cell does, beyond withdrawing what rests there, with a position
/// it holds at a venue whose feed has gone silent.
///
/// A silent feed leaves a position the cell can no longer watch: its book
/// serves the prices from before the silence, and nothing the market does
/// there reaches the cell. Withdrawing resting orders stops the exposure
/// growing; it does nothing about what already filled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FeedLossPlaybook {
    /// Withdraw resting orders and hold the position until the feed returns.
    /// For an operator who would rather carry a blind position than trade
    /// against it elsewhere.
    Withdraw,
    /// Withdraw resting orders and offset the position, once per silence,
    /// at a venue still heard that lists the same instrument — chosen by
    /// the cell's own venue choice, sent through [`Cell::send`], and
    /// journaled as [`Decision::Hedged`]. With no such venue the cell says
    /// so under [`GATE_FEED_LOSS_PLAYBOOK`]. The default, because a
    /// position nobody can watch is the exposure a playbook exists for.
    #[default]
    Hedge,
}

/// The gate a feed-loss hedge is refused under when the cell holds a
/// position at a silent venue and no venue still heard can take the
/// offset. Refused through [`Cell::refuse`], so the label needs no second
/// enumeration.
pub const GATE_FEED_LOSS_PLAYBOOK: &str = "feed_loss_playbook";

/// The gate a net intent is refused under when it stands on no signal its
/// contributors raised and no feature revision they reasoned from: an order
/// whose only reason is the trade itself (R12-GOV-6127). A constant for the
/// same cardinality reason as every gate here.
pub const GATE_JUSTIFICATION: &str = "justification";

/// The gate a sale is refused under when it needs borrow the venue has not
/// stated it can lend, or would open a short whose funding the venue has
/// not stated (R12-REFLEX-5038). Armed by
/// [`CellConfig::with_borrow_required`]; recorded at [`Cell::send`], which
/// has no report to push a refusal onto, so it is a constant for the
/// cardinality reason every directly recorded gate is.
pub const GATE_BORROW: &str = "borrow";

/// The gate an order on a venue-instrument book this cell does not own is
/// refused under (ADR 0136, R12-EXEC-1067). Recorded at [`Cell::send`], the
/// one place a [`Placer`] is called, so it is a constant for the cardinality
/// reason every directly recorded gate is.
pub const GATE_BOOK_OWNERSHIP: &str = "book_ownership";

/// Five per cent. Venues quoting one instrument normally sit within a few
/// basis points; a gap twenty times the widest arbitrage the scanner acts
/// on is a broken or manipulated book, not an opportunity.
pub const DEFAULT_CROSS_SOURCE_TOLERANCE: Decimal =
    Decimal::from_raw(qip_core::decimal::SCALE / 20);

/// The net-edge margin every composition root arms, in basis points of
/// notional: 25 (decision 38 of wave b52, 2026-11-14). **Provisional and
/// deliberately restrictive** — a stated edge must clear the cell's fixed cost
/// by this much or the order is refused. It is a risk value a person
/// set, not one a lane derived; loosening it is a risk decision, so it lives
/// in one constant rather than in each root, where two roots could drift
/// apart and a demonstration cell could run on a gate the node does not.
pub const NET_EDGE_MARGIN_BP: Decimal = Decimal::from_raw(qip_core::decimal::SCALE * 25);

/// The gate a cell refuses a cycle under when its legs' venues fill too far
/// apart in time (§32.1). Refused through [`Cell::refuse`] like every other
/// pass gate, so the label needs no second enumeration.
pub const GATE_FILL_DISPERSION: &str = "fill_dispersion";
/// The gate literal an order is refused under when the gateway holding it
/// for its release instant (ADR 0084) found that instant already further in
/// the past than it will send late, and withdrew the order rather than
/// releasing it. A `pub const` for the reason [`GATE_QUOTE_BUDGET`] is one:
/// this refusal is recorded from `Cell::confirm_execution_reports`, which has
/// no `WorkReport` and so records directly, and a formatted string there
/// would unbound the `gate` label.
///
/// Sent late is the guess the schedule exists to prevent: a leg that arrives
/// outside the window its cycle was admitted on is exactly the exposure the
/// offsets were computed against. Withdrawn is the refusal.
pub const GATE_RELEASE_LATE: &str = "release_late";

/// The gate an order is refused under when the gateway held it for a later
/// release and then refused it at that release — today, because the
/// listing permission the gateway re-admits every release against had
/// lapsed in between (R12-COVERAGE-5107). A `pub const` for the reason
/// [`GATE_RELEASE_LATE`] is one: recorded from the same seam, which has no
/// `WorkReport`.
///
/// Distinct from [`GATE_RELEASE_LATE`] because the remedy is: a late
/// release is a schedule the gateway could not keep, a refused one is a
/// permission somebody withdrew. Until 2026-10-24 the refusal reached the
/// cell as nothing at all — `advance_to` returned it as error text, the
/// pass stopped on it, and the cell's record kept the order open as sent.
pub const GATE_RELEASE_REFUSED: &str = "release_refused";

/// The gate a halted cell journals under when it holds resting orders and
/// the gateway it was handed cannot withdraw them (§29.2).
///
/// Journaled and deliberately **not** counted on
/// `qip_edge_refusals_total`: it is a statement about the gateway a
/// composition root supplied rather than a gate a pass met, it can only be
/// true for as long as that gateway is attached, and counting it would add
/// a per-pass series that rises for a configuration fact. The journal is
/// the record; the chain says it once per halted pass with the order count
/// in it.
pub const GATE_MASS_CANCEL: &str = "mass_cancel";

/// The gate a cell refuses a cross-region cycle under when the region on the
/// other side of one of its mirror edges has gone dark (§36.3).
///
/// A constant rather than a literal because the refusal is raised at the
/// routing seam and asserted by name in two suites, and a gate an operator
/// pages on must not be renameable by an edit that a test would still pass.
/// Refused through [`Cell::refuse`] like every other pass gate, so the label
/// needs no second enumeration.
///
/// Distinct from [`GATE_PATH_ROUTER`] on purpose. "The router had no row for
/// this cycle" and "the cell on the other end of this mirror is not
/// answering" are different findings with different remedies — the first is
/// a whitelist the desk wrote, the second is somebody else's node — and a
/// cycle refused for the second reason under the first gate would send an
/// operator to read a routing table about an outage in another region.
pub const GATE_DARK_REGION: &str = "dark_region";

/// The token a refusal carries when the **centre** has derived the region
/// on the far end of a mirror dark (ADR 0079) — read off policy slot 11's
/// `dark_regions` against this cell's own `venue_regions` in
/// [`Cell::check_extension_for`].
///
/// Distinct from [`GATE_DARK_REGION`], which is this cell's *own* reading of
/// its peers off the region wire the node polls: the two are different
/// sources with different remedies — a mount on this node against a
/// derivation at the centre — and a refusal from the second filed under the
/// first would send an operator to read a local wire about a silence the
/// centre measured. A constant so the token cannot be reworded by an edit a
/// test would still pass.
///
/// **Where it is charted, stated so it is not mistaken for a gate label.**
/// The refusal is raised inside the extension check and so reaches the
/// pass under `GATE_PATH_EXTENSION`, the constant that seam already passes
/// to `Cell::refuse` — `qip_edge_refusals_total{gate}` gains no value and
/// stays bounded. This token opens the refusal's reason, so the journal
/// and the report tell the two dark findings apart even though the series
/// does not. Promoting it to its own `RoutedOutcome` arm and its own label
/// is a change to the routing dispatch and belongs to the lane that owns
/// it.
pub const GATE_CENTRE_DARK_REGION: &str = "centre_dark_region";

/// The gate a second admission of a cycle already resting a leg is refused
/// under (§32.1's passive-first mechanism).
///
/// A constant for the same reason as [`GATE_DARK_REGION`], and distinct from
/// `open_orders` and `arbitrage_cycle_broken` because it is neither: nothing
/// is wrong, the cell is waiting, and a refusal filed under a capacity gate
/// or a break would have an operator looking for a fault during the one
/// window in which the mechanism is doing exactly what it was built to do.
/// Refused through [`Cell::refuse`] like every other pass gate, so the label
/// needs no second enumeration.
pub const GATE_CYCLE_RESTING: &str = "cycle_resting";

/// The gate a restarted cell refuses every pass under until each of its
/// venues has been reconciled against (§36.3, §48's degradation matrix).
///
/// A constant for the same reason as [`GATE_DARK_REGION`]. The cell forms no
/// order at all while this gate is in force; see
/// [`Cell::require_reconciliation_before_resuming`] for what arms it and
/// [`Cell::observe_venue_account`] for the only thing that clears it.
pub const GATE_AWAITING_RECONCILIATION: &str = "awaiting_reconciliation";

/// The gate a cell refuses a disposition under (ADR 0080): the centre named
/// a retired strategy's lot for this cell to unwind, and the cell will not
/// unwind it as named.
///
/// One literal for every reason — the cell holds nothing for that strategy
/// in that instrument, the instruction names no quantity, or its sign would
/// increase the lot or carry it through flat — because the operational
/// reading is the same for all of them: the centre's attribution and this
/// cell's book disagree, and nothing moves until they agree. That is the
/// discipline `disposition_for` applies at the centre when a reported book
/// disagrees with the attribution, applied at the other end of the wire, and
/// the refusal rides the delta so both ends are seen to disagree. The reason
/// string says which. A disposition that fails a *routing* gate — no venue,
/// no book, a stale one, no pricing policy — is refused under that gate's
/// own literal, as a signal would be, and the report line names it.
///
/// The same literal refuses a **signal** from a strategy the applied slot
/// names. The centre has retired it; an envelope it still holds here is one
/// that expires and is never renewed (ADR 0075), and a directional intent
/// raised on it would net against the strategy's own unwind and hide it.
///
/// A literal like every other gate name, refused through [`Cell::refuse`]
/// and therefore counted at the one pass-time recording site rather than a
/// new one, so `qip_edge_refusals_total{gate}` gains a value and no seam.
pub const GATE_DISPOSITION: &str = "disposition";

/// The gate a cell refuses under while the journal spool it writes through
/// is exhausted, and the gate a narrowing of its sizing is journaled under
/// (ADR 0100 §6).
///
/// A constant because it is passed to [`Cell::refuse`] and so becomes a
/// value of `qip_edge_refusals_total{gate}`: a label is bounded only while
/// every site hands it a constant or a literal.
pub const GATE_JOURNAL_PRESSURE: &str = "journal_pressure";

/// The gate a strategy's signal is refused under when its conviction is not
/// a finite number (REFLEX-015).
///
/// `Conviction::new` clamps, and `f64::NAN.clamp(0.0, 1.0)` is `NaN`, so a
/// rule whose conviction expression evaluates to `NaN` produces a signal
/// that reads as a belief and is none. Left to the journal, the entry is
/// refused at encoding and the signal carries on regardless: it is sized,
/// netted and sent on a number nobody can read back, and the chain records
/// a codec failure rather than the strategy that produced it. Refused here,
/// at the one site a signal enters the cell, it goes no further and the
/// refusal names the strategy. A constant for the same cardinality reason
/// as [`GATE_JOURNAL_PRESSURE`].
pub const GATE_SIGNAL_CONVICTION: &str = "signal_conviction";

/// The gate a signal that states an edge is refused under when that edge does
/// not clear the cell's measured fixed cost plus the configured margin (ADR
/// 0155 §8), and — only when [`CellConfig::with_edgeless_signals_refused`] is
/// on — the gate an edgeless directional signal is refused under.
///
/// Deliberately **not** in `qip_contracts::feasibility::EDGE_GATES`: a
/// refusal in that array enters the window a venue is withdrawn on (ADR 0062),
/// and a strategy's thin edge is not evidence about a venue. Outside the array
/// the centre counts it under `other` and seats it nowhere.
pub const GATE_NET_EDGE: &str = "net_edge";

/// The gate a signal is refused under when the edge it states is not a finite
/// number. Beside [`GATE_SIGNAL_CONVICTION`] for the same reason: `NaN`
/// survives every comparison a cell would make of it.
pub const GATE_SIGNAL_EDGE: &str = "signal_edge";

/// The gate a pass is refused under when the applied policy's produced
/// `acceptable_builds` set does not name this cell's build (ADR 0155 section
/// 14). Named apart from `policy_halt` because the release is different: a
/// fresh payload whose set names the build, not a halt barrier.
pub const GATE_DEPLOYMENT_HALT: &str = "deployment_halt";

/// The gate a pass is refused under when a venue the cell trades has a
/// credential inside its lead window (ADR 0155 section 15, decision 33.253).
/// Its own gate: the release is a fresh payload whose schedule moves the
/// expiry out, or the clock never reaching it, and neither is a halt barrier.
pub const GATE_CREDENTIAL_EXPIRY: &str = "credential_expiry";

/// The refusal a cell makes while the ledger trails by more than the committed
/// ceiling (R12-RES-10127): orders stop, and a capital share is not re-based.
pub const GATE_LEDGER_LAG: &str = "ledger_lag";

/// The gate a cell refuses a pass under when its applied policy payload is
/// outside its own `valid_for` window at the pass instant (R12-REFLEX-7061).
///
/// The cell keeps trading under the last valid package while its slots age
/// and narrow, and at or past `valid_for` the package is no longer valid: a pass
/// formed from it would be a decision the centre did not authorise for this
/// instant. Withdrawals and fill confirmations still run above this gate, so
/// a cell cut off from the centre still reduces resting exposure and learns
/// what filled; it forms no new order until a fresh payload arrives. A cell
/// that never applied a payload has no window to leave and keeps its
/// floor-sized behaviour from the nothing-known degradation table.
pub const GATE_POLICY_EXPIRED: &str = "policy_expired";

/// Proof that [`Cell::admit_replacement`] admitted a replacement (R12-GOV-6127).
///
/// The node's repricer re-sends an acknowledged remainder beneath the cell's
/// placer seam, so a replacement never passes through [`Cell::send`] and was, once,
/// the one route to a venue no gate had seen. This value has no constructor
/// outside this module, so a function that takes one as an argument cannot be
/// reached by a requote that skipped the gate: the check is in the type, and
/// not in a reviewer's reading of the call site.
#[derive(Debug)]
#[must_use = "a replacement is sent only with the admission that proves the gates ran"]
pub struct ReplacementAdmitted {
    _sealed: (),
}

/// Why a cell is held on the ledger (R12-RES-10127, decision 33.458). Told
/// apart because they are different faults with different doors: a ledger that
/// is behind is the ledger's to catch up, and a node that cannot read the
/// ledger is the node's scrape to repair, and an operator staring at a quiet
/// cell needs to know which.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LedgerLagCause {
    /// The reading is over the ceiling, in records.
    Over(f64),
    /// The newest reading is older than the node's horizon.
    Stale,
    /// The node's latest scrape of the ledger failed.
    ScrapeFailed,
}

impl LedgerLagCause {
    fn describe(self) -> String {
        match self {
            Self::Over(records) => format!(
                "the ledger trails by {records} records, past the ceiling of \
                 {LEDGER_LAG_CEILING_RECORDS}"
            ),
            Self::Stale => "the newest ledger lag reading is older than the node's horizon, so \
                            the lag is treated as over the ceiling"
                .to_string(),
            Self::ScrapeFailed => "the node's scrape of the ledger failed, so the lag is \
                                   treated as over the ceiling"
                .to_string(),
        }
    }
}

/// How many cycle signals the cell remembers as anchors (R12-GOV-6127). The oldest
/// entry is dropped first; a leg citing a dropped signal is refused, which is the
/// restrictive failure.
const MAX_CYCLE_SIGNALS: usize = 256;

/// The gate an order is refused under when the instrument's product class is
/// not one the envelope's authority bounds name, or the instrument has no
/// class at all (ADR 0155 section 2). Leverage and regulated-function
/// refusals ride the existing envelope gates, and each reason names which
/// bound refused.
pub const GATE_ENVELOPE_PRODUCT: &str = "envelope_product";

/// The gate an order is refused under when its book is awaiting a snapshot
/// after a sequence gap — a book the cell knows to be wrong, refused whatever
/// its age. A constant so the degradation envelope's ingestion row
/// ([`crate::degradation::FreshnessBound::PerBook`]) names the gate the
/// refusal is actually made under rather than a copy of its spelling.
pub const GATE_STALE_BOOK: &str = "stale_book";

/// The gate an order is refused under when its venue's feed has said nothing
/// for longer than [`CellConfig::max_staleness`].
///
/// Distinct from `stale_book`, which is a book the cell *knows* to be wrong
/// because a sequence gap reset it. A feed that simply stops produces no gap
/// and resets nothing: the book stands, serves a mid, and is exactly as old
/// as the silence. Until this gate existed `max_staleness` was read by
/// nothing, so a strategy whose features came from another instrument could
/// route against a book frozen an hour ago — a limit that could not fire. A
/// constant for the same cardinality reason as [`GATE_JOURNAL_PRESSURE`].
pub const GATE_SILENT_FEED: &str = "silent_feed";

/// The gate an order is refused under while its venue's feed stamps messages
/// ahead of the cell's own clock by more than [`CellConfig::max_clock_skew`],
/// and the gate the arbitrage desk's cross-venue cycles pause under while any
/// venue does.
///
/// A message cannot have happened after this cell captured it, so a venue time
/// in the future is a clock fault on one side or the other, and the cell
/// cannot say which from one venue. It refuses either way: a price whose
/// timestamp cannot be placed against the cell's own clock cannot be ordered
/// against another venue's, and an order that depends on that order is a
/// guess. A constant for the same cardinality reason as
/// [`GATE_SILENT_FEED`].
pub const GATE_CLOCK_SKEW: &str = "clock_skew";
/// Refuses the arbitrage desk's scan when a measured funding rate is invalid
/// (R12-MESH-5055, ADR 0681: a rate of 1 or more is probably a percentage).
pub const GATE_MEASURED_BORROW: &str = "measured_borrow";

/// How far ahead of the cell's clock a venue may stamp a message before the
/// cell stops trading it. A house default and not a calibrated figure: it is
/// wide enough that a venue's ordinary clock error does not trip it and
/// narrow enough that a clock running seconds out does. A deployment states
/// its own through [`CellConfig::max_clock_skew`].
pub const DEFAULT_MAX_CLOCK_SKEW: Duration = Duration::from_millis(500);

/// The gate an order is refused under while its venue is quarantined for
/// rejecting orders ([`CellConfig::with_venue_health`]).
///
/// A venue that fails a placement fails the pass: `gateway.place`'s error
/// propagates out of [`Cell::work`]. Without a quarantine the next pass sends
/// to the same venue again, and a venue that is down takes every pass down
/// with it — every other venue's orders included — for as long as it stays
/// down. The quarantine is what turns that into a refusal naming the venue,
/// with a cooldown after which it is tried again. A constant for the same
/// cardinality reason as [`GATE_JOURNAL_PRESSURE`].
pub const GATE_VENUE_QUARANTINE: &str = "venue_quarantine";

/// The gate a cell records under when orders rest at a venue that has
/// failed and the gateway it was handed has no cancel path to withdraw them.
///
/// The counterpart of [`GATE_MASS_CANCEL`] for one venue's failure rather
/// than a halt: the cell is stating that it cannot reduce exposure at a
/// venue it can no longer see or send to. Recorded once per failure, not
/// once per pass. A constant because it is recorded directly, on a path
/// with no `WorkReport`.
pub const GATE_VENUE_WITHDRAWAL: &str = "venue_withdrawal";

/// The gate an order is refused under when it asks for more of the visible
/// depth on the side it takes than its envelope's participation bound allows,
/// or when there is no visible depth to measure it against
/// (R12-CAPITAL-4088). A constant so the `gate` label stays bounded by source.
pub const GATE_ENVELOPE_LIQUIDITY: &str = "envelope_liquidity";

/// The gate an order is refused under once its owner's realised
/// peak-to-trough fall within the grant has reached the envelope's drawdown
/// stop (ADR 0126 decision 2, R12-CAPITAL-4088, R12-CONTRACT-7066). Its own
/// gate rather than `capital`, because "gave back what it made" and "is
/// under water" send an operator to different places.
pub const GATE_ENVELOPE_DRAWDOWN: &str = "envelope_drawdown";

/// The gate an order is refused under when it would carry its envelope past
/// the leverage the grant allows on the equity it has left after realised
/// loss (R12-CAPITAL-4088).
pub const GATE_ENVELOPE_LEVERAGE: &str = "envelope_leverage";

/// The gate an order is refused under when the cell requires exposure bounds
/// ([`CellConfig::with_exposure_bounds_required`]) and the envelope it would
/// spend carries none — an envelope issued before the bounds existed, or one
/// minted without them (R12-CAPITAL-4088).
pub const GATE_ENVELOPE_UNBOUNDED: &str = "envelope_unbounded";

/// How long a disposition's intent is good for once built. It enters the
/// netting set in the same pass, so this is documentation of the intent's
/// scope rather than a bound anything waits on: the instruction is re-read
/// from the applied slot on every pass, and a lot still open next pass gets
/// a new intent from the book as it then stands.
const DISPOSITION_VALIDITY: Duration = Duration::from_secs(60);

/// How a cell is identified and what it is allowed to reach.
#[derive(Clone, Debug)]
pub struct CellConfig {
    pub cell_id: String,
    pub region: String,
    /// Venues this cell may trade. A venue absent here is unreachable to it
    /// whatever an envelope says — the two are independent bounds, and an
    /// order must clear both.
    pub venues: Vec<VenueId>,
    /// How long a book may go unrefreshed before its prices stop counting.
    pub max_staleness: Duration,
    /// How far ahead of this cell's clock a venue may stamp a message
    /// before orders to that venue are refused under [`GATE_CLOCK_SKEW`].
    /// Validated positive at [`Cell::new`]: a bound of zero refuses every
    /// venue whose clock leads by a nanosecond.
    pub max_clock_skew: Duration,
    /// The runtime node budget a strategy may not exceed.
    pub strategy_budget: usize,
    /// What the cell knows about executing at each venue, keyed by venue id
    /// (blueprint §18.1). A venue absent here is judged for depth alone —
    /// see [`crate::feasibility`] for why that is stated rather than
    /// defaulted.
    pub feasibility: BTreeMap<String, VenueModel>,
    /// When each venue's proceeds become usable as funding, keyed by venue
    /// id (§56.2 rule 21, §32.2). A venue absent here is not projected — its
    /// dependent legs are counted on `qip_edge_settlement_unprojected_venues`
    /// rather than judged — see [`crate::settlement`] for why that is stated
    /// rather than defaulted in either direction.
    pub settlement: BTreeMap<String, SettlementTerms>,
    /// Which region each venue sits in, for the venues that are not in this
    /// cell's own (blueprint §31.1).
    ///
    /// Keyed by venue id. **A venue absent here is in the cell's own
    /// region**, which is what every cell did before §31.1 and is still the
    /// default, so an empty map is exactly the behaviour ADR 0068 shipped.
    ///
    /// # This can never widen what the cell may reach
    ///
    /// It says *where* a venue is, never *whether* the cell may trade there.
    /// That is `venues` alone, and [`Cell::install_arbitrage`] refuses an
    /// entry here naming a venue `venues` does not, so the map is a strict
    /// annotation of a list the operator already wrote. A venue that is not
    /// in `venues` is unreachable whatever this says, and a venue that is in
    /// `venues` is reachable whether or not this says anything — all this
    /// decides is whether a hop to it is a transport edge or a mirror edge,
    /// which is the difference between §30.2's row 2 and its rows 3 to 6.
    pub venue_regions: BTreeMap<String, String>,
    /// The interval §27.1's forty percent crossing cap is measured over, if
    /// the owner of the cap has chosen one.
    ///
    /// `None` — the default — measures the cap against each net on its own,
    /// which is what this cell has always done and is the safe reading:
    /// under it a net that cancels completely is always over the cap and is
    /// never crossed (see [`Cell::cross_internally`] for the arithmetic).
    /// The blueprint writes the cap "per instrument per interval" and never
    /// says how long the interval is; the length decides when a safety
    /// control fires, so the default does not guess one, and setting this is
    /// the owner's decision (completion plan D3), not this crate's.
    pub crossing_interval: Option<CrossingInterval>,
    /// The venue message limits this cell quotes within (§29.2).
    ///
    /// Not an `Option`, and that is the decision: a rate limit that
    /// defaults to absent fires in no deployment that forgot to set it,
    /// which is the shape of control this repository has already shipped
    /// once and the rules name by name. Every [`RateLimits`] is built by a
    /// constructor that refuses an incoherent one, so this field being
    /// public cannot smuggle a budget past the checks the way
    /// `crossing_interval` can — the fields inside it are private.
    ///
    /// This is what a venue runs under when [`Self::venue_quote_limits`]
    /// holds nothing for it.
    pub quote_limits: RateLimits,
    /// The limits of each venue that has its own (EXEC-004).
    ///
    /// A message rate and a message-to-trade ratio are a venue's rule, so
    /// one figure applied to every venue a cell holds is right for at most
    /// one of them: too loose for the strict venue, which then enforces its
    /// limit on the cell, or too tight for the lenient one. A venue absent
    /// from this map keeps `quote_limits`, so the budget is still never
    /// absent. An entry for a venue the cell was not configured for is
    /// refused at assembly rather than ignored — it is a limit somebody
    /// wrote that would bind nothing.
    pub venue_quote_limits: BTreeMap<VenueId, RateLimits>,
    /// The spread in fill time a multi-venue cycle may carry (§32.1).
    /// Always in force, for the reason above.
    pub dispersion: DispersionPolicy,
    /// The smallest fraction of its planned size a cycle will be completed at
    /// once a leg has filled short (§32.1). Always in force, for the reason
    /// above: a decomposition policy that defaulted to absent would send
    /// every later leg at its planned size, which is the position this
    /// control exists to stop.
    pub decomposition: DecompositionPolicy,
    /// The bound on the cell's own cancel-before-fill pattern
    /// ([`crate::conduct`]). Always in force, for the reason above: a cell
    /// that decides alone has no surveillance desk behind it, and a conduct
    /// control that defaulted to absent would be the spoofing pattern
    /// waiting for a strategy that happens to produce it.
    pub conduct: ConductPolicy,
    /// How far, as a fraction of the other source's mid, the chosen venue's
    /// mid for an instrument may sit from the mid another venue this cell
    /// reaches serves for the same instrument before the intent is refused
    /// under [`GATE_CROSS_SOURCE`]. Always in force; validated at
    /// [`Cell::new`], where a bound outside `(0, 1)` stops assembly.
    pub cross_source_tolerance: Decimal,
    /// What the cell does with a position held at a venue whose feed has
    /// gone silent ([`FeedLossPlaybook`]). Resting orders there are
    /// withdrawn under either arm.
    pub feed_loss_playbook: FeedLossPlaybook,
    /// Whether this cell reads the journal-pressure wire (ADR 0100 §6).
    ///
    /// Off by default, and that is the decision rather than an omission. A
    /// wired cell fails engaged until it is handed its first reading, which
    /// is right for the node that owns a spool and wrong for every cell user
    /// that has none: armed on every cell, the wire would halt the demo, the
    /// chaos and e2e suites and the legacy node mode on a spool nobody
    /// writes. Only [`Self::with_journal_wire`] turns it on.
    pub journal_wire: bool,
    /// How old the spool writer's heartbeat may be before the node reads the
    /// writer as stopped and halts new exposure, when the node states it
    /// ([`Self::with_journal_heartbeat`]). The degradation envelope's ledger
    /// row states this bound (R12-RES-8026); without it the row says only
    /// that the node judges the spool.
    pub journal_heartbeat_bound: Option<Duration>,
    /// Whether the node hands this cell a custody reading derived from the
    /// venue's own custody statements (ADR 0242, R12-RES-7099). Armed only
    /// by [`Self::with_custody_statements`]; a cell without it records no
    /// custody row and sizes on none, as before.
    pub custody_statements: bool,
    /// Whether the composition root reconciles this cell's confirmed fills
    /// against the venues' drop copy on every pass ([`Cell::reconcile`]),
    /// so a disagreement halts the cell. Armed only by
    /// [`Self::with_drop_copy_reconciliation`]; the degradation envelope
    /// states a drop-copy row only for a cell that has it (R12-RES-8026).
    pub drop_copy_reconciled: bool,
    /// How often the venue states custody, when the cell holds the watch
    /// itself (ADR 0242, R12-RES-7099). Armed only by
    /// [`Self::with_custody_watch`], which also arms
    /// [`Self::custody_statements`].
    pub custody_statement_period: Option<Duration>,
    /// How often the venue states custody when the node judges the
    /// statements and hands the cell the reading
    /// ([`Self::with_custody_statements`]). Held so the degradation
    /// envelope's custody row states the periods the node ages custody by
    /// (R12-RES-8026); it arms no watch.
    pub custody_reading_period: Option<Duration>,
    /// This build's own identity (ADR 0155 section 14), or `None` on a cell
    /// built without the wire. Armed only by [`Self::with_build_identity`];
    /// a cell with no identity has no deployment halt to report.
    pub build_identity: Option<String>,
    /// The product class of each instrument the cell may trade, as
    /// `AssetClass::as_str` spells it (ADR 0155 section 2). The cell holds
    /// strings and takes no `qip-financial` edge: the composition root builds
    /// the map from the committed catalogue.
    pub product_classes: BTreeMap<ObjectId, String>,
    /// Whether an envelope's authority bounds are enforced and an envelope
    /// without them refused (ADR 0155 section 6). Off in the library; arming
    /// it before the issuer signs the block into every envelope is the
    /// refuse-everything failure.
    pub authority_bounds_required: bool,
    /// Whether this cell's journal drops what it has shipped to a mirror.
    ///
    /// Off by default: every reader of `Cell::journal().entries()` written
    /// before trimming existed — the chaos and region-share suites among
    /// them — expects the whole session. A cell whose mirror is the durable
    /// record turns it on with [`Self::with_journal_trimmed_on_ship`], so its
    /// memory is bounded by what has not shipped rather than by uptime.
    /// `Journal::len` reads the same either way.
    pub journal_trimmed_on_ship: bool,
    /// When a venue that rejects orders is taken out of rotation, and for
    /// how long (`qip_routing::health`).
    ///
    /// `None` by default, for the reason [`Self::journal_wire`] is off: a
    /// quarantine armed on every cell changes what a failing venue does to a
    /// pass in suites written before it existed. The composition root arms
    /// it with [`Self::with_venue_health`]; `qip-edge-node`'s `assemble` does.
    pub venue_health: Option<HealthPolicy>,
    /// Whether an envelope without liquidity and leverage bounds is refused
    /// (R12-CAPITAL-4088).
    ///
    /// Bounds an envelope *does* carry are enforced whatever this says; this
    /// decides only what an envelope without them means. Off by default for
    /// the reason [`Self::journal_wire`] is: every envelope a suite or the
    /// demo minted before the bounds existed carries none, and arming the
    /// refusal on every cell would stop them on a grant nobody re-signed.
    /// That is a weaker library default than the deployment's, and it is
    /// stated rather than hidden: the composition root arms it with
    /// [`Self::with_exposure_bounds_required`] — `qip-edge-node`'s
    /// `assemble` does — and the centre's issuer signs the bounds into every
    /// envelope it issues, so on the binary path an unbounded envelope is
    /// one the centre did not issue.
    pub exposure_bounds_required: bool,
    /// Whether a sale beyond what the cell holds long at a venue is refused
    /// unless the cell holds that venue's stated borrow availability, large
    /// enough, and a stated funding rate (R12-REFLEX-5038), under
    /// [`GATE_BORROW`]. Off by default for the reason
    /// [`Self::exposure_bounds_required`] is: suites minted before the venue
    /// stated either would stop. `qip-edge-node`'s `assemble` arms it; its
    /// simulated feed states neither fact, because the simulated exchange
    /// models no lending, so on that path a sale needing borrow is refused.
    pub borrow_required: bool,
    /// Whether an order needs the centre's signed `books` slot to name its
    /// venue-instrument book (ADR 0136). Off in the library, because the
    /// centre does not yet produce the slot and an armed cell with none may
    /// only reduce what it holds; armed by a composition root once it does.
    pub book_ownership_required: bool,
    /// Whether an envelope without a drawdown stop is refused (ADR 0126
    /// decision 2). Off by default for the reason `exposure_bounds_required`
    /// is; `qip-edge-node`'s `assemble` arms it, and the centre's issuer
    /// signs a stop into every envelope, so on the binary path an envelope
    /// without one is one the centre did not issue.
    pub drawdown_stop_required: bool,
    /// The margin, in basis points of notional, a stated edge must clear on
    /// top of the cell's fixed cost (ADR 0155 §8). `None` — the only default —
    /// means the net-edge gate is not built: the value is a risk matter and no
    /// number is chosen here.
    pub net_edge_margin_bp: Option<Decimal>,
    /// Whether a directional signal that states no edge is refused under
    /// [`GATE_NET_EDGE`] (ADR 0155 §9). Off: it passes and is counted.
    pub edgeless_signals_refused: bool,
    /// Each instrument's cost model and the daily volume its impact is
    /// measured against, for the net-edge gate's square-root impact term
    /// (owner decision 12 of 2026-11-29, R12-RISK-5044). An instrument with
    /// no entry has no daily volume held, and an entry signal on it that
    /// states an edge is refused rather than priced at zero impact: zero is
    /// the least restrictive impact there is. Empty by default; no committed
    /// configuration fills it, so on the deployed node the term refuses
    /// every stated edge, and it is measured only in tests.
    pub instrument_costs: BTreeMap<ObjectId, InstrumentCosts>,
}

/// What the net-edge gate prices an instrument's market impact from: its
/// [`TransactionCostModel`]'s square-root impact coefficient, read at the
/// participation an order takes of `average_daily_volume`.
#[derive(Clone, Debug, PartialEq)]
pub struct InstrumentCosts {
    model: TransactionCostModel,
    average_daily_volume: Decimal,
}

impl InstrumentCosts {
    /// Refused when the model fails [`TransactionCostModel::checked`] or the
    /// daily volume is not positive: a zero volume makes every order an
    /// unbounded share of the day, and a negative one is not a volume.
    pub fn new(model: TransactionCostModel, average_daily_volume: Decimal) -> Result<Self> {
        let model = model.checked()?;
        if !average_daily_volume.is_positive() {
            return Err(Error::invalid(format!(
                "a daily volume of {average_daily_volume} is not a volume an order's \
                 participation can be measured against; state the instrument's positive \
                 average daily volume, or leave the instrument without costs so its entries \
                 are refused"
            )));
        }
        Ok(Self {
            model,
            average_daily_volume,
        })
    }

    /// The square-root impact, in basis points, of trading `size` units.
    /// Statistics are `f64` and sizes are `Decimal`; the crossing is here.
    fn impact_bp(&self, size: Decimal) -> f64 {
        let participation = size.abs().to_f64() / self.average_daily_volume.to_f64();
        self.model.impact_bps(participation)
    }
}

/// The rolling window §27.1's crossing cap is evaluated against.
///
/// Both forms are "trailing, this pass included": the cap compares the
/// crossed size the window has admitted plus the one proposed against the
/// gross intent the window has seen plus this net's. Neither form lets a
/// cross be trimmed to fit — the cap still refuses whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossingInterval {
    /// The last `n` passes of [`Cell::work`], counting the current one.
    /// `Passes(1)` is the per-net reading with the accounting switched on.
    Passes(u32),
    /// Every net evaluated within the trailing span of wall time.
    Span(Duration),
}

/// How many nets one instrument's crossing window may hold.
///
/// One sample per net per pass, so `Passes(n)` holds at most `n` and is
/// refused above this at configuration. A `Span` window holds as many as
/// arrive; at this bound the history is truncated *and the cap refuses every
/// cross* until it drains, because a window whose oldest gross has been
/// dropped cannot be measured, and a cap measured against part of its window
/// is a cap that fires late.
pub const MAX_CROSSING_WINDOW_SAMPLES: usize = 1_024;

impl CellConfig {
    pub fn new(cell_id: impl Into<String>, region: impl Into<String>) -> Self {
        Self {
            cell_id: cell_id.into(),
            region: region.into(),
            venues: Vec::new(),
            max_staleness: Duration::from_secs(5),
            max_clock_skew: DEFAULT_MAX_CLOCK_SKEW,
            strategy_budget: 4_096,
            feasibility: BTreeMap::new(),
            settlement: BTreeMap::new(),
            venue_regions: BTreeMap::new(),
            crossing_interval: None,
            quote_limits: RateLimits::default(),
            venue_quote_limits: BTreeMap::new(),
            dispersion: DispersionPolicy::default(),
            decomposition: DecompositionPolicy::default(),
            conduct: ConductPolicy::default(),
            cross_source_tolerance: DEFAULT_CROSS_SOURCE_TOLERANCE,
            feed_loss_playbook: FeedLossPlaybook::Hedge,
            journal_wire: false,
            journal_heartbeat_bound: None,
            custody_statements: false,
            drop_copy_reconciled: false,
            custody_statement_period: None,
            custody_reading_period: None,
            build_identity: None,
            product_classes: BTreeMap::new(),
            authority_bounds_required: false,
            journal_trimmed_on_ship: false,
            venue_health: None,
            exposure_bounds_required: false,
            borrow_required: false,
            book_ownership_required: false,
            drawdown_stop_required: false,
            net_edge_margin_bp: None,
            edgeless_signals_refused: false,
            instrument_costs: BTreeMap::new(),
        }
    }

    /// Refuse every order against an envelope that carries no liquidity and
    /// leverage bounds (R12-CAPITAL-4088), under [`GATE_ENVELOPE_UNBOUNDED`].
    /// The fail-closed reading of an absent bound: a grant signed over no
    /// participation and no leverage authorises neither.
    #[must_use]
    pub fn with_exposure_bounds_required(mut self) -> Self {
        self.exposure_bounds_required = true;
        self
    }

    /// Refuse a sale that needs borrow the venue has not stated it can lend,
    /// or whose short carries no stated funding rate, under [`GATE_BORROW`]
    /// (R12-REFLEX-5038). The fail-closed reading of an absent fact: a venue
    /// that said nothing about borrow lends nothing the cell may count on.
    #[must_use]
    pub fn with_borrow_required(mut self) -> Self {
        self.borrow_required = true;
        self
    }

    /// Refuse every order against an envelope that carries no drawdown stop
    /// (ADR 0126 decision 2), under [`GATE_ENVELOPE_DRAWDOWN`].
    #[must_use]
    pub fn with_drawdown_stop_required(mut self) -> Self {
        self.drawdown_stop_required = true;
        self
    }

    /// Build the net-edge gate with this margin, in basis points of notional
    /// (ADR 0155 §8). Refused when negative: a negative margin would admit an
    /// edge below its own cost, which loosens the gate instead of arming it.
    pub fn with_net_edge_margin_bp(mut self, margin_bp: Decimal) -> Result<Self> {
        if margin_bp.is_negative() {
            return Err(Error::invalid(format!(
                "net-edge margin {margin_bp} bp is negative; a margin below zero admits an \
                 edge smaller than its own cost. Declare zero or more."
            )));
        }
        self.net_edge_margin_bp = Some(margin_bp);
        Ok(self)
    }

    /// Hold `object_id`'s cost model and daily volume for the net-edge gate's
    /// impact term (R12-RISK-5044). A second entry for one instrument is
    /// refused rather than replacing the first.
    pub fn with_instrument_costs(
        mut self,
        object_id: ObjectId,
        costs: InstrumentCosts,
    ) -> Result<Self> {
        if self.instrument_costs.contains_key(&object_id) {
            return Err(Error::invalid(format!(
                "{} already has costs on this cell; a second entry would silently replace the \
                 first",
                object_id.as_str()
            )));
        }
        self.instrument_costs.insert(object_id, costs);
        Ok(self)
    }

    /// Refuse a directional signal that states no edge (ADR 0155 §9). Turning
    /// this on stops every strategy whose rules declare none, so it is a
    /// deliberate act; it has no effect unless a margin is configured.
    #[must_use]
    pub fn with_edgeless_signals_refused(mut self) -> Self {
        self.edgeless_signals_refused = true;
        self
    }

    /// Quarantine a venue whose reject rate crosses `policy`'s line, for
    /// `policy`'s cooldown (see [`GATE_VENUE_QUARANTINE`]).
    ///
    /// The policy is validated when the cell is assembled, so thresholds
    /// that could never fire stop `Cell::new` rather than sitting unread.
    #[must_use]
    pub fn with_venue_health(mut self, policy: HealthPolicy) -> Self {
        self.venue_health = Some(policy);
        self
    }

    /// Build the cell's journal to trim behind every shipped batch.
    #[must_use]
    pub fn with_journal_trimmed_on_ship(mut self) -> Self {
        self.journal_trimmed_on_ship = true;
        self
    }

    /// Declare the product class of an instrument (ADR 0155 section 2). An
    /// armed cell refuses an instrument with no entry rather than reading it
    /// as the first class on a list.
    #[must_use]
    pub fn with_product_class(mut self, object: ObjectId, class: impl Into<String>) -> Self {
        self.product_classes.insert(object, class.into());
        self
    }

    /// Require the centre's signed `books` slot to name an order's book
    /// (ADR 0136). A book the slot does not name is refused while the slot is
    /// fresh; with the slot unproduced or stale the cell may only reduce a
    /// position it already holds, so a silent centre narrows the cell and
    /// never widens it.
    #[must_use]
    pub fn with_book_ownership_required(mut self) -> Self {
        self.book_ownership_required = true;
        self
    }

    /// Enforce authority bounds and refuse an envelope without them (ADR
    /// 0155 section 6). Armed by a composition root only once the issuer
    /// states the block in every envelope it signs and the root can name a
    /// class for every instrument the cell may trade.
    #[must_use]
    pub fn with_authority_bounds_required(mut self) -> Self {
        self.authority_bounds_required = true;
        self
    }

    /// Arm the journal wire and state the heartbeat bound the node judges the
    /// spool writer against (ADR 0100 §6), so the ledger row of the
    /// degradation envelope names a duration rather than deferring to a
    /// judgement nobody wrote down (R12-RES-8026). Refused unless `bound` is
    /// positive: a writer that is stopped the instant it beats is no bound.
    pub fn with_journal_heartbeat(self, bound: Duration) -> Result<Self> {
        if bound <= Duration::ZERO {
            return Err(Error::invalid(
                "the spool heartbeat bound must be positive; state how old the writer's \
                 heartbeat may be before new exposure halts",
            ));
        }
        let mut config = self.with_journal_wire();
        config.journal_heartbeat_bound = Some(bound);
        Ok(config)
    }

    /// Arm the deployment-identity wire (ADR 0155 section 14): the cell takes
    /// no new exposure when a produced `acceptable_builds` set does not name
    /// `identity`. Refused when blank, because a blank identity would match
    /// nothing and halt the cell on the first produced set.
    pub fn with_build_identity(mut self, identity: impl Into<String>) -> Result<Self> {
        let identity = identity.into();
        if identity.trim().is_empty() {
            return Err(Error::invalid(
                "the build identity is blank; state the identity this build was started under",
            ));
        }
        self.build_identity = Some(identity);
        Ok(self)
    }

    /// Arm the journal-pressure wire (ADR 0100 §6).
    ///
    /// The cell this builds halts new exposure until
    /// [`Cell::apply_journal_pressure`] hands it a reading, and afterwards
    /// sizes and halts by the last reading handed. A composition root arms
    /// this only where it also polls a spool on every pass: a wired cell
    /// nobody feeds stays halted, which is the fail-closed reading of a
    /// wire whose state is unknown.
    #[must_use]
    pub fn with_journal_wire(mut self) -> Self {
        self.journal_wire = true;
        self
    }

    /// State that the composition root reconciles this cell against the
    /// venues' drop copy on every pass. `qip-edge-node`'s pass does
    /// (`decide_act_reconcile` drains the drop copies and calls
    /// [`Cell::reconcile`]), and its configuration arms this so the
    /// degradation envelope carries the row that says what a disagreement
    /// does: it halts the cell.
    #[must_use]
    pub fn with_drop_copy_reconciliation(mut self) -> Self {
        self.drop_copy_reconciled = true;
        self
    }

    /// Arm the custody reading (ADR 0242): the node derives custody's
    /// freshness from the venue's custody statements, which the venue makes
    /// every `period`, and hands it to the cell, which records the row and
    /// sizes by it. The period is stated so the degradation envelope's
    /// custody row names the bound the node ages custody by (stale past
    /// [`crate::custody::STALE_AFTER_PERIODS`] periods, unavailable past
    /// [`crate::custody::UNAVAILABLE_AFTER_PERIODS`]); a reading with no stated
    /// period is a row with no bound, which the envelope refuses
    /// (R12-RES-8026). Refused unless `period` is positive.
    pub fn with_custody_statements(mut self, period: Duration) -> Result<Self> {
        if period <= Duration::ZERO {
            return Err(Error::invalid(
                "a custody statement period must be positive; state how often the venue states \
                 custody",
            ));
        }
        self.custody_statements = true;
        self.custody_reading_period = Some(period);
        Ok(self)
    }

    /// Arm the custody reading and let the cell keep the watch (ADR 0242):
    /// the venue's statements are handed to [`Cell::observe_custody_statement`]
    /// and custody's freshness is read from the newest one at every pass
    /// instant, so a venue that stops stating ages into stale and then
    /// unavailable with nobody having to hand the cell a reading.
    ///
    /// Refused unless `period` is positive, for the reason
    /// [`CustodyWatch::new`] gives.
    pub fn with_custody_watch(mut self, period: Duration) -> Result<Self> {
        CustodyWatch::new(period)?;
        self.custody_statements = true;
        self.custody_statement_period = Some(period);
        Ok(self)
    }

    /// Measure the crossing cap over `interval` rather than per net.
    ///
    /// Refused rather than clamped when the interval is empty or longer
    /// than the history can hold: a zero-pass window would make the cap
    /// compare a cross against nothing and admit everything, and a window
    /// longer than the bound would be silently shortened to it — the safety
    /// parameter the operator wrote replaced by one they did not.
    pub fn with_crossing_interval(mut self, interval: CrossingInterval) -> Result<Self> {
        Self::check_crossing_interval(interval)?;
        self.crossing_interval = Some(interval);
        Ok(self)
    }

    /// The interval check, shared with [`Self::validate`].
    ///
    /// Extracted because every field of this struct is `pub`, so
    /// `config.crossing_interval = Some(CrossingInterval::Passes(0))` reaches
    /// the cell without ever passing through the builder above. Assembly runs
    /// the same predicate again, so the builder is the convenient door rather
    /// than the only one holding the property.
    fn check_crossing_interval(interval: CrossingInterval) -> Result<()> {
        match interval {
            CrossingInterval::Passes(0) => {
                return Err(Error::invalid(
                    "a crossing interval of zero passes measures the cap against nothing; \
                     leave it unset to measure per net, or name at least one pass",
                ));
            }
            CrossingInterval::Passes(passes)
                if usize::try_from(passes).is_ok_and(|n| n > MAX_CROSSING_WINDOW_SAMPLES) =>
            {
                return Err(Error::invalid(format!(
                    "a crossing interval of {passes} passes exceeds the {MAX_CROSSING_WINDOW_SAMPLES} \
                     the history holds per instrument, and would be measured over fewer than \
                     configured"
                )));
            }
            CrossingInterval::Span(span) if span.as_nanos() <= 0 => {
                return Err(Error::invalid(format!(
                    "a crossing interval of {} nanoseconds measures the cap against nothing; \
                     leave it unset to measure per net, or name a positive span",
                    span.as_nanos()
                )));
            }
            CrossingInterval::Passes(_) | CrossingInterval::Span(_) => {}
        }
        Ok(())
    }

    /// What this configuration must satisfy before a cell is assembled from
    /// it, or the refusal naming what to set instead.
    ///
    /// [`Cell::new`] has returned `Result` since it was written and its body
    /// was a single `Ok(Self { .. })`: a signature advertising that assembly
    /// refuses a bad configuration, over a constructor no input could make
    /// fail. That is the shape the risk rules call out by name — a control
    /// that reads as protection and is not — and it sat on the type the
    /// safety rules cite as the third layer of the paper-trading boundary.
    ///
    /// Each clause below refuses a configuration that would leave the cell
    /// looking deployed while it could not do its job, and each refuses
    /// rather than substituting a value the operator did not write:
    ///
    /// * an unnamed cell numbers its orders `-1`, `-2`, … and keys its region
    ///   holds on the empty string, so two such cells sharing one regional
    ///   allocation take each other's holds;
    /// * an unnamed region reaches the centre as a state delta attributed to
    ///   nowhere, and reaches the metric registry as an empty `region` label;
    /// * a cell with no venue can never send: `Cell::venue_for` searches the
    ///   configured list and returns `None` for every object, so every signal
    ///   it raises dies at venue selection and the cell is inert while
    ///   reporting healthy;
    /// * a crossing interval that measures the §27.1 cap against nothing —
    ///   the case [`Self::with_crossing_interval`] already refuses, re-checked
    ///   here because the field is `pub` and the builder is skippable.
    ///
    /// The autonomy ceiling is deliberately *not* among them. A cell builds
    /// its own [`AutonomyController`], whose ceiling is paper trading and
    /// which no argument here can raise, so a clause asserting it would be a
    /// check that cannot fire — the very thing the rest of this list exists
    /// to remove.
    pub fn validate(&self) -> Result<()> {
        // Refused, not clamped: a bound of zero refuses any two venues that
        // differ by a tick, and one of a whole mid or more admits any book.
        if !self.cross_source_tolerance.is_positive() || self.cross_source_tolerance >= Decimal::ONE
        {
            return Err(Error::invalid(format!(
                "a cross-source tolerance of {} can never judge two sources; state a fraction \
                 above zero and below one",
                self.cross_source_tolerance
            )));
        }
        if self.max_clock_skew <= Duration::ZERO {
            return Err(Error::invalid(format!(
                "a clock-skew tolerance of {} ms refuses every venue whose clock leads this \
                 cell's by any amount; state a positive bound",
                self.max_clock_skew.as_millis()
            )));
        }
        if self.cell_id.trim().is_empty() {
            return Err(Error::invalid(
                "a cell was assembled with no cell id; orders are numbered and region holds are \
                 keyed on it, so set QIP_CELL_ID to the identifier the centre knows this cell by",
            ));
        }
        if self.region.trim().is_empty() {
            return Err(Error::invalid(format!(
                "cell {} was assembled with no region; its state deltas and its metrics are \
                 attributed by region, so set QIP_CELL_REGION to the region it runs in",
                self.cell_id
            )));
        }
        if self.venues.is_empty() {
            return Err(Error::invalid(format!(
                "cell {} was assembled with no venue; it would raise signals it could never \
                 send, so name at least one venue in QIP_VENUES",
                self.cell_id
            )));
        }
        // ADR 0078, decision three: no reserved venue identifier, now or
        // later. `qip-routing`'s consolidator reserves this name for "the
        // strategy chose no venue"; a cell configured with it would have
        // `venue_for` choose it and `place_net` send an order to a venue
        // literally named so. In this crate the venue is chosen before the
        // intent exists, so the sentinel has nothing to mean here.
        if let Some(reserved) = self
            .venues
            .iter()
            .find(|venue| venue.as_str() == qip_routing::UNSPECIFIED_VENUE)
        {
            return Err(Error::invalid(format!(
                "cell {} was assembled with the venue {}, which is the reserved name for an \
                 intent that chose no venue; a cell chooses the venue itself before an intent \
                 exists, so name a real venue in QIP_VENUES",
                self.cell_id,
                reserved.as_str()
            )));
        }
        if let Some(interval) = self.crossing_interval {
            Self::check_crossing_interval(interval)?;
        }
        if let Some(stray) = self
            .venue_quote_limits
            .keys()
            .find(|venue| !self.venues.contains(venue))
        {
            return Err(Error::invalid(format!(
                "cell {} was given quote limits for {}, which is not a venue it was configured \
                 for; the limit would bind nothing while reading as one, so name the venue in \
                 QIP_VENUES or remove its limits",
                self.cell_id,
                stray.as_str()
            )));
        }
        Ok(())
    }

    /// Hold `venue` to its own message limits rather than the cell's
    /// fallback (EXEC-004). The venue must be one this cell was configured
    /// for; [`Self::validate`] refuses the entry otherwise.
    #[must_use]
    pub fn with_venue_quote_limits(mut self, venue: VenueId, limits: RateLimits) -> Self {
        self.venue_quote_limits.insert(venue, limits);
        self
    }

    pub fn with_venue(mut self, venue: VenueId) -> Self {
        self.venues.push(venue);
        self
    }

    /// Name a venue this cell may trade **and** say it sits in another
    /// region (§31.1).
    ///
    /// Both halves in one call on purpose: the venue is pushed onto
    /// `venues` by this method, so there is no way to annotate a region for
    /// a venue the cell was not configured for. That is the structural half
    /// of the guarantee; [`Cell::install_arbitrage`] holds the other half at
    /// runtime, for the caller that set the `pub` field directly.
    ///
    /// Refused when `region` is empty or carries surrounding whitespace, and
    /// **not trimmed**: `RegionId::new` refuses the same thing at the
    /// router, two ids differing by a space are two regions to a mirror
    /// edge, and a value corrected here is a configuration bug that survives
    /// into every later pass.
    pub fn with_venue_in_region(
        mut self,
        venue: VenueId,
        region: impl Into<String>,
    ) -> Result<Self> {
        let region = region.into();
        if region.is_empty() || region.trim() != region {
            return Err(Error::invalid(format!(
                "region id {region:?} for venue {} is empty or carries surrounding whitespace; \
                 two region ids differing by a space are two regions to a mirror edge, so \
                 supply it exactly rather than relying on this to trim",
                venue.as_str()
            )));
        }
        self.venue_regions
            .insert(venue.as_str().to_string(), region);
        self.venues.push(venue);
        Ok(self)
    }

    /// Install the feasibility model for a venue.
    ///
    /// The model is keyed by the venue's id and read on every intent for that
    /// venue; installing one for a venue the cell cannot reach is harmless
    /// and installing none for a venue it can is the depth-only case.
    #[must_use]
    pub fn with_feasibility(mut self, venue: &VenueId, model: VenueModel) -> Self {
        self.feasibility.insert(venue.as_str().to_string(), model);
        self
    }

    /// Install the settlement terms for a venue (§56.2 rule 21).
    ///
    /// Read at every cycle admission for a leg that spends what the leg
    /// before it delivered at this venue. Installing terms for a venue the
    /// cell cannot reach is harmless, as with a feasibility model, and
    /// installing none for a venue it can is the unprojected arm that the
    /// gauge counts.
    #[must_use]
    pub fn with_settlement(mut self, venue: &VenueId, terms: SettlementTerms) -> Self {
        self.settlement.insert(venue.as_str().to_string(), terms);
        self
    }

    /// How many of this cell's venues carry no settlement terms.
    pub fn unprojected_settlement_venues(&self) -> usize {
        self.venues
            .iter()
            .filter(|venue| !self.settlement.contains_key(venue.as_str()))
            .count()
    }
}

/// One tracked venue's last trade, as a pass read it (R12-REFLEX-5038).
///
/// Read from [`VenueState::last_trade`] for every book the cell tracks on
/// every pass, before any halt or refusal gate: a halted cell still needs to
/// say what trade its books last saw, because a dark cell with a stale last
/// print is exactly the state an operator has to diagnose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VenueLastTrade {
    pub venue: VenueId,
    pub object_id: ObjectId,
    pub price: Decimal,
    pub quantity: Decimal,
    pub condition: qip_contracts::message::TradeCondition,
    pub aggressor: Option<BookSide>,
    pub at: Timestamp,
}

/// One open short position's funding carry, as a pass read it
/// (R12-REFLEX-5038).
///
/// The rate is the value held in [`Cell::funding_state`], not only whether a
/// rate was stated: the pass multiplies the short's notional at the mark by
/// that rate. A positive rate is a cost to the holder and a negative rate a
/// credit, as [`crate::funding::FundingRate`] states. An instrument the venue
/// has stated no funding rate for produces no entry rather than a zero carry.
/// The mark is the venue's last trade where it has printed one, otherwise the
/// usable book mid; without either the carry cannot be valued and both are
/// `None` rather than invented.
#[derive(Clone, Debug, PartialEq)]
pub struct ShortCarry {
    pub venue: VenueId,
    pub object_id: ObjectId,
    /// The short position's quantity as a positive magnitude.
    pub quantity: Decimal,
    /// The locally held funding rate the carry was computed from.
    pub funding_rate: crate::funding::FundingRate,
    /// The price the short's notional was valued at, where one was available.
    pub mark: Option<Decimal>,
    /// `quantity * mark * funding_rate`, in quote currency per funding period;
    /// positive is a cost to the holder. `None` when no mark was available.
    pub carry: Option<Decimal>,
}

/// What one pass of the cell's work produced.
#[derive(Clone, Debug, Default)]
pub struct WorkReport {
    pub signals: Vec<Signal>,
    /// Cycles the arbitrage desk found over the operator's market reference
    /// with an edge outside the signed whitelist (ADR 0502). Reported and
    /// journaled as `Decision::CycleDiscovered`; never sent.
    pub discovered_cycles: Vec<crate::arbitrage::DiscoveredCycle>,
    /// The feature vector this pass evaluated and every strategy sized
    /// against (ADR 0132 decision 4): carried out so the node can digest it
    /// per pass without a second evaluation that could disagree.
    pub features: FeatureVector,
    /// Directional signals this pass that stated no edge and so were not
    /// judged by the net-edge gate (ADR 0155 §9). Counted only on a cell that
    /// built the gate, so the desk can see how much trading it does not judge.
    pub edgeless_signals: usize,
    /// Orders the venue accepted this pass. Accepted, not filled: an entry
    /// here is a resting or working order until a [`Self::fills`] entry names
    /// it, and nothing downstream may read it as a position.
    pub orders: Vec<PlacedOrder>,
    /// Fills the venue reported this pass, on orders from this pass or an
    /// earlier one, each attributed to its contributors. These — and only
    /// these — are what the cell has traded.
    pub fills: Vec<ConfirmedFill>,
    /// Nets that cancelled to zero: strategies that wanted opposite things,
    /// whose disagreement never reached a venue. Recorded because a
    /// cancellation is an outcome the platform should be able to explain, not
    /// an absence.
    pub cancelled: Vec<NetIntent>,
    /// Gross intent over net order volume, per blueprint §27 — the single
    /// best summary of whether the strategy set has genuine diversity. `None`
    /// when everything cancelled, because the ratio is unbounded there and a
    /// sentinel would be a number nobody computed.
    pub netting_ratio: Option<f64>,
    /// Every gate that said no, and why. A cell must answer "why did nothing
    /// trade" as precisely as "why did this trade".
    pub refusals: Vec<(String, String)>,
    /// The venue each *feasibility* refusal in `refusals` was about, keyed
    /// by that entry's index. Only `admit_feasible` pushes here, at the
    /// instant it refuses, so the index is exact and the join in
    /// [`Cell::state_delta`] cannot attach a venue to the wrong refusal. A
    /// side table rather than a third element on `refusals`, because the
    /// pair is read by every test and by `refused_under`, and a posture
    /// refusal has no venue to carry.
    pub feasibility_venues: Vec<(usize, VenueId)>,
    /// The legs of each arbitrage cycle refused whole this pass, keyed by
    /// the index in `refusals` of the refusal that refused it, for the same
    /// reason `feasibility_venues` is a side table (R12-MESH-5068). Only
    /// `admit_cycle` pushes here.
    pub refused_legs: Vec<(usize, Vec<RefusedLeg>)>,
    /// Set on the report of a pass that failed after sending: the gate the
    /// pass refused under last and the pass number (ADR 0209). The cell sets
    /// it before keeping the report for [`Cell::take_failed_report`]; `None`
    /// on every pass that finished.
    pub failed_pass: Option<FailedPass>,
    /// Every internal cross booked this pass (§27.1). A cross is a trade
    /// between two of the platform's own strategies; it is reported rather
    /// than merely journaled so a caller can see it without replaying the
    /// chain.
    pub crosses: Vec<InternalCross>,
    /// The execution path blueprint §30.2 assigned each cycle the scan found,
    /// in the scan's own order (ADR 0068).
    ///
    /// An entry here is **not** an order and **not** a trade. It says how the
    /// cell would execute the cycle if every later gate admits it; the
    /// feasibility gate, the capital envelope and the region allocation all
    /// run afterwards and any of them may still veto it, in which case
    /// [`Self::refusals`] names which. The alternative — reporting only the
    /// cycles that survived — would answer "how did this execute" and leave
    /// "what did the router make of what the scan found" unanswerable, and
    /// the second is the question asked about a cell that is quiet.
    ///
    /// A cycle the router **refused** appears in [`Self::refusals`] under
    /// [`GATE_PATH_ROUTER`] and not here. Every cycle the scan surfaced
    /// therefore leaves at least one of the two marks, and never neither.
    ///
    /// "At least", not "exactly", and the difference is §33.1's extension.
    /// A cycle the router assigned and [`GATE_PATH_EXTENSION`] then refused
    /// leaves **both**: the assignment here, because the platform did decide
    /// how it would execute the cycle, and the refusal there, because the
    /// conditions that path needs were not met. Collapsing the two would
    /// lose the distinction between a cell that cannot route a cycle and one
    /// correctly waiting for its inventory band, which are a configuration
    /// fault and a normal market state respectively.
    pub paths: Vec<RoutedCycle>,
    /// ADR 0080: one line per disposition the applied policy named this
    /// pass, acted on or refused, in the slot's own order. A refusal is also
    /// in [`Self::refusals`] under [`GATE_DISPOSITION`] or the routing gate
    /// that refused it; this is the line that pairs the instruction with
    /// what the cell held and what it built, which the refusal pair cannot
    /// carry. Empty on a pass whose applied policy names nothing.
    pub dispositions: Vec<DispositionLine>,
    /// §30.1's edge update as this pass ran it: how many of the desk's trade
    /// edges were re-quoted because their book had moved, and how many were
    /// left holding their rate. `None` on a pass that ran no refresh — no
    /// desk, a halt, or a degradation that paused the scan — which is a
    /// different fact from a refresh that found nothing moved, and the two
    /// must not read alike.
    pub edge_refresh: Option<EdgeRefresh>,
    /// Every tracked venue book whose last trade exists, as this pass read it
    /// (R12-REFLEX-5038). Populated before the halt check, so a halted pass
    /// still reports the trades its local state holds.
    pub last_trades: Vec<VenueLastTrade>,
    /// Every open short position whose instrument carries a stated funding
    /// rate, with the rate's value applied to its notional (R12-REFLEX-5038).
    /// Empty when the book is flat, long, or the venue has stated no rate.
    pub short_carry: Vec<ShortCarry>,
    pub halted: bool,
}

/// What the cell did with one disposition the centre shipped (ADR 0080).
#[derive(Clone, Debug, PartialEq)]
pub struct DispositionLine {
    pub strategy: StrategyId,
    pub object_id: ObjectId,
    /// The signed quantity the centre named: negative flattens a long,
    /// positive a short.
    pub flatten_by: Decimal,
    /// The signed lot this cell held for the strategy in the instrument at
    /// the instant it read the instruction, summed over its venues.
    pub held: Decimal,
    pub verdict: DispositionVerdict,
}

/// The two things a disposition can become at the cell.
#[derive(Clone, Debug, PartialEq)]
pub enum DispositionVerdict {
    /// A reduce-only intent of this signed size, at this venue, entered the
    /// netting set. Not an order: the feasibility gate and the placement
    /// path may still refuse it, under their own literals.
    Intent {
        signed_size: Decimal,
        venue: VenueId,
    },
    /// Refused under this gate for this reason; nothing entered the netting
    /// set for it.
    Refused { gate: String, reason: String },
}

/// One found cycle and the execution path §30.2 assigns it.
///
/// Carries the whole [`PathAssignment`] rather than only
/// [`PathAssignment::assigned`], because the eligible set and the rationale
/// are what separate "this cycle had one possible path" from "a preference
/// chose between four" — and §30.2 is explicit that the preference is the
/// caller's rather than the router's, so which of the two happened is the
/// fact an argument about routing will turn on.
///
/// Inert, like everything in `qip_routing::path`: an `ExecutionPath`, a set
/// of them and a string. It names no venue, carries no size and cannot be
/// turned into an order.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutedCycle {
    pub cycle_id: String,
    pub assignment: PathAssignment,
}

impl RoutedCycle {
    /// The path assigned, for a caller that wants the decision without the
    /// evidence.
    pub const fn path(&self) -> ExecutionPath {
        self.assignment.assigned()
    }
}

/// One offsetting portion crossed inside the cell rather than at a venue.
///
/// §27.1: the price is the prevailing mid at the netting instant, "never a
/// price either side chose", and both sides are named because the blueprint
/// treats a cross as a ledger entry and a regulatory expectation rather than
/// an optimisation detail.
#[derive(Clone, Debug, PartialEq)]
pub struct InternalCross {
    pub object_id: ObjectId,
    pub venue: VenueId,
    /// The matched size — the smaller of the buying and selling sides, which
    /// is exactly how much never needed a venue.
    pub quantity: Decimal,
    /// The prevailing mid at the netting instant, read from the book rather
    /// than taken from any intent's own reference price.
    pub price: Decimal,
    pub bought: Vec<StrategyId>,
    pub sold: Vec<StrategyId>,
}

/// An order the cell actually sent.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedOrder {
    pub order_id: String,
    /// The largest contributor by absolute intended size, kept so every
    /// existing reader of this field still sees a strategy. It is no longer
    /// the whole truth once an order carries more than one — `contributors`
    /// is — and it is retained rather than removed so the change is additive
    /// at every seam that already reads it.
    pub strategy: StrategyId,
    /// Every strategy whose intent this order carries, and how much each
    /// wanted. This is the mechanism by which a fill remains traceable to the
    /// strategies that caused it after netting has collapsed them into one
    /// order.
    pub contributors: Vec<Contributor>,
    pub object_id: ObjectId,
    pub venue: VenueId,
    /// The side of the book the order takes: `Ask` is a buy, `Bid` is a sell.
    /// Every gateway reads it this way, and so does the sign on each
    /// contributor below — a positive share bought. Stated here because the
    /// enum's own names do not say which reading an *order* carries.
    pub side: BookSide,
    pub quantity: Decimal,
    pub price: Decimal,
    /// Set by the cell from the gateway's own answer, never taken from the
    /// order. A paper fill counted as real is the single most consequential
    /// bit in the execution path.
    pub simulated: bool,
}

/// The order-entry session's report that part of an order traded.
///
/// This is the channel the order went out on answering — the venue's
/// acknowledgement, or a later execution report on an order that rested. It
/// is the only thing that turns a sent order into a fill inside the cell.
/// The drop copy is the *other* channel and is never read for this; it is
/// what the fills confirmed here are checked against.
#[derive(Clone, Debug, PartialEq)]
pub struct ExecutionReport {
    pub order_id: String,
    pub venue: VenueId,
    pub quantity: Decimal,
    pub price: Decimal,
    pub at: Timestamp,
}

/// The gate a failed pass's report is refused under when it recorded no
/// refusal to be marked with (ADR 0209 decision 4).
pub const GATE_FAILED_PASS_UNMARKED: &str = "failed_pass_unmarked";

/// What marks a failed pass's report when it is shipped (ADR 0209).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FailedPass {
    /// The gate of the last refusal the pass recorded.
    pub gate: String,
    /// The cell's pass counter at that pass.
    pub pass: u64,
}

/// An order the gateway withdrew without sending, because the instant it was
/// told to release it at was already further in the past than it will send
/// late (ADR 0084 §4), or because it refused the order at that release
/// (`refused`, R12-COVERAGE-5107).
///
/// Not an [`ExecutionReport`]: nothing traded. Not a cancel either — the
/// venue never saw the order, so there is no remaining quantity for it to
/// answer with. It is the gateway telling the cell that a record the cell
/// wrote as sent describes an order that never arrived, which is why the
/// cell treats it as a break and not as housekeeping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreleasedOrder {
    pub order_id: String,
    pub venue: VenueId,
    /// The instant the cell asked for the order to be released no earlier
    /// than.
    pub scheduled: Timestamp,
    /// How far past `scheduled` the gateway found itself on the first pass
    /// that could have released the order.
    pub lag: Duration,
    /// The most lag the gateway will release under; what `lag` exceeded,
    /// when the order was withdrawn for being late.
    pub tolerance: Duration,
    /// The gateway's refusal, when it withdrew the order because it refused
    /// it at release rather than because the release came too late. `None`
    /// is the late case, which `lag` and `tolerance` describe.
    pub refused: Option<String>,
}

/// A venue's report that the fills on one order settled (ADR 0130 decision
/// 2, ADR 0440, ADR 0530).
///
/// The venue's statement, carried to the journal as it arrived: the cell
/// does not date settlement, because a cell that computed a settlement date
/// and journaled it would be booking a fact nobody observed, which is the
/// exact claim ADR 0130 keeps the ledger from making. `settlement_date` is
/// the instant the venue says the proceeds became usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementReport {
    pub order_id: String,
    pub venue: VenueId,
    pub settlement_date: Timestamp,
}

/// A fill the venue reported, attributed to the strategies whose intent the
/// order carried (§43.4: the chain starts at the fill).
///
/// `shares` is the pro-rata split of `quantity` across the order's
/// contributors by [`NetIntent::split_fill`], so the shares sum to the fill
/// exactly, per fill. It is computed from what the venue reported traded and
/// never from what the cell sent: an order that filled in three parts is
/// attributed three times, each summing to its own part.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfirmedFill {
    pub order_id: String,
    pub venue: VenueId,
    pub object_id: ObjectId,
    /// The side of the book the order took: `Ask` bought, `Bid` sold.
    pub side: BookSide,
    pub quantity: Decimal,
    pub price: Decimal,
    /// From the gateway's answer at the time the order was sent.
    pub simulated: bool,
    pub at: Timestamp,
    pub shares: Vec<(StrategyId, Decimal)>,
}

/// An order the venue accepted, as the cell holds it until it is settled.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenOrder {
    pub order_id: String,
    pub venue: VenueId,
    pub object_id: ObjectId,
    pub side: BookSide,
    /// What was sent.
    pub quantity: Decimal,
    /// The limit it rests at: the one it was sent with, until a requote
    /// re-sends its remainder at another ([`Cell::record_replacement`]).
    pub price: Decimal,
    /// What the venue has reported traded, summed over every report.
    pub filled: Decimal,
    pub simulated: bool,
    /// The pass instant the cell decided the order on.
    pub sent_at: Timestamp,
    /// The instant the gateway was told not to release it before (ADR 0084):
    /// `sent_at` plus the leg's offset on its cycle's release schedule, and
    /// equal to `sent_at` for a net or an unequalised cycle. **The fill time
    /// is measured from here, not from `sent_at`.** Measured from the decision
    /// instant, a held leg's fill time would include its own hold, the median
    /// would grow by the offset, the next schedule would shrink it, and the
    /// equaliser would chase its own tail.
    pub release_at: Timestamp,
    /// When the cell withdraws what has not filled, for an order sent under
    /// [`PricingPolicy::RestAtMid`]. `None` for a marketable order, which
    /// either filled on acceptance or was cancelled by the venue.
    pub expires_at: Option<Timestamp>,
    /// Why the cell has finished with it, once it has: `filled` when the
    /// reports sum to the quantity sent, `expired` when the cell withdrew
    /// the remainder. `None` is an order still working at the venue — which
    /// is not a position, and not a break.
    pub closed: Option<String>,
}

impl OpenOrder {
    pub fn remaining(&self) -> Decimal {
        self.quantity - self.filled
    }
}

/// An open order and the net it was made from, for attributing its fills.
#[derive(Clone, Debug)]
struct Working {
    order: OpenOrder,
    net: NetIntent,
    /// What the region allocation committed for this order when it went out,
    /// kept on the order so an expiry returns exactly that and not a number
    /// recomputed from a different price. Zero for a cell with no allocation
    /// and for a cycle leg, whose cycle holds once for every leg.
    region_committed: Decimal,
    /// The grounds `Cell::send` resolved when the order went out, rendered as
    /// its `OrderSent` records them (ADR 0200). A replacement stands on
    /// these, and [`Cell::admit_replacement`] refuses to requote an order
    /// whose recorded grounds name no evidence: a new price with nothing
    /// behind it but the price is the order R12-GOV-6127 forbids. Set by
    /// `record_sent`, the one place a `Working` enters the set.
    grounds: Vec<String>,
    /// The sequence of this order's `OrderSent` entry, set by `record_sent`
    /// from the entry it journals, so each fill can name the decision it
    /// rests on (ADR 0454) without the ledger rebuilding it by order id.
    decision_sequence: Option<u64>,
}

/// How many orders the cell will hold open at once.
///
/// An order leaves the set when it is settled — closed and agreed with the
/// venue — so this bounds the working memory of the fill path by the number
/// of orders the venue has not finished with. At the bound the cell refuses
/// to send under the `open_orders` gate rather than sending an order it
/// could not attribute a fill on; the refusal is counted and journaled like
/// every other, so a cell that stopped for this reason says so.
pub const MAX_OPEN_ORDERS: usize = 256;

/// How many feature nodes a cell's engine will hold.
///
/// Every pass evaluates what is dirty in the engine, so the engine's size is
/// a term in the pass's cost and the memory of every series a feature keeps.
/// Features arrive with the strategies a plan names
/// ([`Cell::register_features`]) and a withdrawn strategy's features stay, so
/// without a bound a cell that ran for weeks under a churning plan would
/// grow with every instrument any plan had ever named. A registration that
/// would pass the bound is refused whole.
pub const MAX_FEATURE_NODES: usize = 1_024;

/// How a strategy's intents are priced when they reach a venue.
///
/// Stated at deployment, per strategy, and read when the net order is
/// placed — never defaulted. A strategy deployed with no policy has its
/// intents refused under the `pricing` gate, because the alternative is a
/// cell deciding on its own whether to cross a spread, and a cell that
/// crosses spreads nobody asked it to is paying for liquidity nobody
/// budgeted. Until this existed every order was a limit at the mid: an
/// order that, against a real two-sided book, rests — and, with nothing to
/// withdraw it, rests forever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingPolicy {
    /// Take the touch: a buy is sent at the best ask, a sell at the best bid,
    /// so it fills on acceptance against what rests there. The net's size
    /// is checked against the size at the touch when it is placed, and a net
    /// that would walk past the touch is refused rather than reduced — the
    /// feasibility gate's rule, applied once more at the size that actually
    /// goes out, because two feasible contributors can net to more than the
    /// touch holds.
    Marketable,
    /// Rest at the prevailing mid, and have the cell withdraw whatever has
    /// not filled once `time_to_live` has elapsed.
    ///
    /// The withdrawal is the cell's own, through [`Placer::cancel`], which is
    /// the venue's cancel path and nothing invented here; a gateway that
    /// cannot withdraw refuses to rest at all, because an order nothing can
    /// withdraw is a position the cell has promised to take at a price the
    /// market has since left. The simulated venue offers no venue-side
    /// expiry, so the cell's own clock is the only one there is.
    RestAtMid { time_to_live: Duration },
}

impl PricingPolicy {
    /// A resting policy, refusing a time to live that could not elapse.
    ///
    /// Zero would withdraw the order on the pass after it was sent, which
    /// is a marketable order that pays to rest for nothing; negative would
    /// never withdraw it. Neither is what anybody meant.
    pub fn rest_at_mid(time_to_live: Duration) -> Result<Self> {
        if time_to_live.as_nanos() <= 0 {
            return Err(Error::invalid(format!(
                "a resting order needs a positive time to live and {} nanoseconds is not one; \
                 name how long the order may rest, or price it marketable",
                time_to_live.as_nanos()
            )));
        }
        Ok(Self::RestAtMid { time_to_live })
    }

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Marketable => "marketable",
            Self::RestAtMid { .. } => "rest_at_mid",
        }
    }
}

/// A deployed strategy, the arena its plan indexes into, and the capital it
/// runs under.
///
/// The runtime is per-strategy rather than per-cell. One shared arena would
/// mean a plan compiled against one program being evaluated against another,
/// and the failure mode is not a crash: `NodeRef` is an index, so the run
/// would read whatever node happened to sit at that position and emit a signal
/// derived from a different strategy's arithmetic. Giving each deployment the
/// program it was compiled against costs a few kilobytes and removes the
/// aliasing entirely.
#[derive(Debug)]
struct Deployed {
    strategy: CompiledStrategy,
    runtime: StrategyRuntime,
    envelope: VerifiedEnvelope,
    utilisation: Utilisation,
    /// Which of the degradation table's pause rules apply to this strategy.
    /// Everything deployed through [`Cell::deploy`] is `PriceOnly`, which is
    /// true of every strategy this platform ships today: nothing at the edge
    /// consumes world events, so an ingestion or episodic loss must not pause
    /// it.
    class: StrategyClass,
    /// How this strategy's intents are priced at the venue, if the
    /// deployment said. `None` refuses every intent under `pricing`.
    pricing: Option<PricingPolicy>,
}

/// One edge cell.
#[derive(Debug)]
pub struct Cell {
    config: CellConfig,
    protocols: ProtocolRegistry,
    sequencer: Sequencer,
    /// The narrowing the journal last stated: what the latest
    /// `PolicyApplied` named, or what a later `DegradationChanged` did.
    /// Compared on every pass so a payload that ages into staleness with no
    /// successor is sealed once, at the pass that first sized under it,
    /// rather than never. Starts as the nothing-known reading, because a
    /// chain with no `PolicyApplied` in it already says exactly that.
    journaled_narrowing: Vec<String>,
    liquidity: CellLiquidity,
    features: FeatureEngine,
    deployed: BTreeMap<String, Deployed>,
    autonomy: AutonomyController,
    /// The last verified policy payload applied, if any ever was.
    ///
    /// `None` is not a neutral state: with no payload every payload-fed
    /// capability reads as unavailable and the cell sizes at its conservative
    /// floor. A cell nobody ships policy to trades small, not blind.
    policy: Option<VerifiedPolicy>,
    /// The payload `policy` replaced, kept resident so that a rollback is an
    /// assignment and not a fetch (REFLEX-065). One step deep on purpose: a
    /// history would be a menu of old, wider policies.
    previous_policy: Option<VerifiedPolicy>,
    /// The highest sequence ever applied. Replay discipline reads this and not
    /// the applied payload's own sequence, because after a rollback the
    /// applied payload is older than a sequence the centre already issued, and
    /// that issued payload must not be replayable.
    highest_policy_sequence: Option<u64>,
    /// Whether the centre has halted this cell through policy. Separate from
    /// the local kill switch on purpose: the switch clears only with an
    /// operator credential, while this clears only with a newer verified
    /// payload saying it is over. Two halts, two release disciplines, and
    /// neither can release the other.
    policy_halted: bool,
    /// Whether a venue this cell trades has a credential inside its lead
    /// window, as the last pass found it (ADR 0155 section 15). Re-read at the
    /// start of every pass from the applied payload and the pass's own `now`,
    /// so it can only disagree with the payload between passes.
    credential_halted: bool,
    /// The most recent ledger lag the node read, in records (R12-RES-10127).
    /// `None` until the node has fed one: a cell with no ledger to read has no lag
    /// to halt on, and says so by charting nothing.
    ledger_lag: Option<f64>,
    /// Whether that reading is past [`LEDGER_LAG_CEILING_RECORDS`].
    ledger_lag_halted: bool,
    /// Why the cell is held on the ledger, when it is: the lag is over the
    /// ceiling, or the node cannot say what it is (R12-RES-10127, decision 33.458).
    ledger_lag_cause: Option<LedgerLagCause>,
    /// The instant of the newest halt applied. A payload releases the policy
    /// halt only if it was issued *after* this, so a pre-halt payload still in
    /// flight cannot un-halt the cell it was racing.
    policy_halt_barrier: Option<Timestamp>,
    /// The hedge narrowing the cell last applied (ADR 0126 decision 4).
    /// Kept past its deadline so a replay of it, or of an older one, is
    /// still recognised; whether it binds is asked of its deadline at every
    /// use.
    hedge: Option<VerifiedHedge>,
    /// The second halt wire (§46.2): the reason the polled flag gave, while
    /// it is engaged. Independent of the two above in both directions — it
    /// is set only by [`Self::apply_polled_halt`], which reads a flag the
    /// node polls from a file and not a frame off the mesh, and it is
    /// released only by that flag reading absent or released; no policy
    /// payload, however new, and no operator credential on the kill switch
    /// touches it. Two wires that shared a release would share a failure.
    polled_halt: Option<String>,
    /// The fourth wire (ADR 0100 §6): the last journal-pressure reading
    /// handed to this cell. `None` is a cell built without the wire, which
    /// never reads it; a wired cell starts at
    /// `Exhausted(NeverApplied)` so that a node which forgets to feed it
    /// trades nothing rather than trading with no record. Released only by
    /// a reading that does not halt — no payload, credential or flag
    /// touches it, for the same reason the polled wire keeps its own
    /// release.
    journal_pressure: Option<JournalPressure>,
    /// The custody reading the node last handed in (ADR 0242), or `None`
    /// before one arrives or on a cell built without custody statements.
    custody: Option<Freshness>,
    /// The newest custody statement the venue sent, when the cell keeps the
    /// watch itself ([`CellConfig::with_custody_watch`]). Its reading is
    /// taken at the pass instant, so it supersedes `custody`.
    custody_watch: Option<CustodyWatch>,
    dropcopy: DropCopyReconciler,
    /// The arbitrage desk, if the composition root installed one. `None` is
    /// a cell that runs strategy programs and scans no graph, which is every
    /// cell before this field existed and every test that does not ask for
    /// one.
    desk: Option<InstalledDesk>,
    journal: Journal,
    /// Orders the venue accepted and the cell has not settled, by order id.
    /// Bounded by [`MAX_OPEN_ORDERS`]; see the constant for the refusal at
    /// the bound.
    working: BTreeMap<String, Working>,
    /// The report of a pass that failed after sending, held until the
    /// caller takes it (ADR 0209).
    failed_report: Option<WorkReport>,
    /// Every fill the order-entry channel has confirmed on an order still in
    /// `working`. This is the cell's side of reconciliation. Until this
    /// existed the cell wrote a fill here the moment the venue *accepted* an
    /// order, so an order that rested unfilled was a position the cell
    /// believed in and the venue did not — and the reconciler, doing its
    /// job, halted the cell on the first strategy that fired against a real
    /// two-sided book. Retired with its order on settlement; the journal
    /// keeps the record.
    confirmed: Vec<ConfirmedFill>,
    /// Signed quantity held per venue and instrument, from confirmed fills
    /// alone. Keyed like the crossing history — by what the cell holds books
    /// for — so it is bounded by the instrument set, and it survives
    /// settlement because a position does not stop existing when the order
    /// that built it is agreed.
    positions: BTreeMap<String, Decimal>,
    /// What each strategy holds from internal crosses, keyed by strategy,
    /// venue and instrument, and the cash each has paid or received for it,
    /// keyed by strategy. A cross is a trade between two of the cell's own
    /// strategies at the recorded mid: the buyer's lot goes up and its cash
    /// down by the notional, the seller's the other way round, and the two
    /// cash legs sum to zero because nothing left the cell. Until these
    /// existed a cross was booked — journal entry, both sides, price, size —
    /// and no position or cash balance moved, so a reader of
    /// `crossed_internally` in the chain assumed books that did not exist
    /// (traceability F7). Bounded by the deployed strategies and the
    /// instruments the cell holds books for; `positions` above stays the
    /// venue-facing aggregate and a cross moves it by exactly nothing, which
    /// is why the drop-copy reconciler never sees one.
    strategy_positions: BTreeMap<String, Decimal>,
    strategy_cash: BTreeMap<String, Decimal>,
    /// The same two seams — each fill share and each cross leg — as
    /// average-cost positions and each owner's realised P&L, which is where
    /// every `Utilisation::realised_loss` this cell holds is written from.
    /// Until it existed nothing wrote that field and no grant's drawdown
    /// limit could fire (CAPITAL-026); see [`crate::realised_loss`]. Keyed
    /// as `strategy_positions` is, so bounded by the same thing.
    realised: RealisedLedger,
    /// Every disagreement between this cell's fills and the venue's own
    /// account, kept so the centre hears about it in the state delta as well as
    /// in the journal.
    ///
    /// Bounded, like everything else that grows on a signal from outside. It
    /// can only grow while an operator keeps resuming a cell that a break has
    /// already halted, and past the bound the count is what travels: a
    /// truncation nobody can see would understate an incident.
    breaks: Vec<String>,
    breaks_omitted: u32,
    /// Regional episodes (EXPAND-009): what this cell observed at its own
    /// venues, typed, each naming the cell and region. See
    /// [`Self::episodes`] for which kinds are recorded and where.
    ///
    /// In memory only, and bounded at [`MAX_RETAINED_EPISODES`], oldest
    /// dropped first. **Not journaled**: an episode dropped from here, or
    /// held here when the process stops, is gone. The facts it summarises —
    /// the fill, the break — are in the hash-chained journal; the episode's
    /// classification of them is not.
    episodes: Vec<RegionalEpisode>,
    order_sequence: u64,
    /// The session the decision chains this cell mints are scoped to, or
    /// zero while none has been told (see [`Cell::set_chain_epoch`]).
    chain_epoch: u64,
    /// The journal sequence of the `SignalRaised` entry each strategy wrote
    /// this pass, so the order those signals netted into can name them.
    /// Cleared at the start of every pass and bounded by the deployed
    /// strategies, one slot each.
    signal_sequences: BTreeMap<String, u64>,
    /// The (strategy, instrument) lots the applied dispositions slot told
    /// this pass to unwind and that became intents, so the order carrying
    /// one names the signed instruction as its ground (R12-GOV-6127). Kept
    /// here rather than re-read from the slot, which has one reader.
    instructed_unwinds: BTreeSet<(String, String)>,
    /// Passes of [`Self::work`] so far, counting the halted ones. What a
    /// [`CrossingInterval::Passes`] window is measured in.
    pass: u64,
    /// What each instrument's crossing window has seen, oldest first, keyed
    /// by venue, instrument and representation — the same key `net` groups
    /// on. Empty forever when no interval is configured, so the per-net
    /// reading costs nothing.
    ///
    /// Bounded twice: the key set by the instruments the cell holds books
    /// for, since a net exists only for an instrument a strategy could price
    /// here; and each history by [`MAX_CROSSING_WINDOW_SAMPLES`], past which
    /// the oldest sample is dropped and the cap refuses until the window
    /// drains — see the constant for why refusing is the only honest answer.
    crossing_history: BTreeMap<String, VecDeque<CrossingSample>>,
    /// Where the cell's facts go.
    ///
    /// Given, never reached for: a cell assembled without one records into a
    /// registry nobody reads, which is what every test in the tree does. See
    /// [`crate::telemetry`] for why nothing here can block or fail the pass.
    metrics: CellMetrics,
    /// Per-venue execution-mode enablement (EXEC-020). `None` is a cell built
    /// without one, which behaves as it always did; once installed, every
    /// order must be admitted in its mode before a sequence number is spent.
    mode_gate: Option<qip_execution_engine::modes::ModeGate>,
    /// The deterministic pre-trade Risk Gate `Cell::send` evaluates every
    /// order against before a `Placer` is called (W1.9; see
    /// [`crate::risk_gate`]). `None` is a cell built without one, which sends
    /// as it always did — a composition root asserts it installed one through
    /// [`Cell::risk_gate`] rather than this field promising it.
    risk_gate: Option<crate::risk_gate::CellRiskGate>,
    /// The fencing epoch this cell places under, when it runs beside a
    /// standby (R12-REFLEX-8069; see [`crate::fencing`]). `None` is a cell
    /// with no standby, which places as it always did.
    fence: Option<crate::fencing::Fence>,
    /// The §31.1 cross-region mirrors this cell takes part in, if an
    /// operator installed any.
    ///
    /// `None` is every cell before §31.1 and is still the default. It is not
    /// a permissive default: without it `mirror_facts_for` supplies no facts
    /// for a mirror edge and `eligible_paths` refuses the cycle whole, which
    /// is what a cell that cannot say how it would execute a cross-region
    /// cycle should do.
    mirror: Option<MirrorArrangement>,
    /// The capital this cell's region may commit, if a composition root gave
    /// it a table, and every hold against it — this cell's and, when the
    /// table is shared, its siblings'.
    ///
    /// `None` is the cell as it was before B12: every strategy bounded by its
    /// own signed envelope and nothing bounding their sum. It is not a
    /// silently permissive default — [`CellMetrics::region_allocation`] writes
    /// on every pass whether one is held, so a cell running without this
    /// bound says so in its series rather than looking like one that has it.
    /// Given, never reached for, like the metric registry: a cell that chose
    /// its own amount would be deciding how much it may risk, which is the
    /// one thing ADR 0008 says it never does.
    region_allocation: Option<RegionTable>,
    /// What this cell may still say to each venue this second (§29.2).
    ///
    /// One bucket per configured venue, fixed at assembly. A venue enforces
    /// a message rate and disconnects a session that exceeds it — at a
    /// moment nobody chose, leaving resting orders the cell can then no
    /// longer withdraw. The cell runs out of budget deliberately instead,
    /// keeping [`RateLimits::withdrawal_reserve`] back so that the mass
    /// cancel below is fundable after a burst of quoting.
    budget: QuoteBudget,
    /// How long each venue has taken from this cell's send to the venue's
    /// own confirmed fill, and the spread between them (§32.1).
    ///
    /// Measured from the cell's own orders and nothing else. Read by
    /// [`Cell::admit_cycle`], which refuses a cycle whose legs would arrive
    /// too far apart to be one position.
    fill_times: FillTimes,
    /// What the cell placed and withdrew unfilled, per side of each book,
    /// over the conduct window. Read before an order is built in
    /// `place_net`; written where the venue accepts an order (`send`) and
    /// where the cell withdraws one at its time to live (`withdraw_all`).
    conduct: ConductWatch,
    /// What this cell has been told about the other regions (§36.3).
    ///
    /// [`RegionOutlook::AllLit`] is the state every cell has run in and is
    /// not a permissive default in the dangerous sense: it is what a cell
    /// whose operator has declared nothing believes, and
    /// [`CellMetrics::regions_dark`] writes it on every pass, so a cell
    /// running with no region wire at all says so on a chart rather than
    /// looking like one whose peers are all answering.
    outlook: RegionOutlook,
    /// What the region wire last declared, before the uplink's circuit is
    /// taken into account (R12-RES-10131). `outlook` is the more restrictive of
    /// this and `uplink_unreachable`.
    declared_outlook: RegionOutlook,
    /// Why the cell cannot hear the centre, when the uplink's circuit is not
    /// closed. `None` is a circuit that is, or a node with no uplink.
    uplink_unreachable: Option<String>,
    /// Cycles whose slow leg is resting at a venue while the rest of the
    /// cycle waits for it (§32.1's passive-first mechanism), by cycle id.
    ///
    /// The one piece of cell state that deliberately survives a pass. Every
    /// other thing `work` decides is committed or released before the pass
    /// ends — that is what the region-hold sweep at the top of `work`
    /// enforces — and this is the exception because the mechanism *is* the
    /// waiting. It is bounded by [`MAX_OPEN_ORDERS`] rather than by anything
    /// new: every entry holds exactly one open order, an entry whose order
    /// the cell no longer holds is removed the next time it is looked at, and
    /// a cycle already in here is refused a second admission.
    suspended: BTreeMap<String, SuspendedCycle>,
    /// The venues this cell must be shown an account of before it forms
    /// another order (§36.3), if a composition root armed the discipline.
    ///
    /// `None` is a cell that is not resuming from anything. Only a
    /// composition root can arm it, because only the composition root knows
    /// whether this process is a restart — see [`crate::resume`].
    resume: Option<ResumeDiscipline>,
    /// The custody each configured venue last stated, as journaled (ADR
    /// 0494): its holdings and the cash units it left out. A statement equal
    /// to the last one is not journaled again. Bounded by the configured
    /// venue list, because a statement for any other venue is refused.
    custody_stated: BTreeMap<VenueId, (BTreeMap<String, Decimal>, BTreeSet<String>)>,
    /// When each venue's feed was last heard, on this cell's own clock.
    ///
    /// Written by [`Cell::on_bytes`] and [`Cell::feed_heartbeat`] and by
    /// nothing else. A venue absent here has never been heard and is not
    /// judged silent: a book handed over by [`Cell::track`] with no feed
    /// behind it has no silence to measure, and the gates that already
    /// judge a book — presence, staleness, a usable mid — are the ones that
    /// apply to it.
    feed_heard: BTreeMap<VenueId, Timestamp>,
    /// Armed by [`Cell::on_bytes_normalized`] for one call and filled by
    /// [`Cell::on_bytes`] with the messages its decoder produced; `None`
    /// otherwise, so the hot path copies nothing unless a capture asked.
    /// One frame at most, taken before the call returns: bounded.
    normalized_capture: Option<Vec<MarketMessage>>,
    /// The largest signed lead, per venue, its last batch stamped: venue time
    /// minus the cell's receive instant (positive when the venue clock runs
    /// ahead, negative when it trails, so the cell's own clock runs ahead).
    /// A venue is skewed while the magnitude of its entry exceeds
    /// [`CellConfig::max_clock_skew`]; one with no entry has never been
    /// measured, which the clock row reads as unknown and not as healthy.
    clock_lead: BTreeMap<VenueId, Duration>,
    /// The venues currently journaled as silent, the instant each was last
    /// heard, and the journal sequence of the `FeedSilent` entry — so the
    /// incident is recorded once, not once per pass, the reconciliation
    /// entry can name where the blind interval began, and a hedge the
    /// silence prompts can cite the entry it answers (ADR 0200).
    feed_silent: BTreeMap<VenueId, (Timestamp, u64)>,
    /// The cycles being unwound right now, each with the journal sequence of
    /// the refusal that broke it (ADR 0200). Filled by `break_cycle` for the
    /// length of one `unwind_cycle` call and emptied after it, so an offset
    /// can cite the break it answers and nothing else can cite one.
    unwinding_breaks: BTreeMap<String, u64>,
    /// The journal sequence of the `SignalRaised` entry the desk wrote for each
    /// book-found arbitrage cycle it admitted, by cycle id (R12-GOV-6127, decision
    /// 33.401). The anchor a cycle's opening legs cite. Kept across passes because a
    /// resting leg completes on a later pass, and bounded by
    /// [`MAX_CYCLE_SIGNALS`] so an anchor table cannot grow without limit.
    cycle_signals: BTreeMap<String, u64>,
    /// The silent venues the feed-loss playbook has already acted on, so a
    /// silence is hedged once and a venue heard again can be hedged on its
    /// next silence.
    feed_loss_handled: BTreeSet<VenueId>,
    /// What each venue has done with the orders sent to it, when the
    /// composition root armed the quarantine. `None` records nothing.
    venue_health: Option<HealthTracker>,
    /// What each input this cell reads does to its size as it ages or is
    /// lost, validated at assembly so no input goes without one
    /// (R12-RES-8026). The pass reads the clock row's multiplier from it.
    degradation: crate::degradation::DegradationEnvelope,
    /// The venues currently journaled as quarantined, and until when — the
    /// same once-only bookkeeping as `feed_silent`.
    quarantined: BTreeMap<VenueId, Timestamp>,
    /// The streams holding messages behind a sequence gap, and the venue
    /// each belongs to. A book at such a venue cannot be declared whole:
    /// what is held may still be released into it, or abandoned over it.
    /// Failed venues at which the cell has already said it cannot withdraw
    /// what rests there, so it says so once per failure.
    unwithdrawable: BTreeSet<VenueId>,
    open_gaps: BTreeMap<String, VenueId>,
    /// When each discarded book was discarded, keyed like the books are —
    /// the start of the interval `BookResynchronised` closes.
    unreliable_since: BTreeMap<(String, String), Timestamp>,
    /// Funding rates and borrow availability for instruments (REFLEX-021).
    /// Updated each pass and exposed to the feasibility gate.
    funding: crate::funding::FundingState,
}

/// A book the cell will not price from until the feed handler rebuilds it
/// with [`Cell::apply_snapshot`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotRequest {
    pub venue: VenueId,
    pub object_id: ObjectId,
    /// Why the book was discarded, as the book itself records it.
    pub reason: String,
}

/// How many reconciliation breaks a cell keeps for reporting.
const MAX_RETAINED_BREAKS: usize = 32;

/// How many regional episodes a cell keeps (EXPAND-009). A cell under load
/// observes without end, and an unbounded working set is what the data
/// rules forbid; the oldest is dropped first.
pub const MAX_RETAINED_EPISODES: usize = 128;

/// How long after its release an order may take to complete before the cell
/// records a `LatencySpike` episode. A house default, not a calibrated
/// figure: the blueprint names latency episodes without saying what a spike
/// is, and no per-venue expectation is used yet.
pub const LATENCY_SPIKE_THRESHOLD: Duration = Duration::from_millis(100);

impl Cell {
    /// Assemble a cell.
    ///
    /// The autonomy ceiling is paper trading and there is no constructor that
    /// takes another. A cell cannot raise its own ceiling; a live-capable cell
    /// is a differently-assembled deployment the central plane signs off, and
    /// the absence of that constructor here is what makes the claim true
    /// rather than merely intended.
    ///
    /// The `Result` is now earned. [`CellConfig::validate`] is the check this
    /// signature always advertised and, until it was added, did not perform:
    /// the body was one `Ok(Self { .. })` and the configuration was moved in
    /// unexamined, so no input could make assembly refuse.
    pub fn new(config: CellConfig, features: FeatureEngine) -> Result<Self> {
        config.validate()?;
        // Before anything is built from the configuration: a cell that reads
        // an input whose loss nobody decided is refused here, by name, not
        // discovered at the pass where that input first goes quiet.
        let degradation = crate::degradation::DegradationEnvelope::for_cell(&config)?;
        // Both are built from the validated venue list, so the bucket set
        // and the fill-time history are exactly the venues this cell may
        // reach: neither can be grown by an admission naming a venue the
        // cell was never configured for, which would be an unbounded label
        // as well as a venue with a fresh full budget every time its name
        // changed.
        let budget = QuoteBudget::per_venue(
            config.quote_limits,
            &config.venues,
            &config.venue_quote_limits,
        );
        let fill_times = FillTimes::new(config.dispersion, &config.venues);
        let journal_pressure = config
            .journal_wire
            .then_some(JournalPressure::Exhausted(Exhaustion::NeverApplied));
        let venue_health = config.venue_health.map(HealthTracker::new).transpose()?;
        Ok(Self {
            protocols: ProtocolRegistry::new(),
            sequencer: Sequencer::new(ReorderPolicy::default()),
            journaled_narrowing: narrowed_names(&Self::narrowing_of(
                None,
                journal_pressure,
                Timestamp::from_secs(0),
            )),
            liquidity: CellLiquidity::new(),
            features,
            deployed: BTreeMap::new(),
            autonomy: AutonomyController::new(),
            policy: None,
            previous_policy: None,
            highest_policy_sequence: None,
            policy_halted: false,
            credential_halted: false,
            ledger_lag: None,
            ledger_lag_halted: false,
            ledger_lag_cause: None,
            policy_halt_barrier: None,
            hedge: None,
            polled_halt: None,
            journal_pressure,
            custody: None,
            custody_watch: config
                .custody_statement_period
                .and_then(|period| CustodyWatch::new(period).ok()),
            dropcopy: DropCopyReconciler::new(),
            desk: None,
            journal: if config.journal_trimmed_on_ship {
                Journal::trimmed_on_ship()
            } else {
                Journal::new()
            },
            working: BTreeMap::new(),
            failed_report: None,
            confirmed: Vec::new(),
            positions: BTreeMap::new(),
            strategy_positions: BTreeMap::new(),
            strategy_cash: BTreeMap::new(),
            realised: RealisedLedger::default(),
            breaks: Vec::new(),
            breaks_omitted: 0,
            episodes: Vec::new(),
            order_sequence: 0,
            chain_epoch: 0,
            signal_sequences: BTreeMap::new(),
            instructed_unwinds: BTreeSet::new(),
            pass: 0,
            crossing_history: BTreeMap::new(),
            metrics: CellMetrics::silent(),
            mode_gate: None,
            risk_gate: None,
            fence: None,
            mirror: None,
            region_allocation: None,
            budget,
            fill_times,
            conduct: ConductWatch::new(config.conduct.clone()),
            suspended: BTreeMap::new(),
            outlook: RegionOutlook::AllLit,
            declared_outlook: RegionOutlook::AllLit,
            uplink_unreachable: None,
            resume: None,
            custody_stated: BTreeMap::new(),
            feed_heard: BTreeMap::new(),
            normalized_capture: None,
            clock_lead: BTreeMap::new(),
            feed_silent: BTreeMap::new(),
            unwinding_breaks: BTreeMap::new(),
            cycle_signals: BTreeMap::new(),
            feed_loss_handled: BTreeSet::new(),
            venue_health,
            degradation,
            quarantined: BTreeMap::new(),
            unwithdrawable: BTreeSet::new(),
            open_gaps: BTreeMap::new(),
            unreliable_since: BTreeMap::new(),
            funding: crate::funding::FundingState::new(),
            config,
        })
    }

    pub fn config(&self) -> &CellConfig {
        &self.config
    }

    /// The degradation envelope this cell was assembled with: one row per
    /// input it reads, each with a freshness bound and its stale and
    /// unavailable multipliers.
    pub fn degradation_envelope(&self) -> &crate::degradation::DegradationEnvelope {
        &self.degradation
    }

    /// Get access to the funding state for inspection.
    pub fn funding_state(&self) -> &crate::funding::FundingState {
        &self.funding
    }

    /// Update funding rate for an instrument.
    pub fn set_funding_rate(&mut self, instrument: String, rate: crate::funding::FundingRate) {
        self.funding.set_funding_rate(instrument, rate);
    }

    /// Update borrow availability for an instrument.
    pub fn set_borrow_availability(
        &mut self,
        instrument: String,
        availability: crate::funding::BorrowAvailability,
    ) {
        self.funding
            .set_borrow_availability(instrument, availability);
    }

    /// Record into the composition root's registry rather than the silent one
    /// this cell was built with.
    ///
    /// Called once, in `qip-edge-node`, with the handle taken from the
    /// telemetry before it is used anywhere else — exactly as `qip-fastbrain`
    /// and `qip-deepbrain` install theirs. Taking a second registry here would
    /// produce a scrape surface that answers empty forever while the cell
    /// records diligently into one nothing can reach, which is the defect this
    /// seam exists to close rebuilt one level up.
    ///
    /// The halt gauge is written immediately so a cell that starts halted, and
    /// is scraped before its first pass, does not read as running.
    #[must_use]
    pub fn with_metrics(mut self, metrics: std::sync::Arc<qip_observability::Metrics>) -> Self {
        self.metrics = CellMetrics::new(metrics, &self.config.cell_id, &self.config.region);
        self.record_halt();
        // Both §36.3 gauges, for the reason the halt gauge is written here: a
        // cell assembled against a dark region, or armed to reconcile before
        // it resumes, and scraped before its first pass must not read as a
        // cell with neither.
        self.record_dark_regions();
        self.record_awaiting_reconciliation();
        self
    }

    /// Require every order to be admitted by `gate` in its execution mode
    /// (EXEC-020): a netted strategy order is `OrderTaking`, an arbitrage leg
    /// is `Routing`. A builder, so a cell without one is unchanged; with one,
    /// a mode nobody recorded legal and operational support for is refused at
    /// `Cell::send` before an order number is spent.
    #[must_use]
    pub fn with_mode_gate(mut self, gate: qip_execution_engine::modes::ModeGate) -> Self {
        self.mode_gate = Some(gate);
        self
    }

    /// The installed mode gate, if any, so a composition root's wiring can be
    /// asserted rather than trusted.
    pub fn mode_gate(&self) -> Option<&qip_execution_engine::modes::ModeGate> {
        self.mode_gate.as_ref()
    }

    /// Require every order this cell sends to pass `gate` — the same
    /// `PreTradeChecker` the desk runs, over the cell's own book — at the one
    /// seam a `Placer` is called. Contraction only: the gate can refuse an
    /// order the cell would otherwise have sent, and can admit nothing the
    /// cell's other gates refused, because it runs after them.
    pub fn with_risk_gate(mut self, gate: crate::risk_gate::CellRiskGate) -> Self {
        self.risk_gate = Some(gate);
        self
    }

    /// The installed Risk Gate, if any, so a composition root's wiring can be
    /// asserted rather than trusted.
    pub fn risk_gate(&self) -> Option<&crate::risk_gate::CellRiskGate> {
        self.risk_gate.as_ref()
    }

    /// Place only under the fencing epoch `fence` admits. Contraction only:
    /// the fence can refuse an order the cell would otherwise have sent and
    /// admits nothing another gate refused. See [`crate::fencing`] for why
    /// the check sits here rather than in whatever keeps the lease.
    pub fn with_fence(mut self, fence: crate::fencing::Fence) -> Self {
        self.fence = Some(fence);
        self
    }

    /// [`Self::with_fence`] on a cell already assembled.
    pub fn install_fence(&mut self, fence: crate::fencing::Fence) {
        self.fence = Some(fence);
    }

    /// The installed fence, if any.
    pub fn fence(&self) -> Option<&crate::fencing::Fence> {
        self.fence.as_ref()
    }

    /// Bound everything this cell commits by one amount.
    ///
    /// A builder rather than a [`CellConfig`] field, so a cell assembled
    /// without one keeps compiling and behaves exactly as it did. The bound
    /// can only ever narrow a deployment: a hold is taken *in addition to*
    /// the per-strategy envelope check that already ran, never instead of it.
    ///
    /// See [`crate::reservation`] for what this is and is not — in particular
    /// that the amount is an operator's, not a signed grant from the centre.
    pub fn with_region_allocation(self, amount: Decimal) -> Result<Self> {
        Ok(self.with_region_table(RegionTable::new(amount)?))
    }

    /// Bound everything this cell commits by a share the centre has yet to
    /// name, under an operator's ceiling (ADR 0039).
    ///
    /// The table opens funding nothing: every hold is refused under
    /// `region_reservation` until a verified policy payload's grant manifest
    /// names grants this cell holds, at which point [`Self::apply_policy`]
    /// re-bases the table to their gross. `ceiling` is the most the table
    /// will ever be bounded to whatever the centre names — the operator's
    /// backstop, which can only narrow. Contrast [`Self::with_region_allocation`],
    /// which funds the cell at the operator's number from the start: that is
    /// the number nothing at the centre ever checked against a region's
    /// grant, and two such cells under one grant could together spend it
    /// twice.
    pub fn with_unfunded_region(self, ceiling: Decimal) -> Result<Self> {
        Ok(self.with_region_table(RegionTable::unfunded(ceiling)?))
    }

    /// Hold against a table this cell shares with every other cell of its
    /// region — the blueprint's per-region reservation table (§26/§33).
    ///
    /// The root opens one [`RegionTable`] per region and hands a clone to
    /// each cell it assembles there, so a second cell's proposal is refused
    /// against the balance the first cell spent without either asking the
    /// centre. Holds are filed under this cell's id, so two cells running the
    /// same strategy on the same pass number do not collide, and one cell's
    /// pass-scoped sweep cannot return a hold its sibling is mid-pass on.
    #[must_use]
    pub fn with_region_table(mut self, table: RegionTable) -> Self {
        self.region_allocation = Some(table);
        self
    }

    /// What the region allocation has left, or `None` if this cell holds no
    /// allocation. The two are different facts and a zero would conflate them.
    pub fn region_allocation_free(&self) -> Option<Decimal> {
        self.region_allocation.as_ref().map(RegionTable::free)
    }

    /// Install a venue's settlement terms into a cell that is already
    /// running (§56.2 rule 21).
    ///
    /// What a composition root needs where the fact arrives with the seam
    /// that knows it rather than with the configuration: `qip-edge-node`
    /// binds the simulator's feed to the cell after assembly, and it is the
    /// simulator — not the operator — that knows its proceeds are credited
    /// on the fill. Refused for a venue this cell was not configured for:
    /// terms for a venue the cell cannot reach are a wiring error at a
    /// runtime seam, where the same entry in [`CellConfig::with_settlement`]
    /// is merely inert. Terms already held for the venue are replaced, and
    /// the replacement is journaled so a reader can see when the calendar
    /// a cycle was judged against changed.
    pub fn install_settlement(&mut self, venue: &VenueId, terms: SettlementTerms) -> Result<()> {
        if !self.config.venues.iter().any(|known| known == venue) {
            return Err(Error::invalid(format!(
                "cell {} is not configured for venue {}, so it has no leg there to project \
                 settlement for; name the venue in the cell's venue list before giving it terms",
                self.config.cell_id,
                venue.as_str()
            )));
        }
        self.config
            .settlement
            .insert(venue.as_str().to_string(), terms);
        Ok(())
    }

    /// Install the arbitrage desk this cell scans with.
    ///
    /// A builder rather than a constructor argument, like [`Self::with_metrics`],
    /// so [`Self::new`] stays the one way to assemble a cell and stays
    /// paper-only. Refused when the desk's envelope names another cell, or
    /// when its graph reaches a venue this cell may not: a cycle is priced
    /// against the cell's own books, and a venue absent from the cell's list
    /// has no book here to price against and no gateway here to send to.
    pub fn with_arbitrage(mut self, desk: ArbitrageDesk) -> Result<Self> {
        self.install_arbitrage(desk)?;
        Ok(self)
    }

    /// Install the desk into a cell that is already running.
    ///
    /// What a composition root needs, because the desk's two inputs arrive
    /// after the cell is assembled: the whitelist rides a policy payload and
    /// the desk's capital rides a grant, and neither is known at start-up.
    /// The same refusals as [`Self::with_arbitrage`], plus one: a cell that
    /// already holds a desk refuses a second, because replacing one would
    /// discard the utilisation the first has spent and hand the strategy its
    /// gross limit again.
    pub fn install_arbitrage(&mut self, desk: ArbitrageDesk) -> Result<()> {
        if self.desk.is_some() {
            return Err(Error::denied(
                "this cell already holds an arbitrage desk; a second would reset the capital \
                 the first has committed",
            ));
        }
        if desk.envelope().cell() != self.config.cell_id {
            return Err(Error::denied(format!(
                "an envelope for cell {} cannot fund the arbitrage desk at {}",
                desk.envelope().cell(),
                self.config.cell_id
            )));
        }
        for edge in desk.graph().edges() {
            for venue in [&edge.from.venue, &edge.to.venue] {
                if !self.config.venues.contains(venue) {
                    return Err(Error::denied(format!(
                        "conversion {} reaches {}, which this cell may not trade; a cycle \
                         through a venue the cell holds no book for cannot be priced here",
                        edge.label(),
                        venue.as_str()
                    )));
                }
            }
        }
        // §30.2's path router, built from what the cell already knows and
        // nothing else (ADR 0068): its own region, and the venues it may
        // trade. Built *before* the desk is stored, so a router that cannot
        // be built stops the desk installing rather than leaving a cell that
        // scans cycles it can never classify. That is the pairing
        // `path_router`'s own comment names, and it is the only place either
        // field is written.
        //
        // Two refusals travel out of here that did not before, and both are
        // configuration errors rather than market facts. `RegionId::new`
        // refuses a region id with surrounding whitespace — `CellConfig`'s
        // own check is `trim().is_empty()`, which admits `" us-east "`, and
        // two ids differing by a space are two regions to a mirror edge, so
        // the router will not normalise one away. `VenueRegions::all_in`
        // refuses an empty venue list, which `CellConfig::validate` already
        // rejects, so it is the belt to that braces.
        //
        // `RepresentationClasses::new()` is deliberately empty, and **§30.2's
        // rows 7 and 8 are therefore unreachable from a cell — but one layer
        // earlier than this**, which is the thing to get right before anybody
        // reads the empty map as the gate. `ArbitrageDesk::new` already
        // refuses a graph holding any synthetic edge outright: the cell has no
        // book to re-quote a synthetic from, so a cycle through one would be
        // priced on a template rate nobody observed. No desk a cell can hold
        // reaches a synthetic, so no composition this router sees carries a
        // basis or an equivalence edge.
        //
        // The empty map is therefore the second of two refusals, not the
        // first, and it is still worth supplying empty: if the desk ever
        // learns to price a synthetic, the router refuses it until somebody
        // states whether it is a basis or an equivalence, rather than routing
        // an options structure under a carry check. A default here would be
        // the guess ADR 0068 exists to refuse. See `mirror_facts_for` for
        // what rows 3 to 6 now need instead.
        //
        // **The region map is no longer every venue in the cell's own
        // region** (§31.1). It still starts that way — `VenueRegions::all_in`
        // is kept precisely for its refusal of an empty venue list, which is
        // the belt to `CellConfig::validate`'s braces — and then each venue
        // the operator annotated is moved to the region they named. The
        // annotation is checked against `self.config.venues` first, and that
        // check is the one thing standing between "this venue is abroad" and
        // "this venue exists": a `venue_regions` entry naming a venue the
        // cell may not trade is refused here rather than silently placing a
        // venue the cell has no book for. `CellConfig::with_venue_in_region`
        // cannot produce one, but the field is `pub` and the builder is
        // skippable, so the runtime check is not redundant with it.
        let home = RegionId::new(self.config.region.as_str())?;
        let mut regions = VenueRegions::all_in(home, &self.config.venues)?;
        for (venue, region) in &self.config.venue_regions {
            let venue = VenueId::new(venue.as_str());
            if !self.config.venues.contains(&venue) {
                return Err(Error::denied(format!(
                    "venue {} is placed in region {region} and is not one this cell may trade; \
                     a region annotation says where a venue is and never that the cell may \
                     reach it, so add it to QIP_VENUES deliberately or remove the annotation",
                    venue.as_str()
                )));
            }
            regions = regions.with(venue, RegionId::new(region.as_str())?);
        }
        let router = CycleRouter::new(PathPolicy::default(), regions, RepresentationClasses::new());
        self.desk = Some(InstalledDesk { desk, router });
        Ok(())
    }

    /// Install the §31.1 mirror arrangement this cell takes part in.
    ///
    /// Refused twice over rather than replaced: a second arrangement would
    /// move a band under a cycle already priced against the first, and an
    /// arrangement naming a round trip to the cell's own region describes a
    /// mirror edge that cannot exist — `CompositionEdge::new` refuses a
    /// mirror whose ends share a region, so the entry could only ever be
    /// looked up by a lookup that never happens.
    pub fn install_mirror(&mut self, arrangement: MirrorArrangement) -> Result<()> {
        if self.mirror.is_some() {
            return Err(Error::denied(
                "this cell already holds a mirror arrangement; a second would move a band under \
                 a cycle already gated against the first",
            ));
        }
        if arrangement.is_empty() {
            return Err(Error::invalid(
                "a mirror arrangement naming no instrument gates nothing and would leave every \
                 cross-region cycle refused for a missing band; name the instruments this \
                 region mirrors, or install no arrangement at all",
            ));
        }
        if arrangement.round_trip(self.config.region.as_str()).is_ok() {
            return Err(Error::denied(format!(
                "a round trip to this cell's own region {} was recorded; a mirror edge is one \
                 asset in two regions and the router refuses one whose ends share a region, so \
                 that measurement could never be read",
                self.config.region
            )));
        }
        self.mirror = Some(arrangement);
        Ok(())
    }

    /// The mirror arrangement, if one is installed.
    pub const fn mirror(&self) -> Option<&MirrorArrangement> {
        self.mirror.as_ref()
    }

    // --- §36.3: a region that has gone dark ---------------------------------

    /// Apply what the cell has been told about the other regions.
    ///
    /// Handed a reading, exactly as [`Self::apply_polled_halt`] is: the cell
    /// reads no file and opens no socket, so the same seam is driven by a
    /// test with nothing mounted anywhere. A cell cannot work this out for
    /// itself — the venues in another region answer whether or not the cell
    /// that trades them is alive — and a cell that inferred a peer's death
    /// from its own sessions would be publishing a claim about a process it
    /// has never spoken to.
    ///
    /// Idempotent: a reading identical to the one in force is no event, so
    /// polling this every pass writes one chain entry per change rather than
    /// one per pass.
    pub fn apply_region_outlook(&mut self, outlook: RegionOutlook, now: Timestamp) {
        self.declared_outlook = outlook;
        self.settle_outlook(now);
    }

    /// Tell the cell whether it can hear the centre (R12-RES-10131, §36.3):
    /// `Some(reason)` while the uplink's circuit to the central plane is not
    /// closed, `None` once it is.
    ///
    /// A cell that cannot hear the centre cannot tell a region that is lit from
    /// one it has stopped hearing about, which is what
    /// [`RegionOutlook::Unreadable`] says, so the outlook the cell acts on is that
    /// reading while this is `Some`, whatever the wire declared. The wire's own
    /// declaration is kept beside it and is the outlook again the moment the
    /// circuit closes, which is why this is a second input and not a write to
    /// the first: written to the same slot, the wire's poller and the circuit
    /// would overwrite each other every turn and the journal would record both.
    pub fn apply_uplink_circuit(&mut self, unreachable: Option<String>, now: Timestamp) {
        self.uplink_unreachable = unreachable;
        self.settle_outlook(now);
    }

    /// Recompute the outlook the cell acts on from the wire's declaration and the
    /// uplink, journaling a change and only a change.
    fn settle_outlook(&mut self, now: Timestamp) {
        let outlook = match &self.uplink_unreachable {
            Some(reason) => RegionOutlook::Unreadable(reason.clone()),
            None => self.declared_outlook.clone(),
        };
        if outlook != self.outlook {
            self.journal.record(
                Decision::RegionOutlookChanged {
                    source: outlook.source().map_or_else(
                        || "all_lit".to_string(),
                        |source| source.as_str().to_string(),
                    ),
                    regions: outlook.named(),
                    detail: outlook.describe(),
                },
                now,
            );
            self.outlook = outlook;
        }
        self.record_dark_regions();
    }

    /// What the cell has been told about the other regions.
    pub const fn region_outlook(&self) -> &RegionOutlook {
        &self.outlook
    }

    /// Whether `region` is dark to this cell.
    ///
    /// A cell is never dark to itself, whatever the reading says: it is the
    /// process asking, and a cell that read itself as dark would suspend the
    /// local half of §36.3's "everything else" column too.
    pub fn is_region_dark(&self, region: &str) -> bool {
        self.outlook.is_dark(region, &self.config.region)
    }

    /// How many of the regions this cell's own venue map places abroad are
    /// dark, which is how many regions its mirrors are suspended into.
    ///
    /// Counted over the venue map rather than over the reading, so the
    /// number says what it costs this cell. A reading naming six regions
    /// this cell has no venue in suspends nothing here, and a gauge carrying
    /// the six would have an operator hunting for mirrors that never
    /// existed.
    fn dark_foreign_regions(&self) -> usize {
        let home = self.config.region.as_str();
        self.config
            .venue_regions
            .values()
            .filter(|region| region.as_str() != home)
            .collect::<std::collections::BTreeSet<&String>>()
            .into_iter()
            .filter(|region| self.is_region_dark(region))
            .count()
    }

    fn record_dark_regions(&self) {
        self.metrics
            .regions_dark(self.outlook.source(), self.dark_foreign_regions());
    }

    // --- §36.3: reconciling against every venue before resuming --------------

    /// Refuse to form an order until every venue has been reconciled against.
    ///
    /// Armed by the composition root when it finds evidence that this
    /// process is a restart of a cell that ran before — the node reads that
    /// from its own journal store. It is not armed by the cell, and
    /// [`crate::resume`] says why: a cell that armed itself on every start
    /// would wait for ever on the first start of a node that has never sent
    /// anything, which is a gate that cannot open rather than a control that
    /// fires.
    ///
    /// Refuses a second arming rather than resetting the first. A cell that
    /// silently re-armed would throw away the venues that had already
    /// answered, and an operator watching the pending list would see it grow
    /// back for no reason they could name.
    pub fn require_reconciliation_before_resuming(
        &mut self,
        reason: impl Into<String>,
        now: Timestamp,
    ) -> Result<()> {
        if let Some(existing) = &self.resume {
            return Err(Error::denied(format!(
                "this cell is already reconciling before it resumes ({}), with {} venue(s) still \
                 to answer; a second arming would discard the accounts already agreed",
                existing.reason(),
                existing.pending().len()
            )));
        }
        let discipline = ResumeDiscipline::new(reason, self.config.venues.iter().cloned())?;
        self.journal.record(
            Decision::ReconciliationRequired {
                reason: discipline.reason().to_string(),
                venues: discipline.pending(),
            },
            now,
        );
        self.resume = Some(discipline);
        self.record_awaiting_reconciliation();
        Ok(())
    }

    /// Journal what a configured venue states it holds for this cell, as
    /// that venue's custody statement on the cell's own chain (ADR 0130
    /// decision 4, ADR 0494; R12-LEDGER-10185).
    ///
    /// The entry's chain position is the statement's: every fill the cell
    /// journaled before it is in the venue's figure, and `qip-ledgerd`
    /// compares the two when it applies the entry. Journaled only when the
    /// venue's statement differs from the last one journaled for it — every
    /// fill moves the venue's holdings, so every fill is followed by a
    /// statement that covers it, and a quiet cell does not grow its chain by
    /// a statement per pass. Answers the sequence journaled, or `None` when
    /// nothing moved.
    ///
    /// A venue with no statement journaled yet that names no holding has not
    /// moved either: holding nothing is where every chain starts. Journaling
    /// it put a P1 outcome on a pass the capital gate had refused outright,
    /// which `vertical_slice_cell_ledger` forbids — a refused pass books
    /// nothing. Only the first statement is read this way: a venue that
    /// stated a holding and now states none has moved, and that is journaled.
    /// The cost is stated in ADR 0494 decision 2: a restarted cell's fresh
    /// venue is compared at its first statement naming a holding, not at its
    /// first pass.
    ///
    /// Always `simulated: true`, and there is no argument that says
    /// otherwise: a cell is paper by construction, and a custody statement
    /// it journals is a simulated venue's. Refuses a venue the cell was not
    /// configured with, and a unit stated both as a holding and as cash.
    pub fn record_custody_statement(
        &mut self,
        venue: &VenueId,
        holdings: BTreeMap<String, Decimal>,
        cash_units: BTreeSet<String>,
        now: Timestamp,
    ) -> Result<Option<u64>> {
        if !self.config.venues.contains(venue) {
            return Err(Error::invalid(format!(
                "{} is not a venue this cell trades at, so it holds nothing there to state; a \
                 custody statement names one of the cell's configured venues",
                venue.as_str()
            )));
        }
        if let Some(unit) = holdings.keys().find(|unit| cash_units.contains(*unit)) {
            return Err(Error::invalid(format!(
                "{unit} is stated both as a holding and as a cash unit of {}'s custody \
                 statement; one unit is compared or left out, not both",
                venue.as_str()
            )));
        }
        let stated = (holdings, cash_units);
        let unmoved = match self.custody_stated.get(venue) {
            Some(last) => last == &stated,
            None => stated.0.is_empty(),
        };
        if unmoved {
            return Ok(None);
        }
        let entry = self.journal.record(
            Decision::CustodyStatement {
                venue: venue.as_str().to_string(),
                holdings: stated
                    .0
                    .iter()
                    .map(|(unit, quantity)| (unit.clone(), quantity.to_string()))
                    .collect(),
                cash_units: stated.1.iter().cloned().collect(),
                simulated: true,
            },
            now,
        );
        let sequence = entry.sequence;
        self.custody_stated.insert(venue.clone(), stated);
        Ok(Some(sequence))
    }

    /// Journal one rebalancing task a closed peer epoch raised
    /// (R12-CAPITAL-5067, ADR 0154 decision 6), answering its sequence.
    ///
    /// The node is the caller: it reads the tasks from the peer link's port
    /// and hands each one here, field by field, because a reflex crate may
    /// not name the peer link's types (MESH-013). Refuses a task with no
    /// place, no opportunity or no drift rather than journaling it: a task
    /// that names nothing to rebalance is a caller bug, and an entry that
    /// recorded it would read as drift nobody can find.
    pub fn record_rebalance_task(
        &mut self,
        place: &str,
        amount: Decimal,
        opportunity: &str,
        epoch_sequence: u64,
        now: Timestamp,
    ) -> Result<u64> {
        if place.trim().is_empty() || opportunity.trim().is_empty() {
            return Err(Error::invalid(format!(
                "a rebalancing task names its place and its opportunity; got place {place:?} and \
                 opportunity {opportunity:?} from epoch {epoch_sequence}, and it was not journaled"
            )));
        }
        if amount.is_zero() {
            return Err(Error::invalid(format!(
                "a rebalancing task for {place} carries no drift; a place holding its target \
                 needs no task, and it was not journaled"
            )));
        }
        let entry = self.journal.record(
            Decision::RebalanceTaskRaised {
                place: place.to_string(),
                amount: amount.to_string(),
                opportunity: opportunity.to_string(),
                epoch_sequence,
            },
            now,
        );
        Ok(entry.sequence)
    }

    /// The discipline in force, if the cell is still reconciling.
    pub const fn awaiting_reconciliation(&self) -> Option<&ResumeDiscipline> {
        self.resume.as_ref()
    }

    /// Compare one venue's own account of what it holds open for this cell
    /// against the cell's record, and clear that venue if the two agree.
    ///
    /// The only thing that clears a venue. Nothing the cell computes about
    /// itself can: a cell that cleared its own gate would be asserting the
    /// very fact it was asked to prove.
    ///
    /// A disagreement is a reconciliation break, which halts the cell and is
    /// never auto-corrected — §36.3's own row for a break, and §48's "human
    /// investigation". That is the failure this whole discipline exists to
    /// find: a restarted process rebuilds its books from the feed and its
    /// journal from genesis, so an order the dead process left resting is
    /// one nothing in this platform can see, withdraw or attribute a fill
    /// on, and the ordinary reconciler cannot find it because the cell's
    /// side of that comparison is empty and agreeing with nothing reads as
    /// agreement.
    ///
    /// Refused outside the resume window rather than compared anyway: the
    /// working set moves within a pass — an order sent, a fill booked — and
    /// a comparison against a venue's account taken at some other instant
    /// would halt a healthy cell on a difference that is just the clock.
    pub fn observe_venue_account(&mut self, account: VenueAccount, now: Timestamp) -> Result<()> {
        let Some(discipline) = self.resume.as_ref() else {
            return Err(Error::denied(format!(
                "this cell is not reconciling before it resumes, so an account from {} would be \
                 compared against a working set this pass is still changing; arm the discipline \
                 first, or reconcile through the drop-copy channel",
                account.venue().as_str()
            )));
        };
        if !self.config.venues.contains(account.venue()) {
            return Err(Error::invalid(format!(
                "{} is not a venue this cell was configured for, so an account from it says \
                 nothing about what this cell left open; supply an account for one of the {} \
                 venues in the cell's own list",
                account.venue().as_str(),
                self.config.venues.len()
            )));
        }
        let awaited = discipline.awaits(account.venue());
        let mine: BTreeMap<String, Decimal> = self
            .working
            .iter()
            .filter(|(_, working)| {
                working.order.closed.is_none() && &working.order.venue == account.venue()
            })
            .map(|(order_id, working)| (order_id.clone(), working.order.remaining()))
            .collect();
        let venue = account.venue().as_str().to_string();
        let mut findings: Vec<String> = Vec::new();
        for (order_id, remaining) in account.open() {
            match mine.get(order_id) {
                None => findings.push(format!(
                    "{venue} is holding order {order_id} open for {remaining} and this cell has \
                     no record of sending it; a restarted cell can neither withdraw it nor \
                     attribute a fill on it"
                )),
                Some(ours) if ours != remaining => findings.push(format!(
                    "{venue} says order {order_id} has {remaining} open and this cell says {ours}"
                )),
                Some(_) => {}
            }
        }
        for (order_id, ours) in &mine {
            if !account.open().contains_key(order_id) {
                findings.push(format!(
                    "this cell holds order {order_id} open for {ours} at {venue} and the venue's \
                     account does not name it"
                ));
            }
        }
        if account.quotes() > 0 {
            // §48 asks for "resting orders and quotes". The cell keeps no
            // quote inventory of its own, so any quote the venue holds live
            // for it is exposure with no owner in this process — the same
            // finding as an unknown resting order, and reported as one
            // rather than left out because there is no field to compare it
            // against.
            findings.push(format!(
                "{venue} is holding {} quote(s) live for this cell and the cell keeps no quote of \
                 its own; something is quoting in this cell's name",
                account.quotes()
            ));
        }
        if !findings.is_empty() {
            for finding in findings {
                self.break_on(finding, now);
            }
            return Ok(());
        }
        if !awaited {
            // A venue that has already answered, answering again. Clean, and
            // deliberately not journaled: the node offers this every pass
            // while the discipline stands, and one chain entry per pass for
            // a venue that cleared three passes ago is noise in the record
            // an incident review reads.
            return Ok(());
        }
        let (pending, resumed) = match self.resume.as_mut() {
            Some(discipline) => {
                discipline.answered(account.venue());
                (discipline.pending(), discipline.is_satisfied())
            }
            None => (Vec::new(), true),
        };
        self.journal.record(
            Decision::VenueReconciled {
                venue,
                open: account.open().len(),
                quotes: account.quotes(),
                pending,
                resumed,
            },
            now,
        );
        if resumed {
            self.resume = None;
        }
        self.record_awaiting_reconciliation();
        Ok(())
    }

    fn record_awaiting_reconciliation(&self) {
        self.metrics.awaiting_reconciliation(
            self.resume
                .as_ref()
                .map_or(0, |discipline| discipline.pending().len()),
        );
    }

    /// The tenth policy slot's inventory targets and the instant they were
    /// produced, **whatever their freshness**.
    ///
    /// Deliberately unlike [`Self::cycle_whitelist`], which reads stale as
    /// none. The window this slot is read under is §33.1's own
    /// "reference inside TTL" check, which
    /// `qip_routing::extension::check` performs on the
    /// `DistributedReference` built from `produced_at`. Filtering here as
    /// well would mean the extension's window arm could never be reached
    /// from a cell — a control that reads as protection and cannot fire —
    /// and would replace a refusal naming a stale reference with one naming
    /// a missing band.
    pub fn inventory_targets(
        &self,
    ) -> Option<(&qip_contracts::policy::InventoryTargets, Timestamp)> {
        let policy = self.policy.as_ref()?;
        let slot = &policy.payload().inventory_targets;
        Some((slot.value()?, slot.produced_at()?))
    }

    /// The cycle whitelist the applied policy carries, while it is fresh.
    ///
    /// Fresh only: the slot's own time-to-live is a minute, and a desk built
    /// from a whitelist the centre has stopped republishing would price a
    /// graph the centre may since have withdrawn. Stale reads as none.
    pub fn cycle_whitelist(
        &self,
        now: Timestamp,
    ) -> Option<&qip_contracts::policy::CycleWhitelist> {
        let policy = self.policy.as_ref()?;
        if policy
            .payload()
            .freshness(qip_contracts::policy::PolicyItem::CycleWhitelist, now)
            != qip_contracts::degradation::Freshness::Fresh
        {
            return None;
        }
        policy.payload().cycle_whitelist.value()
    }

    /// The opportunity manifest the last applied payload carries (ADR 0149
    /// decision 7), read three ways: `None` when the slot is unproduced (or
    /// no payload is applied), which narrows nothing; `Some(None)` when it
    /// was produced and is no longer fresh, which a reader treats as naming
    /// nothing, since a manifest the centre stopped vouching for cannot
    /// widen; and `Some(Some(manifest))` while it is fresh.
    pub fn opportunity_manifest(
        &self,
        now: Timestamp,
    ) -> Option<Option<&qip_contracts::policy::OpportunityManifest>> {
        let policy = self.policy.as_ref()?;
        let slot = &policy.payload().opportunity_definitions;
        if slot.is_unproduced() {
            return None;
        }
        if slot.freshness(
            qip_contracts::policy::PolicyItem::OpportunityDefinitions,
            now,
        ) != qip_contracts::degradation::Freshness::Fresh
        {
            return Some(None);
        }
        Some(slot.value())
    }

    /// The compiled plan the last applied payload names (§41.5 item 2),
    /// while that slot is fresh.
    ///
    /// Fresh only, exactly as [`Self::cycle_whitelist`]: a stale plan is a
    /// plan the centre has stopped vouching for, and a node that deployed
    /// from it would be running strategies on the strength of a payload
    /// whose every other slot has already narrowed the cell. The slot names
    /// the plan by digest and count and carries no strategy itself; whoever
    /// holds the plan's bytes checks them against this before deploying.
    pub fn compiled_plan(&self, now: Timestamp) -> Option<&qip_contracts::policy::PlanDigest> {
        let policy = self.policy.as_ref()?;
        if policy
            .payload()
            .freshness(qip_contracts::policy::PolicyItem::CompiledPlan, now)
            != qip_contracts::degradation::Freshness::Fresh
        {
            return None;
        }
        policy.payload().compiled_plan.value()
    }

    /// The installed arbitrage desk, if any.
    pub fn arbitrage(&self) -> Option<&ArbitrageDesk> {
        self.desk.as_ref().map(|installed| &installed.desk)
    }

    /// Publish the halt state as it now stands.
    ///
    /// Called wherever either halt can change, rather than once per pass: a
    /// cell halted by a reconciliation break stops running passes, so a gauge
    /// written only inside `work` would never report the halt that stopped it.
    fn record_halt(&self) {
        self.metrics.halt(
            self.autonomy.kill_switch().is_globally_tripped(),
            self.policy_halted,
            self.polled_halt.is_some(),
            self.journal_pressure.map(JournalPressure::halts),
        );
        if self.config.build_identity.is_some() {
            self.metrics.deployment_halt(self.deployment_halted());
        }
    }

    pub fn protocols_mut(&mut self) -> &mut ProtocolRegistry {
        &mut self.protocols
    }

    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    /// Tell the cell which session it runs in, so the decision chains it
    /// opens carry an id the spool writer derives identically.
    ///
    /// The cell numbers orders from one at every start, so an order id alone
    /// names a chain only within a session; the chain id is scoped by the
    /// session the spool writer committed (`SpoolWriter::session`), which the
    /// cell cannot know on its own. Refused rather than defaulted: zero is no
    /// session (the writer's first is one), a second call would split a
    /// session's chains under two ids, and a call after an order has been
    /// numbered would leave that order's hops under the epoch it was minted
    /// in. Until it is called the cell opens no chain link, so a cell built
    /// without a spool journals exactly what it always did.
    pub fn set_chain_epoch(&mut self, epoch: u64) -> Result<()> {
        if epoch == 0 {
            return Err(Error::invalid(
                "a chain epoch of zero names no session; pass the session the spool writer \
                 committed, which starts at one",
            ));
        }
        if self.chain_epoch != 0 {
            return Err(Error::invalid(format!(
                "this cell's chains are already scoped to session {}; a second epoch would give \
                 one session's orders two ids",
                self.chain_epoch
            )));
        }
        if self.order_sequence != 0 {
            return Err(Error::invalid(
                "an order has already been numbered; set the chain epoch before the first pass",
            ));
        }
        self.chain_epoch = epoch;
        Ok(())
    }

    /// The chain id of an order this cell sent, under the epoch it was told.
    /// `None` until [`Self::set_chain_epoch`] has been called.
    pub fn chain_of(&self, order_id: &str) -> Option<qip_core::CorrelationId> {
        (self.chain_epoch != 0).then(|| {
            qip_contracts::reflex::chain_correlation(
                &self.config.cell_id,
                self.chain_epoch,
                order_id,
            )
        })
    }

    /// Record that a package became the one this cell runs. The installer
    /// that deploys a plan lives in the node, beside the cell; the series is
    /// the cell's, so it lands in the registry the scrape surface serves.
    pub fn record_package_activation(&self, outcome: crate::telemetry::PackageActivation) {
        self.metrics.package_activation(outcome);
    }

    /// Read the local books' last trades and the open shorts' stated funding
    /// carry into `report` (R12-REFLEX-5038).
    ///
    /// `last_trades` comes from [`VenueState::last_trade`] for every tracked
    /// book that has printed one. `short_carry` reads each negative confirmed
    /// position's instrument from [`Self::funding_state`] and multiplies its
    /// magnitude, the venue mark (last trade, else usable mid) and the rate;
    /// an unstated rate or absent mark invents nothing.
    fn read_local_state(&self, report: &mut WorkReport) {
        report.last_trades = self
            .liquidity
            .iter()
            .filter_map(|state| {
                let trade = state.last_trade()?;
                Some(VenueLastTrade {
                    venue: state.venue().clone(),
                    object_id: state.object_id().clone(),
                    price: trade.price,
                    quantity: trade.quantity,
                    condition: trade.condition,
                    aggressor: trade.aggressor,
                    at: trade.at,
                })
            })
            .collect();
        report.short_carry = self
            .positions
            .iter()
            .filter(|(_, quantity)| quantity.is_negative())
            .filter_map(|(key, quantity)| {
                let (venue, object) = key.split_once('/')?;
                let venue = VenueId::new(venue);
                let object_id = ObjectId::from_string(object.to_string());
                let funding_rate = self.funding.funding_rate(object)?;
                let mark = self.liquidity.get(&venue, &object_id).and_then(|state| {
                    state
                        .last_trade()
                        .map(|trade| trade.price)
                        .or_else(|| state.mid())
                });
                let short = -*quantity;
                let carry = mark
                    .and_then(|price| short.checked_mul(price)?.checked_mul(funding_rate.rate()));
                Some(ShortCarry {
                    venue,
                    object_id,
                    quantity: short,
                    funding_rate,
                    mark,
                    carry,
                })
            })
            .collect();
    }

    /// The registry every series this cell records lands in.
    ///
    /// Exposed so a composition root's test can prove, by pointer identity,
    /// that it is the same registry the scrape surface serves. A cell that
    /// records into one registry while the health thread serves another
    /// answers every scrape empty forever, and nothing at runtime reports it.
    pub fn metrics_registry(&self) -> &std::sync::Arc<qip_observability::Metrics> {
        self.metrics.registry()
    }

    pub fn autonomy(&self) -> &AutonomyController {
        &self.autonomy
    }

    pub fn autonomy_mut(&mut self) -> &mut AutonomyController {
        &mut self.autonomy
    }

    pub fn liquidity(&self) -> &CellLiquidity {
        &self.liquidity
    }

    /// The fingerprint of the book this cell holds for `object` at `venue`
    /// ([`qip_orderbook::BookSnapshot::digest`]), or `None` when it tracks no
    /// book there (R12-TICK-1201).
    ///
    /// Read-only, and read from the state every gate prices against rather
    /// than from a copy, so a replay outside the cell — the tick lake read
    /// back through `qip_orderbook::replay` — can prove it rebuilt the book
    /// this cell actually decided from. Without it the only comparison
    /// available was the lake against the venue's own depth, which cannot
    /// see a decoder that misread the venue's bytes: the venue and the lake
    /// would agree and the cell would trade off a third book nobody checked.
    ///
    /// Not filtered by staleness, unlike [`CellLiquidity`]'s pricing
    /// accessors: this answers "what does the cell hold", and a stale book is
    /// still what it holds. [`qip_orderbook::venue::VenueState::is_stale`]
    /// says whether it may be priced from.
    pub fn book_digest(&self, venue: &VenueId, object: &ObjectId) -> Option<String> {
        self.liquidity
            .get(venue, object)
            .map(|state| state.snapshot().book.digest())
    }

    pub fn dropcopy_mut(&mut self) -> &mut DropCopyReconciler {
        &mut self.dropcopy
    }

    /// Fills the venue has confirmed and the cell has not yet settled.
    ///
    /// Confirmed means reported by the order-entry channel; an order the
    /// venue accepted and has not filled is in [`Self::open_orders`] and not
    /// here. Settled fills leave this list and stay in the journal.
    pub fn fills(&self) -> &[ConfirmedFill] {
        &self.confirmed
    }

    /// Orders the venue accepted and the cell has not settled, in order-id
    /// order — including closed ones awaiting a clean reconciliation.
    pub fn open_orders(&self) -> Vec<OpenOrder> {
        self.working
            .values()
            .map(|working| working.order.clone())
            .collect()
    }

    /// The signed quantity confirmed filled on one instrument at one venue:
    /// bought positive, sold negative. Zero for an instrument nothing has
    /// filled on, however much is resting there.
    pub fn position(&self, venue: &VenueId, object_id: &ObjectId) -> Decimal {
        self.positions
            .get(&Self::position_key(venue, object_id))
            .copied()
            .unwrap_or(Decimal::ZERO)
    }

    fn position_key(venue: &VenueId, object_id: &ObjectId) -> String {
        format!("{}/{}", venue.as_str(), object_id.as_str())
    }

    /// The signed lot one strategy holds on one instrument at one venue at
    /// this cell: bought positive, sold negative. From two sources, both
    /// facts of this cell — internal crosses settled here, and the
    /// strategy's pro-rata share of every fill the venue confirmed here.
    ///
    /// The fill share was not booked here until ADR 0080, and the reason it
    /// is now is the reason that record gives: the cell unwinds a retired
    /// strategy's lot **against the lot it holds for that strategy**, and a
    /// book that held only the crossed part would have refused every
    /// disposition for a lot built at a venue as "holds nothing". The same
    /// fills are attributed at the centre (`CentralPlane::ingest`) from the
    /// same shares, so this is one fact — the fill — read at both ends and
    /// not a second source of truth: the centre's lot for a strategy at this
    /// cell and this book agree by construction, and the sum of this book
    /// over the strategies at one venue is [`Self::position`] there, since
    /// the crosses net to zero.
    pub fn strategy_position(
        &self,
        strategy: &StrategyId,
        venue: &VenueId,
        object_id: &ObjectId,
    ) -> Decimal {
        self.strategy_positions
            .get(&Self::strategy_position_key(strategy, venue, object_id))
            .copied()
            .unwrap_or(Decimal::ZERO)
    }

    /// The cash one strategy has paid (negative) or received (positive) for
    /// its crossed lots at this cell, at the mid each cross was journaled at.
    /// Sums to zero across the strategies of every cross, because a cross
    /// moves money between two of the cell's own books and nowhere else.
    pub fn strategy_cash(&self, strategy: &StrategyId) -> Decimal {
        self.strategy_cash
            .get(strategy.as_str())
            .copied()
            .unwrap_or(Decimal::ZERO)
    }

    /// The signed lot one strategy holds on one instrument at this cell,
    /// summed over every venue the cell reaches — the quantity ADR 0080's
    /// disposition is judged against, because the centre keys its books by
    /// cell, strategy and instrument and names no venue.
    pub fn strategy_lot(&self, strategy: &StrategyId, object_id: &ObjectId) -> Decimal {
        self.config
            .venues
            .iter()
            .map(|venue| self.strategy_position(strategy, venue, object_id))
            .sum()
    }

    fn strategy_position_key(
        strategy: &StrategyId,
        venue: &VenueId,
        object_id: &ObjectId,
    ) -> String {
        format!(
            "{}/{}",
            strategy.as_str(),
            Self::position_key(venue, object_id)
        )
    }

    /// Whether the cell is stopped, by any of its four halts.
    pub fn is_halted(&self) -> bool {
        self.halted_other_than_by_journal() || self.journal_exhausted()
    }

    /// Whether a halt other than the journal wire holds the cell.
    ///
    /// Separate because the journal wire releases itself the moment the
    /// spool recovers. `break_on`, which trips the kill switch on a
    /// reconciliation break, asks this rather than [`Self::is_halted`]:
    /// asking the latter, a break found while the spool was exhausted would
    /// trip nothing, and the cell would resume trading on a book that
    /// disagrees with the venue as soon as the disk freed up.
    /// `break_cycle` cannot run while the journal wire holds the cell, and
    /// keeps `is_halted` — see the note there.
    fn halted_other_than_by_journal(&self) -> bool {
        self.autonomy.kill_switch().is_globally_tripped()
            || self.policy_halted
            || self.polled_halt.is_some()
            || self.deployment_halted()
            || self.credential_halted
            || self.ledger_lag_halted
    }

    /// The venues of `payload`'s credential schedule that this cell trades
    /// and that are inside their lead window at `now`, with each one's seconds
    /// to expiry (ADR 0155 section 15). Empty for an unproduced schedule: no
    /// schedule is not a credential that expires, so it halts nothing.
    fn credentials_in_lead(
        &self,
        payload: &qip_contracts::policy::PolicyPayload,
        now: Timestamp,
    ) -> Vec<(String, i64)> {
        let Some(schedule) = payload.venue_credentials.value() else {
            return Vec::new();
        };
        self.config
            .venues
            .iter()
            .filter(|venue| schedule.in_lead(venue.as_str(), now))
            .filter_map(|venue| {
                schedule
                    .seconds_to_not_after(venue.as_str(), now)
                    .map(|seconds| (venue.as_str().to_string(), seconds))
            })
            .collect()
    }

    /// Read the applied credential schedule against `now` (ADR 0155 section
    /// 15, decision 33.253): chart seconds to expiry for every venue the
    /// schedule names and the cell trades, and latch the halt for any inside
    /// its lead. Narrowing only: a payload carrying no schedule clears the
    /// latch only because there is nothing left to read, and a schedule can
    /// never be read as permission to trade past an expiry it names.
    fn refresh_credential_halt(&mut self, now: Timestamp) {
        let Some(policy) = self.policy.as_ref() else {
            self.credential_halted = false;
            return;
        };
        let payload = policy.payload();
        let Some(schedule) = payload.venue_credentials.value() else {
            self.credential_halted = false;
            return;
        };
        for venue in &self.config.venues {
            if let Some(seconds) = schedule.seconds_to_not_after(venue.as_str(), now) {
                self.metrics
                    .credential_seconds_to_not_after(venue.as_str(), seconds);
            }
        }
        self.credential_halted = !self.credentials_in_lead(payload, now).is_empty();
        self.metrics.credential_halt(self.credential_halted);
    }

    /// Record how far the ledger trails the broker, in records, as the node read
    /// it from the ledger's own gauge (R12-RES-10127, blueprint section 22).
    ///
    /// Refuses a reading that is not a finite, non-negative count rather than
    /// clamping it: a lag nobody can read is not zero, and treating it as zero
    /// would be the one reading that keeps a cell trading on capital the
    /// ledger has not confirmed. The halt is the strict comparison
    /// [`LEDGER_LAG_CEILING_RECORDS`] states for the objective: a lag at the
    /// ceiling is still keeping up, and one record beyond it is not.
    pub fn observe_ledger_lag(&mut self, records: f64, now: Timestamp) -> Result<()> {
        if !records.is_finite() || records < 0.0 {
            return Err(Error::invalid(format!(
                "a ledger lag of {records} records is not a count the node can have read; \
                 pass a finite, non-negative number or none at all"
            )));
        }
        let was_halted = self.ledger_lag_halted;
        self.ledger_lag = Some(records);
        self.ledger_lag_halted = records > LEDGER_LAG_CEILING_RECORDS;
        self.ledger_lag_cause = self
            .ledger_lag_halted
            .then_some(LedgerLagCause::Over(records));
        self.metrics.ledger_lag_halt(self.ledger_lag_halted);
        if was_halted && !self.ledger_lag_halted {
            // A share the cell declined to re-base while the ledger lagged is
            // taken now that it has caught up, rather than waiting for the
            // centre's next payload.
            if let Some(sequence) = self.policy_sequence() {
                self.apply_region_share(sequence, now);
            }
        }
        Ok(())
    }

    /// The node could not tell what the ledger's lag is (R12-RES-10127,
    /// decision 33.458): its newest reading is older than its horizon, or its
    /// scrape failed. Treated as over the ceiling, because an unread lag is the
    /// one reading that must not be taken as keeping up; the cause says which, so
    /// a stale reading and a lagging ledger are not one alarm.
    pub fn observe_ledger_unreadable(&mut self, cause: LedgerLagCause) -> Result<()> {
        if matches!(cause, LedgerLagCause::Over(_)) {
            return Err(Error::invalid(
                "a measured lag is passed to observe_ledger_lag; this door is for a lag that \
                 could not be read",
            ));
        }
        self.ledger_lag_halted = true;
        self.ledger_lag_cause = Some(cause);
        self.metrics.ledger_lag_halt(true);
        Ok(())
    }

    /// Why the cell is held on the ledger, or `None` when it is not.
    #[must_use]
    pub fn ledger_lag_cause(&self) -> Option<LedgerLagCause> {
        self.ledger_lag_cause
    }

    /// Whether the cell is stopped, and its capital share held, because the
    /// ledger trails by more than the ceiling.
    #[must_use]
    pub fn ledger_lagging(&self) -> bool {
        self.ledger_lag_halted
    }

    /// Refuse under [`GATE_LEDGER_LAG`] a re-base of the region table while the
    /// ledger lags. A share is capital moved to this cell by the centre's
    /// payload; the ledger that confirms it is the one that is behind, so the
    /// move waits (R12-RES-10127). Journaled and counted here, because a payload
    /// is applied outside [`Cell::work`] and has no report to push onto.
    fn ledger_lag_holds_share(&mut self, now: Timestamp) -> bool {
        if !self.ledger_lag_halted {
            return false;
        }
        let cause = self
            .ledger_lag_cause
            .map_or_else(|| "the ledger lags".to_string(), LedgerLagCause::describe);
        self.metrics.refusal(GATE_LEDGER_LAG);
        self.journal.record(
            Decision::Refused {
                gate: GATE_LEDGER_LAG.to_string(),
                reason: format!(
                    "{cause}; the region share is not re-based until the ledger is read and \
                     within it"
                ),
            },
            now,
        );
        true
    }

    /// Whether the applied policy's produced `acceptable_builds` set omits
    /// this cell's build (ADR 0155 section 14). Computed from the payload the
    /// cell serves rather than latched, so it can never disagree with it; an
    /// unproduced set, or a cell with no identity, is not a halt.
    fn deployment_halted(&self) -> bool {
        match (&self.config.build_identity, self.acceptable_builds()) {
            (Some(identity), Some(set)) => !set.builds.contains(identity),
            _ => false,
        }
    }

    fn excludes_build(&self, payload: &qip_contracts::policy::PolicyPayload) -> bool {
        match (
            &self.config.build_identity,
            payload.acceptable_builds.value(),
        ) {
            (Some(identity), Some(set)) => !set.builds.contains(identity),
            _ => false,
        }
    }

    fn journal_exhausted(&self) -> bool {
        self.journal_pressure.is_some_and(JournalPressure::halts)
    }

    /// The journal-pressure reading in force, or `None` on a cell built
    /// without the wire.
    pub fn journal_pressure(&self) -> Option<JournalPressure> {
        self.journal_pressure
    }

    /// Apply what the journal spool read as, this pass (ADR 0100 §6).
    ///
    /// The discipline of [`Self::apply_polled_halt`]: the reading is the
    /// state, every pass re-applies it, and a steady state is no event.
    /// `Exhausted` halts new exposure; `Narrow` sizes it down; `Normal` does
    /// neither. What the node hands is what the node judged, freshness
    /// included — see [`crate::pressure::Freshness::judge`] — so the cell
    /// reads no clock here and a replay acts on the same reading.
    ///
    /// Transitions are journaled with the variants the chain already has:
    /// `HaltChanged` when the wire engages or releases, and `Refused` under
    /// [`GATE_JOURNAL_PRESSURE`] when sizing becomes narrowed. The wired
    /// cell's construction state, `Exhausted(NeverApplied)`, was never
    /// journaled — there is no instant to stamp it with — so leaving it for
    /// `Normal` is not journaled either; the passes it refused are, under
    /// the gate. Leaving it for another exhausted cause is journaled as the
    /// halt, because that is the first time a cause exists to name.
    ///
    /// Refused on a cell built without the wire, rather than ignored: a
    /// reading the cell would drop is a reading the node believes is in
    /// force. Refused too for `Exhausted(NeverApplied)`, which is the cell's
    /// own state before any reading and not something a spool can report.
    pub fn apply_journal_pressure(
        &mut self,
        reading: JournalPressure,
        now: Timestamp,
    ) -> Result<()> {
        let Some(previous) = self.journal_pressure else {
            return Err(Error::invalid(
                "this cell was built without the journal wire and reads no journal pressure; \
                 build it from CellConfig::with_journal_wire, or stop handing it readings",
            ));
        };
        if reading == JournalPressure::Exhausted(Exhaustion::NeverApplied) {
            return Err(Error::invalid(
                "never_applied is the cell's own state before its first reading, not a reading; \
                 hand the spool's actual state",
            ));
        }
        let never_applied = previous == JournalPressure::Exhausted(Exhaustion::NeverApplied);
        self.journal_pressure = Some(reading);
        match (previous.halts(), reading.halts()) {
            (false, true) => {
                self.journal.record(
                    Decision::HaltChanged {
                        halted: true,
                        reason: format!("journal pressure: {}", reading.describe()),
                    },
                    now,
                );
            }
            (true, true) if never_applied => {
                self.journal.record(
                    Decision::HaltChanged {
                        halted: true,
                        reason: format!("journal pressure: {}", reading.describe()),
                    },
                    now,
                );
            }
            (true, false) if !never_applied => {
                // `halted` names the cell, not the wire, as in the polled
                // wire's release: another halt may still hold it.
                let halted = self.is_halted();
                self.journal.record(
                    Decision::HaltChanged {
                        halted,
                        reason: format!(
                            "journal pressure reads {}; the cell is {}",
                            reading.describe(),
                            if halted {
                                "still halted by another wire"
                            } else {
                                "released"
                            }
                        ),
                    },
                    now,
                );
            }
            (true, false) | (true, true) | (false, false) => {}
        }
        if let JournalPressure::Narrow(narrowing) = reading
            && previous != reading
        {
            self.journal.record(
                Decision::Refused {
                    gate: GATE_JOURNAL_PRESSURE.to_string(),
                    reason: format!(
                        "the journal spool is filling; new exposure is sized at {} of what it \
                         would otherwise be until the spool drains",
                        narrowing.multiplier()
                    ),
                },
                now,
            );
        }
        self.record_halt();
        Ok(())
    }

    /// The multiplier the journal wire applies to a pass's sizing: one on a
    /// cell built without it.
    fn journal_sizing_multiplier(&self) -> Decimal {
        self.journal_pressure
            .map_or(Decimal::ONE, JournalPressure::sizing_multiplier)
    }

    /// The reason the polled halt wire is engaged, while it is.
    pub fn polled_halt(&self) -> Option<&str> {
        self.polled_halt.as_deref()
    }

    /// Apply what the polled halt flag read as, this poll.
    ///
    /// The flag is the state: engaged or unreadable halts, absent or
    /// released does not, and every poll re-applies it. That is the
    /// opposite discipline from [`Self::apply_halt`], whose broadcast is
    /// engage-only and released by a newer signed payload, and the
    /// difference is the point. §46.2 asks for two paths that do not share
    /// a failure: the broadcast fails when the mesh does, and a mesh
    /// failure cannot reach this one, because this one is a file on the
    /// node that nothing on the mesh writes or clears. Neither halt can
    /// release the other.
    ///
    /// Unreadable halts. A flag that exists but cannot be read — the mount
    /// is gone, the permission is wrong, the content is not one of the two
    /// words — is a wire whose state is unknown, and a kill switch whose
    /// state is unknown must read as engaged ("stale is treated as engaged",
    /// §46.2). Reading it as absent would let the failure of the mount be
    /// the release of the halt.
    pub fn apply_polled_halt(&mut self, reading: PolledHalt, now: Timestamp) {
        let halting = reading.halts();
        match (self.polled_halt.is_some(), halting) {
            (false, true) => {
                let reason = format!("polled halt: {}", reading.describe());
                self.journal.record(
                    Decision::HaltChanged {
                        halted: true,
                        reason: reason.clone(),
                    },
                    now,
                );
                self.polled_halt = Some(reason);
            }
            (true, false) => {
                self.polled_halt = None;
                // `halted` names the cell, not the wire: the other two halts
                // may still hold it, and a reader of the chain must not take
                // this entry for a cell that resumed.
                let halted = self.is_halted();
                self.journal.record(
                    Decision::HaltChanged {
                        halted,
                        reason: format!(
                            "the polled halt flag {}; the cell is {}",
                            reading.describe(),
                            if halted {
                                "still halted by another wire"
                            } else {
                                "released"
                            }
                        ),
                    },
                    now,
                );
            }
            // Idempotent in both steady states: a flag re-read as engaged is
            // one halt, and a flag re-read as absent is no event.
            (true, true) | (false, false) => {}
        }
        self.record_halt();
    }

    /// The degradation narrowing currently in force, derived from the applied
    /// policy payload.
    ///
    /// With no policy this is [`DegradationState::nothing_known`], which reads
    /// every payload-fed capability as unavailable — the fail-closed floor.
    /// Ingestion is deliberately not observed here: the cell's book-staleness
    /// seam already refuses to route on a stale book, per book, which is
    /// stricter than the capability-level pause would be.
    ///
    /// Two dependency rows of the v12 failure table are recorded beside the
    /// payload-fed ones, because they are the two a cell can read:
    ///
    /// * [`Capability::Ledger`] from the journal wire, when the cell has one:
    ///   `Normal` is fresh, `Narrow` stale, `Exhausted` unavailable. The wire
    ///   already narrows and halts the pass by its own gate, so the pass does
    ///   not compound [`DegradationState::dependency_multiplier`] over it a
    ///   second time; the row is here so the chain and the table state the
    ///   same fact. A cell built without the wire records no ledger row, as
    ///   it has no journal halt to report.
    /// * [`Capability::Fabric`], derived from what the fabric carries: no
    ///   policy held is unavailable, a held policy with every payload-fed row
    ///   fresh is fresh, and anything else stale. Derived and not measured —
    ///   the mesh link's own circuit lives in the node — and it narrows
    ///   nothing, by [`qip_contracts::degradation::FABRIC_MULTIPLIER`].
    ///
    /// Three more dependency rows are recorded from what the cell measures
    /// itself, each only once it has measured something:
    ///
    /// * [`Capability::Clock`] from the lead each venue's last batch showed
    ///   over the cell's clock: fresh while every measured venue is within
    ///   [`CellConfig::max_clock_skew`], stale while some are not, and
    ///   unavailable while all are. The pass compounds this row's multiplier
    ///   into its size and the arbitrage desk pauses on it
    ///   ([`DegradationState::pauses_cross_venue_ordering`]).
    /// * [`Capability::Feed`] from how many of the venues the cell has heard
    ///   at all have gone silent past [`CellConfig::max_staleness`].
    /// * [`Capability::VenueSession`] from how many of the configured
    ///   venues the venue-health record has quarantined, when the cell holds
    ///   one.
    ///
    /// Custody is recorded only once the node has handed in a reading
    /// ([`Self::observe_custody`], ADR 0242): until then a cell has no
    /// reading of it, and a row without a reading would be a number nobody
    /// computed.
    pub fn narrowing(&self, now: Timestamp) -> DegradationState {
        let mut state = self.narrowing_without_custody(now);
        // ADR 0242: the custody reading the node handed in, recorded only
        // once one was; a cell nobody hands a reading records no row.
        // A watch the cell keeps is read at `now`, so a venue that went
        // quiet narrows the pass with no one handing in a reading.
        if let Some(watch) = &self.custody_watch {
            state.observe(Capability::Custody, watch.freshness(now));
        } else if let Some(custody) = self.custody {
            state.observe(Capability::Custody, custody);
        }
        state
    }

    /// Hand the cell custody's freshness as the node derived it from the
    /// venue's own custody statements (ADR 0242, R12-RES-7099): stale past
    /// two statement periods, unavailable past four or with none since the
    /// node started. The cell records the row and sizes by it, so it can
    /// only narrow.
    ///
    /// Refused on a cell built without custody statements, rather than
    /// ignored, for the reason [`Self::apply_journal_pressure`] gives: a
    /// reading the cell would drop is a reading the node believes in force.
    pub fn observe_custody(&mut self, reading: Freshness) -> Result<()> {
        if !self.config.custody_statements {
            return Err(Error::invalid(
                "this cell was built without custody statements and sizes on no custody \
                 reading; build it from CellConfig::with_custody_statements, or stop handing it \
                 readings",
            ));
        }
        if self.custody_watch.is_some() {
            return Err(Error::invalid(
                "this cell keeps its own custody watch and reads custody from the statements                  handed to observe_custody_statement; a second, handed-in reading would be one                  the cell ignores",
            ));
        }
        self.custody = Some(reading);
        Ok(())
    }

    /// Whether this cell keeps its own custody watch, so a node knows whether
    /// to hand it the venue's statements.
    pub fn keeps_custody_watch(&self) -> bool {
        self.custody_watch.is_some()
    }

    /// Record a custody statement the venue sent (ADR 0242). Only a newer
    /// statement moves the reading. Refused on a cell that does not keep the
    /// watch, and for a venue the cell does not trade at: a statement from
    /// elsewhere says nothing about the custody this cell sizes against.
    pub fn observe_custody_statement(&mut self, statement: &CustodyStatement) -> Result<()> {
        if !self.config.venues.contains(&statement.venue) {
            return Err(Error::invalid(format!(
                "{} is not a venue this cell trades at, so its custody statement says nothing                  about this cell's custody",
                statement.venue.as_str()
            )));
        }
        let Some(watch) = self.custody_watch.as_mut() else {
            return Err(Error::invalid(
                "this cell was built without a custody watch; build it from                  CellConfig::with_custody_watch, or stop handing it statements",
            ));
        };
        watch.record(statement);
        Ok(())
    }

    fn narrowing_without_custody(&self, now: Timestamp) -> DegradationState {
        let mut state = Self::narrowing_of(self.policy.as_ref(), self.journal_pressure, now);
        let share = |lost: usize, total: usize| {
            if lost == 0 {
                Freshness::Fresh
            } else if lost < total {
                Freshness::Stale
            } else {
                Freshness::Unavailable
            }
        };
        if let Some(clock) = self.clock_row() {
            state.observe(Capability::Clock, clock);
        }
        if !self.feed_heard.is_empty() {
            let silent = self
                .feed_heard
                .values()
                .filter(|heard| {
                    now.since(**heard).as_nanos() > self.config.max_staleness.as_nanos()
                })
                .count();
            state.observe(Capability::Feed, share(silent, self.feed_heard.len()));
        }
        if let Some(health) = self.venue_health.as_ref()
            && !self.config.venues.is_empty()
        {
            let quarantined = self
                .config
                .venues
                .iter()
                .filter(|venue| {
                    matches!(
                        health.assess(venue, Duration::ZERO, now).verdict,
                        HealthVerdict::Quarantined { .. }
                    )
                })
                .count();
            state.observe(
                Capability::VenueSession,
                share(quarantined, self.config.venues.len()),
            );
        }
        state
    }

    /// [`Self::narrowing`] over its inputs, so construction can state the
    /// reading a cell holds before its first pass and the pass's first
    /// comparison against it is not itself a change.
    fn narrowing_of(
        policy: Option<&VerifiedPolicy>,
        journal_pressure: Option<JournalPressure>,
        now: Timestamp,
    ) -> DegradationState {
        let mut state = match policy {
            Some(policy) => policy.payload().narrowing(now),
            None => DegradationState::nothing_known(),
        };
        let fabric = if policy.is_none() {
            Freshness::Unavailable
        } else if [
            Capability::CausalGraph,
            Capability::EpisodicMemory,
            Capability::BeliefState,
        ]
        .into_iter()
        .all(|capability| state.freshness(capability).is_fresh())
        {
            Freshness::Fresh
        } else {
            Freshness::Stale
        };
        state.observe(Capability::Fabric, fabric);
        if let Some(pressure) = journal_pressure {
            state.observe(
                Capability::Ledger,
                match pressure {
                    JournalPressure::Normal => Freshness::Fresh,
                    JournalPressure::Narrow(_) => Freshness::Stale,
                    JournalPressure::Exhausted(_) => Freshness::Unavailable,
                },
            );
        }
        state
    }

    /// The sequence of the applied policy, if any.
    pub fn policy_sequence(&self) -> Option<u64> {
        self.policy.as_ref().map(VerifiedPolicy::sequence)
    }

    /// The long-horizon knowledge items whose value in the copy this cell
    /// serves differs from `global`'s (ARCH-009); empty for a cell holding no
    /// payload, which has no copy to disagree with.
    ///
    /// Read-only, and the one question about the held copy this type
    /// answers: [`Self::apply_policy`] asks it before the swap to journal
    /// what the swap resolved, and anything auditing a cell against the
    /// centre's payload asks it afterwards and expects nothing back.
    pub fn knowledge_divergence_from(
        &self,
        global: &qip_contracts::policy::PolicyPayload,
    ) -> Vec<qip_contracts::policy::PolicyItem> {
        self.policy
            .as_ref()
            .map(|held| held.payload().knowledge_divergence(global))
            .unwrap_or_default()
    }

    /// Apply a verified halt command.
    ///
    /// Engage-only and idempotent: there is no release command, because
    /// release is a fresh policy decision and rides a newer signed payload
    /// issued after the barrier this records. Applying the same halt twice is
    /// one halt.
    pub fn apply_halt(&mut self, halt: VerifiedHalt, now: Timestamp) {
        // A halt at or behind the barrier of one already resolved is a
        // replay: a captured frame re-delivered after a legitimate release
        // would otherwise re-halt the cell in the gaps between publishes — a
        // bounded denial of service in the safe direction, but free to
        // remove. The asymmetry is preserved with care: a *fresh* halt is
        // accepted unconditionally, and an already-halted cell is never
        // released by this path — refusing the replay below leaves it exactly
        // as halted as it was.
        if !self.policy_halted
            && self
                .policy_halt_barrier
                .is_some_and(|barrier| halt.issued_at() <= barrier)
        {
            self.journal.record(
                Decision::Refused {
                    gate: "halt_replay".to_string(),
                    reason: format!(
                        "a halt issued at {} is at or behind the resolved barrier and does not \
                         re-halt this cell",
                        halt.issued_at()
                    ),
                },
                now,
            );
            return;
        }
        let barrier = match self.policy_halt_barrier {
            Some(existing) if existing >= halt.issued_at() => existing,
            _ => halt.issued_at(),
        };
        self.policy_halt_barrier = Some(barrier);
        if !self.policy_halted {
            self.journal.record(
                Decision::HaltChanged {
                    halted: true,
                    reason: format!("central halt: {}", halt.reason()),
                },
                now,
            );
        }
        self.policy_halted = true;
        self.record_halt();
    }

    /// Apply a verified hedge narrowing, or refuse it whole (ADR 0126
    /// decision 4).
    ///
    /// Refused and journaled under [`GATE_HEDGE_FRAME`], changing nothing:
    /// a narrowing past its deadline; one issued at or before the one
    /// already applied (a replay must not put back a target a newer plan
    /// replaced); one naming a venue no live envelope here grants; and one
    /// whose target for an instrument is not between what the cell holds
    /// there and zero. Never partly applied: a plan with one target the
    /// cell cannot honour is a plan the centre wrote against a book this
    /// cell does not have.
    ///
    /// Applying one authorises nothing. The cell's only use of it is
    /// [`Self::hedge_refusal`], which refuses.
    pub fn apply_hedge(&mut self, verified: VerifiedHedge, now: Timestamp) -> Result<()> {
        let refusal = self.hedge_frame_refusal(&verified, now);
        if let Some(reason) = refusal {
            self.metrics.refusal(GATE_HEDGE_FRAME);
            self.journal.record(
                Decision::Refused {
                    gate: GATE_HEDGE_FRAME.to_string(),
                    reason: reason.clone(),
                },
                now,
            );
            return Err(Error::denied(reason));
        }
        self.journal.record(
            Decision::HedgeApplied {
                plan_id: verified.plan_id().to_string(),
                deadline: verified.deadline(),
                targets: verified
                    .targets()
                    .iter()
                    .map(|target| {
                        format!(
                            "{}/{}={}",
                            target.venue.as_str(),
                            target.object_id.as_str(),
                            target.target_net
                        )
                    })
                    .collect(),
            },
            now,
        );
        self.hedge = Some(verified);
        Ok(())
    }

    /// Why a verified narrowing may not be applied, if it may not.
    fn hedge_frame_refusal(&self, verified: &VerifiedHedge, now: Timestamp) -> Option<String> {
        let plan = verified.plan_id();
        if !verified.is_live(now) {
            return Some(format!(
                "hedge narrowing {plan} is past its deadline of {} and binds nothing",
                verified.deadline()
            ));
        }
        if let Some(applied) = &self.hedge
            && verified.issued_at() <= applied.issued_at()
        {
            return Some(format!(
                "hedge narrowing {plan} was issued at {}, at or behind the one already applied \
                 ({} at {}), and does not replace it",
                verified.issued_at(),
                applied.plan_id(),
                applied.issued_at()
            ));
        }
        for target in verified.targets() {
            let granted = self.deployed.values().any(|deployed| {
                deployed.envelope.is_live(now) && deployed.envelope.permits_venue(&target.venue)
            }) || self.desk.as_ref().is_some_and(|installed| {
                let envelope = installed.desk.envelope();
                envelope.is_live(now) && envelope.permits_venue(&target.venue)
            });
            if !granted {
                return Some(format!(
                    "hedge narrowing {plan} names venue {}, which no live envelope at this cell \
                     grants",
                    target.venue.as_str()
                ));
            }
            let held = self.position(&target.venue, &target.object_id);
            if !hedge::is_toward_zero(held, target.target_net) {
                return Some(format!(
                    "hedge narrowing {plan} targets {} of {} at {} while the cell holds {held}; \
                     a target is between the holding and zero, and adding exposure needs an \
                     envelope",
                    target.target_net,
                    target.object_id.as_str(),
                    target.venue.as_str()
                ));
            }
        }
        None
    }

    /// The hedge narrowing the cell holds, while its deadline has not
    /// passed.
    pub fn live_hedge(&self, now: Timestamp) -> Option<&VerifiedHedge> {
        self.hedge.as_ref().filter(|hedge| hedge.is_live(now))
    }

    /// Why an order of `signed_size` is refused by the live hedge target on
    /// its instrument, if it is: it would leave the cell's confirmed net
    /// there further from the target, or past it.
    ///
    /// Measured on the confirmed position, as the drawdown bound is measured
    /// on realised P&L: orders resting unfilled are not netted in, so two
    /// reducing orders sent before either fills can together pass the
    /// target. Each is still inside its envelope, and the next pass refuses
    /// from the position the fills left.
    fn hedge_refusal(
        &self,
        venue: &VenueId,
        object_id: &ObjectId,
        signed_size: Decimal,
        now: Timestamp,
    ) -> Option<String> {
        let hedge = self.live_hedge(now)?;
        let target = hedge.target(venue, object_id)?;
        let held = self.position(venue, object_id);
        hedge::moves_away(held, target, signed_size).then(|| {
            format!(
                "an order of {signed_size} on {} at {} moves the net of {held} away from the \
                 target of {target} set by hedge narrowing {} until {}",
                object_id.as_str(),
                venue.as_str(),
                hedge.plan_id(),
                hedge.deadline()
            )
        })
    }

    /// Apply a verified policy payload by atomic swap.
    ///
    /// "Atomic" in a single-threaded cell means one assignment and never a
    /// partial application: the payload was verified whole before this became
    /// callable — [`VerifiedPolicy`]'s only constructor recomputes the
    /// signature — and nothing below reads a slot before the swap. Trading is
    /// never paused; the previous policy serves until the assignment.
    ///
    /// Sequence discipline lives here because this is where "last applied" is
    /// a fact: a payload at or below the applied sequence is refused, which is
    /// what stops a replayed old payload from un-halting or re-widening the
    /// cell.
    pub fn apply_policy(&mut self, verified: VerifiedPolicy, now: Timestamp) -> Result<()> {
        if verified.payload().cell != self.config.cell_id {
            return Err(Error::denied(format!(
                "a policy payload for cell {} cannot apply to {}",
                verified.payload().cell,
                self.config.cell_id
            )));
        }
        if let Some(applied) = self.highest_policy_sequence
            && verified.sequence() <= applied
        {
            return Err(Error::denied(format!(
                "policy sequence {} is not newer than the applied {applied}; an old payload \
                 cannot re-widen or un-halt this cell",
                verified.sequence()
            )));
        }

        // A payload that would release the halt must postdate the halt it
        // releases. `halting` is what the cell will actually do, which may be
        // stricter than what the payload says.
        let releasing_too_early = !verified.halted()
            && self.policy_halted
            && self
                .policy_halt_barrier
                .is_some_and(|barrier| verified.payload().issued_at <= barrier);
        let halting = verified.halted() || releasing_too_early;
        let sequence = verified.sequence();
        let was_halted = self.policy_halted;
        // ARCH-009: what this cell's copy of long-horizon knowledge disagrees
        // with the centre about, read before the swap below destroys the
        // copy. The centre's version wins — that is the swap — and the
        // disagreement is journaled beside it, because a cell that sized on a
        // belief the centre had already left is otherwise indistinguishable
        // from one that was simply re-sent what it held.
        let replaced = self.policy_sequence();
        let diverged = self.knowledge_divergence_from(verified.payload());
        let narrowed: Vec<String> = verified
            .payload()
            .narrowing(now)
            .narrowed()
            .iter()
            .map(|(capability, freshness)| {
                format!("{}:{}", capability.as_str(), freshness.as_str())
            })
            .collect();

        self.journaled_narrowing.clone_from(&narrowed);
        self.journal.record(
            Decision::PolicyApplied {
                sequence: verified.sequence(),
                halted: halting,
                narrowed,
            },
            now,
        );
        if let (Some(replaced), false) = (replaced, diverged.is_empty()) {
            self.journal.record(
                Decision::KnowledgeReconciled {
                    sequence,
                    replaced,
                    items: diverged
                        .iter()
                        .map(|item| item.as_str().to_string())
                        .collect(),
                },
                now,
            );
        }
        if releasing_too_early {
            self.journal.record(
                Decision::Refused {
                    gate: "halt_release".to_string(),
                    reason: format!(
                        "policy sequence {} was issued at or before the halt barrier and cannot \
                         release it",
                        verified.sequence()
                    ),
                },
                now,
            );
        }
        if halting != was_halted {
            self.journal.record(
                Decision::HaltChanged {
                    halted: halting,
                    reason: if halting {
                        "the centre halted this cell through policy".to_string()
                    } else {
                        format!(
                            "policy sequence {} released the central halt",
                            verified.sequence()
                        )
                    },
                },
                now,
            );
        }
        if verified.halted() {
            // A halt carried by policy is a halt decision like any other, and
            // it raises the same release barrier: whatever releases it must
            // postdate it, whatever its sequence says.
            self.policy_halt_barrier = Some(match self.policy_halt_barrier {
                Some(existing) if existing >= verified.payload().issued_at => existing,
                _ => verified.payload().issued_at,
            });
        }
        self.policy_halted = halting;
        self.previous_policy = self.policy.replace(verified);
        self.highest_policy_sequence = Some(sequence);
        self.record_halt();
        // The sequence the cell has *applied*, recorded once the swap has
        // happened. Recording it before would publish a payload the cell might
        // still have refused.
        self.metrics.policy_applied(sequence);
        // Slot 12, read after the swap for the same reason the sequence is:
        // the posture charted is the posture of a payload the cell holds.
        self.record_adversary_postures();
        // After the swap, so the share is applied from a payload the cell has
        // already accepted whole and never from one it went on to refuse.
        self.apply_region_share(sequence, now);
        Ok(())
    }

    /// Return to the payload the applied one replaced, with no fetch
    /// (REFLEX-065).
    ///
    /// A rollback is for a payload that verified and then behaved badly, so it
    /// may only narrow the cell's exposure to the centre's say-so, never widen
    /// it: it is refused while any halt from the centre is in force (the
    /// previous payload cannot release what the newer one imposed), refused
    /// when the previous payload is itself a halt (halting is the centre's
    /// act, not a side effect of a rollback), and refused once the previous
    /// payload has outlived its `valid_for`, because serving a payload every
    /// slot of which reads stale is a rollback in name only. The sequence
    /// floor stays where the newer payload put it, so the rolled-away payload
    /// cannot be replayed and only a strictly newer one can follow.
    pub fn roll_back_policy(&mut self, now: Timestamp) -> Result<u64> {
        let Some(previous) = self.previous_policy.as_ref() else {
            return Err(Error::invalid(
                "no previous policy payload is held; the centre must ship a corrected payload",
            ));
        };
        if self.policy_halted {
            return Err(Error::denied(
                "the cell is halted by the centre; a rollback cannot release a halt,                  only a newer verified payload can",
            ));
        }
        if previous.halted() {
            return Err(Error::denied(
                "the previous payload is a halt; a rollback cannot halt the cell",
            ));
        }
        if self.deployment_halted() || self.excludes_build(previous.payload()) {
            return Err(Error::denied(
                "a rollback cannot release or impose a deployment halt: this build is absent \
                 from an acceptable-builds set, and only a fresh payload naming it can say \
                 otherwise",
            ));
        }
        if self.credential_halted || !self.credentials_in_lead(previous.payload(), now).is_empty() {
            return Err(Error::denied(
                "a rollback cannot release or impose a credential-expiry halt: a venue's \
                 credential is inside its lead window, and only a fresh payload that moves the \
                 expiry can say otherwise",
            ));
        }
        let payload = previous.payload();
        if now < payload.issued_at || now >= payload.issued_at.saturating_add(payload.valid_for) {
            return Err(Error::denied(format!(
                "the previous payload (sequence {}) is outside its validity window;                  the centre must ship a fresh one",
                payload.sequence
            )));
        }
        let narrowed: Vec<String> = payload
            .narrowing(now)
            .narrowed()
            .iter()
            .map(|(capability, freshness)| {
                format!("{}:{}", capability.as_str(), freshness.as_str())
            })
            .collect();
        let sequence = previous.sequence();
        self.journaled_narrowing.clone_from(&narrowed);
        // The record names the sequence now serving, so the journal's last
        // `policy_applied` is the package decisions are made under.
        self.journal.record(
            Decision::PolicyApplied {
                sequence,
                halted: false,
                narrowed,
            },
            now,
        );
        self.policy = self.previous_policy.take();
        self.metrics.policy_applied(sequence);
        self.record_adversary_postures();
        Ok(sequence)
    }

    /// The adversary posture the applied policy's slot 12 states for one of
    /// this cell's venues (§41.5 item 12), as this build reads it.
    ///
    /// `Unstated` for a venue the slot does not name, a slot the centre has
    /// not produced, or a cell with no policy at all; `Unknown` for a
    /// posture string this build cannot map. Read whatever the slot's
    /// freshness: a stale posture is the last thing the centre said, and the
    /// chart says what was said rather than nothing. Nothing that decides
    /// reads this — see [`crate::telemetry::EDGE_VENUE_ADVERSARY_POSTURE`].
    pub fn adversary_posture(&self, venue: &VenueId) -> AdversaryPostureLabel {
        let profile = self
            .adversary_profiles()
            .and_then(|profiles| profiles.venues.get(venue.as_str()));
        AdversaryPostureLabel::read(profile)
    }

    /// Chart slot 12 for every configured venue, one-hot per venue.
    ///
    /// Over `config.venues` and not over the slot's own keys, so the label
    /// set stays the deployment's venue list and a payload naming a venue
    /// this cell was never configured for mints no series.
    fn record_adversary_postures(&self) {
        for venue in &self.config.venues {
            self.metrics
                .adversary_posture(venue.as_str(), self.adversary_posture(venue));
        }
    }

    /// Re-base the region table to this cell's share of its region's grant,
    /// as the applied payload's grant manifest names it (ADR 0039).
    ///
    /// The share is not a number on the wire. The manifest names the
    /// signatures of the grants the centre believes live for this cell, and
    /// the share is the sum of `gross_limit` over the verified, deployed,
    /// still-live envelopes among them — the one signed fact about each grant
    /// the cell already holds, so the share and the envelopes are one claim
    /// from one source rather than two that can disagree. The centre ships a
    /// manifest only when that sum fits inside the cell's disjoint share of
    /// the region's grant (`CentralPlane::region_shares`), so the sum here can
    /// only be at or below the share the centre computed.
    ///
    /// Three stated cases. A produced manifest naming none of this cell's
    /// grants is a share of nothing, and the table narrows to nothing: a
    /// cell absent from the shares books nothing. An unproduced slot leaves
    /// the table as it was — the centre said nothing about capital, which
    /// cannot widen a table and, for a table opened unfunded, has nothing to
    /// narrow. A cell with no table has nothing to re-base and records
    /// nothing, exactly as it holds nothing on a pass.
    fn apply_region_share(&mut self, sequence: u64, now: Timestamp) {
        if self.ledger_lag_holds_share(now) {
            return;
        }
        let Some((table, share, grants)) = self.derive_region_share(now) else {
            // Charted only for a cell that holds a table. A cell with no table
            // has no share for the centre to withhold, and counting one for it
            // would put every unfunded cell in the tree on a series meant to
            // say that a downlink has gone quiet about capital.
            if self.region_allocation.is_some() {
                self.metrics.region_share(RegionShareOutcome::Withheld);
            }
            return;
        };
        // Read before the ledger is asked, because a refusal changes nothing
        // and this is the only fact that classifies one. The label names the
        // condition the cell verified here — a share offered under a sequence
        // no newer than the one the ledger already holds — and not a parse of
        // the refusal's message. A refusal the cell cannot classify this way
        // is journaled below and left off the series rather than filed under
        // a cause nobody established.
        let replayed = table
            .share_sequence()
            .is_some_and(|applied| sequence <= applied);
        let outcome = table.rebase(&self.config.cell_id, share, sequence);
        self.record_region_share(
            outcome,
            RegionShareOutcome::Applied,
            replayed.then_some(RegionShareOutcome::RefusedLowerSequence),
            sequence,
            grants,
            now,
        );
    }

    /// Sum the applied manifest again under its own sequence, because the
    /// grants this cell holds have changed (ADR 0039).
    ///
    /// Called after a grant is deployed, renewed or withdrawn. The node
    /// applies a payload before it deploys the plan that payload names, so
    /// the first sum over the manifest finds no grant and the table narrows
    /// to nothing; when the grant lands the same signed manifest is summed
    /// once more, under the same sequence, and the table funds. A withdrawal
    /// or a renewal under a new signature narrows by the same arithmetic,
    /// which is the safe direction. Nothing here can widen past the payload:
    /// only grants the manifest names are counted, and the centre ships a
    /// manifest only when their gross fits the share it computed. A table no
    /// payload has funded yet is left alone — a share arrives with a payload
    /// and never from a grant by itself — and the ledger refuses the
    /// re-derivation on its own if this check is ever wrong.
    fn rederive_region_share(&mut self, now: Timestamp) {
        if self.ledger_lag_holds_share(now) {
            return;
        }
        let Some(sequence) = self.policy_sequence() else {
            return;
        };
        if self.region_share_sequence() != Some(sequence) {
            return;
        }
        let Some((table, share, grants)) = self.derive_region_share(now) else {
            return;
        };
        let outcome = table.rederive(&self.config.cell_id, share, sequence);
        // No refusal outcome: a re-derivation is *defined* at the sequence
        // already applied, so "no newer than the applied" is its normal state
        // and cannot classify anything here. The refusals this call can
        // return are about whose share the table holds, which the journal
        // names and the `outcome` label deliberately does not guess at.
        self.record_region_share(
            outcome,
            RegionShareOutcome::Rederived,
            None,
            sequence,
            grants,
            now,
        );
    }

    /// The share the applied manifest names for this cell: the gross of the
    /// verified, deployed, still-live envelopes among the grants it lists,
    /// and how many there were. `None` when there is no table to re-base or
    /// no produced manifest to sum.
    fn derive_region_share(&mut self, now: Timestamp) -> Option<(RegionTable, Decimal, usize)> {
        let table = self.region_allocation.clone()?;
        let manifest = self.capital_grants()?;
        let mut share = Decimal::ZERO;
        let mut grants = 0usize;
        for deployed in self.deployed.values() {
            let envelope = &deployed.envelope;
            if !envelope.is_live(now)
                || !manifest
                    .live_grants
                    .iter()
                    .any(|named| named == envelope.signature())
            {
                continue;
            }
            match share.checked_add(envelope.gross_limit()) {
                Some(sum) => share = sum,
                None => {
                    // A share the cell cannot compute funds nothing: the
                    // table narrows to zero rather than to a number the cell
                    // guessed at, and the reason is journaled beside it.
                    self.journal.record(
                        Decision::Refused {
                            gate: "region_share".to_string(),
                            reason: format!(
                                "the grants named for this cell cannot be summed past {share}; \
                                 the region share is taken as nothing"
                            ),
                        },
                        now,
                    );
                    share = Decimal::ZERO;
                    grants = 0;
                    break;
                }
            }
            grants += 1;
        }
        Some((table, share, grants))
    }

    /// Journal what a re-base or a re-derivation did, and chart the balance,
    /// the bound and which of the two it was.
    ///
    /// `accepted` is what the caller's own call was — a re-base or a
    /// re-derivation — and `refused` is the outcome to chart if the ledger
    /// turned it down, or `None` where the caller cannot say why a refusal
    /// happened. A refusal nobody can attribute is journaled and left off the
    /// series: an `outcome` label naming a cause the cell did not establish
    /// would read on a chart as a finding.
    fn record_region_share(
        &mut self,
        outcome: Result<crate::reservation::Rebase>,
        accepted: RegionShareOutcome,
        refused: Option<RegionShareOutcome>,
        sequence: u64,
        grants: usize,
        now: Timestamp,
    ) {
        match outcome {
            Ok(rebase) => {
                self.journal.record(
                    Decision::RegionShareApplied {
                        sequence,
                        grants,
                        share: rebase.share.to_string(),
                        bound: rebase.bound.to_string(),
                        free: rebase.free.to_string(),
                        deficit: rebase.deficit.to_string(),
                    },
                    now,
                );
                self.metrics.region_allocation(Some(rebase.free));
                // The bound the ledger now enforces, from the ledger's own
                // answer rather than from the share that was offered: the
                // ceiling may have capped it, and charting the offer would
                // report a number this cell will never be allowed to commit.
                self.metrics.region_share_bound(rebase.bound);
                self.metrics.region_share(accepted);
            }
            Err(error) => {
                // The payload's own sequence check ran above, so this fires
                // only when the ledger knows something the cell does not — a
                // sibling re-based a table that was meant to be private, or a
                // share the centre's plan could not have produced.
                self.journal.record(
                    Decision::Refused {
                        gate: "region_share".to_string(),
                        reason: error.message().to_string(),
                    },
                    now,
                );
                if let Some(refused) = refused {
                    self.metrics.region_share(refused);
                }
            }
        }
    }

    /// The bound the region table enforces now, or `None` if this cell holds
    /// no table. Distinct from [`Self::region_allocation_free`]: the bound is
    /// what the cell may commit in total, and free is what is left of it.
    pub fn region_allocation_bound(&self) -> Option<Decimal> {
        self.region_allocation.as_ref().map(RegionTable::bound)
    }

    /// The sequence of the last share the region table applied, if a table
    /// is held and a share ever was.
    pub fn region_share_sequence(&self) -> Option<u64> {
        self.region_allocation
            .as_ref()
            .and_then(RegionTable::share_sequence)
    }

    /// The operator's ceiling on the region table, which no share can raise,
    /// or `None` if this cell holds no table.
    pub fn region_allocation_ceiling(&self) -> Option<Decimal> {
        self.region_allocation.as_ref().map(RegionTable::ceiling)
    }

    /// Track an instrument at a venue.
    ///
    /// A state inserted here replaces whatever the cell held for the pair
    /// wholesale, so the desk is told to forget which books it has read: a
    /// replacement can carry the same `(observed_at, observations)` pair as
    /// the state it displaced while showing a different touch, and §30.1's
    /// affected-edge filter would otherwise keep a rate no book holds.
    pub fn track(&mut self, state: VenueState) {
        self.liquidity.insert(state);
        if let Some(installed) = self.desk.as_mut() {
            installed.desk.forget_books();
        }
    }

    /// Register feature definitions into the engine this cell evaluates.
    ///
    /// The seam a composition root gives a strategy its inputs through. A
    /// cell is constructed with an engine, and until this existed nothing
    /// could add to it afterwards — so the node, which does not know at
    /// start-up which instruments its plan will name, ran every pass against
    /// an engine holding nothing: a strategy reading a computed feature
    /// compiled, deployed, and never fired, because the value it read was
    /// never computed. Two registrations of one key are one node, so
    /// redeploying a strategy registers nothing new.
    ///
    /// Bounded by [`MAX_FEATURE_NODES`], checked before anything is
    /// registered so a refused batch leaves the graph as it was. Returns how
    /// many nodes the batch added.
    pub fn register_features(
        &mut self,
        definitions: Vec<Box<dyn FeatureDefinition>>,
    ) -> Result<usize> {
        let before = self.features.graph().len();
        let fresh: BTreeSet<String> = definitions
            .iter()
            .map(|definition| definition.key())
            .filter(|key| !self.features.graph().is_defined(key))
            .map(|key| key.canonical())
            .collect();
        if before.saturating_add(fresh.len()) > MAX_FEATURE_NODES {
            return Err(Error::guard(format!(
                "registering {} more feature(s) would take this cell's engine past the \
                 {MAX_FEATURE_NODES} it evaluates per pass ({before} registered); withdraw a \
                 strategy on another instrument, or split the plan across cells",
                fresh.len()
            )));
        }
        for definition in definitions {
            self.features.register(definition)?;
        }
        Ok(self.features.graph().len().saturating_sub(before))
    }

    /// The feature engine, for reading what is registered and what it last
    /// computed.
    pub fn features(&self) -> &FeatureEngine {
        &self.features
    }

    /// Deploy a strategy, the program its plan indexes into, and the verified
    /// capital envelope it runs under.
    ///
    /// The envelope is the verified type, so a strategy cannot be deployed
    /// against a grant nobody signed. The program is taken here rather than at
    /// assembly for the reason that made this call worth changing: a cell used
    /// to be constructed with an empty arena, so a strategy whose plan pointed
    /// into a real one could be deployed, accepted, and then refuse on every
    /// pass of `work` — a cell that looked healthy, held a strategy, and could
    /// not evaluate it. Every reason that can be established without the market
    /// is established here instead, and a deployment that returns `Ok` is one
    /// the cell can actually run:
    ///
    /// * the envelope names this cell,
    /// * the program is internally consistent,
    /// * every node the plan names exists in that program,
    /// * the strategy fits the cell's evaluation budget.
    ///
    /// What deliberately is *not* checked here is whether the feature engine
    /// will produce the inputs the strategy reads. That depends on the market —
    /// a feature can be registered and still undefined for want of a quote —
    /// so it stays a per-pass judgement the runtime makes against the vector it
    /// was actually handed.
    ///
    /// Deployed this way the strategy names no [`PricingPolicy`], and every
    /// intent it raises is refused under the `pricing` gate until it is
    /// deployed through [`Self::deploy_with_pricing`]. The refusal is the
    /// safe default: a cell that guessed a pricing would either cross
    /// spreads nobody budgeted or rest orders nothing withdraws.
    pub fn deploy(
        &mut self,
        strategy: CompiledStrategy,
        program: Program,
        envelope: VerifiedEnvelope,
    ) -> Result<()> {
        self.install(strategy, program, envelope, None)
    }

    /// [`Self::deploy`], naming how the strategy's intents are priced.
    ///
    /// A `RestAtMid` policy is validated here as it is in
    /// [`PricingPolicy::rest_at_mid`], so a literal built around the
    /// constructor is refused at the same seam.
    pub fn deploy_with_pricing(
        &mut self,
        strategy: CompiledStrategy,
        program: Program,
        envelope: VerifiedEnvelope,
        pricing: PricingPolicy,
    ) -> Result<()> {
        let pricing = match pricing {
            PricingPolicy::Marketable => pricing,
            PricingPolicy::RestAtMid { time_to_live } => PricingPolicy::rest_at_mid(time_to_live)?,
        };
        self.install(strategy, program, envelope, Some(pricing))
    }

    fn install(
        &mut self,
        strategy: CompiledStrategy,
        program: Program,
        envelope: VerifiedEnvelope,
        pricing: Option<PricingPolicy>,
    ) -> Result<()> {
        if envelope.cell() != self.config.cell_id {
            return Err(Error::denied(format!(
                "an envelope for cell {} cannot deploy into {}",
                envelope.cell(),
                self.config.cell_id
            )));
        }
        if envelope.strategy() != strategy.id() {
            return Err(Error::denied(format!(
                "an envelope for strategy {} cannot deploy {}",
                envelope.strategy().as_str(),
                strategy.id().as_str()
            )));
        }

        // `NodeRef` is an index. A plan naming a node the arena does not hold
        // is the case where an out-of-range read would be the *lucky* outcome:
        // in a larger arena the index resolves, to a node belonging to some
        // other strategy, and the cell emits a signal computed from arithmetic
        // nobody wrote for it.
        program.validate()?;
        for node in strategy.plan() {
            if program.node(*node).is_none() {
                return Err(Error::invalid(format!(
                    "strategy {} plans node {} and the program it was deployed \
                     with holds {} node(s); the plan and the program do not \
                     belong together",
                    strategy.id().as_str(),
                    node.index(),
                    program.len()
                )));
            }
        }

        // ADR 0083's deploy stage. A learned function reaches this cell only
        // inline, as `Op::Model`, and every one the plan carries must be a
        // model the centre promoted — named, at its digest, in the manifest
        // this cell holds. Checked after the membership loop above, so every
        // node the walk visits is known to exist.
        self.check_models_promoted(&strategy, &program)?;

        // `with_budget` refuses a program it could not evaluate in bounded
        // time. Doing it here means an over-budget strategy is refused by the
        // deployment that shipped it rather than silently, later, by a market
        // that moved.
        let runtime = StrategyRuntime::with_budget(program, self.config.strategy_budget)?;
        if strategy.cost() > runtime.budget() {
            return Err(Error::guard(format!(
                "strategy {} needs {} nodes and this cell evaluates at most {}",
                strategy.id().as_str(),
                strategy.cost(),
                runtime.budget()
            )));
        }

        // The grant's own clock, for the share: this method takes no
        // timestamp, so `is_live` is judged at the instant the envelope was
        // verified, which is the latest instant it knows and one the grant
        // is live at by construction. A sibling grant that has expired since
        // is counted until the next pass or payload — every order still
        // checks its own envelope's window, and the centre named only grants
        // live at its own clock, so the sum stays inside the centre's share.
        let verified_at = envelope.verified_at();
        // The strategy's realised loss and any fill it could not price carry
        // across a redeploy unless this grant was issued after them — see
        // `RealisedLedger::redeployed`. A plan that changes one rule redeploys
        // under the grant it lost money under, and a drawdown that an
        // unsigned redeploy cleared would be a limit anyone holding the call
        // could reset. The envelope states no issue instant a cell can read;
        // its window is the statement of one, and an instant before its
        // expiry at which it is not live is exactly an instant before it was
        // granted.
        let owner = envelope.strategy().as_str().to_string();
        self.realised.redeployed(&owner, |at| {
            at < envelope.expires_at() && !envelope.is_live(at)
        });
        let utilisation = Utilisation {
            realised_loss: self.realised.realised_loss(&owner),
            ..Utilisation::default()
        };
        let deployed = Deployed {
            strategy,
            runtime,
            envelope,
            utilisation,
            class: StrategyClass::PriceOnly,
            pricing,
        };
        // Named before it is installed, so a plan that cannot be encoded to
        // be named is refused here and not run under no identity at all.
        let admitted = Self::plan_admitted(&owner, &deployed)?;
        self.deployed.insert(owner, deployed);
        self.journal.record(admitted, verified_at);
        // A grant the applied manifest names is now held, so the share the
        // manifest carries can be summed against it — see
        // `rederive_region_share`.
        self.rederive_region_share(verified_at);
        Ok(())
    }

    /// Refuse a plan whose inline model the cell's manifest does not name.
    ///
    /// The manifest is the policy's `trained_models` slot, a map from model
    /// name to [`DistilledModel::digest`] — the model's own content identity,
    /// which the cell can compute from the inline value without reaching for
    /// any library above it. A plan's model is admitted only when the
    /// manifest names it under its own name at its own digest: a match on
    /// the digest alone would let promoted weights ship under an unpromoted
    /// name, and a match on the name alone is the whole failure this guards
    /// against — a plan carrying a model nobody promoted, and the deploy
    /// stage then a formality that reads as a control.
    ///
    /// **An absent manifest admits a plan with no inline model and refuses
    /// one with any.** The slot is produced by `qip-api`'s mesh from the
    /// kernel's promoted set (`Platform::model_manifest_targeted`; locate it
    /// with `grep -n 'payload.trained_models' backend/crates/apps/qip-api/src/mesh.rs`,
    /// read 2026-10-31; this said "produced nowhere" until then), so a cell
    /// holds a manifest only once a policy carrying one has reached it. Until
    /// then every plan carrying a model is refused and every plan without
    /// one is unaffected. That is the fail-closed reading: a cell that holds no list of promoted models
    /// has no grounds to say a model was promoted. Freshness is deliberately
    /// not consulted — the slot's staleness narrows the cell's capability
    /// table elsewhere, and a stale manifest is still the last set the
    /// centre signed, so refusing anything outside it is the safe direction.
    ///
    /// [`DistilledModel::digest`]: qip_strategy::model::DistilledModel::digest
    fn check_models_promoted(&self, strategy: &CompiledStrategy, program: &Program) -> Result<()> {
        let manifest = self.trained_models();
        for node in program.reachable_from(strategy.plan()) {
            let Some(Node {
                op: Op::Model { model, .. },
                ..
            }) = program.node(node)
            else {
                continue;
            };
            // The manifest names the model by the fixed-shape digest of its
            // canonical form, computed by the one function the kernel issues it
            // with (R12-FABRIC-7060); the canonical form is what the pack signs.
            let digest = qip_contracts::policy::ModelManifest::digest_of(&model.digest());
            let Some(manifest) = manifest else {
                return Err(Error::denied(format!(
                    "strategy {} carries model `{}` inline and this cell holds no model \
                     manifest; ship the manifest in the policy's `trained_models` slot before \
                     deploying a plan that carries a model — a model nobody promoted is not one \
                     this cell may evaluate",
                    strategy.id().as_str(),
                    model.name()
                )));
            };
            if manifest.models.get(model.name()) != Some(&digest) {
                return Err(Error::denied(format!(
                    "strategy {} carries model `{}` at digest {digest} inline and the manifest \
                     this cell holds does not name it; promote the model and ship the manifest \
                     naming it before deploying the plan — a model nobody promoted is not one \
                     this cell may evaluate",
                    strategy.id().as_str(),
                    model.name()
                )));
            }
        }
        Ok(())
    }

    /// The pricing policy a deployed strategy was given, if any.
    pub fn pricing_of(&self, strategy: &str) -> Option<PricingPolicy> {
        self.deployed
            .get(strategy)
            .and_then(|deployed| deployed.pricing)
    }

    /// Declare which pause rules govern an already-deployed strategy.
    ///
    /// Separate from [`Self::deploy`] so that classification is an explicit
    /// act rather than a defaulted parameter nobody reads. `PriceOnly` is the
    /// deploy-time default because it is true of everything shipped today; a
    /// strategy that consumes world events must say so, and saying so is what
    /// makes the degradation table able to pause it.
    pub fn classify(&mut self, strategy: &str, class: StrategyClass) -> Result<()> {
        match self.deployed.get_mut(strategy) {
            Some(deployed) => {
                deployed.class = class;
                // The class is inside the deployment digest, so the digest
                // the admission recorded no longer names what runs.
                let at = deployed.envelope.verified_at();
                let admitted = Self::plan_admitted(strategy, deployed)?;
                self.journal.record(admitted, at);
                Ok(())
            }
            None => Err(Error::invalid(format!(
                "no strategy named {strategy} is deployed in this cell, so there is nothing to \
                 classify"
            ))),
        }
    }

    pub fn deployed_strategies(&self) -> Vec<&str> {
        self.deployed.keys().map(String::as_str).collect()
    }

    /// The content identity of what a deployed strategy runs: SHA-256 over
    /// its compiled form — rules, parameters, plan and cost — the program
    /// that plan indexes into, its pause class and its pricing policy.
    /// `None` for a strategy that is not deployed.
    ///
    /// The cell's answer to "is this still the package I was given"
    /// (MODEL-015). A deployed strategy is replaced only by
    /// [`Self::deploy`] and removed only by [`Self::withdraw`], so a digest
    /// that moved between two passes with neither call in between is the
    /// silent adaptation the blueprint forbids: fills, slippage or a venue's
    /// behaviour rewriting what trades without a promotion. The capital
    /// envelope is deliberately outside the digest — utilisation is charged
    /// on every pass and a grant the centre renews is a different act with
    /// its own record.
    pub fn deployment_digest(&self, strategy: &str) -> Result<Option<String>> {
        self.deployed
            .get(strategy)
            .map(|deployed| Self::digest_of(strategy, deployed))
            .transpose()
    }

    fn digest_of(strategy: &str, deployed: &Deployed) -> Result<String> {
        let unencodable = |error: serde_json::Error| {
            Error::invalid(format!(
                "the deployment of {strategy} could not be encoded to be named by digest: \
                 {error}; redeploy it from a plan that serialises"
            ))
        };
        let compiled = serde_json::to_string(&deployed.strategy).map_err(unencodable)?;
        let program = serde_json::to_string(deployed.runtime.program()).map_err(unencodable)?;
        let pricing = match deployed.pricing {
            None => "unpriced".to_string(),
            Some(PricingPolicy::Marketable) => "marketable".to_string(),
            Some(PricingPolicy::RestAtMid { time_to_live }) => {
                format!("rest_at_mid:{}", time_to_live.as_nanos())
            }
        };
        Ok(qip_core::sha256_hex(
            format!(
                "{compiled}\n{program}\n{}\n{pricing}",
                deployed.class.as_str()
            )
            .as_bytes(),
        ))
    }

    /// The journal record naming what a deployed strategy runs: its
    /// deployment digest and each inline model's own digest, by name.
    fn plan_admitted(strategy: &str, deployed: &Deployed) -> Result<Decision> {
        let program = deployed.runtime.program();
        let mut models: BTreeMap<String, String> = BTreeMap::new();
        for node in program.reachable_from(deployed.strategy.plan()) {
            if let Some(Node {
                op: Op::Model { model, .. },
                ..
            }) = program.node(node)
            {
                models.insert(model.name().to_string(), model.digest());
            }
        }
        Ok(Decision::PlanAdmitted {
            strategy: strategy.to_string(),
            digest: Self::digest_of(strategy, deployed)?,
            models: models.into_iter().collect(),
        })
    }

    /// Withdraw a deployed strategy, handing back the envelope it ran under.
    ///
    /// The path a node takes when a fresh plan no longer names a strategy,
    /// or names it differently. Refused — nothing withdrawn — while an
    /// order carrying the strategy's intent is still open at a venue: the
    /// fill that order may yet report is attributed through the strategy's
    /// contributor share, and a strategy withdrawn out from under a resting
    /// order would leave a fill the cell could book but not explain. The
    /// caller tries again once the order has filled or expired; a resting
    /// order has a time to live somebody chose, and this does not shorten it.
    ///
    /// The envelope is returned rather than dropped because it is capital
    /// the centre signed for this strategy at this cell. A plan that renames
    /// nothing but changes a rule redeploys under the same grant; a plan
    /// that drops the strategy leaves the caller holding a grant it must not
    /// spend on anything else, which `renew_capital` already refuses.
    pub fn withdraw(&mut self, strategy: &str, now: Timestamp) -> Result<VerifiedEnvelope> {
        if !self.deployed.contains_key(strategy) {
            return Err(Error::not_found(format!(
                "no strategy named {strategy} is deployed in this cell, so there is nothing to \
                 withdraw"
            )));
        }
        let open: Vec<&str> = self
            .working
            .values()
            .filter(|working| {
                working.order.closed.is_none()
                    && working
                        .net
                        .contributors
                        .iter()
                        .any(|contributor| contributor.strategy.as_str() == strategy)
            })
            .map(|working| working.order.order_id.as_str())
            .collect();
        if !open.is_empty() {
            return Err(Error::denied(format!(
                "strategy {strategy} has {} open order(s) at the venue ({}); it is withdrawn once \
                 they have filled or expired, not while a fill on them could still arrive",
                open.len(),
                open.join(", ")
            )));
        }
        let Some(deployed) = self.deployed.remove(strategy) else {
            return Err(Error::not_found(format!(
                "no strategy named {strategy} is deployed in this cell, so there is nothing to \
                 withdraw"
            )));
        };
        self.journal.record(
            Decision::StrategyWithdrawn {
                strategy: strategy.to_string(),
            },
            now,
        );
        // A grant the cell no longer runs under no longer funds its share:
        // the narrowing direction, applied at once rather than at the next
        // payload.
        self.rederive_region_share(now);
        Ok(deployed.envelope)
    }

    // --- the hot path -------------------------------------------------------

    /// Bytes in: decode, sequence, apply, and mark features dirty.
    ///
    /// Does no file or network I/O. The mirror is drained by [`Cell::flush`]
    /// precisely so that this call's cost is arithmetic and memory, never a
    /// storage system's availability.
    pub fn on_bytes(&mut self, feed: &FeedKey, bytes: &[u8], now: Timestamp) -> Result<usize> {
        let (decoded, skipped) = {
            let decoder = self.protocols.decoder_mut(&feed.venue, &feed.feed)?;
            let decoded = decoder.decode(bytes, now)?;
            // Read the counter after decoding: it is cumulative, and the
            // difference is what this call actually skipped.
            let skipped = usize::try_from(decoder.diagnostics().messages_skipped).unwrap_or(0);
            (decoded, skipped)
        };
        let count = decoded.len();
        self.observe_clock_lead(&feed.venue, &decoded, now);
        self.journal.record(
            Decision::Ingested {
                feed: format!("{}/{}", feed.venue.as_str(), feed.feed),
                decoded: count,
                skipped,
            },
            now,
        );

        // A hole whose deadline has passed is given up on before anything
        // newer is accepted, so the reset reaches the books ahead of the
        // messages that were held behind it.
        self.expire_sequence_gaps(now)?;
        if let Some(capture) = self.normalized_capture.as_mut() {
            capture.clone_from(&decoded);
        }
        let batch = self.sequencer.accept(decoded, now);
        self.absorb_sequenced(batch, Some(&feed.venue), now)?;
        // Bytes that decoded are a feed that is connected. Recorded after
        // the batch is applied, so a resumption that opened a gap is counted
        // in the reconciliation entry as the stale book it left.
        self.feed_heartbeat(&feed.venue, now);
        Ok(count)
    }

    /// [`Self::on_bytes`], returning the messages the cell's decoder
    /// normalized the bytes into, in decode order, as they were handed to
    /// the sequencer (R12-TICK-1201).
    ///
    /// The capture path needs the cell's own reading of the frame, not the
    /// publisher's: a tick lake that sealed what the venue meant to say
    /// beside a cell that read something else would replay a session the
    /// cell never saw. Separate from `on_bytes` so the hot path pays for no
    /// copy it does not use; the copy here is one frame, so bounded.
    pub fn on_bytes_normalized(
        &mut self,
        feed: &FeedKey,
        bytes: &[u8],
        now: Timestamp,
    ) -> Result<Vec<MarketMessage>> {
        self.normalized_capture = Some(Vec::new());
        let read = self.on_bytes(feed, bytes, now);
        let normalized = self.normalized_capture.take().unwrap_or_default();
        read.map(|_| normalized)
    }

    /// The feed handler's statement that `venue`'s feed is connected and
    /// current as of `now`, whether or not anything changed.
    ///
    /// A feed that publishes only what moved says nothing in a quiet market,
    /// and nothing is also what a dead feed says. The handler knows which it
    /// is and the cell cannot, so the handler says so here; a venue whose
    /// handler stops calling this — and stops delivering bytes — is silent
    /// once [`CellConfig::max_staleness`] has passed, and every order bound
    /// for it is refused under [`GATE_SILENT_FEED`].
    ///
    /// Hearing a venue that had been journaled silent records the
    /// reconciliation entry for the interval: what the cell still had resting
    /// there and how many of its books are still awaiting resynchronisation.
    pub fn feed_heartbeat(&mut self, venue: &VenueId, now: Timestamp) {
        self.feed_heard.insert(venue.clone(), now);
        let Some((silent_from, _)) = self.feed_silent.remove(venue) else {
            return;
        };
        let resting_orders = self
            .working
            .values()
            .filter(|working| working.order.closed.is_none() && working.order.venue == *venue)
            .count();
        let stale_books = self
            .liquidity
            .iter()
            .filter(|state| state.venue() == venue && state.is_stale())
            .count();
        self.journal.record(
            Decision::FeedReconciled {
                venue: venue.as_str().to_string(),
                silent_from,
                resting_orders,
                stale_books,
            },
            now,
        );
    }

    /// Measure how far ahead of this cell's clock `venue` stamped the batch
    /// just decoded, and journal the transition into or out of skew.
    ///
    /// A batch carrying no message says nothing about the venue's clock and
    /// leaves the last reading standing; a batch that does replaces it, so a
    /// venue whose clock was corrected is trusted again by the first batch
    /// that shows it.
    fn observe_clock_lead(&mut self, venue: &VenueId, decoded: &[MarketMessage], now: Timestamp) {
        let Some(lead) = decoded
            .iter()
            .map(|message| message.venue_time.since(message.capture_time))
            .max()
        else {
            return;
        };
        // The signed lead is recorded, not clamped at zero (R12-RISK-4101,
        // the 2026-10-31 ruling): a venue stamp trailing the cell's receive
        // instant proves the cell's clock runs ahead, and clamping it would
        // read that as latency rather than a clock fault.
        let limit = self.config.max_clock_skew;
        let was_skewed = self
            .clock_lead
            .get(venue)
            .is_some_and(|held| held.abs() > limit);
        let skewed = lead.abs() > limit;
        self.clock_lead.insert(venue.clone(), lead);
        if skewed != was_skewed {
            self.journal.record(
                Decision::ClockSkew {
                    venue: venue.as_str().to_string(),
                    skewed,
                    skew_ms: lead.as_millis(),
                    limit_ms: limit.as_millis(),
                },
                now,
            );
        }
    }

    /// The [`Capability::Clock`] row as this cell measures it: fresh while
    /// every measured venue is within [`CellConfig::max_clock_skew`] in either
    /// direction, stale while some are not, unavailable while all are
    /// (including a cell clock running ahead of every venue it measures), and
    /// `None` before any venue has been measured.
    ///
    /// One function for [`Self::narrowing`] and [`Self::clock_uncertainty`]
    /// so the row the pass sizes against and the row a captured event's
    /// uncertainty is widened by cannot disagree about the same clock.
    fn clock_row(&self) -> Option<Freshness> {
        if self.clock_lead.is_empty() {
            return None;
        }
        let skewed = self
            .clock_lead
            .keys()
            .filter(|venue| self.clock_skewed(venue))
            .count();
        Some(if skewed == 0 {
            Freshness::Fresh
        } else if skewed < self.clock_lead.len() {
            Freshness::Stale
        } else {
            Freshness::Unavailable
        })
    }

    /// The clock uncertainty — a half-width — an event captured from `venue`
    /// must be stored with, given the `lead` its own venue stamp showed over
    /// this cell's receive instant (R12-RES-7103).
    ///
    /// Never narrower than `lead`, and wider where the cell knows more:
    ///
    /// * A venue the cell has measured carries at least the largest lead its
    ///   last batch showed. Clock error belongs to the pair of clocks, not to
    ///   one message: a batch whose worst message led by two seconds proves
    ///   the pair is out by two seconds for the level message beside it too.
    /// * A venue the cell has **not** measured, while the clock row is stale
    ///   or unavailable, carries at least the widest lead any measured venue
    ///   shows. From one venue the cell cannot tell which of the two clocks
    ///   is wrong; once some venue proves a skew past the tolerance the
    ///   cell's own clock is a suspect, and an event from a venue nobody
    ///   measured, stored with only its own lead, is a precision-sensitive
    ///   label written down as exact beside a clock the cell has already
    ///   stopped trading against.
    ///
    /// A fresh or unobserved row widens nothing for an unmeasured venue: no
    /// venue has shown a skew, and widening on a number nobody computed is
    /// the failure [`DegradationState::pauses_cross_venue_ordering`] refuses
    /// for the pause.
    ///
    /// A negative `lead` is refused, not floored: it is a subtraction that
    /// ran the wrong way. A caller whose stamp trails receipt — which proves
    /// nothing about the clock — floors it at zero itself, where the reason
    /// is visible.
    pub fn clock_uncertainty(&self, venue: &VenueId, lead: Duration) -> Result<Duration> {
        if lead < Duration::ZERO {
            return Err(Error::invalid(format!(
                "a negative clock lead ({} ns) was offered for an event from {}; a lead is the \
                 venue stamp's distance ahead of receipt, and the caller floors it at zero \
                 where the stamp trails",
                lead.as_nanos(),
                venue.as_str()
            )));
        }
        if let Some(measured) = self.clock_lead.get(venue) {
            return Ok(lead.max(measured.abs()));
        }
        match self.clock_row() {
            Some(Freshness::Stale | Freshness::Unavailable) => {
                let widest = self
                    .clock_lead
                    .values()
                    .map(|lead| lead.abs())
                    .max()
                    .unwrap_or(Duration::ZERO);
                Ok(lead.max(widest))
            }
            Some(Freshness::Fresh) | None => Ok(lead),
        }
    }

    /// Whether any venue's last batch stamped messages more than the bound
    /// away from this cell's clock, either ahead of it or behind it (behind
    /// means the cell's own clock runs ahead).
    fn clock_skewed(&self, venue: &VenueId) -> bool {
        self.clock_lead
            .get(venue)
            .is_some_and(|lead| lead.abs() > self.config.max_clock_skew)
    }

    /// Why no new order may go to `venue` right now, if its feed is silent
    /// or it is quarantined: the gate to refuse under and the reason.
    ///
    /// The one predicate venue selection, the routing gates and cycle
    /// admission all read, so the three cannot disagree about which venues
    /// are withheld. Computed from the receipt times and the health record
    /// themselves, never from the journaled sets, so a path that runs before
    /// [`Self::review_venues`] has journaled the incident is refused all the
    /// same.
    fn venue_withheld(&self, venue: &VenueId, now: Timestamp) -> Option<(&'static str, String)> {
        if self.clock_skewed(venue) {
            let lead = self
                .clock_lead
                .get(venue)
                .copied()
                .unwrap_or(Duration::ZERO);
            let relation = if lead.as_nanos() < 0 {
                "behind"
            } else {
                "ahead of"
            };
            return Some((
                GATE_CLOCK_SKEW,
                format!(
                    "the feed for {} stamped messages {} ms {} this cell's clock, past \
                     the {} ms tolerated; one of the two clocks is wrong and nothing is sent \
                     against a price that cannot be placed in time until a batch shows the \
                     venue's time within the tolerance of the cell's",
                    venue.as_str(),
                    lead.abs().as_millis(),
                    relation,
                    self.config.max_clock_skew.as_millis()
                ),
            ));
        }
        if let Some(heard) = self.feed_heard.get(venue) {
            let age = now.since(*heard);
            if age.as_nanos() > self.config.max_staleness.as_nanos() {
                return Some((
                    GATE_SILENT_FEED,
                    format!(
                        "the feed for {} has been silent for {} ms, past the {} ms a book may \
                         go unrefreshed; its prices are from before the silence and nothing \
                         is sent against them until the feed is heard again",
                        venue.as_str(),
                        age.as_millis(),
                        self.config.max_staleness.as_millis()
                    ),
                ));
            }
        }
        // The verdict is the reject-rate one alone; a zero typical latency
        // charges nothing. The cell does publish each venue's first answer
        // (`EDGE_VENUE_ACK_LATENCY_MILLIS`, recorded in `confirm`), but only
        // for orders the venue answered, so a venue that answers nothing
        // would read as fast here; feeding it in is a separate decision.
        let assessment = self
            .venue_health
            .as_ref()?
            .assess(venue, Duration::ZERO, now);
        match assessment.verdict {
            HealthVerdict::Quarantined { until, reason } => Some((
                GATE_VENUE_QUARANTINE,
                format!("{reason}; quarantined until {until}"),
            )),
            HealthVerdict::Healthy | HealthVerdict::Degraded { .. } => None,
        }
    }

    /// Journal each venue's passage into silence or quarantine once, at the
    /// first pass that finds it there.
    ///
    /// The refusals in `route_for` say why one order was not sent; a cell
    /// with a second venue routes around the first and refuses nothing, so
    /// without this the chain of a cell that quietly stopped using a venue
    /// would not say that it had, or why. Run before the halt check: a
    /// halted cell that loses a feed has still lost a feed.
    fn review_venues(&mut self, now: Timestamp, report: &mut WorkReport) {
        let limit = self.config.max_staleness;
        let silent: Vec<(VenueId, Timestamp)> = self
            .feed_heard
            .iter()
            .filter(|(venue, heard)| {
                !self.feed_silent.contains_key(*venue)
                    && now.since(**heard).as_nanos() > limit.as_nanos()
            })
            .map(|(venue, heard)| (venue.clone(), *heard))
            .collect();
        for (venue, last_heard) in silent {
            let entry = self
                .journal
                .record(
                    Decision::FeedSilent {
                        venue: venue.as_str().to_string(),
                        last_heard,
                        limit_ms: limit.as_millis(),
                    },
                    now,
                )
                .sequence;
            self.feed_silent.insert(venue, (last_heard, entry));
        }

        let Some(health) = self.venue_health.as_ref() else {
            return;
        };
        let mut entered: Vec<(VenueId, Timestamp, String)> = Vec::new();
        let mut lapsed: Vec<VenueId> = Vec::new();
        for venue in &self.config.venues {
            match health.assess(venue, Duration::ZERO, now).verdict {
                HealthVerdict::Quarantined { until, reason } => {
                    if !self.quarantined.contains_key(venue) {
                        entered.push((venue.clone(), until, reason));
                    }
                }
                HealthVerdict::Healthy | HealthVerdict::Degraded { .. } => {
                    if self.quarantined.contains_key(venue) {
                        lapsed.push(venue.clone());
                    }
                }
            }
        }
        for venue in lapsed {
            self.quarantined.remove(&venue);
        }
        for (venue, until, reason) in entered {
            // ADR 0612: the venue's own answers moved it out of rotation,
            // which is a change in how it behaves and is recorded once, on
            // entry, like the journal line below it.
            self.record_episode(
                EpisodeKind::VenueBehaviour,
                format!(
                    "{} left rotation: {reason}; quarantined until {until}",
                    venue.as_str()
                ),
                None,
                now,
            );
            self.refuse(
                report,
                GATE_VENUE_QUARANTINE,
                &format!("{reason}; quarantined until {until}"),
                now,
            );
            self.quarantined.insert(venue, until);
        }
    }

    /// Act on each venue newly found silent, once, per
    /// [`CellConfig::feed_loss_playbook`].
    ///
    /// Run after the halt check: a halted cell sends nothing, and the offset
    /// is an order. The resting orders at the silent venue are withdrawn by
    /// [`Cell::withdraw_expired`] whatever the playbook says.
    fn apply_feed_loss_playbook(
        &mut self,
        gateway: &mut dyn Placer,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        let silent: BTreeSet<VenueId> = self.feed_silent.keys().cloned().collect();
        self.feed_loss_handled
            .retain(|venue| silent.contains(venue));
        let fresh: Vec<VenueId> = silent
            .into_iter()
            .filter(|venue| !self.feed_loss_handled.contains(venue))
            .collect();
        for venue in fresh {
            self.feed_loss_handled.insert(venue.clone());
            if self.config.feed_loss_playbook == FeedLossPlaybook::Withdraw {
                continue;
            }
            let prefix = format!("{}/", venue.as_str());
            let held: Vec<(ObjectId, Decimal)> = self
                .positions
                .iter()
                .filter(|(_, quantity)| !quantity.is_zero())
                .filter_map(|(key, quantity)| {
                    key.strip_prefix(&prefix)
                        .map(|object| (ObjectId::from_string(object), *quantity))
                })
                .collect();
            for (object_id, quantity) in held {
                self.hedge_blind_position(&venue, &object_id, quantity, gateway, now, report);
            }
        }
    }

    /// Offset `held` of `object_id`, held at the silent `blind` venue, at a
    /// venue still heard, or refuse and say why.
    fn hedge_blind_position(
        &mut self,
        blind: &VenueId,
        object_id: &ObjectId,
        held: Decimal,
        gateway: &mut dyn Placer,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        // Long is offset by selling into the bid, short by buying the ask.
        let side = if held.is_positive() {
            BookSide::Bid
        } else {
            BookSide::Ask
        };
        let quantity = held.abs();
        let target = self
            .venue_for(object_id, now)
            .filter(|venue| venue != blind && self.venue_withheld(venue, now).is_none());
        let touch = target.as_ref().and_then(|venue| {
            self.liquidity
                .get(venue, object_id)
                .and_then(|state| match side {
                    BookSide::Ask => state.best_ask(),
                    BookSide::Bid => state.best_bid(),
                })
                .map(|level| level.price)
        });
        let (Some(target), Some(price)) = (target, touch) else {
            self.refuse(
                report,
                GATE_FEED_LOSS_PLAYBOOK,
                &format!(
                    "the feed for {} is silent and the cell holds {held} {} there; no venue \
                     still heard quotes the instrument, so the position stands unhedged until \
                     the feed returns",
                    blind.as_str(),
                    object_id.as_str()
                ),
                now,
            );
            return;
        };
        // The hedge answers a fact the cell journaled: the venue fell
        // silent with a position open there. It cites that entry by
        // sequence, which `Cell::send` resolves against `feed_silent`.
        let grounds = self
            .feed_silent
            .get(blind)
            .map(|(_, entry)| vec![Ground::Evidence(format!("journal:feed_silent:{entry}"))])
            .unwrap_or_default();
        let justification = match Justification::of(grounds) {
            Ok(justification) => justification,
            Err(error) => {
                self.refuse(report, GATE_JUSTIFICATION, error.message(), now);
                return;
            }
        };
        match self.send(
            object_id,
            &target,
            side,
            quantity,
            price,
            now,
            now,
            qip_execution_engine::modes::ExecutionMode::OrderTaking,
            &justification,
            gateway,
        ) {
            Ok((order_id, simulated)) => {
                self.journal.record(
                    Decision::Hedged {
                        order_id,
                        venue: target.as_str().to_string(),
                        object: object_id.as_str().to_string(),
                        quantity: quantity.to_string(),
                        simulated,
                        grounds: justification.rendered(),
                    },
                    now,
                );
            }
            Err(error) => self.refuse(
                report,
                GATE_FEED_LOSS_PLAYBOOK,
                &format!(
                    "the feed for {} is silent and the offset of {held} {} at {} was not \
                     sent: {}",
                    blind.as_str(),
                    object_id.as_str(),
                    target.as_str(),
                    error.message()
                ),
                now,
            ),
        }
    }

    /// Give up on every sequence gap whose deadline has passed.
    ///
    /// The sequencer abandons a gap on a deadline only when it is told the
    /// time, and until this existed nothing in the cell told it: a stream
    /// that lost a message and then went quiet held everything behind the
    /// hole for ever, and the cell went on pricing off the book as it stood
    /// before the loss — a book with a silent hole in it, which is the one
    /// failure sequencing exists to prevent. Called from [`Cell::on_bytes`]
    /// before newer bytes are accepted and from [`Cell::work`] before
    /// anything reads a book, so a feed that has stopped talking is still
    /// judged on every pass.
    fn expire_sequence_gaps(&mut self, now: Timestamp) -> Result<()> {
        let batch = self.sequencer.poll(now);
        if batch.is_empty() {
            return Ok(());
        }
        // `None`: a poll knows no feed, and every gap it can touch was filed
        // under its venue on the `on_bytes` path when it opened.
        self.absorb_sequenced(batch, None, now)
    }

    /// Apply what the sequencer released and journal what it observed.
    ///
    /// Shared by [`Self::on_bytes`] and [`Self::expire_sequence_gaps`], so a
    /// gap abandoned because time passed is handled exactly as one abandoned
    /// because a message arrived. `venue` is the feed the batch came from,
    /// known only on the `on_bytes` path, and is what a newly opened gap is
    /// filed under.
    ///
    /// Every observation but a stream's first message is recorded, each
    /// under its own leading word — `gap`, `reorder`, `duplicate`,
    /// `abandoned` — so a reader counts the kinds without parsing a
    /// sentence. Duplicates are summed per stream per call rather than
    /// journaled one by one: a redundant line delivers every message twice,
    /// and an entry for each would double the journal at feed rate to say
    /// one thing.
    fn absorb_sequenced(
        &mut self,
        batch: SequencedBatch,
        venue: Option<&VenueId>,
        now: Timestamp,
    ) -> Result<()> {
        // What the sequencer released and what it gave up on, counted before
        // the batch is applied so a failing apply cannot hide a loss. A lost
        // range is `missing_to - missing_from + 1` sequences; saturating
        // because a range read off a wire that authenticates nobody is not
        // trusted to be well formed.
        let lost: u64 = batch
            .events
            .iter()
            .map(|event| match event {
                SequenceEvent::GapAbandoned {
                    missing_from,
                    missing_to,
                    ..
                } => missing_to.saturating_sub(*missing_from).saturating_add(1),
                _ => 0,
            })
            .fold(0, u64::saturating_add);
        self.metrics.feed_messages(
            u64::try_from(batch.released.len()).unwrap_or(u64::MAX),
            lost,
        );
        self.apply_batch(batch.released, now)?;
        let mut duplicates: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for event in &batch.events {
            if let SequenceEvent::Duplicate { stream, sequence } = event {
                let seen = duplicates.entry(stream.clone()).or_insert((*sequence, 0));
                seen.1 = seen.1.saturating_add(1);
                continue;
            }
            if let Some(detail) = gap_detail(event) {
                self.journal.record(
                    Decision::GapDetected {
                        stream: detail.0,
                        detail: detail.1,
                    },
                    now,
                );
            }
            let stream = match event {
                SequenceEvent::GapOpened { stream, .. }
                | SequenceEvent::GapFilled { stream, .. }
                | SequenceEvent::GapAbandoned { stream, .. } => stream,
                SequenceEvent::StreamStarted { .. } | SequenceEvent::Duplicate { .. } => continue,
            };
            // Read from the tracker rather than inferred from the event: an
            // abandoned gap can leave a second one open behind it without
            // saying so.
            let still_open = self
                .sequencer
                .tracker(stream)
                .is_some_and(|tracker| tracker.has_open_gap());
            if !still_open {
                self.open_gaps.remove(stream);
            } else if let Some(venue) = venue {
                self.open_gaps
                    .entry(stream.clone())
                    .or_insert_with(|| venue.clone());
            }
        }
        for (stream, (first, count)) in duplicates {
            self.journal.record(
                Decision::GapDetected {
                    stream,
                    detail: format!(
                        "duplicate: {count} delivery unit(s) arrived again, the first at \
                         sequence {first}; each was already applied or held and is applied once"
                    ),
                },
                now,
            );
        }
        Ok(())
    }

    /// Apply released messages to books and the feature graph.
    fn apply_batch(&mut self, messages: Vec<MarketMessage>, now: Timestamp) -> Result<()> {
        if messages.is_empty() {
            return Ok(());
        }
        for message in &messages {
            let venue = message.origin.venue.clone();
            if let MessageBody::Reset { reason } = &message.body {
                self.reset_venue_books(&venue, message, reason, now)?;
                continue;
            }
            if let Some(state) = self.liquidity.get_mut(&venue, &message.object_id) {
                // A message the book refuses is a book that would be wrong if
                // it accepted it; the refusal is recorded by the reset path,
                // not swallowed here.
                state.apply(message)?;
            }
            // R12-TICK-2062: the feature engine is told how far the venue's
            // stamp may be from the truth, so a cross-instrument feature can
            // decline to order two samples the clocks cannot separate. The
            // lead is the stamp's distance ahead of receipt, floored at zero
            // where the stamp trails, as the feed's capture floors it.
            let lead = message
                .venue_time
                .since(message.capture_time)
                .max(Duration::ZERO);
            let uncertainty = self.clock_uncertainty(&venue, lead)?;
            self.features.ingest_placed(message, uncertainty)?;
        }
        // Judged once the whole batch is in, never between two messages of
        // it: a venue moving up publishes the new bid before it withdraws
        // the old ask, and a book read between the two is crossed by the
        // order of the lines rather than by anything the venue did. An
        // auction is excluded for the reason the venue state gives — an
        // uncrossing book is expected to cross.
        // ponytail: every book the cell holds is read once per batch, which
        // is the node's sixty-four instruments at most. Collect the books a
        // batch touched if a cell ever holds enough for this to show.
        let crossed: Vec<(VenueId, ObjectId, String)> = self
            .liquidity
            .iter()
            .filter(|state| {
                !state.is_stale()
                    && state.status() != VenueStatus::Auction
                    && state.condition() == BookCondition::Crossed
            })
            .map(|state| {
                let by = state
                    .book()
                    .crossed_by()
                    .map_or_else(|| "an unmeasurable amount".to_string(), |by| by.to_string());
                (
                    state.venue().clone(),
                    state.object_id().clone(),
                    format!(
                        "the book crossed by {by} while the venue is {}; a bid above the ask \
                         is a corrupt book, not a price",
                        state.status().as_str()
                    ),
                )
            })
            .collect();
        for (venue, object_id, reason) in crossed {
            if let Some(state) = self.liquidity.get_mut(&venue, &object_id) {
                state.reset(reason.clone());
            }
            // ADR 0612: a book the venue left crossed outside an auction is
            // the microstructure fact this cell can name without a figure of
            // its own, so it is the one `Microstructure` episode recorded.
            self.record_episode(
                EpisodeKind::Microstructure,
                format!("{} {}: {reason}", venue.as_str(), object_id.as_str()),
                None,
                now,
            );
            self.mark_unreliable(&venue, &object_id, &reason, now);
        }
        Ok(())
    }

    /// Discard every book this cell holds at `venue`, because the sequencer
    /// gave up on a gap in that venue's stream.
    ///
    /// The sequencer's reset names no instrument — it carries an identifier
    /// of its own, because the messages that would have said which books
    /// were touched are the ones that were lost. Applied by instrument, as
    /// every other message is, it therefore matched no book: the gap was
    /// journaled as having reset the affected books and reset none, and the
    /// cell went on pricing from depth it had just been told was wrong, and
    /// the messages held behind an abandoned gap were then applied to books
    /// still carrying everything from before the hole. So the reset is
    /// fanned out here to each book at the venue and to that
    /// instrument's features, under the instrument's own identifier.
    // ponytail: every book at the venue, not only those on the gapped
    // stream — books are keyed by venue and instrument, not by feed. Key
    // them by stream if a venue ever carries feeds worth isolating.
    fn reset_venue_books(
        &mut self,
        venue: &VenueId,
        reset: &MarketMessage,
        reason: &str,
        now: Timestamp,
    ) -> Result<()> {
        let objects: Vec<ObjectId> = self
            .liquidity
            .iter()
            .filter(|state| state.venue() == venue)
            .map(|state| state.object_id().clone())
            .collect();
        for object_id in objects {
            let message = MarketMessage::new(
                object_id.clone(),
                reset.origin.clone(),
                MessageBody::Reset {
                    reason: reason.to_string(),
                },
                reset.venue_time,
                reset.capture_time,
            );
            if let Some(state) = self.liquidity.get_mut(venue, &object_id) {
                state.apply(&message)?;
            }
            self.features.ingest(&message)?;
            self.mark_unreliable(venue, &object_id, reason, now);
        }
        Ok(())
    }

    /// Journal one book's discard and remember when it happened.
    fn mark_unreliable(
        &mut self,
        venue: &VenueId,
        object_id: &ObjectId,
        reason: &str,
        now: Timestamp,
    ) {
        self.unreliable_since
            .entry((venue.as_str().to_string(), object_id.as_str().to_string()))
            .or_insert(now);
        // R12-RES-7102: every feature of the instrument, and every feature
        // computed from one, is held out of the pass's vector from this
        // instant until `apply_snapshot` rebuilds the book. Without it the
        // increments that keep arriving after the discard rebuilt the
        // engine's copy of the book piecemeal, and a crossed book was never
        // discarded from the engine at all — either way a strategy read a
        // price from a book the cell had just refused to price from, and the
        // signal it raised was a label for training.
        self.features.quarantine(object_id, now);
        self.journal.record(
            Decision::BookReset {
                venue: venue.as_str().to_string(),
                object: object_id.as_str().to_string(),
                reason: reason.to_string(),
            },
            now,
        );
        if let Some(installed) = self.desk.as_mut() {
            installed.desk.forget_books();
        }
    }

    /// The books the cell is waiting on the feed handler to rebuild.
    ///
    /// The cell's request for a snapshot. It is a standing one — read every
    /// pass by whatever owns the feed — because the cell does no I/O and so
    /// cannot ask a venue for anything; what it can do is refuse to price
    /// from the book, which it does, and say so here until it is answered.
    pub fn snapshot_requests(&self) -> Vec<SnapshotRequest> {
        self.liquidity
            .iter()
            .filter(|state| state.is_stale())
            .map(|state| SnapshotRequest {
                venue: state.venue().clone(),
                object_id: state.object_id().clone(),
                reason: state
                    .reset_reason()
                    .unwrap_or("the book is awaiting resynchronisation")
                    .to_string(),
            })
            .collect()
    }

    /// Whether a stream of `venue` is holding messages behind a sequence gap
    /// — the condition under which [`Self::apply_snapshot`] refuses, so a
    /// feed handler can leave a snapshot request standing rather than
    /// provoke a refusal it would have to propagate.
    pub fn sequence_gap_open_at(&self, venue: &VenueId) -> bool {
        self.open_gaps.values().any(|gapped| gapped == venue)
    }

    /// Rebuild a discarded book from the venue's snapshot and price from it
    /// again.
    ///
    /// `edits` is the whole book as book edits — level sets for an
    /// aggregated book — and replaces whatever the cell held. Refused, and
    /// the book left discarded, when:
    ///
    /// * a stream of this venue still has a gap open. Continuity has not
    ///   been re-established: the messages held behind the gap will either
    ///   be released into the rebuilt book or abandoned over it, and a book
    ///   marked whole in between is whole by assertion.
    /// * the cell holds no such book, or holds one it trusts — a snapshot
    ///   over a trusted book would discard updates applied since it was cut.
    /// * the snapshot is itself crossed outside an auction.
    // ponytail: the snapshot is taken to be as of the stream's position.
    // True of the in-process feed, which cuts it synchronously; a remote
    // feed must carry the snapshot's sequence and drop older increments,
    // and that check belongs here when one exists.
    pub fn apply_snapshot(
        &mut self,
        venue: &VenueId,
        object_id: &ObjectId,
        edits: &[MessageBody],
        now: Timestamp,
    ) -> Result<()> {
        if let Some(stream) = self
            .open_gaps
            .iter()
            .find(|(_, gapped)| *gapped == venue)
            .map(|(stream, _)| stream.clone())
        {
            return Err(Error::invalid(format!(
                "stream {stream} still has a sequence gap open, so the book for {object_id} at \
                 {} cannot be declared whole: the messages held behind the gap have yet to be \
                 released or abandoned. Apply the snapshot once the gap has closed",
                venue.as_str()
            )));
        }
        let Some(state) = self.liquidity.get_mut(venue, object_id) else {
            return Err(Error::not_found(format!(
                "the cell holds no book for {object_id} at {}, so there is nothing to rebuild; \
                 track the instrument first",
                venue.as_str()
            )));
        };
        if !state.is_stale() {
            return Err(Error::invalid(format!(
                "the book for {object_id} at {} is not awaiting a snapshot; rebuilding a book \
                 the cell trusts would discard the updates applied since the snapshot was cut. \
                 Answer only what snapshot_requests names",
                venue.as_str()
            )));
        }
        state.book_mut().clear();
        for body in edits {
            state.book_mut().apply(body)?;
        }
        if state.status() != VenueStatus::Auction && state.condition() == BookCondition::Crossed {
            state.book_mut().clear();
            return Err(Error::invalid(format!(
                "the snapshot for {object_id} at {} is itself crossed; the book stays discarded \
                 until a snapshot that is a book arrives",
                venue.as_str()
            )));
        }
        state.resynchronised(now);
        // The features are cleared and rebuilt from the same edits, or they
        // would describe the handful of increments that arrived since the
        // discard — or, for a crossed book, the cross itself, which the
        // discard never cleared from the engine. Cleared here rather than
        // trusted to have been cleared at the discard, so every series that
        // resumes starts at the snapshot and no window reaches back across
        // the unreliable span.
        let origin = Origin::new(venue.clone(), "snapshot", 0, 0);
        self.features.ingest(&MarketMessage::new(
            object_id.clone(),
            origin.clone(),
            MessageBody::Reset {
                reason: "rebuilt from the venue's snapshot".to_string(),
            },
            now,
            now,
        ))?;
        for body in edits {
            self.features.ingest(&MarketMessage::new(
                object_id.clone(),
                origin.clone(),
                body.clone(),
                now,
                now,
            ))?;
        }
        let unreliable_from = self
            .unreliable_since
            .remove(&(venue.as_str().to_string(), object_id.as_str().to_string()));
        // Lifted only once no other venue's book of the same instrument is
        // still awaiting its own snapshot: the engine keys features by
        // instrument, not by venue, so a feature of an instrument listed on
        // two venues is as unreliable as the worse of its two books.
        let still_unreliable = self
            .unreliable_since
            .keys()
            .any(|(_, object)| object == object_id.as_str());
        if !still_unreliable {
            self.features.lift_quarantine(object_id);
        }
        self.journal.record(
            Decision::BookResynchronised {
                venue: venue.as_str().to_string(),
                object: object_id.as_str().to_string(),
                unreliable_from,
                levels: edits.len(),
            },
            now,
        );
        if let Some(installed) = self.desk.as_mut() {
            installed.desk.forget_books();
        }
        Ok(())
    }

    /// Record one regional episode (EXPAND-009), naming this cell and region.
    ///
    /// Private on purpose: an episode is the cell's own classification of
    /// something it observed, and a public recorder would let any caller
    /// file an observation under this cell's name that the cell never made.
    fn record_episode(
        &mut self,
        kind: EpisodeKind,
        detail: String,
        occurred_at: Option<Timestamp>,
        now: Timestamp,
    ) {
        // `CellConfig::validate` refuses a blank cell id or region, and every
        // detail constructed in this crate is non-blank. A refusal from the
        // shared contract therefore means a call site produced an invalid
        // episode; it is dropped rather than stored unvalidated.
        let Ok(mut episode) = RegionalEpisode::new(
            self.config.cell_id.clone(),
            self.config.region.clone(),
            kind,
            now,
            detail,
        ) else {
            return;
        };
        if let Some(at) = occurred_at {
            episode = episode.with_occurred_at(at);
        }
        // The cell journal's position when the episode is recorded: the last
        // entry on the chain, or none if the chain is still empty. This is
        // the lineage the episode carries to the centre (R12-EXPAND-6038).
        if let Some(entry) = self.journal.entries().last() {
            episode = episode.with_lineage(EpisodeLineage {
                journal_sequence: entry.sequence,
                journal_digest: entry.digest.clone(),
            });
        }
        self.episodes.push(episode);
        if self.episodes.len() > MAX_RETAINED_EPISODES {
            self.episodes.remove(0);
        }
    }

    /// The regional episodes this cell has recorded, oldest first, at most
    /// [`MAX_RETAINED_EPISODES`] of them.
    ///
    /// All six of [`EpisodeKind`]'s kinds are recorded, each at the seam
    /// where the fact becomes known, in [`Self::confirm_execution_reports`]
    /// and the break path:
    ///
    /// - `Anomaly` — an execution report the cell cannot book: a
    ///   non-positive quantity or price, an order id it never sent, or a
    ///   venue other than the one it sent to. The cell then halts, which is
    ///   recorded separately as the `Failure` below: the anomaly is what
    ///   arrived, the failure is the cell stopping.
    /// - `Failure` — every reconciliation break, once each.
    /// - `LatencySpike` — an order completed more than
    ///   [`LATENCY_SPIKE_THRESHOLD`] after its release.
    /// - `FillSlippage` — a fill at a price other than the order's limit,
    ///   signed by side so price improvement is not filed as a cost.
    ///
    /// - `Microstructure` — a book the venue left crossed outside an
    ///   auction, when the cell discards it (ADR 0612).
    /// - `VenueBehaviour` — a venue entering quarantine on its reject rate
    ///   (ADR 0612). Drift, queue behaviour and fee or latency-profile changes
    ///   need a detector with a figure nobody has given, and are not recorded.
    pub fn episodes(&self) -> &[RegionalEpisode] {
        &self.episodes
    }

    /// One pass of decide-and-act.
    ///
    /// Every gate that refuses records why, in order, so the reason a cell was
    /// quiet is reconstructable without re-running it.
    pub fn work(&mut self, now: Timestamp, gateway: &mut dyn Placer) -> Result<WorkReport> {
        self.refresh_credential_halt(now);
        let mut report = WorkReport {
            halted: self.is_halted(),
            ..WorkReport::default()
        };
        match self.work_into(now, gateway, &mut report) {
            Ok(()) => Ok(report),
            Err(error) => {
                // ADR 0209: what a failed pass sent is still what ran. Kept
                // for the caller to take and ship, never dropped with the
                // error; a failed pass that sent nothing has nothing to bill.
                if !report.orders.is_empty() {
                    match report.refusals.last().map(|(gate, _)| gate.clone()) {
                        Some(gate) => {
                            report.failed_pass = Some(FailedPass {
                                gate,
                                pass: self.pass,
                            });
                            self.failed_report = Some(report);
                        }
                        // Fail closed: a failed pass that recorded no
                        // refusal names no gate to mark it with, and an
                        // unmarked report is never shipped.
                        None => {
                            self.journal.record(
                                Decision::Refused {
                                    gate: GATE_FAILED_PASS_UNMARKED.to_string(),
                                    reason: format!(
                                        "pass {} failed after sending {} order(s) and recorded no \
                                     refusal to mark its report with; the report is refused \
                                     whole rather than shipped unmarked: {}",
                                        self.pass,
                                        report.orders.len(),
                                        error.message()
                                    ),
                                },
                                now,
                            );
                        }
                    }
                }
                Err(error)
            }
        }
    }

    /// The report of the last pass that failed after sending at least one
    /// order, taken once (ADR 0209). `None` when no such pass is waiting.
    pub fn take_failed_report(&mut self) -> Option<WorkReport> {
        self.failed_report.take()
    }

    /// [`Self::work`]'s pass, into a report the caller owns, so an error
    /// leaves the orders already sent where [`Self::work`] can keep them.
    fn work_into(
        &mut self,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        // Recorded before the halt check, so a halted cell still counts its
        // passes. A refusal count with no pass count underneath it cannot tell
        // "nothing was refused" from "the cell never ran".
        self.metrics.work_pass();
        // Counted before the halt check too, for the crossing window: a
        // `Passes` interval that skipped halted passes would stretch over
        // more wall time the longer the cell was stopped.
        self.pass = self.pass.saturating_add(1);
        // Local book and funding state is read before the halt check, for the
        // same reason the pass count is: a halted cell's report must still
        // state the last trades and short carry its books hold (R12-REFLEX-5038).
        self.read_local_state(report);

        // Region holds are pass-scoped: each is committed or released before
        // its pass ends. This is the backstop for the path that did neither —
        // most plausibly an error propagating out of phase three — and it runs
        // before the halt check so a cell that halts mid-incident does not pin
        // its region's capital for as long as the halt lasts. Journaled rather
        // than silent: a hold reaching here means a release site was missed,
        // and that is a defect an operator should be able to find afterwards.
        let abandoned = match self.region_allocation.as_ref() {
            Some(allocation) => allocation.sweep_before(&self.config.cell_id, self.pass),
            None => Vec::new(),
        };
        for (id, amount) in abandoned {
            self.journal.record(
                Decision::Refused {
                    gate: "region_reservation_abandoned".to_string(),
                    reason: format!(
                        "the region hold {id} outlived its pass holding {amount}; it has been \
                         returned to the allocation"
                    ),
                },
                now,
            );
        }
        // Published before the halt check, so a halted cell still reports what
        // its region has left rather than going dark on the number.
        self.metrics
            .region_allocation(self.region_allocation.as_ref().map(RegionTable::free));
        // §29.2 and §32.1, published before the halt check for the reason
        // the region allocation above is: a halted cell that goes dark on
        // its own limits reads exactly like a cell that has none. Accrued
        // first, so the headroom on the gauge is what this pass holds
        // rather than what the last pass that sent something left behind —
        // a cell quiet for an hour would otherwise publish the bucket it
        // drained an hour ago and an operator would read a spent budget as
        // the cause of the silence it is not.
        self.budget.refill_all(now);
        self.metrics.quote_budget(&self.budget.summary());
        // The number that says the dispersion gate has nothing to judge
        // with. Every venue unmeasured is the state in which that gate
        // admits every cycle, and it looks identical to a gate that is
        // passing unless this is on a chart.
        self.metrics
            .fill_time_unmeasured(self.fill_times.unmeasured());
        // The age of the book this pass decides on, per venue heard, before
        // the halt check: a halted cell with a dead feed is the case the
        // `market-data-freshness` objective most needs to see. A venue never
        // heard has no age and publishes none rather than a number nobody
        // measured.
        for (venue, heard) in &self.feed_heard {
            // A heartbeat stamped after this pass's clock is not an age; it
            // is two clocks disagreeing, and recording it as zero would read
            // as a perfectly fresh book.
            if now >= *heard {
                self.metrics.book_age(venue, now.since(*heard));
            }
        }
        // §56.2 rule 21's silence, made a number for the same reason: a
        // venue with no settlement terms has every dependent leg admitted
        // unjudged, and a chart on which that reads as zero refusals is a
        // chart that says the settlement gate is passing.
        self.metrics
            .settlement_unprojected(self.config.unprojected_settlement_venues());
        // §36.3's two, published before the halt check for the reason every
        // gauge above is: a halted cell that goes dark on how many of its
        // peers have gone dark, or on how many venues it has yet to
        // reconcile against, reads exactly like a cell with neither problem.
        // "Nothing is dark and nothing is outstanding" is the finding an
        // operator is looking for during somebody else's incident.
        self.record_dark_regions();
        self.record_awaiting_reconciliation();
        // A gap's deadline, passed here because nothing else passes it. The
        // sequencer abandons a gap on a clock it has to be handed, and until
        // this line the cell handed it one only when a message arrived — so
        // a feed that went quiet behind a gap kept its book, unmarked, for
        // as long as it stayed quiet. Before the halt check: a halted cell's
        // books go wrong like any other's.
        self.expire_sequence_gaps(now)?;
        self.review_venues(now, report);

        self.record_halt();

        // What the venue has done with the orders already out, before the
        // halt check: a halted cell sends nothing, and still has to learn
        // what filled, because a fill it does not confirm is a fill the
        // reconciler will read as unknown to it.
        report.fills = self.confirm_execution_reports(gateway, now);
        // And what has rested long enough. Also before the halt check:
        // withdrawing is not sending, and a halted cell with orders resting
        // at a price the market has left is exactly the cell that should
        // withdraw them.
        self.withdraw_expired(gateway, now);

        if report.halted {
            // Books keep absorbing and the journal keeps recording while
            // halted. A cell that stops seeing the market cannot tell whether
            // it is safe to resume. The gate names which halt is in force,
            // because the two release disciplines are different and an
            // operator staring at a quiet cell needs to know which door to
            // knock on.
            let gate = if self.autonomy.kill_switch().is_globally_tripped() {
                "kill_switch"
            } else if self.policy_halted {
                "policy_halt"
            } else if self.polled_halt.is_some() {
                "polled_halt"
            } else if self.deployment_halted() {
                GATE_DEPLOYMENT_HALT
            } else if self.credential_halted {
                GATE_CREDENTIAL_EXPIRY
            } else if self.ledger_lag_halted {
                GATE_LEDGER_LAG
            } else {
                GATE_JOURNAL_PRESSURE
            };
            let reason = if gate == GATE_LEDGER_LAG {
                self.ledger_lag_cause.map_or_else(
                    || "the cell is halted".to_string(),
                    LedgerLagCause::describe,
                )
            } else {
                "the cell is halted".to_string()
            };
            self.refuse(report, gate, &reason, now);
            return Ok(());
        }
        // R12-REFLEX-7061: a pass is formed only under a payload inside its
        // half-open validity window [issued_at, issued_at + valid_for). At
        // exactly expires_at with no grace the pass refuses. The pass reads
        // and journals its degradation state below first, so the gauges and
        // chain still show the aged table, then refuses before any signal or
        // order is formed. An expired package forms no feed-loss hedge
        // either; withdrawals and fill confirmations above still run.
        let expired_policy = self.policy.as_ref().and_then(|policy| {
            let payload = policy.payload();
            let expires_at = payload.issued_at.saturating_add(payload.valid_for);
            (now < payload.issued_at || now >= expires_at).then(|| {
                format!(
                    "the applied policy payload (sequence {}) is outside its validity window: \
                     issued at {}, valid for {} ns, now {} — no new order is formed until the \
                     centre ships a fresh payload",
                    payload.sequence,
                    payload.issued_at,
                    payload.valid_for.as_nanos(),
                    now
                )
            })
        });
        if expired_policy.is_none() {
            self.apply_feed_loss_playbook(gateway, now, report);
        }

        // The class of the gateway this pass was handed, before a signal is
        // raised or a net is formed. `Cell::send` refuses each order at the
        // seam and is the guarantee; this is what makes a live-class gateway
        // *visible*. Without it a misconfigured cell is silent on every quiet
        // pass and errors out of the middle of a busy one, so the series an
        // operator would look at — `qip_edge_refusals_total{gate}` — never
        // moves until the cell happens to want to trade.
        //
        // Placed after the halt check because a halted cell is already sending
        // nothing and the halt gate is the one an operator must act on first;
        // placed before the confirmation and withdrawal above would have been
        // wrong for the opposite reason, since learning what filled and pulling
        // resting orders back both *reduce* exposure.
        if !gateway.is_simulated() {
            let reason = format!(
                "the gateway this cell was handed reports itself live and the cell's ceiling is \
                 {}; no order is formed this pass. Attach a simulated gateway, or stop the cell",
                self.autonomy.ceiling().as_str()
            );
            self.refuse(report, GATE_LIVE_VENUE, &reason, now);
            return Ok(());
        }

        // §36.3's node-crash row: a cell that restarted forms no order until
        // every venue's own account has agreed with its record. Placed after
        // the halt and gateway gates, which are the two an operator must act
        // on first, and before anything that could raise a signal — a
        // strategy that ran here would price against a book whose venue may
        // still be holding size this process cannot see.
        //
        // The borrow ends before the refusal, because `refuse` takes the cell
        // mutably to journal and count what it refused.
        let awaiting = self
            .resume
            .as_ref()
            .map(|discipline| (discipline.reason().to_string(), discipline.pending()));
        if let Some((reason, pending)) = awaiting {
            let detail = format!(
                "this cell is reconciling before it resumes ({reason}) and {} venue(s) have not \
                 answered — {}; §36.3 reconciles against every venue, including resting orders \
                 and quotes, before resuming, so no order is formed this pass",
                pending.len(),
                pending.join(", ")
            );
            self.refuse(report, GATE_AWAITING_RECONCILIATION, &detail, now);
            return Ok(());
        }

        // The degradation table, consulted once per pass. Everything below
        // reads the same narrowing, so a payload applied mid-pass changes the
        // next pass, never half of this one.
        let narrowing = self.narrowing(now);
        // The journal wire compounds with the degradation table rather than
        // replacing it: both narrow, and a pass is sized by the stricter
        // product. A product that cannot be represented narrows to nothing,
        // the same asymmetry the table keeps.
        // And the clock: a venue time that cannot be placed against this
        // cell's own clock widens the uncertainty on every price it quoted,
        // which §6.2 answers with a smaller size. Only this dependency row is
        // compounded here — the ledger is already the journal wire's, and the
        // feed and session rows act per venue through their own gates.
        // And custody, on a cell armed for it (ADR 0242): a position the
        // cell cannot confirm the venue still holds is sized smaller.
        let custody = if self.config.custody_statements {
            self.degradation
                .multiplier(Capability::Custody, narrowing.observed(Capability::Custody))
        } else {
            Decimal::ONE
        };
        let multiplier = narrowing
            .sizing_multiplier()
            .checked_mul(self.journal_sizing_multiplier())
            .and_then(|size| {
                size.checked_mul(
                    self.degradation
                        .multiplier(Capability::Clock, narrowing.observed(Capability::Clock)),
                )
            })
            .and_then(|size| size.checked_mul(custody))
            .unwrap_or(Decimal::ZERO);
        // Freshness is a function of `now`, so this is the instant it becomes
        // known and the only instant at which the recorded value is what the
        // cell actually sized against. Before this the whole table was
        // formatted into a journal string and discarded.
        self.metrics.narrowing(&narrowing);
        // And the chain, when the reading has moved since the chain last
        // stated it. A payload's slots age on the cell's own clock, so a cell
        // whose centre has gone quiet narrows with no payload arriving — and
        // `PolicyApplied` is written only when one does. Until this entry
        // the only record that a cell had started sizing at half was a gauge;
        // the journal showed the last payload as fresh and then smaller
        // orders, with nothing between to say why. Once per change, not once
        // per pass: the entry is the transition.
        let narrowed = narrowed_names(&narrowing);
        if narrowed != self.journaled_narrowing {
            self.journal.record(
                Decision::DegradationChanged {
                    sequence: self.policy_sequence(),
                    narrowed: narrowed.clone(),
                    sizing_multiplier: narrowing.sizing_multiplier().to_string(),
                },
                now,
            );
            self.journaled_narrowing = narrowed;
        }

        if let Some(reason) = expired_policy {
            self.refuse(report, GATE_POLICY_EXPIRED, &reason, now);
            return Ok(());
        }

        // Phase one collects; phase two nets; phase three sends. The split is
        // the blueprint's, and §28 is why the per-strategy gates stay in phase
        // one rather than moving onto the net.
        let mut intents: Vec<Intent> = Vec::new();

        // ADR 0080: the retired strategies' lots the centre has asked this
        // cell to unwind, before the strategy loop and after every halt gate
        // above — so a halted cell unwinds nothing, and an unwind is in the
        // netting set before any live strategy's opposite intent so the two
        // can cross under §27.1's cap. Placed ahead of the feature
        // evaluation, deliberately: reducing a lot needs no feature vector,
        // and a feature-engine fault that stops every signal should not also
        // stop the one intent that only lowers gross.
        // Cleared before the disposition path refills it: the lots this
        // pass was told to unwind are this pass's grounds and no later one's.
        self.instructed_unwinds.clear();
        let retired = self.disposition_intents(now, report, &mut intents);

        let vector = self.features.evaluate(now)?;
        report.features = vector.clone();
        let strategy_ids: Vec<String> = self.deployed.keys().cloned().collect();
        self.signal_sequences.clear();

        for id in strategy_ids {
            // A strategy the applied policy names as retired evaluates
            // nothing. See `GATE_DISPOSITION` for why its own signal is
            // refused rather than run: a directional intent on its stale
            // envelope would net against its own unwind.
            if retired.contains(&id) {
                self.refuse(
                    report,
                    GATE_DISPOSITION,
                    &format!(
                        "strategy {id} is retired at the centre and its lot here is being \
                         unwound; it evaluates no signal while the applied policy names it"
                    ),
                    now,
                );
                continue;
            }
            // A paused strategy does not evaluate at all. Refusing before the
            // run rather than after keeps the journal honest about why the
            // cell was quiet: no signal existed, because the capability the
            // strategy depends on is gone.
            if let Some(deployed) = self.deployed.get(&id)
                && narrowing.pauses(deployed.class)
            {
                self.refuse(
                    report,
                    "degradation_pause",
                    &format!("strategy {id} pauses while its capability is degraded"),
                    now,
                );
                continue;
            }
            // Each deployment evaluates against the arena it was compiled
            // with. `runtime` and `strategy` are disjoint fields of the same
            // deployment, so the borrow ends with the call and the refusal
            // path below can take `&mut self` to journal why it refused.
            let outcome = match self.deployed.get_mut(&id) {
                Some(deployed) => deployed.runtime.run(&deployed.strategy, &vector, now),
                None => continue,
            };
            let signal = match outcome {
                Ok(Some(signal)) => signal,
                Ok(None) => continue,
                Err(error) => {
                    self.refuse(report, "strategy_runtime", error.message(), now);
                    continue;
                }
            };
            // Both readings are checked because both leave the cell: the
            // probability sizes the intent and the shrunk value is what the
            // journal hashes. Infinite probabilities are clamped by
            // `Conviction::new`; `NaN` survives the clamp.
            if !signal.conviction.probability().is_finite()
                || !signal.conviction.shrunk().is_finite()
            {
                self.refuse(
                    report,
                    GATE_SIGNAL_CONVICTION,
                    &format!(
                        "strategy {} raised a {} signal on {} whose conviction is not a finite \
                         number; a belief nobody can read back is not acted on",
                        signal.strategy.as_str(),
                        signal.kind.as_str(),
                        signal.object_id.as_str()
                    ),
                    now,
                );
                continue;
            }

            if signal
                .expected_edge_bp
                .is_some_and(|edge| !edge.is_finite())
            {
                self.refuse(
                    report,
                    GATE_SIGNAL_EDGE,
                    &format!(
                        "strategy {} raised a {} signal on {} whose stated edge is not a finite \
                         number; an edge nobody can read back gates nothing and is not acted on",
                        signal.strategy.as_str(),
                        signal.kind.as_str(),
                        signal.object_id.as_str()
                    ),
                    now,
                );
                continue;
            }

            let raised = self
                .journal
                .record(
                    Decision::SignalRaised {
                        strategy: signal.strategy.as_str().to_string(),
                        object: signal.object_id.as_str().to_string(),
                        kind: signal.kind.as_str().to_string(),
                        conviction_shrunk_f64: signal.conviction.shrunk(),
                        expected_edge_bp: signal.expected_edge_bp,
                    },
                    now,
                )
                .sequence;
            self.signal_sequences
                .insert(signal.strategy.as_str().to_string(), raised);
            self.metrics.signal(signal.kind);
            report.signals.push(signal.clone());

            if let Some(intent) = self.intent_for(&signal, multiplier, now, report)? {
                intents.push(intent);
            }
        }

        // The arbitrage desk, at the seam §27.2 names: after the strategies
        // have asked and before anything is netted, so that legs and
        // directional intents meet at one place — and part company there,
        // because a leg is never netted. Every leg is judged by the same
        // feasibility gate the directional intents meet below, then held
        // until the nets have gone out.
        let cycles = self.scan_cycles(now, multiplier, &narrowing, report)?;

        // The feasibility gate, between collection and netting (§18.1). An
        // intent that cannot execute at its size never enters the netting
        // set: a net built from an infeasible contributor would carry that
        // contributor's share to the venue inside an order whose other
        // contributors were feasible, and the venue's rejection — or the
        // fee's bite — would land on all of them. `retain` judges in place,
        // so the gate allocates nothing per pass.
        intents.retain(|intent| {
            let feasible = self.admit_feasible(intent, now, report);
            if !feasible {
                // The region hold this intent took in phase one, given back:
                // it will not reach a net, so it can never be committed.
                self.release_region_hold_for(intent.strategy.as_str());
            }
            feasible
        });

        // Phase two. Everything the strategies asked for collapses onto one
        // intent per instrument, venue and representation — so two strategies
        // buying the same thing send one order and pay the spread once, and
        // two wanting opposite things cancel without either reaching the
        // venue. Before this, each strategy placed its own order and the two
        // could cross each other, which is a self-trade: a regulatory problem
        // and a pure loss at the same time.
        let nets = net(intents);
        report.netting_ratio = netting_ratio(&nets);
        // `None` when everything cancelled: the ratio is unbounded there, and
        // observing a sentinel would put a number nobody computed into the
        // distribution. The cancellation is counted in `place_net` instead.
        if let Some(ratio) = report.netting_ratio {
            self.metrics.netting_ratio(ratio);
        }
        for net_intent in &nets {
            if let Some(order) = self.place_net(net_intent, now, gateway, report)? {
                report.orders.push(order);
            }
        }

        // §32.1: a cycle whose slow leg was left resting on an earlier pass
        // is finished — or given up on — before a new one is opened. The
        // order is the point. A cell that opened fresh cycles while an older
        // one sat half-formed would be spending its open-order capacity on
        // opportunities it has not committed to ahead of the one it has.
        self.resume_rested_cycles(now, gateway, report)?;

        // Cycles go out after the nets. Never through `net`: each leg is
        // sent by the same order path a net intent uses, one leg after
        // another in the plan's order, least reversible first.
        for cycle in &cycles {
            self.place_cycle(cycle, now, gateway, report)?;
        }

        if self.config.net_edge_margin_bp.is_some() {
            self.metrics.edgeless_signals(report.edgeless_signals);
        }
        Ok(())
    }

    /// Build a reduce-only intent for each lot the applied policy's
    /// dispositions slot names, or refuse it (ADR 0080, decision four).
    ///
    /// For each `(strategy, instrument, flatten_by)` the cell reads the lot
    /// *it* holds for that strategy in that instrument — its own book, never
    /// the centre's claim — and refuses under [`GATE_DISPOSITION`] when it
    /// holds nothing, when the instruction names no quantity, or when the
    /// instruction's sign would increase the lot or carry it through flat.
    /// Otherwise the intent is sized to the smaller of the instruction and
    /// the lot, so it can never overshoot flat whichever of the two claims
    /// is stale, and taken through the routing gates a signal meets
    /// (`route_for`) and the autonomy gate.
    ///
    /// **Two gates are skipped, and only here.** The capital envelope: a
    /// retired strategy can never again receive one (ADR 0075), and the
    /// intent commits no new notional — the sign check above makes it
    /// structurally reduce-only, so it can only lower gross, and that is the
    /// whole of why an intent with no envelope is admissible at all. The
    /// region hold: a hold reserves capital for exposure being *added*, and
    /// this adds none. The degradation multiplier is not applied either,
    /// because it narrows new risk and an unwind is the removal of risk;
    /// what bounds the size instead is the lot and, after this, the
    /// feasibility gate's reading of the ladder.
    ///
    /// The intent enters the netting set as `Nettable`, so it can cross
    /// internally against a peer strategy's opposite intent — the cheapest
    /// exit there is — and its fill is attributed to the retired strategy
    /// through the same contributor vector as every other fill.
    ///
    /// Returns every strategy the slot named, acted on or refused, so the
    /// strategy loop can decline to evaluate them this pass.
    fn disposition_intents(
        &mut self,
        now: Timestamp,
        report: &mut WorkReport,
        intents: &mut Vec<Intent>,
    ) -> BTreeSet<String> {
        let mut named = BTreeSet::new();
        // Copied out of the applied payload so the loop can take `&mut self`
        // to journal and count each refusal.
        let instructions: Vec<(StrategyId, String, Decimal)> = match self.dispositions() {
            Some(dispositions) => dispositions
                .unwinds
                .iter()
                .flat_map(|(strategy, lots)| {
                    lots.iter().map(move |(instrument, flatten_by)| {
                        (strategy.clone(), instrument.clone(), *flatten_by)
                    })
                })
                .collect(),
            None => return named,
        };
        for (strategy, instrument, flatten_by) in instructions {
            named.insert(strategy.as_str().to_string());
            let object_id = ObjectId::from_string(&instrument);
            let held = self.strategy_lot(&strategy, &object_id);
            let line = |verdict: DispositionVerdict| DispositionLine {
                strategy: strategy.clone(),
                object_id: object_id.clone(),
                flatten_by,
                held,
                verdict,
            };

            // The sign check, and the two readings that make it undecidable.
            // A lot of zero has no sign to reduce against; an instruction of
            // zero asks for nothing. Both are the centre's claim and this
            // book disagreeing, and both are refused rather than read.
            let refusal = if flatten_by.is_zero() {
                Some(format!(
                    "the disposition for strategy {} on {} names no quantity; nothing is unwound \
                     on an instruction to trade nothing",
                    strategy.as_str(),
                    object_id.as_str()
                ))
            } else if held.is_zero() {
                Some(format!(
                    "this cell holds no lot for strategy {} on {}, so there is nothing to unwind \
                     by {flatten_by}; the centre's attribution and this book disagree and nothing \
                     moves until they agree",
                    strategy.as_str(),
                    object_id.as_str()
                ))
            } else if flatten_by.is_positive() == held.is_positive() {
                Some(format!(
                    "the disposition for strategy {} on {} would trade {flatten_by} against a lot \
                     of {held}, which increases the lot rather than reducing it; a disposition \
                     is reduce-only and this one is refused on its sign",
                    strategy.as_str(),
                    object_id.as_str()
                ))
            } else {
                None
            };
            if let Some(reason) = refusal {
                self.refuse(report, GATE_DISPOSITION, &reason, now);
                report.dispositions.push(line(DispositionVerdict::Refused {
                    gate: GATE_DISPOSITION.to_string(),
                    reason,
                }));
                continue;
            }

            // The smaller of what was asked and what is held, in the
            // instruction's direction — which the check above has just made
            // the lot's opposite. Never `flatten_by` alone: an instruction
            // derived from a book one fill behind this one would carry the
            // lot through flat, and that is the one thing this path may not do.
            let size = flatten_by.abs().min(held.abs());
            let signed_size = if flatten_by.is_positive() {
                size
            } else {
                -size
            };

            let Some((venue, price)) = self.route_for(strategy.as_str(), &object_id, now, report)
            else {
                // `route_for` refused, journaled and counted under the
                // routing gate's own literal; the line carries which.
                let (gate, reason) = report
                    .refusals
                    .last()
                    .cloned()
                    .unwrap_or_else(|| (GATE_DISPOSITION.to_string(), "refused".to_string()));
                report
                    .dispositions
                    .push(line(DispositionVerdict::Refused { gate, reason }));
                continue;
            };
            if self.autonomy.level() == AutonomyLevel::Observation {
                let reason = "the cell is at observation and sends nothing".to_string();
                self.refuse(report, "autonomy", &reason, now);
                report.dispositions.push(line(DispositionVerdict::Refused {
                    gate: "autonomy".to_string(),
                    reason,
                }));
                continue;
            }
            let intent = match Intent::new(
                strategy.clone(),
                object_id.clone(),
                venue.clone(),
                signed_size,
                price,
                now.saturating_add(DISPOSITION_VALIDITY),
            ) {
                Ok(intent) => intent,
                Err(error) => {
                    // Unreachable while `size` is the minimum of two non-zero
                    // magnitudes, and refused rather than unwrapped because
                    // the constructor is the one that decides.
                    let reason = error.message().to_string();
                    self.refuse(report, GATE_DISPOSITION, &reason, now);
                    report.dispositions.push(line(DispositionVerdict::Refused {
                        gate: GATE_DISPOSITION.to_string(),
                        reason,
                    }));
                    continue;
                }
            };
            self.journal.record(
                Decision::DispositionIntent {
                    strategy: strategy.as_str().to_string(),
                    object: object_id.as_str().to_string(),
                    venue: venue.as_str().to_string(),
                    flatten_by: flatten_by.to_string(),
                    held: held.to_string(),
                    signed_size: signed_size.to_string(),
                },
                now,
            );
            report
                .dispositions
                .push(line(DispositionVerdict::Intent { signed_size, venue }));
            self.instructed_unwinds.insert((
                strategy.as_str().to_string(),
                object_id.as_str().to_string(),
            ));
            intents.push(intent);
        }
        named
    }

    /// The venue and reference price an intent for `strategy` on `object_id`
    /// would be reasoned at, through the routing gates every intent passes
    /// before its size is bounded: venue selection, book presence, book
    /// staleness, venue status, a usable mid, and the strategy's stated
    /// pricing policy. `None` when any of them refused, journaled and counted
    /// under that gate's own literal.
    ///
    /// Shared by [`Self::intent_for`] and the disposition path (ADR 0080) so
    /// the two cannot drift: an unwind meets exactly the routing gates a
    /// signal does, in the same order, and a gate added here is added to
    /// both. What the disposition path does **not** share — the degradation
    /// multiplier, the capital envelope and the region hold — is left in
    /// `intent_for` on purpose, and the ADR says why each is skipped.
    fn route_for(
        &mut self,
        strategy: &str,
        object_id: &ObjectId,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Option<(VenueId, Decimal)> {
        let Some(venue) = self.venue_for(object_id, now) else {
            self.refuse(
                report,
                "venue_selection",
                "no venue this cell may reach quotes the instrument",
                now,
            );
            return None;
        };

        // A stale or unpriceable book routes nothing. The book already refuses
        // to serve a mid; routing against one anyway would use a price from
        // before the gap that made it stale.
        // Read everything needed from the book in one borrow, so the refusal
        // path below can take `&mut self` to journal why it refused.
        let assessment = self.liquidity.get(&venue, object_id).map(|state| {
            (
                state.is_stale(),
                state
                    .reset_reason()
                    .unwrap_or("the book is awaiting resynchronisation")
                    .to_string(),
                state.status(),
                state.mid(),
            )
        });
        let Some((stale, reset_reason, status, mid)) = assessment else {
            self.refuse(
                report,
                "book",
                "the cell holds no book for the instrument",
                now,
            );
            return None;
        };
        if stale {
            self.refuse(report, GATE_STALE_BOOK, &reset_reason, now);
            return None;
        }
        if let Some((gate, reason)) = self.venue_withheld(&venue, now) {
            self.refuse(report, gate, &reason, now);
            return None;
        }
        if !status.accepts_orders() {
            self.refuse(
                report,
                "venue_status",
                &format!("the venue is {}", status.as_str()),
                now,
            );
            return None;
        }
        let Some(price) = mid else {
            self.refuse(report, "pricing", "the book serves no usable price", now);
            return None;
        };
        if let Some(reason) = self.cross_source_disagreement(&venue, object_id, price, now) {
            self.refuse(report, GATE_CROSS_SOURCE, &reason, now);
            return None;
        }
        // The price the intent is *reasoned* at is the mid; the price it is
        // *sent* at is decided by the strategy's policy when the net is
        // placed, and a strategy that stated none is refused here, before
        // it can contribute to a net that another strategy's policy would
        // then price.
        if self.pricing_of(strategy).is_none() {
            self.refuse(
                report,
                "pricing",
                &format!(
                    "strategy {} was deployed with no pricing policy; deploy it with \
                     deploy_with_pricing naming marketable or rest-at-mid with a time to live, \
                     because an intent with no stated pricing is never sent",
                    strategy
                ),
                now,
            );
            return None;
        }

        Some((venue, price))
    }

    /// Why `price`, the mid `venue` serves for `object_id`, cannot be
    /// trusted against another venue's mid for the same instrument, or
    /// `None` when every other usable source agrees within the tolerance
    /// (see [`GATE_CROSS_SOURCE`]). A source is usable when its book is
    /// fresh, priced, accepting orders and not withheld — the same tests
    /// [`Self::venue_for`] applies — because a stale book disagreeing is
    /// staleness, which has its own gate.
    fn cross_source_disagreement(
        &self,
        venue: &VenueId,
        object_id: &ObjectId,
        price: Decimal,
        now: Timestamp,
    ) -> Option<String> {
        let tolerance = self.config.cross_source_tolerance;
        for other in &self.config.venues {
            if other == venue || self.venue_withheld(other, now).is_some() {
                continue;
            }
            let Some(state) = self.liquidity.get(other, object_id) else {
                continue;
            };
            if state.is_stale() || !state.status().accepts_orders() {
                continue;
            }
            let Some(reference) = state.mid() else {
                continue;
            };
            // A non-positive reference mid is a book that cannot be divided
            // by; it disagrees with any positive price by definition.
            let gap = (price - reference).abs().checked_div(reference);
            if gap.is_none_or(|gap| gap > tolerance) {
                return Some(format!(
                    "{} serves a mid of {price} for {} and {} serves {reference}, further apart \
                     than the {tolerance} this cell admits; one of the two sources is wrong and \
                     the cell cannot tell which, so it trades on neither until they agree",
                    venue.as_str(),
                    object_id.as_str(),
                    other.as_str(),
                ));
            }
        }
        None
    }

    /// The price an order for `strategy` taking `side` of `object_id` at
    /// `venue` would be sent at by [`Self::resolve_pricing`], read from the
    /// same book: the touch for a marketable strategy, the mid for one that
    /// rests there.
    ///
    /// A marketable strategy with nothing resting at the touch is charged at
    /// `mid`. That order cannot be sent — `resolve_pricing` refuses it under
    /// the depth gate and the hold is given back — and refusing it here
    /// instead would refuse a contributor whose side a net may yet cancel.
    fn sending_price(
        &self,
        strategy: &str,
        venue: &VenueId,
        object_id: &ObjectId,
        side: BookSide,
        mid: Decimal,
    ) -> Decimal {
        let Some(PricingPolicy::Marketable) = self.pricing_of(strategy) else {
            return mid;
        };
        self.liquidity
            .get(venue, object_id)
            .and_then(|state| match side {
                BookSide::Ask => state.best_ask(),
                BookSide::Bid => state.best_bid(),
            })
            .map_or(mid, |touch| touch.price)
    }

    /// Take one signal through every per-strategy gate to an intent, or
    /// refuse it.
    ///
    /// Phase one of the two the blueprint separates. §28 is explicit that
    /// strategy-level limits are checked *before* netting, "because a strategy
    /// that has exhausted its budget must not contribute to a net intent at
    /// all" — so expiry, venue, book staleness, pricing, the degradation
    /// multiplier and the capital envelope all run here, per strategy, exactly
    /// as they did when this function placed an order directly. No gate was
    /// removed and none was reordered; what changed is that the admitted size
    /// becomes an intent instead of an order.
    fn intent_for(
        &mut self,
        signal: &Signal,
        multiplier: Decimal,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Result<Option<Intent>> {
        if !signal.is_live(now) {
            self.refuse(report, "signal_expiry", "the signal is no longer live", now);
            return Ok(None);
        }

        let Some((venue, price)) =
            self.route_for(signal.strategy.as_str(), &signal.object_id, now, report)
        else {
            return Ok(None);
        };

        let side = match signal.kind {
            SignalKind::Enter => BookSide::Ask,
            SignalKind::Exit | SignalKind::Hedge => BookSide::Bid,
            SignalKind::Stand => {
                self.refuse(report, "signal_kind", "the signal asks for no action", now);
                return Ok(None);
            }
        };

        // Confidence-weighted sizing, §6.2's consumer. The multiplier narrows
        // the *ask* before the envelope bounds it, so utilisation accounting
        // sees the quantity that will actually be requested. It is exact
        // arithmetic — this scales a position — and a multiply that cannot be
        // represented narrows to nothing rather than widening, the same
        // asymmetry the degradation table itself keeps.
        let desired = signal
            .desired_quantity
            .checked_mul(multiplier)
            .unwrap_or(Decimal::ZERO);
        if !desired.is_positive() {
            self.refuse(
                report,
                "degradation_sizing",
                "the degradation multiplier narrowed the size to nothing",
                now,
            );
            return Ok(None);
        }
        // Admission and the region hold are priced where the order will be
        // *sent*, not where the intent is reasoned. They were both charged at
        // the mid while a marketable net goes out at the touch, and the Risk
        // Gate measures the touch — so a buy committed half a spread more than
        // the region held for it, and an allocation sized to its holds was
        // spent past its bound by the sum of those half-spreads. One price for
        // all three is what makes "the hold" and "what the gate sees" the
        // same number.
        let charged_at = self.sending_price(
            signal.strategy.as_str(),
            &venue,
            &signal.object_id,
            side,
            price,
        );
        let notional = desired * charged_at;
        // What this signal proposes, as a refusal past this line carries it
        // (ADR 0448): every gate below judges an intent whose instrument,
        // venue, side and size are known, so the centre can price the veto.
        // The size is the one the gate judged — the narrowed ask before the
        // envelope, the admitted quantity after it.
        let proposed = |quantity: Decimal| RefusedLeg {
            object_id: signal.object_id.clone(),
            venue: venue.clone(),
            side,
            quantity,
            reference_price: price,
        };
        let key = signal.strategy.as_str().to_string();
        let Some(deployed) = self.deployed.get(&key) else {
            self.refuse(
                report,
                "deployment",
                "the strategy is not deployed here",
                now,
            );
            return Ok(None);
        };

        // Expiry is checked at every use rather than once at verification:
        // it is the backstop bounding a cell that lost contact, and a backstop
        // consulted only on arrival is not one.
        if !deployed.envelope.is_live(now) {
            self.refuse_proposed(
                report,
                "envelope_expiry",
                "the capital envelope has expired; the cell stops rather than continues",
                now,
                proposed(desired),
            );
            return Ok(None);
        }

        // A strategy holding a fill the cell could not price is stopped
        // before its envelope is asked, because `admit` reads only the
        // realised-loss number and that number does not contain the fill
        // nobody could price. Asking anyway would treat an unknown loss as
        // none and send the next order.
        if let Some(unpriced) = self.realised.latched(&key) {
            let reason = unpriced_refusal(
                &key,
                self.is_desk(&key),
                deployed.envelope.signature(),
                unpriced,
            );
            self.refuse_proposed(report, "capital", &reason, now, proposed(desired));
            return Ok(None);
        }

        // The hedge narrowing, before capital is asked: an order that moves
        // the instrument's net away from a live target is refused whatever
        // the envelope would have granted it (ADR 0126 decision 4).
        let signed = match side {
            BookSide::Ask => desired,
            BookSide::Bid => -desired,
        };
        if let Some(reason) = self.hedge_refusal(&venue, &signal.object_id, signed, now) {
            self.refuse_proposed(report, GATE_HEDGE_TARGET, &reason, now, proposed(desired));
            return Ok(None);
        }

        // The drawdown stop, before the money limits: a strategy that has
        // given back its peak by the bound sends nothing more under this
        // grant, whatever headroom the loss limit still shows.
        if let Err(reason) = drawdown_verdict(
            self.config.drawdown_stop_required,
            &deployed.envelope,
            self.realised.realised_drawdown(&key),
        ) {
            let reason = format!(
                "strategy {key} under grant {}: {reason}",
                deployed.envelope.signature()
            );
            self.refuse_proposed(
                report,
                GATE_ENVELOPE_DRAWDOWN,
                &reason,
                now,
                proposed(desired),
            );
            return Ok(None);
        }

        let quantity = match deployed
            .envelope
            .admit(&venue, notional, &deployed.utilisation, now)
        {
            CapitalAdmission::Full => desired,
            CapitalAdmission::Reduced(cap) => {
                let reduced = cap.checked_div(charged_at).unwrap_or(Decimal::ZERO);
                self.refuse(
                    report,
                    "capital_reduced",
                    &format!("reduced to {reduced} by the capital envelope"),
                    now,
                );
                reduced
            }
            CapitalAdmission::Refused(reason) => {
                let reason = drawdown_refusal(
                    &key,
                    &deployed.envelope,
                    &deployed.utilisation,
                    &venue,
                    notional,
                    reason,
                    now,
                );
                self.refuse_proposed(report, "capital", &reason, now, proposed(desired));
                return Ok(None);
            }
        };
        if !quantity.is_positive() {
            self.refuse(
                report,
                "capital",
                "the permitted size rounded to nothing",
                now,
            );
            return Ok(None);
        }

        // The envelope's liquidity and leverage bounds (R12-CAPITAL-4088),
        // after the money limits and before the region hold or any intent
        // exists. The money limits bound how much; these bound whether the
        // position can be exited and whether it is carried on equity the
        // grant still has.
        let verdict = self.deployed.get(&key).and_then(|deployed| {
            exposure_verdict(
                &self.liquidity,
                self.config.exposure_bounds_required,
                &deployed.envelope,
                &venue,
                &signal.object_id,
                side,
                quantity,
                quantity.checked_mul(price),
                &deployed.utilisation,
            )
        });
        if let Some((gate, reason)) = verdict {
            self.refuse_proposed(report, gate, &reason, now, proposed(quantity));
            return Ok(None);
        }

        // ADR 0155: the envelope's authority bounds, with the order's own
        // product class, regulated function and the one leverage measure
        // `check_exposure` computes. A net is sent as order taking, so that is
        // the function this order performs.
        let authority = self.deployed.get(&key).and_then(|deployed| {
            authority_verdict(
                self.config.authority_bounds_required,
                &self.config.product_classes,
                &deployed.envelope,
                &signal.object_id,
                quantity.checked_mul(price),
                &deployed.utilisation,
                qip_execution_engine::modes::ExecutionMode::OrderTaking,
            )
        });
        if let Some((gate, reason)) = authority {
            self.refuse_proposed(report, gate, &reason, now, proposed(quantity));
            return Ok(None);
        }

        // ADR 0136: the book is one this cell owns, or the order only
        // reduces what the cell holds on it. Refused into the report so the
        // cell's other books still trade this pass.
        if let Some(reason) =
            self.book_ownership_refusal(&signal.object_id, &venue, side, quantity, now)
        {
            self.refuse_proposed(
                report,
                GATE_BOOK_OWNERSHIP,
                &reason,
                now,
                proposed(quantity),
            );
            return Ok(None);
        }

        if self.autonomy.level() == AutonomyLevel::Observation {
            self.refuse_proposed(
                report,
                "autonomy",
                "the cell is at observation and sends nothing",
                now,
                proposed(quantity),
            );
            return Ok(None);
        }

        // The region's own bound, taken before the intent exists. The envelope
        // above bounds this *strategy*; until this line nothing bounded the
        // sum of the strategies, so a cell with four deployments could commit
        // four envelopes' worth against a region budget the centre had set
        // aside once — and with seven cells deciding alone while partitioned,
        // that is a double-spend of the same capital. The hold is released
        // below if any gate between here and the venue refuses, and committed
        // when the order goes out.
        let pass = self.pass;
        let Some(notional_held) = quantity.checked_mul(charged_at) else {
            self.refuse(
                report,
                "region_reservation",
                "the admitted notional cannot be represented, so no region hold can be taken \
                 against it; nothing is sent on a number the cell could not compute",
                now,
            );
            return Ok(None);
        };
        if !self.hold_region_capital(
            region_hold_id(pass, signal.strategy.as_str()),
            notional_held,
            now,
            report,
        ) {
            return Ok(None);
        }

        // Signed, because netting is addition: a buy is positive, a sell is
        // negative, and two opposing intents of equal size sum to nothing
        // without anybody writing a conditional that could be got backwards.
        //
        // `side` names the side of the book the order *takes* — the one
        // convention every seam past this point shares (`Placer`, the node's
        // gateways, `sweep_cost`) — so taking the ask is the buy and is the
        // positive one. This line once read the other way round, and
        // `place_net` read `is_buy` the other way round to match, so an
        // `Enter` still reached the venue as a buy while every fact computed
        // from the sign in between — the cross ledger's `bought` and `sold`,
        // the contributor shares shipped to the centre, `NetIntent::is_buy`
        // itself — named the buyer as the seller. Two inversions that cancel
        // at the venue are not a convention; they are a defect the venue
        // happens not to see.
        let signed = if matches!(side, BookSide::Ask) {
            quantity
        } else {
            -quantity
        };
        let intent = Intent::new(
            signal.strategy.clone(),
            signal.object_id.clone(),
            venue,
            signed,
            price,
            signal.valid_until,
        )?
        // The revisions travel with the intent because this is the last point
        // that has them: after netting, several strategies' shares share one
        // order, and a fill can only be traced back to the values that caused
        // it if each contributor kept its own.
        .with_inputs(signal.inputs.clone());

        // ADR 0155 §8, after the intent exists and before it can join a net.
        if let Some(reason) = self.net_edge_refusal(signal, &intent, charged_at, report) {
            self.release_region_hold_for(signal.strategy.as_str());
            self.refuse_proposed(report, GATE_NET_EDGE, &reason, now, refused_leg(&intent));
            return Ok(None);
        }
        Ok(Some(intent))
    }

    /// Why a directional signal's stated edge does not clear the cell's
    /// measured cost, or `None` when it does, when the gate is not built, or
    /// when the signal is not one that adds risk.
    ///
    /// Exits and hedges are never judged here: refusing one because its edge
    /// is thin is how a profitability control becomes the accident. The cost
    /// is three terms (owner decision 12 of 2026-11-29, R12-RISK-5044):
    /// `feasibility::fixed_cost_fraction`; the slippage of `charged_at`, the
    /// price the order is sent at, against the intent's reference price; and
    /// the square-root impact of the instrument's
    /// [`TransactionCostModel::impact_coefficient_bps`] at the participation
    /// the intent takes of its daily volume. An instrument with no daily
    /// volume held is refused, never priced at zero impact. The margin
    /// stands on top. Every term only raises the cost, so each refuses more.
    /// An edgeless signal passes and is counted unless the second switch is
    /// on.
    ///
    /// No committed strategy states an edge and the node refuses edgeless
    /// entries, so on committed configuration this gate refuses every entry
    /// and the cost terms are exercised only in tests.
    fn net_edge_refusal(
        &self,
        signal: &Signal,
        intent: &Intent,
        charged_at: Decimal,
        report: &mut WorkReport,
    ) -> Option<String> {
        let margin = self.config.net_edge_margin_bp?;
        if !signal.kind.increases_risk() {
            return None;
        }
        let Some(edge_bp) = signal.expected_edge_bp else {
            if self.config.edgeless_signals_refused {
                return Some(format!(
                    "strategy {} raised an {} signal that states no edge, and this cell refuses \
                     what it cannot judge; declare an expected edge on the rule",
                    signal.strategy.as_str(),
                    signal.kind.as_str()
                ));
            }
            report.edgeless_signals += 1;
            return None;
        };
        let cost = match feasibility::fixed_cost_fraction(
            self.config.feasibility.get(intent.venue.as_str()),
            self.feasibility_constraints(),
            intent,
        ) {
            Ok(fraction) => fraction,
            Err(infeasible) => return Some(infeasible.reason),
        };
        let Some(costs) = self.config.instrument_costs.get(&signal.object_id) else {
            return Some(format!(
                "strategy {} states an edge on {}, but this cell holds no daily volume for it, \
                 so its market impact cannot be priced; the entry is refused rather than priced \
                 at zero impact. Configure the instrument's costs with \
                 CellConfig::with_instrument_costs",
                signal.strategy.as_str(),
                signal.object_id.as_str()
            ));
        };
        let reference = intent.reference_price;
        if !reference.is_positive() {
            return Some(format!(
                "strategy {} reasoned at a reference price of {reference}, against which no \
                 slippage can be measured",
                signal.strategy.as_str()
            ));
        }
        // Statistics are `f64` and money is `Decimal`; the crossing is here:
        // the cost fraction and the slippage become basis points and are
        // compared as floats.
        let cost_bp = cost.to_f64() * 10_000.0;
        let Some(slipped) = charged_at.checked_sub(reference) else {
            return Some(format!(
                "strategy {} would be sent at {charged_at} against a reference of {reference}, \
                 a difference the cell cannot represent; nothing is sent on a cost it could \
                 not compute",
                signal.strategy.as_str()
            ));
        };
        let slippage_bp = slipped.abs().to_f64() / reference.to_f64() * 10_000.0;
        let impact_bp = costs.impact_bp(intent.signed_size);
        let needed = cost_bp + slippage_bp + impact_bp + margin.to_f64();
        if edge_bp >= needed {
            return None;
        }
        Some(format!(
            "strategy {} states an edge of {edge_bp} bp, below the {cost_bp} bp of fixed cost, \
             {slippage_bp} bp of slippage to the sending price, {impact_bp} bp of market impact \
             and the {margin} bp margin this cell requires; the trade would give the edge to the \
             venue",
            signal.strategy.as_str()
        ))
    }

    /// Send one net intent as one order, or record that it cancelled.
    ///
    /// Phase three. A net of zero is not a refusal: it is two strategies that
    /// wanted opposite things, cancelled internally, and the venue never sees
    /// either — which is the self-trade this whole mechanism exists to
    /// prevent. It is recorded so the cell can still explain what happened.
    ///
    /// Every path that returns without sending gives back the region holds
    /// the contributors took in phase one; the send path commits them. The
    /// one exception is `self.send(...)?`, whose error propagates out of
    /// `work` and leaves the holds standing — that pass has ended, and the
    /// sweep at the top of the next one returns them.
    fn place_net(
        &mut self,
        net_intent: &NetIntent,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<Option<PlacedOrder>> {
        // Evaluated before the zero-net guard below so that a net cancelling
        // to nothing is still assessed rather than skipped. It is *not* true,
        // as this comment previously claimed, that doing so lets the cap catch
        // its flagship case: see `cross_internally`, where the arithmetic that
        // makes a full cancellation permanently out of cap is set out.
        let crossed = self.cross_internally(net_intent, now, report);
        // The unit the cross is priced in: the listing's own, from the placer
        // whose book gave the mid, asked only when there is a cross to price.
        // A cross leg booked with no unit against a position a venue fill
        // opened in a stated one would read as a second unit and stop the
        // strategy for a mismatch that is not there.
        let cross_unit = crossed.as_ref().and_then(|_| {
            gateway
                .quote_terms(&net_intent.object_id, &net_intent.venue)
                .map(|terms| terms.quote_unit.as_str().to_string())
        });

        let Some(is_buy) = net_intent.is_buy() else {
            // Nothing reached the venue, so the cross — if the cap allowed one
            // — is final at this point and safe to seal into the chain.
            self.settle_cross(net_intent, crossed, cross_unit.as_deref(), now, report);
            self.journal.record(
                Decision::Refused {
                    gate: "internal_cross".to_string(),
                    reason: format!(
                        "{} intents on {} at {} cancelled to zero; nothing reached the venue",
                        net_intent.contributors.len(),
                        net_intent.object_id.as_str(),
                        net_intent.venue.as_str()
                    ),
                },
                now,
            );
            self.metrics.intent_cancelled();
            report.cancelled.push(net_intent.clone());
            // Nothing reached the venue, so nothing of the region's capital
            // was spent. A hold left standing here would take the whole
            // cancelled pair's notional out of the region for the pass.
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        };
        // A buy takes the ask. See `intent_for` for why this must agree with
        // the sign there rather than compensate for it.
        let side = if is_buy { BookSide::Ask } else { BookSide::Bid };
        let quantity = net_intent.order_quantity();
        let venue = net_intent.venue.clone();

        // Every refusal from here to the send drops the cross unsealed, like
        // the send-error path below: nothing of this net happened, and a
        // cross booked beside a refused order would be a trade between two
        // strategies that the chain could not pair with the order it was the
        // residual of.
        if self.would_self_trade(net_intent, side) {
            self.refuse(
                report,
                "self_trade",
                &format!(
                    "an order of the cell's own is resting on the other side of {} at {}; a {} \
                     now would trade with it, so the net is refused until that order fills or \
                     expires",
                    net_intent.object_id.as_str(),
                    venue.as_str(),
                    if is_buy { "buy" } else { "sell" }
                ),
                now,
            );
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        }
        // The cell's own conduct, before pricing builds anything: a place-and-
        // cancel pattern is refused on the record of what this side of this
        // book already did, whatever this one order looks like on its own.
        if let Some(reason) = self
            .conduct
            .refusal(&venue, &net_intent.object_id, side, now)
        {
            self.refuse(report, GATE_CONDUCT_SPOOFING, &reason, now);
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        }
        if !self.has_open_capacity(1) {
            self.refuse_for_capacity(report, now);
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        }
        let Some((price, expires_at)) =
            self.resolve_pricing(net_intent, side, quantity, now, gateway, report)
        else {
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        };

        // §29.2's token bucket, immediately before the one call that speaks
        // to the venue and after every gate that could still refuse. Here
        // rather than earlier because a token spent on an order the pricing
        // gate then refused would be a message billed that never ran, and
        // the budget is the cell's account of what it said to the venue.
        // No order object exists yet: this is a price and a quantity.
        //
        // Placements stop at the withdrawal reserve, so a cell that has
        // quoted its rate away can still pull its resting orders back. That
        // is the whole reason the reserve exists.
        if let Admission::Refused { reason } =
            self.budget.admit(&venue, MessageKind::Placement, now)
        {
            self.refuse(report, GATE_QUOTE_BUDGET, &reason, now);
            self.release_region_holds(&net_intent.contributors);
            return Ok(None);
        }
        self.metrics.message_sent(&venue, MessageKind::Placement);

        // ADR 0084: a net is one order at one venue, so its schedule is the
        // trivially equalised one — offset zero — and it is computed rather
        // than assumed so the journal entry carries the same two fields a
        // cycle leg's does and a reader need not know which path sent it.
        let schedule = self
            .fill_times
            .release_schedule(std::slice::from_ref(&venue));
        let release_at = now.saturating_add(schedule.offset(&venue));
        // R12-GOV-6127: the net stands on the signals its contributors
        // raised this pass and the feature revisions each reasoned from. A
        // net with neither has nothing behind it but the trade, and is
        // refused here rather than sent.
        let justification = match Justification::of(self.grounds_of(net_intent)) {
            Ok(justification) => justification,
            Err(error) => {
                self.refuse(report, GATE_JUSTIFICATION, error.message(), now);
                self.release_region_holds(&net_intent.contributors);
                return Ok(None);
            }
        };
        let (order_id, simulated) = match self.send(
            &net_intent.object_id,
            &venue,
            side,
            quantity,
            price,
            now,
            release_at,
            qip_execution_engine::modes::ExecutionMode::OrderTaking,
            &justification,
            gateway,
        ) {
            Ok(placed) => placed,
            Err(error) if error.code() == "guard" => {
                // Backpressure: broker queue full. Refuse gracefully without
                // releasing the region hold—the cell will retry this order
                // on the next pass when queue capacity may be available.
                self.refuse(report, "broker_backpressure", error.message(), now);
                self.release_region_holds(&net_intent.contributors);
                return Ok(None);
            }
            Err(error) => {
                // Other errors propagate (venue failure, etc.)
                self.release_region_holds(&net_intent.contributors);
                return Err(error);
            }
        };

        // Only now, past the call that can fail. `gateway.place` propagates its
        // error out of `work`, and the caller loses the report with it — so a
        // cross sealed into the hash-chained journal before this line would
        // assert that two strategies traded during a pass that produced
        // nothing at all. The chain is the record; it may not carry a trade
        // the pass did not make.
        self.settle_cross(net_intent, crossed, cross_unit.as_deref(), now, report);

        // Utilisation is charged per contributor, pro-rata on what each
        // wanted, so a netted order still spends each strategy's own envelope
        // rather than one strategy's. The split sums exactly to the order, so
        // the envelopes together are charged what was actually sent.
        //
        // Each charge is journaled against the grant that took it, from the
        // same figure, so the chain cannot cite one amount while the envelope
        // was charged another (CAPITAL-006).
        let mut grants = Vec::new();
        for (strategy, share) in net_intent.split_fill(quantity) {
            if let Some(deployed) = self.deployed.get_mut(strategy.as_str()) {
                let committed = share * price;
                deployed.utilisation.gross_committed += committed;
                deployed.utilisation.orders_sent += 1;
                grants.push((
                    deployed.envelope.signature().to_string(),
                    committed.to_string(),
                ));
            }
        }
        // Beside the envelope charge and for the same reason it is here: the
        // region allocation and the envelopes are two claims about one order,
        // and two claims recorded in different places will disagree.
        let region_committed = self.commit_region_holds(&net_intent.contributors);
        self.record_sent(
            Working {
                order: OpenOrder {
                    order_id: order_id.clone(),
                    venue: venue.clone(),
                    object_id: net_intent.object_id.clone(),
                    side,
                    quantity,
                    price,
                    filled: Decimal::ZERO,
                    simulated,
                    sent_at: now,
                    release_at,
                    expires_at,
                    closed: None,
                },
                net: net_intent.clone(),
                region_committed,
                grounds: Vec::new(),
                decision_sequence: None,
            },
            schedule.equalised(),
            grants,
            justification.rendered(),
            None,
            now,
        );
        self.open_chain(&order_id, net_intent, now);
        // The venue may have filled some of it on acceptance. Those reports
        // are confirmed now, against the record just written, so a fill on
        // this pass is attributed on this pass.
        let confirmed = self.confirm_execution_reports(gateway, now);
        report.fills.extend(confirmed);

        let largest = net_intent
            .contributors
            .iter()
            .max_by(|left, right| {
                left.signed_size
                    .abs()
                    .cmp(&right.signed_size.abs())
                    .then_with(|| right.strategy.as_str().cmp(left.strategy.as_str()))
            })
            .map_or_else(|| StrategyId::new("unknown"), |c| c.strategy.clone());

        Ok(Some(PlacedOrder {
            order_id,
            strategy: largest,
            contributors: net_intent.contributors.clone(),
            object_id: net_intent.object_id.clone(),
            venue,
            side,
            quantity,
            price,
            simulated,
        }))
    }

    /// Number an order and hand it to the venue, or refuse it because the
    /// venue is not a simulated one.
    ///
    /// The one place a `Placer` is called. Both the net path and the cycle
    /// path go through it, so an order that reaches a venue has been numbered
    /// by the cell's own sequence whichever seam produced it, and a second
    /// route to `gateway.place` — the shape of a control being bypassed —
    /// would have to be written in the open. That is what makes this the seam
    /// the venue class is checked at.
    ///
    /// `qip-execution-engine`'s order manager has refused a live venue below a
    /// live level since it was written. The cell read the same bit and used it
    /// only to stamp `simulated` onto the journal entry, so the one process on
    /// this platform that places orders **without asking the central plane**
    /// (ADR 0008) was the one that never compared its posture against the
    /// class of venue it was sending to. The cell's ceiling is paper by
    /// construction, which made that latent rather than live — but the safety
    /// rules keep three independent layers precisely because "structurally
    /// impossible today" and "checked" are different guarantees.
    ///
    /// Deliberately **stricter than the order manager**, which admits a live
    /// venue once the level is live. A cell has no central check to fall back
    /// on, so no ceiling makes a live venue admissible here and the refusal is
    /// unconditional on the class. The ceiling is read to be *recorded* — an
    /// operator reading the chain needs to know what posture was in force when
    /// the order was stopped — and not to decide, because a ceiling in the
    /// condition would be a live path waiting for a future constructor.
    ///
    /// `release_at` is the instant the gateway is told not to release the
    /// order before (ADR 0084); `now` is the pass instant the refusal, if
    /// any, is journaled at. The two differ by the leg's offset on its
    /// cycle's release schedule and by nothing else.
    ///
    /// `justification` is the proof the order stands on more than the
    /// profit it expects (R12-GOV-6127): a value only
    /// [`qip_contracts::action::Justification::of`] makes, and only for
    /// grounds naming independent evidence — the signals and feature
    /// revisions a net intent was formed from, the books a cycle leg was
    /// found over, the journaled silence a hedge or the journaled break an
    /// offset answers. This is the one place a `Placer` is called, so no
    /// order reaches a venue from this cell without one; a caller that
    /// cannot name evidence refuses before it gets here, under
    /// [`GATE_JUSTIFICATION`]. And because a reference is only text, the
    /// type proves that one was named, not that it is true: so here, before
    /// the sequence advances, every reference is resolved against what the
    /// cell itself holds (ADR 0200, [`Self::unresolved_ground`]), and an
    /// order citing something the cell does not hold is refused and
    /// journaled under the same gate.
    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        now: Timestamp,
        release_at: Timestamp,
        mode: qip_execution_engine::modes::ExecutionMode,
        justification: &Justification,
        gateway: &mut dyn Placer,
    ) -> Result<(String, bool)> {
        let simulated = gateway.is_simulated();
        if !simulated {
            // Before the sequence is advanced: a refused order burns no order
            // number, so the numbering stays a record of what the cell sent.
            let reason = format!(
                "{} is a live venue and this cell's ceiling is {}; live trading is disabled. \
                 A cell decides alone and has no central check behind it, so it sends to a \
                 simulated venue or it sends nothing",
                venue.as_str(),
                self.autonomy.ceiling().as_str()
            );
            self.metrics.refusal(GATE_LIVE_VENUE);
            self.journal.record(
                Decision::Refused {
                    gate: GATE_LIVE_VENUE.to_string(),
                    reason: reason.clone(),
                },
                now,
            );
            return Err(Error::denied(reason));
        }
        if let Some(gate) = &self.mode_gate
            && let Err(error) = gate.admit(venue.as_str(), mode)
        {
            self.metrics.refusal(GATE_MODE_DISABLED);
            self.journal.record(
                Decision::Refused {
                    gate: GATE_MODE_DISABLED.to_string(),
                    reason: error.to_string(),
                },
                now,
            );
            return Err(error);
        }
        // Ownership of the book, before anything is asked of the risk gate:
        // an order on a book another cell owns can meet that cell's order,
        // and no limit makes that safe (ADR 0136).
        self.book_ownership_admit(object_id, venue, side, quantity, now)?;
        // After the posture checks, which say what may be sent at all, and
        // before the fence and the risk gate, which say whether this order
        // may be sent now: an order that names nothing the cell can re-read
        // has no reason to be asked about either.
        if let Some(reason) = self.unresolved_ground(justification, now) {
            self.metrics.refusal(GATE_JUSTIFICATION);
            self.journal.record(
                Decision::Refused {
                    gate: GATE_JUSTIFICATION.to_string(),
                    reason: reason.clone(),
                },
                now,
            );
            return Err(Error::denied(reason));
        }
        // Borrow and funding, the cell's own local state (R12-REFLEX-5038):
        // a sale beyond what the cell holds long here needs borrow the venue
        // stated it can lend and a funding rate the venue stated it charges.
        self.borrow_admit(object_id, venue, side, quantity, now)?;
        // The fence, before the risk gate: a process that does not own the
        // venue session has no business asking whether an order is within
        // limits, and the refusal should say which it was.
        self.fence_admit(now)?;
        // The deterministic Risk Gate, last of the checks and before the
        // sequence advances, so a refused order burns no order number. Its
        // state is the cell's own; see `Cell::risk_admit`.
        self.risk_admit(None, object_id, venue, side, quantity, price, now)?;
        self.order_sequence += 1;
        let order_id = format!("{}-{}", self.config.cell_id, self.order_sequence);
        let placed = gateway.try_place(
            &order_id, object_id, venue, side, quantity, price, release_at,
        );
        // The venue's answer, whichever it was, before the error leaves: a
        // rejection the tracker never saw is a venue that can fail every
        // pass and never be quarantined.
        if let Some(health) = self.venue_health.as_mut() {
            health.record_sent(venue);
            if placed.is_err() || matches!(placed, Ok(false)) {
                health.record_reject(venue, now);
            }
        }
        // R12-TICK-2044: a venue's reject is a typed record, not only a
        // health counter and an error that leaves the pass.
        let rejection = match &placed {
            Err(error) => Some(error.message().to_string()),
            Ok(false) => Some("the gateway's queue was at capacity".to_string()),
            Ok(true) => None,
        };
        if let Some(reason) = rejection {
            self.journal.record(
                Decision::OrderRejected {
                    order_id: order_id.clone(),
                    venue: venue.as_str().to_string(),
                    object: object_id.to_string(),
                    reason,
                },
                now,
            );
        }
        if matches!(placed, Ok(true)) {
            self.conduct.placed(venue, object_id, side, now);
        }
        match placed? {
            true => Ok((order_id, simulated)),
            false => Err(Error::guard(
                "broker queue is at capacity; order will be retried on the next pass",
            )),
        }
    }

    /// Ask the installed Risk Gate whether a replacement for the open order
    /// `order_id` may be sent: `quantity` of `object_id` at `price`, at
    /// `venue`, on `side`.
    ///
    /// The node's repricer withdraws a resting order and re-sends its
    /// acknowledged remainder at the touch beneath the cell's placer seam, so
    /// the replacement never passed through [`Cell::send`] — a new price is a
    /// new notional, and the gate never saw it (R12-RISK-4093; the route
    /// table in `qip-acceptance` carried it as the one ungated row). This is
    /// the same gate over the same book, with one difference that is the
    /// point of a separate entry: the order being replaced is left out of the
    /// working set, because the venue has acknowledged withdrawing it, and
    /// the replacement is the order under check. Counting both would charge
    /// the intention twice and refuse a requote that adds nothing.
    ///
    /// A refusal is journaled and counted under [`crate::risk_gate::GATE_RISK`]
    /// here, as at [`Cell::send`], because a requote happens outside
    /// [`Cell::work`] and has no report to push onto. A cell with no gate
    /// installed admits, as `send` does; `qip-edge-node` cannot assemble a
    /// cell without one.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_replacement(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        now: Timestamp,
    ) -> Result<ReplacementAdmitted> {
        self.replacement_grounded(order_id, now)?;
        self.replacement_conduct(venue, object_id, side, now)?;
        self.fence_admit(now)?;
        self.risk_admit(Some(order_id), object_id, venue, side, quantity, price, now)?;
        Ok(ReplacementAdmitted { _sealed: () })
    }

    /// Refuse under [`GATE_CONDUCT_SPOOFING`] a replacement on a side of a
    /// book whose recent record is a place-and-cancel pattern (R12-GOV-6126).
    ///
    /// A requote is a withdrawal and a placement, so a repricer that
    /// requoted fast enough was the pattern the pass gate refuses, sent by
    /// the one path that gate never saw. Journaled and counted here, as
    /// [`Self::replacement_grounded`] is, because a requote has no report to
    /// push a refusal onto.
    fn replacement_conduct(
        &mut self,
        venue: &VenueId,
        object_id: &ObjectId,
        side: BookSide,
        now: Timestamp,
    ) -> Result<()> {
        let Some(reason) = self.conduct.refusal(venue, object_id, side, now) else {
            return Ok(());
        };
        self.metrics.refusal(GATE_CONDUCT_SPOOFING);
        self.journal.record(
            Decision::Refused {
                gate: GATE_CONDUCT_SPOOFING.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// Refuse under [`GATE_JUSTIFICATION`] a replacement for `order_id` when
    /// the order it replaces went out on no evidence (ADR 0200).
    ///
    /// A requote moves an order's price and nothing else: the intention, the
    /// size the venue acknowledged and the reasons are the original's. So
    /// the replacement stands on the grounds `Cell::send` resolved when the
    /// original went out, and those are what is checked — not resolved
    /// again, because the signals of a pass are cleared with it and a ground
    /// re-resolved a pass later would refuse every honest requote. An order
    /// the cell holds no grounds for, or whose grounds were only the profit
    /// it expected, the price it wanted to move and corroborating features,
    /// is not repriced: a new price for such an order is a price impact
    /// with nothing behind it. Journaled and counted here, as at
    /// [`Self::send`], because a requote has no report to push onto.
    fn replacement_grounded(&mut self, order_id: &str, now: Timestamp) -> Result<()> {
        let grounded = self.working.get(order_id).is_some_and(|working| {
            working.grounds.iter().any(|ground| {
                ground != "expected_profit"
                    && ground != "desired_price_impact"
                    && !ground.starts_with("feature:")
            })
        });
        if grounded {
            return Ok(());
        }
        let reason = format!(
            "order {order_id} went out on no evidence the cell recorded, so a new price for it \
             would be justified by the price alone; it is not requoted"
        );
        self.metrics.refusal(GATE_JUSTIFICATION);
        self.journal.record(
            Decision::Refused {
                gate: GATE_JUSTIFICATION.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// Refuse under [`crate::fencing::GATE_FENCED`] when an installed fence
    /// does not admit an order at `now`. Journaled and counted here, as the
    /// live-venue refusal is, because both callers sit outside any report.
    fn fence_admit(&mut self, now: Timestamp) -> Result<()> {
        let Some(fence) = &self.fence else {
            return Ok(());
        };
        let Err(status) = fence.admits(now) else {
            return Ok(());
        };
        let reason = format!("the cell places nothing: {}", status.describe());
        self.metrics.refusal(crate::fencing::GATE_FENCED);
        self.journal.record(
            Decision::Refused {
                gate: crate::fencing::GATE_FENCED.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// The deterministic Risk Gate over the cell's own book: confirmed
    /// positions, every working order at its remaining size except
    /// `replacing`, and the gross its live verified grants sum to. Nothing
    /// here is a model or reaches the centre.
    #[allow(clippy::too_many_arguments)]
    fn risk_admit(
        &mut self,
        replacing: Option<&str>,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        now: Timestamp,
    ) -> Result<()> {
        let Some(gate) = self.risk_gate.as_mut() else {
            return Ok(());
        };
        let granted = self
            .deployed
            .values()
            .filter(|deployed| deployed.envelope.is_live(now))
            .try_fold(Decimal::ZERO, |sum, deployed| {
                sum.checked_add(deployed.envelope.gross_limit())
            })
            .ok_or_else(|| Error::numeric("the cell's granted gross overflows"))?;
        let held = self.positions.iter().map(|(key, quantity)| {
            // `Cell::position_key` writes `venue/object`; a key that does
            // not split that way is priced as nothing the gate has seen,
            // and refuses, rather than being dropped.
            let (venue_key, object) = key.split_once('/').unwrap_or(("", key.as_str()));
            crate::risk_gate::Holding {
                venue: venue_key,
                object,
                signed_quantity: *quantity,
                price: None,
            }
        });
        let resting = self
            .working
            .iter()
            .filter(|(id, _)| replacing != Some(id.as_str()))
            .map(|(_, working)| {
                let order = &working.order;
                let remaining = (order.quantity - order.filled).max(Decimal::ZERO);
                crate::risk_gate::Holding {
                    venue: order.venue.as_str(),
                    object: order.object_id.as_str(),
                    signed_quantity: match order.side {
                        BookSide::Ask => remaining,
                        BookSide::Bid => -remaining,
                    },
                    price: Some(order.price),
                }
            });
        // Timed on the monotonic clock around the check alone: the figure is
        // read by the reflex risk-gate objective and by nothing that decides,
        // so it cannot reach the order's fate or a replay.
        let began = std::time::Instant::now();
        let checked = gate.check(
            &self.config.cell_id,
            held.chain(resting),
            granted,
            object_id,
            venue,
            side,
            quantity,
            price,
            now,
        );
        self.metrics.risk_gate_latency(began.elapsed());
        let checked = checked?;
        if checked.is_approved() {
            return Ok(());
        }
        let reason = format!(
            "the cell's risk gate refused {}{} {} of {} at {}: {}",
            match replacing {
                Some(_) => "the replacement for ",
                None => "",
            },
            match side {
                BookSide::Ask => "a buy of",
                BookSide::Bid => "a sale of",
            },
            quantity,
            object_id.as_str(),
            venue.as_str(),
            checked.decision.describe()
        );
        self.metrics.refusal(crate::risk_gate::GATE_RISK);
        self.journal.record(
            Decision::Refused {
                gate: crate::risk_gate::GATE_RISK.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// Record an order the venue accepted: the open order its fills will be
    /// confirmed against, the chain entry, and the series.
    ///
    /// Nothing here is a fill. An accepted order is a resting one until the
    /// order-entry channel says otherwise, and this function once wrote the
    /// sent quantity straight into the list the reconciler compares with the
    /// venue — which is how the platform came to record trades that had not
    /// happened.
    ///
    /// `equalised` is the release schedule's own verdict on the cycle the
    /// order belongs to, journaled beside `release_at` so an operator reading
    /// the chain sees that a leg was held for four milliseconds on purpose
    /// and not that the node was slow.
    ///
    /// `grants` is what each grant was charged for this order, as
    /// [`Decision::OrderSent`] documents; the caller charged them and passes
    /// the same figures, so the record is the charge and not a second account
    /// of it. `grounds` is the justification [`Self::send`] resolved, rendered,
    /// so the chain says why the order went and not only that it went.
    fn record_sent(
        &mut self,
        working: Working,
        equalised: bool,
        grants: Vec<(String, String)>,
        grounds: Vec<String>,
        cycle_id: Option<String>,
        now: Timestamp,
    ) {
        let order = &working.order;
        let decision_sequence = self
            .journal
            .record(
                Decision::OrderSent {
                    order_id: order.order_id.clone(),
                    venue: order.venue.as_str().to_string(),
                    quantity: order.quantity.to_string(),
                    simulated: order.simulated,
                    release_at: Some(order.release_at),
                    equalised,
                    grants,
                    grounds: grounds.clone(),
                    cycle_id,
                },
                now,
            )
            .sequence;
        self.metrics.order_placed(&order.venue);
        let order_id = order.order_id.clone();
        self.working.insert(
            order_id,
            Working {
                grounds,
                decision_sequence: Some(decision_sequence),
                ..working
            },
        );
    }

    /// The grounds a net intent stands on (R12-GOV-6127): its expected
    /// return, and — the independent part — the journal sequence of each
    /// contributor's signal this pass, every feature revision a contributor
    /// reasoned from, and for a disposition unwind (ADR 0080, which raises no
    /// signal) the signed policy's instruction to unwind that lot. Each is a
    /// record a reader can re-read.
    fn grounds_of(&self, net_intent: &NetIntent) -> Vec<Ground> {
        let mut grounds = vec![Ground::ExpectedProfit];
        if let Some(sequence) = self.policy_sequence() {
            for contributor in &net_intent.contributors {
                let lot = (
                    contributor.strategy.as_str().to_string(),
                    net_intent.object_id.as_str().to_string(),
                );
                if self.instructed_unwinds.contains(&lot) {
                    grounds.push(Ground::Evidence(format!(
                        "policy:{sequence}:disposition:{}:{}",
                        lot.0, lot.1
                    )));
                }
            }
        }
        for contributor in &net_intent.contributors {
            if let Some(sequence) = self.signal_sequences.get(contributor.strategy.as_str()) {
                grounds.push(Ground::Evidence(format!(
                    "journal:signal_raised:{sequence}"
                )));
            }
            for (feature, revision) in &contributor.inputs {
                grounds.push(Ground::Evidence(format!("feature:{feature}@{revision}")));
            }
        }
        grounds
    }

    /// Refuse under [`GATE_BORROW`] a sale of `quantity` of `object_id` at
    /// `venue` that needs borrow the cell does not hold a statement for, or
    /// that opens a short with no stated funding rate. Admits every buy, and
    /// a sale the cell's confirmed long position at the venue covers, and
    /// everything on a cell not armed with
    /// [`CellConfig::with_borrow_required`].
    /// ADR 0136 decision 3. An order on `(venue, object)` is admitted when the
    /// cell is not armed, or when the applied policy's `books` slot is fresh
    /// and names the book. A fresh slot that does not name it refuses the
    /// order outright: the centre has given the book to another cell, and
    /// even a reducing order could meet that cell's. A slot that is
    /// unproduced, absent or stale admits only an order that reduces a
    /// position the cell already holds on the book, net of what it already
    /// rests to reduce it, so a silent centre narrows the cell and never
    /// widens it (fail closed, as every stale slot narrows).
    fn book_ownership_admit(
        &mut self,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        now: Timestamp,
    ) -> Result<()> {
        let Some(reason) = self.book_ownership_refusal(object_id, venue, side, quantity, now)
        else {
            return Ok(());
        };
        self.metrics.refusal(GATE_BOOK_OWNERSHIP);
        self.journal.record(
            Decision::Refused {
                gate: GATE_BOOK_OWNERSHIP.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// Why `book_ownership_admit` would refuse, without recording it, so the
    /// pass gates can refuse one order into the report and carry on with the
    /// cell's other books; `send` keeps the same question as the backstop at
    /// the one place a [`Placer`] is called.
    fn book_ownership_refusal(
        &self,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        now: Timestamp,
    ) -> Option<String> {
        if !self.config.book_ownership_required {
            return None;
        }
        let key = qip_contracts::policy::BookKey::new(venue.clone(), object_id.clone());
        let slot = self.books(now).map(|owned| owned.books.contains(&key));
        match slot {
            Some(true) => None,
            Some(false) => Some(format!(
                "{}/{} is not among the books the centre's fresh policy assigns this cell; \
                 another cell owns it, and an order here could meet that cell's",
                venue.as_str(),
                object_id.as_str()
            )),
            _ => {
                // Unproduced, absent or stale: reduce only. A buy (taking the
                // ask) reduces a short; a sale (taking the bid) a long.
                let position = self.position(venue, object_id);
                let (reducible, resting) = match side {
                    BookSide::Ask => (-position, self.resting_on(venue, object_id, BookSide::Ask)),
                    BookSide::Bid => (position, self.resting_on(venue, object_id, BookSide::Bid)),
                };
                if reducible.is_positive() && quantity + resting <= reducible {
                    return None;
                }
                Some(format!(
                    "the centre's signed policy does not freshly name {}/{} for this cell, so the \
                     cell may only reduce a position it holds there; it holds {position} with \
                     {resting} already resting on this side, and this order is {quantity}",
                    venue.as_str(),
                    object_id.as_str()
                ))
            }
        }
    }

    /// The unfilled quantity this cell has resting on one side of a book.
    fn resting_on(&self, venue: &VenueId, object_id: &ObjectId, side: BookSide) -> Decimal {
        self.working
            .values()
            .map(|working| &working.order)
            .filter(|order| {
                order.closed.is_none()
                    && order.side == side
                    && &order.venue == venue
                    && &order.object_id == object_id
            })
            .fold(Decimal::ZERO, |sum, order| {
                sum + (order.quantity - order.filled).max(Decimal::ZERO)
            })
    }

    fn borrow_admit(
        &mut self,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        now: Timestamp,
    ) -> Result<()> {
        // The side is the book the order takes from: a sale hits the bid.
        if !self.config.borrow_required || side != BookSide::Bid {
            return Ok(());
        }
        // What the stated availability must cover is every sale the cell
        // has outstanding here, not this one alone (R12-REFLEX-5038): the
        // short it already holds, borrowed by its confirmed sales, plus what
        // its resting sells will need once they fill, plus this sale, less
        // the long that covers them. Judged one sale at a time, two sales
        // each within the statement went out together and borrowed twice
        // what the venue said it would lend.
        let position = self.position(venue, object_id);
        let held = position.max(Decimal::ZERO);
        let shorted = (-position).max(Decimal::ZERO);
        let resting = self.resting_sells(venue, object_id);
        let needed = quantity + resting - held;
        if !needed.is_positive() {
            return Ok(());
        }
        let needed = needed + shorted;
        let instrument = object_id.as_str();
        let reason = match (
            self.funding.borrow_availability(instrument),
            self.funding.funding_rate(instrument),
        ) {
            (None, _) => Some(format!(
                "a sale of {quantity} {instrument} at {} needs {needed} borrowed and the venue \
                 has stated no borrow availability; an unstated lender lends nothing",
                venue.as_str()
            )),
            (Some(borrow), _) if borrow.quantity().is_none_or(|lendable| lendable < needed) => {
                Some(format!(
                    "a sale of {quantity} {instrument} at {} needs {needed} borrowed and the \
                     venue states {} available",
                    venue.as_str(),
                    borrow
                        .quantity()
                        .map_or_else(|| "none".to_string(), |lendable| lendable.to_string())
                ))
            }
            (_, None) => Some(format!(
                "a sale of {quantity} {instrument} at {} opens a short and the venue has \
                 stated no funding rate for it, so its carry is unknown",
                venue.as_str()
            )),
            _ => None,
        };
        let Some(reason) = reason else {
            return Ok(());
        };
        self.metrics.refusal(GATE_BORROW);
        self.journal.record(
            Decision::Refused {
                gate: GATE_BORROW.to_string(),
                reason: reason.clone(),
            },
            now,
        );
        Err(Error::denied(reason))
    }

    /// The unfilled remainder of the cell's open sells of `object_id` at
    /// `venue`: borrow those sells will need when they fill, which a further
    /// sale's borrow check must count (R12-REFLEX-5038).
    fn resting_sells(&self, venue: &VenueId, object_id: &ObjectId) -> Decimal {
        self.working
            .values()
            .map(|working| &working.order)
            .filter(|order| {
                order.closed.is_none()
                    && order.side == BookSide::Bid
                    && &order.venue == venue
                    && &order.object_id == object_id
            })
            .fold(Decimal::ZERO, |sum, order| {
                sum + (order.quantity - order.filled).max(Decimal::ZERO)
            })
    }

    /// Why `justification` cannot be sent at `now`, or `None` when it can
    /// (ADR 0200).
    ///
    /// Every evidence ground is a reference in one of seven forms. Four
    /// **anchor** an order — each names a reason that is not the price, held
    /// by this cell and checked against it:
    ///
    /// - `journal:signal_raised:{sequence}` — a signal raised this pass;
    /// - `policy:{sequence}:disposition:{strategy}:{object}` — the signed
    ///   policy in force instructed that lot unwound;
    /// - `journal:feed_silent:{sequence}` — a venue is silent, journaled at
    ///   that entry, and still silent;
    /// - `journal:cycle_broken:{sequence}` — a cycle broke at that entry and
    ///   is being unwound now.
    ///
    /// Three **corroborate** and never carry an order alone:
    ///
    /// - `grant:{signature}` — the arbitrage desk this cell holds is funded
    ///   by the signed grant with that signature, live at `now`. Checked, but
    ///   not an anchor (R12-GOV-6127): the mandate is permission for the
    ///   strategy and not a reason for this order, so a leg with no signal,
    ///   disposition or journaled-failure anchor is refused;
    /// - `book:{venue}:{object}@{sequence}` — the cell holds that book, it is
    ///   not stale, and it has applied that venue message. Checked, because a
    ///   false citation is a false record, but not an anchor: the books a
    ///   cycle was found over are the price discrepancy itself, and a leg on
    ///   its books alone is a leg on its expected profit;
    /// - `feature:{name}@{revision}` — not checked, because the revision
    ///   belongs to a contributor's feature graph, which the send seam does
    ///   not hold.
    ///
    /// A reference in any other form, or a checked reference naming
    /// something the cell does not hold, refuses the order: one false ground
    /// beside a true one is still a false record of why the order went.
    fn unresolved_ground(&self, justification: &Justification, now: Timestamp) -> Option<String> {
        let mut anchored = false;
        for ground in justification.grounds() {
            let Ground::Evidence(reference) = ground else {
                continue;
            };
            match self.resolves(reference, now) {
                Resolution::Anchors => anchored = true,
                Resolution::Corroborates => {}
                Resolution::Fails => {
                    return Some(format!(
                        "the ground {reference} names nothing this cell holds; an order is sent \
                         on evidence the cell can re-read, or not at all"
                    ));
                }
            }
        }
        (!anchored).then(|| {
            "no ground names a signal, an instruction, a mandate or a journaled failure; \
             expected profit, the books it was read from and corroborating features do not \
             carry an order alone"
                .to_string()
        })
    }

    /// What `reference` is worth against this cell's state at `now`. See
    /// [`Self::unresolved_ground`] for the forms.
    fn resolves(&self, reference: &str, now: Timestamp) -> Resolution {
        let sequence_of = |rest: &str| rest.parse::<u64>().ok();
        let anchor = |held: bool| {
            if held {
                Resolution::Anchors
            } else {
                Resolution::Fails
            }
        };
        if reference.starts_with("feature:") {
            Resolution::Corroborates
        } else if let Some(rest) = reference.strip_prefix("book:") {
            let held = rest
                .rsplit_once('@')
                .and_then(|(key, applied)| Some((key.split_once(':')?, sequence_of(applied)?)))
                .is_some_and(|((venue, object), applied)| {
                    self.liquidity
                        .get(&VenueId::new(venue), &ObjectId::from_string(object))
                        .is_some_and(|book| {
                            !book.is_stale()
                                && book.last_sequence().is_some_and(|last| last >= applied)
                        })
                });
            if held {
                Resolution::Corroborates
            } else {
                Resolution::Fails
            }
        } else if let Some(rest) = reference.strip_prefix("journal:signal_raised:") {
            anchor(sequence_of(rest).is_some_and(|entry| {
                self.signal_sequences.values().any(|held| *held == entry)
                    || self.cycle_signals.values().any(|held| *held == entry)
            }))
        } else if let Some(rest) = reference.strip_prefix("journal:feed_silent:") {
            anchor(
                sequence_of(rest)
                    .is_some_and(|entry| self.feed_silent.values().any(|(_, held)| *held == entry)),
            )
        } else if let Some(rest) = reference.strip_prefix("journal:cycle_broken:") {
            anchor(
                sequence_of(rest)
                    .is_some_and(|entry| self.unwinding_breaks.values().any(|held| *held == entry)),
            )
        } else if let Some(signature) = reference.strip_prefix("grant:") {
            // Checked, and since R12-GOV-6127 no longer an anchor. A mandate
            // says the desk may trade, not why this order goes now, so a leg
            // standing on the mandate and the books alone is a leg on its
            // expected profit with a signature attached.
            let held = self.desk.as_ref().is_some_and(|installed| {
                let envelope = installed.desk.envelope();
                envelope.signature() == signature && envelope.is_live(now)
            });
            if held {
                Resolution::Corroborates
            } else {
                Resolution::Fails
            }
        } else if let Some(rest) = reference.strip_prefix("policy:") {
            anchor(
                rest.split_once(":disposition:")
                    .and_then(|(entry, lot)| Some((sequence_of(entry)?, lot.split_once(':')?)))
                    .is_some_and(|(entry, (strategy, object))| {
                        self.policy_sequence() == Some(entry)
                            && self
                                .instructed_unwinds
                                .contains(&(strategy.to_string(), object.to_string()))
                    }),
            )
        } else {
            Resolution::Fails
        }
    }

    /// Journal the join between the signals a netted order answered and the
    /// order, right after its `OrderSent`, so the chain a fill belongs to
    /// can be walked back to the entries that began it.
    ///
    /// A strategy with no signal this pass is skipped rather than named with
    /// a made-up sequence: a net's contributors are all signals of this
    /// pass, so a missing one means the intent did not come from a signal
    /// (a disposition unwind) and has none to point at. Nothing is recorded
    /// on a cell that was never told its session; see
    /// [`Self::set_chain_epoch`].
    fn open_chain(&mut self, order_id: &str, net_intent: &NetIntent, now: Timestamp) {
        let Some(correlation) = self.chain_of(order_id) else {
            return;
        };
        let signals = net_intent
            .contributors
            .iter()
            .filter_map(|contributor| {
                let strategy = contributor.strategy.as_str();
                self.signal_sequences
                    .get(strategy)
                    .map(|sequence| (strategy.to_string(), *sequence))
            })
            .collect();
        // The payload applied at this instant, not the newest one seen: a
        // refused payload never replaced `self.policy`, so a chain is
        // attributed to the decision state the cell was actually sizing
        // under (ADR 0129 decision 5).
        let applied = self.policy.as_ref().map(VerifiedPolicy::payload);
        self.journal.record(
            Decision::ChainOpened {
                correlation: correlation.as_str().to_string(),
                order_id: order_id.to_string(),
                pass: self.pass,
                signals,
                policy_sequence: applied.map(|payload| payload.sequence),
                decision: applied.and_then(|payload| payload.decision.clone()),
            },
            now,
        );
    }

    /// Whether `orders` more can be held open under [`MAX_OPEN_ORDERS`].
    fn has_open_capacity(&self, orders: usize) -> bool {
        self.working.len().saturating_add(orders) <= MAX_OPEN_ORDERS
    }

    fn refuse_for_capacity(&mut self, report: &mut WorkReport, now: Timestamp) {
        self.refuse(
            report,
            "open_orders",
            &format!(
                "the cell holds {} open order(s), the most it will track; nothing more is sent \
                 until fills or expiries settle some, because an order the cell could not hold \
                 is an order whose fill it could not attribute",
                self.working.len()
            ),
            now,
        );
    }

    // --- pricing -------------------------------------------------------------

    /// The price a net goes out at, and when the cell withdraws it, under
    /// the policy its contributors share — or a refusal and `None`.
    ///
    /// The contributors must agree: a net is one order and one order has
    /// one price, and choosing between two strategies' policies would be
    /// the cell deciding what one of them pays. The touch and the mid are
    /// read from the book now, at the instant the order goes out, because
    /// the reference price the net carries is where the size was reasoned
    /// and not where the venue will match it.
    fn resolve_pricing(
        &mut self,
        net_intent: &NetIntent,
        side: BookSide,
        quantity: Decimal,
        now: Timestamp,
        gateway: &dyn Placer,
        report: &mut WorkReport,
    ) -> Option<(Decimal, Option<Timestamp>)> {
        let mut policy: Option<PricingPolicy> = None;
        for contributor in &net_intent.contributors {
            let Some(theirs) = self.pricing_of(contributor.strategy.as_str()) else {
                // `intent_for` refuses an unpriced strategy before it can
                // contribute, so this is a contributor that was undeployed
                // between phases. Refused, not defaulted.
                self.refuse(
                    report,
                    "pricing",
                    &format!(
                        "contributor {} names no pricing policy at the instant the net is placed",
                        contributor.strategy.as_str()
                    ),
                    now,
                );
                return None;
            };
            match policy {
                None => policy = Some(theirs),
                Some(agreed) if agreed == theirs => {}
                Some(agreed) => {
                    self.refuse(
                        report,
                        "pricing_conflict",
                        &format!(
                            "the net on {} at {} carries {} contributors and they do not agree \
                             how to price it ({} and {}); one order has one price, and the \
                             cell does not choose whose",
                            net_intent.object_id.as_str(),
                            net_intent.venue.as_str(),
                            net_intent.contributors.len(),
                            agreed.as_str(),
                            theirs.as_str()
                        ),
                        now,
                    );
                    return None;
                }
            }
        }
        let policy = policy?;

        let book = self
            .liquidity
            .get(&net_intent.venue, &net_intent.object_id)
            .map(|state| (state.best_bid(), state.best_ask(), state.mid()));
        let Some((bid, ask, mid)) = book else {
            self.refuse(
                report,
                "book",
                "the cell holds no book for the instrument at the instant the net is placed",
                now,
            );
            return None;
        };

        match policy {
            PricingPolicy::Marketable => {
                let touch = match side {
                    BookSide::Ask => ask,
                    BookSide::Bid => bid,
                };
                let Some(touch) = touch else {
                    self.refuse(
                        report,
                        feasibility::GATE_DEPTH,
                        &format!(
                            "nothing rests at the touch on the side the net on {} would take at {}",
                            net_intent.object_id.as_str(),
                            net_intent.venue.as_str()
                        ),
                        now,
                    );
                    return None;
                };
                if quantity > touch.size {
                    self.refuse(
                        report,
                        feasibility::GATE_DEPTH,
                        &format!(
                            "the net of {quantity} on {} exceeds the {} resting at the touch at {}; \
                             the net is refused rather than reduced or walked deeper, because a \
                             reduced order is a size nobody reasoned about and a deeper one is a \
                             price nobody did",
                            net_intent.object_id.as_str(),
                            touch.size,
                            net_intent.venue.as_str()
                        ),
                        now,
                    );
                    return None;
                }
                Some((touch.price, None))
            }
            PricingPolicy::RestAtMid { time_to_live } => {
                if !gateway.can_cancel() {
                    self.refuse(
                        report,
                        "pricing",
                        &format!(
                            "the net on {} at {} would rest and this gateway cannot withdraw an \
                             order; a resting order nothing can withdraw is refused rather than \
                             left to fill at a price the market has since left",
                            net_intent.object_id.as_str(),
                            net_intent.venue.as_str()
                        ),
                        now,
                    );
                    return None;
                }
                let Some(mid) = mid else {
                    self.refuse(report, "pricing", "the book serves no mid to rest at", now);
                    return None;
                };
                // The mid is between two grid prices and need not be on the
                // grid itself; the venue would refuse it, and the cell says
                // so first under the gate the feasibility rule names.
                let tick = feasibility::tick_for(
                    self.config.feasibility.get(net_intent.venue.as_str()),
                    self.feasibility_constraints(),
                    net_intent.venue.as_str(),
                    &net_intent.object_id,
                );
                match tick {
                    Err(infeasible) => {
                        self.refuse(report, infeasible.gate, &infeasible.reason, now);
                        return None;
                    }
                    Ok(Some(tick)) if mid.floor_to_step(tick) != mid => {
                        self.refuse(
                            report,
                            feasibility::GATE_TICK,
                            &format!(
                                "the mid {mid} is not on the {tick} tick grid for {} at {}; an order \
                                 cannot rest there and the price is refused rather than rounded",
                                net_intent.object_id.as_str(),
                                net_intent.venue.as_str()
                            ),
                            now,
                        );
                        return None;
                    }
                    Ok(_) => {}
                }
                Some((mid, Some(now.saturating_add(time_to_live))))
            }
        }
    }

    /// Whether an order of the cell's own rests on the other side of this
    /// net's instrument at its venue.
    ///
    /// Netting prevents two strategies crossing each other within a pass;
    /// a resting order from an earlier pass is the same self-trade one pass
    /// later, and the venue would match it. Refused, not withdrawn: the
    /// resting order has a time to live somebody chose.
    fn would_self_trade(&self, net_intent: &NetIntent, side: BookSide) -> bool {
        self.working.values().any(|working| {
            let order = &working.order;
            order.closed.is_none()
                && order.venue == net_intent.venue
                && order.object_id == net_intent.object_id
                && order.side != side
                && order.remaining().is_positive()
        })
    }

    /// Withdraw every resting order whose time to live has elapsed — or, when
    /// the cell is halted, every resting order it holds.
    ///
    /// Returns the ids withdrawn. The cancel goes through the gateway to
    /// the venue and the venue's answer — what was still open — closes the
    /// order as `expired`; a cancel the venue refuses leaves an order whose
    /// state the cell does not know, which is a break and halts the cell.
    /// A fill that landed between the last report and the cancel is
    /// confirmed straight afterwards, so the order settles with everything
    /// the venue did to it.
    ///
    /// **The halted arm is §29.2's mass cancel, and this is where it is
    /// wired.** A halted cell places nothing, and until this existed it also
    /// withdrew nothing but the orders whose own clock happened to run out —
    /// so the kill switch stopped the cell from adding exposure and left
    /// every order already resting at a venue to be filled by a market the
    /// cell had stopped watching. This is the seam because it is the one the
    /// composition root calls on every pass including the halted ones
    /// (`qip-edge-node`'s `run_pass` returns before `Cell::work` when the cell
    /// is halted, and calls this first): a mass cancel that only ran inside
    /// `work` would never run at all in the state it exists for.
    pub fn withdraw_expired(&mut self, gateway: &mut dyn Placer, now: Timestamp) -> Vec<String> {
        if self.is_halted() {
            return self.mass_cancel(gateway, now);
        }
        // What rests at a venue whose feed has gone silent or that is
        // quarantined is withdrawn too, on a cell that is otherwise running.
        // Until this arm existed only a halt pulled an order early, so one
        // venue's failure left its orders to be filled by a market the cell
        // could no longer see while every other venue traded on.
        let stranded = self.stranded_at_failed_venues(gateway.can_cancel(), now);
        // ADR 0136 decision 4: what rests on a book a fresh `books` slot no
        // longer names is withdrawn, so a handover never leaves two cells
        // resting on one book. Only on the payload that *removes* the book:
        // a slot that is merely stale or absent says nothing was reassigned,
        // and withdrawing on silence would stop a cell the centre cannot
        // reach from working inside its envelope (ADR 0008).
        let lost = self.resting_on_lost_books(gateway.can_cancel(), now);
        let due: Vec<String> = self
            .working
            .values()
            .filter(|working| {
                working.order.closed.is_none()
                    && (working
                        .order
                        .expires_at
                        .is_some_and(|expires_at| expires_at <= now)
                        || stranded.contains(&working.order.venue)
                        || lost.contains(&working.order.order_id))
            })
            .map(|working| working.order.order_id.clone())
            .collect();
        self.withdraw_all(due, gateway, now)
    }

    /// The resting orders on books the applied policy's fresh `books` slot
    /// does not name (ADR 0136 decision 4). Empty unless the cell is armed
    /// and the slot is fresh and produced. A gateway with no cancel path is
    /// never handed a resting order (`Placer::can_cancel`), so there is
    /// nothing to withdraw and nothing to say.
    fn resting_on_lost_books(&mut self, can_cancel: bool, now: Timestamp) -> BTreeSet<String> {
        if !can_cancel || !self.config.book_ownership_required {
            return BTreeSet::new();
        }
        let Some(owned) = self.books(now) else {
            return BTreeSet::new();
        };
        let lost: BTreeSet<String> = self
            .working
            .values()
            .filter(|working| working.order.closed.is_none())
            .filter(|working| {
                !owned.books.contains(&qip_contracts::policy::BookKey::new(
                    working.order.venue.clone(),
                    working.order.object_id.clone(),
                ))
            })
            .map(|working| working.order.order_id.clone())
            .collect();
        if lost.is_empty() {
            return lost;
        }
        let reason = format!(
            "{} resting order(s) are on books the centre's fresh policy no longer assigns this \
             cell, so they are withdrawn: another cell may now own those books",
            lost.len()
        );
        self.metrics.refusal(GATE_BOOK_OWNERSHIP);
        self.journal.record(
            Decision::Refused {
                gate: GATE_BOOK_OWNERSHIP.to_string(),
                reason,
            },
            now,
        );
        lost
    }

    /// The failed venues whose resting orders this pass should withdraw.
    ///
    /// Empty when the gateway has no cancel path — and then the cell says
    /// so in the chain, once per failure, rather than withdrawing nothing
    /// quietly or calling a cancel that can only come back as a
    /// reconciliation break.
    fn stranded_at_failed_venues(&mut self, can_cancel: bool, now: Timestamp) -> BTreeSet<VenueId> {
        let mut resting: BTreeMap<VenueId, usize> = BTreeMap::new();
        for working in self.working.values() {
            if working.order.closed.is_none() {
                *resting.entry(working.order.venue.clone()).or_insert(0) += 1;
            }
        }
        let failed: BTreeMap<VenueId, (usize, String)> = resting
            .into_iter()
            .filter_map(|(venue, orders)| {
                let (_, reason) = self.venue_withheld(&venue, now)?;
                Some((venue, (orders, reason)))
            })
            .collect();
        // A venue that has recovered, or been emptied, can fail again and
        // be reported again.
        self.unwithdrawable
            .retain(|venue| failed.contains_key(venue));
        if can_cancel {
            return failed.into_keys().collect();
        }
        for (venue, (orders, reason)) in failed {
            if !self.unwithdrawable.insert(venue.clone()) {
                continue;
            }
            self.metrics.refusal(GATE_VENUE_WITHDRAWAL);
            self.journal.record(
                Decision::Refused {
                    gate: GATE_VENUE_WITHDRAWAL.to_string(),
                    reason: format!(
                        "{orders} order(s) rest at {} and cannot be withdrawn: {reason}, and the \
                         gateway this cell was handed has no cancel path to the venue. The \
                         exposure stands until the venue closes those orders itself",
                        venue.as_str()
                    ),
                },
                now,
            );
        }
        BTreeSet::new()
    }

    /// Withdraw every order this cell has resting, whatever its time to live
    /// (§29.2).
    ///
    /// One withdrawal per resting order rather than one venue-wide message,
    /// because the `Placer` seam has no venue-wide cancel and inventing one
    /// would be a venue capability the cell asserts and the gateway does not
    /// have. Each still costs a message, and each is drawn from the part of
    /// the budget placements may not touch — which is what the withdrawal
    /// reserve is for, and why quoting narrows before cancelling does.
    ///
    /// A gateway with no cancel path withdraws nothing and says so in the
    /// chain. That is not a silent no-op: it is the cell stating that it is
    /// halted and cannot reduce its own exposure, which is the single fact an
    /// operator most needs from a halted cell. Calling `cancel` on such a
    /// gateway would instead turn every halted pass into a reconciliation
    /// break, which halts a cell that is already halted and buries the real
    /// finding under repetition.
    pub fn mass_cancel(&mut self, gateway: &mut dyn Placer, now: Timestamp) -> Vec<String> {
        let open: Vec<String> = self
            .working
            .values()
            .filter(|working| working.order.closed.is_none())
            .map(|working| working.order.order_id.clone())
            .collect();
        if open.is_empty() {
            return Vec::new();
        }
        if !gateway.can_cancel() {
            self.journal.record(
                Decision::Refused {
                    gate: GATE_MASS_CANCEL.to_string(),
                    reason: format!(
                        "the cell holds {} resting order(s) and the gateway it was handed has no \
                         cancel path to the venue, so a mass cancel withdraws nothing; the \
                         exposure stands until the venue closes those orders itself",
                        open.len()
                    ),
                },
                now,
            );
            return Vec::new();
        }
        self.withdraw_all(open, gateway, now)
    }

    /// Withdraw `due`, whatever put each of them on the list.
    ///
    /// The one place a cancel is sent, so the budget is spent once per message
    /// and the two entry points cannot disagree about what a withdrawal costs.
    fn withdraw_all(
        &mut self,
        due: Vec<String>,
        gateway: &mut dyn Placer,
        now: Timestamp,
    ) -> Vec<String> {
        let mut withdrawn = Vec::new();
        let mut venue_left_open = Vec::new();
        // The withdrawals the cell chose — a time to live it set, elapsed —
        // judged for the conduct record once the last reports are in.
        let mut chosen = Vec::new();
        for order_id in due {
            let Some(working) = self.working.get(&order_id) else {
                continue;
            };
            let venue = working.order.venue.clone();
            let object_id = working.order.object_id.clone();
            let side = working.order.side;
            // An order past its own time to live is journaled as expired
            // whatever else is going on, because that is what happened to it;
            // everything else on the list during a halt was pulled by the
            // halt. Two causes, two entries, and an incident review can tell
            // routine housekeeping from a kill switch emptying the book.
            let expired = working
                .order
                .expires_at
                .is_some_and(|expires_at| expires_at <= now);
            // The third cause. Only on a running cell: a halt pulls every
            // order whatever its venue is doing, and that is the cause an
            // operator needs to read for it.
            let venue_failure = if expired || self.is_halted() {
                None
            } else {
                self.venue_withheld(&venue, now).map(|(_, reason)| reason)
            };
            // §29.2: a cancel is a message the venue's rate limit counts, and
            // it is drawn from the reserve placements may not spend. A cancel
            // the budget cannot fund leaves the order open and is journaled
            // as such — the order is withdrawn on a later pass, which is the
            // honest answer, where quietly sending it anyway would be the
            // cell deciding the venue's limit does not apply to it.
            match self.budget.admit(&venue, MessageKind::Withdrawal, now) {
                Admission::Admitted { .. } => {
                    self.metrics.message_sent(&venue, MessageKind::Withdrawal);
                }
                Admission::Refused { reason } => {
                    // Recorded directly rather than through `Cell::refuse`:
                    // there is no `WorkReport` on this path. See
                    // [`GATE_QUOTE_BUDGET`] for the enumeration this makes a
                    // constant necessary for.
                    self.metrics.refusal(GATE_QUOTE_BUDGET);
                    self.journal.record(
                        Decision::Refused {
                            gate: GATE_QUOTE_BUDGET.to_string(),
                            reason,
                        },
                        now,
                    );
                    continue;
                }
            }
            match gateway.cancel(&order_id, &object_id, &venue, now) {
                Ok(remaining) => {
                    if let Some(working) = self.working.get_mut(&order_id) {
                        working.order.closed = Some(
                            if expired {
                                "expired"
                            } else if venue_failure.is_some() {
                                "venue_failure"
                            } else {
                                "mass_cancel"
                            }
                            .to_string(),
                        );
                    }
                    if let Some(reason) = venue_failure {
                        self.journal.record(
                            Decision::VenueWithdrawn {
                                order_id: order_id.clone(),
                                venue: venue.as_str().to_string(),
                                withdrawn: remaining.to_string(),
                                reason,
                            },
                            now,
                        );
                    } else if expired {
                        chosen.push((order_id.clone(), venue.clone(), object_id.clone(), side));
                        self.journal.record(
                            Decision::OrderExpired {
                                order_id: order_id.clone(),
                                venue: venue.as_str().to_string(),
                                withdrawn: remaining.to_string(),
                            },
                            now,
                        );
                        self.metrics.order_expired(&venue);
                    } else {
                        self.journal.record(
                            Decision::MassCancelled {
                                order_id: order_id.clone(),
                                venue: venue.as_str().to_string(),
                                withdrawn: remaining.to_string(),
                            },
                            now,
                        );
                        self.metrics.order_mass_cancelled(&venue);
                    }
                    venue_left_open.push((order_id.clone(), remaining));
                    withdrawn.push(order_id);
                }
                Err(error) => {
                    self.break_on(
                        format!(
                            "order {order_id} on {} was withdrawn and the venue refused to \
                             withdraw it: {}; whether it is still working is unknown",
                            venue.as_str(),
                            error.message()
                        ),
                        now,
                    );
                }
            }
        }
        if !withdrawn.is_empty() {
            self.confirm_execution_reports(gateway, now);
        }
        // After the reports, so a fill that landed between the last report
        // and the cancel makes the order one that traded, not one withdrawn
        // before anything did.
        for (order_id, venue, object_id, side) in chosen {
            let unfilled = self
                .working
                .get(&order_id)
                .is_some_and(|working| working.order.filled.is_zero());
            if unfilled {
                self.conduct
                    .cancelled_unfilled(&venue, &object_id, side, now);
            }
        }
        // Only after the last reports are in: an order the venue says it
        // withdrew whole, on which no report ever named a fill, did not run,
        // and the region's capital it committed goes back. Anything less —
        // a partial fill on either channel — is a position, and the whole
        // commit stays spent, which is the conservative reading.
        for (order_id, remaining) in venue_left_open {
            self.return_region_capital_for_unfilled(&order_id, remaining, now);
        }
        withdrawn
    }

    /// Give a withdrawn order's committed region capital back, when nothing
    /// of it filled.
    ///
    /// Without this a disconnected cell resting orders the market walks away
    /// from spends its region on orders that never became positions, and its
    /// second proposal is refused against capital nothing is holding — "bill
    /// what ran, not what was planned". The venue's own answer to the cancel
    /// and the cell's fill record must both say nothing filled; either alone
    /// could be ahead of the other by one report.
    fn return_region_capital_for_unfilled(
        &mut self,
        order_id: &str,
        venue_remaining: Decimal,
        now: Timestamp,
    ) {
        let Some(working) = self.working.get(order_id) else {
            return;
        };
        let unfilled_everywhere =
            working.order.filled.is_zero() && venue_remaining == working.order.quantity;
        if !unfilled_everywhere || !working.region_committed.is_positive() {
            return;
        }
        let amount = working.region_committed;
        let outcome = match self.region_allocation.as_ref() {
            None => return,
            Some(allocation) => allocation.return_committed(amount),
        };
        match outcome {
            Ok(()) => {
                if let Some(working) = self.working.get_mut(order_id) {
                    // Returned once. A closed order is never due again, and
                    // this zero holds the line if that ever stopped being
                    // true: the ledger's own bound would only catch a second
                    // return while nothing else was committed.
                    working.region_committed = Decimal::ZERO;
                }
            }
            Err(error) => {
                self.journal.record(
                    Decision::Refused {
                        gate: "region_reservation_return".to_string(),
                        reason: format!(
                            "order {order_id} expired unfilled and its {amount} could not be \
                             returned to the region allocation: {}",
                            error.message()
                        ),
                    },
                    now,
                );
            }
        }
    }

    // --- fills: the venue's facts ------------------------------------------

    /// Absorb what the order-entry channel has reported since the last call.
    ///
    /// Returns the fills confirmed, attributed. Safe to call on a halted
    /// cell and meant to be: a halted cell learns what filled so the
    /// reconciler is comparing a record and not a memory. Every report is
    /// judged against the open-order record and a report that names an
    /// order the cell never sent, or fills one past its size, is a break —
    /// the venue's channel disagreeing with the cell's own record is the
    /// same failure the drop copy exists to catch, arriving on the other
    /// channel.
    pub fn confirm_execution_reports(
        &mut self,
        gateway: &mut dyn Placer,
        now: Timestamp,
    ) -> Vec<ConfirmedFill> {
        // What the gateway withdrew unreleased, before what it reports
        // filled: an order on this list never reached the venue, so a report
        // naming it afterwards is a second disagreement rather than a fill.
        for unreleased in gateway.unreleased() {
            self.withdraw_unreleased(unreleased, now);
        }
        let mut confirmed = Vec::new();
        for execution in gateway.execution_reports() {
            if let Some(fill) = self.confirm(execution, &*gateway, now) {
                confirmed.push(fill);
            }
        }
        // What the venue says settled, after what it says filled: a gateway
        // dates a settlement only from a fill it has already handed over, so
        // the `Filled` entry a `Settled` names is always earlier in the
        // chain (ADR 0530). Journaled as the venue stated it, with the
        // paper fence read from the gateway that produced it, exactly as a
        // fill's is; the ledger refuses one not marked simulated, and one
        // naming an order with nothing in settlement parks the cell there
        // (ADR 0440 decision 5) rather than being second-guessed here.
        let simulated = gateway.is_simulated();
        for settlement in gateway.settlements() {
            self.journal.record(
                Decision::Settled {
                    order_id: settlement.order_id,
                    venue: settlement.venue.as_str().to_string(),
                    settlement_date: settlement.settlement_date,
                    simulated,
                },
                now,
            );
        }
        confirmed
    }

    /// Book a gateway's withdrawal of an order it never released (ADR 0084
    /// §4), and stop the cell.
    ///
    /// Stopped rather than tidied, because the cell's chain says the order
    /// was sent and the venue never saw it — the same disagreement between
    /// the cell's record and a venue channel that every other break is. For
    /// a cycle leg it is also a position: the legs released on time are out
    /// against one that is not, which is the exposure the schedule was
    /// computed to prevent. The order is closed on the record so the
    /// reconciler does not hold it against the venue, and what the region
    /// committed for it is returned, because nothing was spent.
    fn withdraw_unreleased(&mut self, unreleased: UnreleasedOrder, now: Timestamp) {
        // Recorded directly rather than through `Cell::refuse`: there is no
        // `WorkReport` on this path. See [`GATE_RELEASE_LATE`] for the
        // enumeration this makes a constant necessary for; each arm passes
        // its own `pub const`, so the label stays bounded.
        let (gate, reason) = match &unreleased.refused {
            None => {
                self.metrics.refusal(GATE_RELEASE_LATE);
                (
                    GATE_RELEASE_LATE,
                    format!(
                        "order {} for {} was to be released no earlier than {} and the gateway \
                         found that instant {} ms past on the first pass that could have \
                         released it, past the {} ms it will send late; withdrawn rather than \
                         sent late, because a leg arriving outside the window its cycle was \
                         admitted on is the exposure the release schedule exists to prevent",
                        unreleased.order_id,
                        unreleased.venue.as_str(),
                        unreleased.scheduled.to_rfc3339(),
                        unreleased.lag.as_millis(),
                        unreleased.tolerance.as_millis()
                    ),
                )
            }
            Some(refusal) => {
                self.metrics.refusal(GATE_RELEASE_REFUSED);
                (
                    GATE_RELEASE_REFUSED,
                    format!(
                        "order {} for {} was held for release no earlier than {} and the \
                         gateway refused it at that release, so it never reached the venue: \
                         {refusal}",
                        unreleased.order_id,
                        unreleased.venue.as_str(),
                        unreleased.scheduled.to_rfc3339()
                    ),
                )
            }
        };
        self.journal.record(
            Decision::Refused {
                gate: gate.to_string(),
                reason,
            },
            now,
        );
        let detail = match self.working.get_mut(&unreleased.order_id) {
            Some(working) if working.order.closed.is_none() => {
                working.order.closed = Some("unreleased".to_string());
                let quantity = working.order.quantity;
                self.return_region_capital_for_unfilled(&unreleased.order_id, quantity, now);
                format!(
                    "the cell's record says order {} was sent to {} and the gateway withdrew it \
                     unreleased, so it never reached the venue",
                    unreleased.order_id,
                    unreleased.venue.as_str()
                )
            }
            Some(_) => format!(
                "the gateway reports withdrawing order {} unreleased and the cell's record \
                 already has it closed, so the two disagree about whether it ever reached {}",
                unreleased.order_id,
                unreleased.venue.as_str()
            ),
            None => format!(
                "the gateway reports withdrawing order {} unreleased at {} and the cell has no \
                 open order under that id",
                unreleased.order_id,
                unreleased.venue.as_str()
            ),
        };
        self.break_on(detail, now);
    }

    fn confirm(
        &mut self,
        execution: ExecutionReport,
        gateway: &dyn Placer,
        now: Timestamp,
    ) -> Option<ConfirmedFill> {
        if !execution.quantity.is_positive() || !execution.price.is_positive() {
            let detail = format!(
                "the order-entry channel reports {} at {} on order {}; a fill needs both \
                 positive, and one that is not is a record the cell cannot book",
                execution.quantity, execution.price, execution.order_id
            );
            self.record_episode(
                EpisodeKind::Anomaly,
                detail.clone(),
                Some(execution.at),
                now,
            );
            self.break_on(detail, now);
            return None;
        }
        let Some(working) = self.working.get_mut(&execution.order_id) else {
            let detail = format!(
                "the order-entry channel reports a fill of {} on order {} at {} and the cell \
                 has no open order under that id",
                execution.quantity,
                execution.order_id,
                execution.venue.as_str()
            );
            self.record_episode(
                EpisodeKind::Anomaly,
                detail.clone(),
                Some(execution.at),
                now,
            );
            self.break_on(detail, now);
            return None;
        };
        if working.order.venue != execution.venue {
            let detail = format!(
                "the order-entry channel reports order {} filled at {} and the cell sent it to {}",
                execution.order_id,
                execution.venue.as_str(),
                working.order.venue.as_str()
            );
            self.record_episode(
                EpisodeKind::Anomaly,
                detail.clone(),
                Some(execution.at),
                now,
            );
            self.break_on(detail, now);
            return None;
        }

        // The fill is booked whatever the size check below says: the venue
        // reports it traded, and a position the cell refuses to believe in
        // is the position nobody is watching.
        //
        // The release instant and not the decision instant, for the fill
        // time below: see `OpenOrder::release_at` for the tail the equaliser
        // would otherwise chase.
        let release_at = working.order.release_at;
        // The first report on an order is the venue's acknowledgement as far
        // as the cell can see one (`EDGE_VENUE_ACK_LATENCY_MILLIS`); every
        // later report on the same order is an execution, not an answer.
        let first_answer = working.order.filled.is_zero();
        let was_complete = working.order.filled >= working.order.quantity;
        let order_price = working.order.price;
        working.order.filled += execution.quantity;
        // §32.1's measurement is of a *completed* order: the leg stops
        // being an exposure when the last of it has traded, and a first
        // partial report would time how long the venue took to start
        // rather than how long the cell was exposed.
        let completed = !was_complete && working.order.filled >= working.order.quantity;
        let overfilled = working.order.filled > working.order.quantity;
        let final_filled_qty = working.order.filled;
        let sent_quantity = working.order.quantity;
        if working.order.filled >= working.order.quantity {
            working.order.closed = Some("filled".to_string());
        }
        let shares = working.net.split_fill(execution.quantity);
        let decision_sequence = working.decision_sequence;
        // The listing's quote currency as the placer states it, read after
        // the venue check above so it is asked about the venue that filled.
        // `None` stays `None`: a price journaled in a currency the cell
        // assumed is a posting in a unit nobody stated (LEDGER-021).
        let quote_unit = gateway
            .quote_terms(&working.order.object_id, &execution.venue)
            .map(|terms| terms.quote_unit.as_str().to_string());
        let fill = ConfirmedFill {
            order_id: execution.order_id.clone(),
            venue: execution.venue.clone(),
            object_id: working.order.object_id.clone(),
            side: working.order.side,
            quantity: execution.quantity,
            price: execution.price,
            simulated: working.order.simulated,
            at: execution.at,
            shares,
        };
        // ADR 0285: a fill at any venue is the other side of a layering
        // pattern on this instrument.
        self.conduct.filled(&fill.object_id, fill.side, fill.at);
        let overfill_detail = overfilled.then(|| {
            format!(
                "order {} was sent for {} and the order-entry channel has now reported {} filled",
                fill.order_id, sent_quantity, final_filled_qty
            )
        });

        let signed = if matches!(fill.side, BookSide::Ask) {
            fill.quantity
        } else {
            -fill.quantity
        };
        *self
            .positions
            .entry(Self::position_key(&fill.venue, &fill.object_id))
            .or_insert(Decimal::ZERO) += signed;
        // Each contributor's share of the same fill, to its own lot at this
        // cell. `split_fill` makes the shares sum to the fill, so the
        // per-strategy book and the venue-facing aggregate move by the same
        // total; see `strategy_position` for why the share is booked here.
        for (strategy, share) in &fill.shares {
            let signed_share = if matches!(fill.side, BookSide::Ask) {
                *share
            } else {
                -*share
            };
            *self
                .strategy_positions
                .entry(Self::strategy_position_key(
                    strategy,
                    &fill.venue,
                    &fill.object_id,
                ))
                .or_insert(Decimal::ZERO) += signed_share;
        }
        self.journal.record(
            Decision::Filled {
                order_id: fill.order_id.clone(),
                venue: fill.venue.as_str().to_string(),
                object: fill.object_id.as_str().to_string(),
                quantity: fill.quantity.to_string(),
                price: fill.price.to_string(),
                simulated: fill.simulated,
                shares: fill
                    .shares
                    .iter()
                    .map(|(strategy, share)| (strategy.as_str().to_string(), share.to_string()))
                    .collect(),
                // The side the cell sent, which is the side that filled:
                // without it the ledger cannot tell a debit from a credit.
                side: Some(fill.side),
                quote_unit: quote_unit.clone(),
                // No venue this cell reaches reports a fee on its execution
                // report, so none is written. Absent means unreported and
                // never zero (LEDGER-019); an estimate here would be the
                // cell inventing a venue fact the ledger then books.
                fee: None,
                // The `OrderSent` entry this order went out on, whose
                // contributors are the shares above (ADR 0454).
                decision_sequence,
            },
            now,
        );
        // The same shares into each owner's realised P&L, after the fill is
        // in the chain so that a refusal naming a fill the cell could not
        // price names one a reader can find. At the fill price and in the
        // unit journaled beside it — the posting fields SLICE-15/20 put on
        // `Filled` — and never with a fee: none is reported, and absent is
        // not zero.
        for (strategy, share) in &fill.shares {
            let signed_share = if matches!(fill.side, BookSide::Ask) {
                *share
            } else {
                -*share
            };
            let position = Self::strategy_position_key(strategy, &fill.venue, &fill.object_id);
            self.book_realised(
                RealisedLeg {
                    owner: strategy.as_str(),
                    position: &position,
                    signed: signed_share,
                    price: fill.price,
                    unit: quote_unit.as_deref(),
                },
                || {
                    format!(
                        "fill on order {} at {} for {}",
                        fill.order_id,
                        fill.venue.as_str(),
                        fill.object_id.as_str()
                    )
                },
                now,
            );
        }
        self.metrics.fill_confirmed(&fill.venue);
        if first_answer {
            let taken = fill.at.since(release_at);
            if taken >= Duration::ZERO {
                self.metrics.venue_ack_latency(&fill.venue, taken);
            }
        }
        // §29.2's denominator. A trade is what the venue says filled and
        // nothing else — an order the cell sent is a message, and counting
        // it as its own trade would make every message-to-trade ratio read
        // as healthy by construction.
        self.budget.observe_trade(&fill.venue);
        if completed {
            // The venue's own instant for the fill against the instant the
            // cell released the order at. A report claiming to predate its
            // release is counted as an anomaly by `FillTimes` rather than
            // recorded as a fast venue.
            let taken = fill.at.since(release_at);
            self.fill_times.observe(&fill.venue, taken);
            self.metrics.fill_time(&fill.venue, taken);
            if taken > LATENCY_SPIKE_THRESHOLD {
                self.record_episode(
                    EpisodeKind::LatencySpike,
                    format!(
                        "order {} completed at {} {} ms after its release, past the {} ms \
                         latency-spike threshold",
                        fill.order_id,
                        fill.venue.as_str(),
                        taken.as_millis(),
                        LATENCY_SPIKE_THRESHOLD.as_millis()
                    ),
                    Some(fill.at),
                    now,
                );
            }
        }
        // Against the limit the order rested at, and signed by side: `Ask` is
        // a buy, so paying above the limit is adverse and below it is price
        // improvement; a sell is the mirror. Unsigned, an improvement would
        // be filed as a cost. Decimal throughout — this is a price — and the
        // ratio is refused rather than guessed when the limit is zero.
        if fill.price != order_price {
            let adverse = match fill.side {
                BookSide::Ask => fill.price - order_price,
                BookSide::Bid => order_price - fill.price,
            };
            let bps = adverse
                .checked_div(order_price)
                .map(|ratio| ratio * Decimal::from_int(10_000));
            let reading = match bps {
                Some(bps) if adverse.is_positive() => format!("{bps} bps adverse"),
                Some(bps) => format!("{} bps price improvement", bps.abs()),
                None => "unmeasured: the order's limit is zero".to_string(),
            };
            self.record_episode(
                EpisodeKind::FillSlippage,
                format!(
                    "order {} filled at {} at {} against a limit of {}: {reading}",
                    fill.order_id,
                    fill.venue.as_str(),
                    fill.price,
                    order_price
                ),
                Some(fill.at),
                now,
            );
        }
        self.confirmed.push(fill.clone());
        if let Some(detail) = overfill_detail {
            // `break_on` records the Failure episode; recording one here as
            // well filed every over-fill twice.
            self.break_on(detail, now);
        }
        Some(fill)
    }

    /// Record a disagreement between the cell's record and a venue channel,
    /// and halt on the first.
    ///
    /// Tripping needs no authority, which is why a break can act immediately:
    /// the cost of a false stop is minutes of missed opportunity, the cost of
    /// trading on a book that disagrees with the venue is unbounded.
    fn break_on(&mut self, detail: String, now: Timestamp) {
        if self.breaks.len() < MAX_RETAINED_BREAKS {
            self.breaks.push(detail.clone());
        } else {
            self.breaks_omitted = self.breaks_omitted.saturating_add(1);
        }
        self.metrics.reconciliation_break();
        self.journal.record(
            Decision::ReconciliationBreak {
                detail: detail.clone(),
            },
            now,
        );
        // The one place a Failure episode is recorded, so a break is one
        // episode whichever seam found it.
        self.record_episode(EpisodeKind::Failure, detail, None, now);
        if !self.halted_other_than_by_journal() {
            self.autonomy.kill_switch_mut().trip_global(
                now,
                "drop-copy",
                "the cell's fills disagree with the venue's own account",
            );
            self.journal.record(
                Decision::HaltChanged {
                    halted: true,
                    reason: "reconciliation break".to_string(),
                },
                now,
            );
            // A break halts the cell, which stops it running passes. Without
            // this the gauge would keep reporting the state of the last pass
            // that ran, which is the one before the break.
            self.record_halt();
        }
    }

    /// Retire every closed order after a clean comparison.
    ///
    /// Only after a clean one: a closed order whose fills the venue has not
    /// yet matched is exactly the order the next comparison has to see. The
    /// journal already holds every fill retired here.
    fn settle(&mut self) {
        let closed: Vec<String> = self
            .working
            .iter()
            .filter(|(_, working)| working.order.closed.is_some())
            // §32.1: never the order a rested cycle is waiting on. Retiring
            // it would delete the only record of what its venue completed,
            // and the fraction the rest of that cycle must be sized to would
            // have to be guessed from the journal or not at all.
            .filter(|(order_id, _)| !self.awaits_rested_leg(order_id))
            .map(|(order_id, _)| order_id.clone())
            .collect();
        for order_id in closed {
            self.working.remove(&order_id);
            self.confirmed.retain(|fill| fill.order_id != order_id);
            self.dropcopy.retire(&order_id);
        }
    }

    // --- the arbitrage desk --------------------------------------------------

    /// Re-quote the graph from the books, scan it, and admit what survives.
    ///
    /// Returns the cycles to send once the nets have gone, each already past
    /// the feasibility gate and the desk's capital envelope. Everything the
    /// scan refused is journaled under the stage that refused it, every
    /// opportunity found is journaled as priced whether or not it is taken,
    /// and everything past the cap is refused and counted — a scan that
    /// found nothing and said nothing is indistinguishable from one that did
    /// not run.
    ///
    /// Two narrowings stop the scan outright. The degradation table's pause
    /// applies to the desk as to any price-only strategy. And a sizing
    /// multiplier below one opens no cycle at all, rather than a smaller one:
    /// the scanner prices at the size policy's size, edge is not linear in
    /// size, and a cycle re-priced narrower is a different cycle whose legs
    /// no longer close on what was priced. Stopping is the fail-closed
    /// reading of §6.2 for a family whose trades cannot be scaled after the
    /// fact.
    /// Route one found cycle through §30.2's router and then §33.1's
    /// extension for whatever path it was assigned.
    ///
    /// `&self` throughout, deliberately: this reads the graph, the cell's own
    /// book, its confirmed positions, its installed mirror arrangement and
    /// the last policy payload, and writes none of them. Nothing here can
    /// name a venue the desk's graph does not already reach —
    /// [`Self::install_arbitrage`] refused that graph if it did — and nothing
    /// here can produce an order.
    fn route_one(
        &self,
        installed: &InstalledDesk,
        opportunity: &Opportunity,
        now: Timestamp,
    ) -> RoutedOutcome {
        let edges = &opportunity.candidate.edges;
        // The composition is built twice, deliberately, and the second one is
        // the router's own.
        //
        // This one exists because the mirror facts are keyed by a mirror
        // edge's position *in the composition's traversal*, so they cannot be
        // built until the composition is. The second is inside
        // [`CycleRouter::route`], which stays the single entry point by which
        // an assignment leaves the router: reaching past it to
        // `qip_routing::path::assign` would give this file a second way to
        // produce one, and the router's own entry point is where a later
        // change to how a cycle is assigned will land. `composition` is a
        // pure function of the graph, the edge list and the region map — all
        // three unchanged between the two calls — so the two are the same
        // composition by construction rather than by coincidence. The cost is
        // one extra walk of at most `MAX_COMPOSITION_EDGES` edges per cycle.
        let composition = match installed.router.composition(installed.desk.graph(), edges) {
            Ok(composition) => composition,
            Err(refusal) => return RoutedOutcome::RouterRefused(refusal),
        };
        // §36.3, before the facts are assembled and before the router runs: a
        // mirror whose other side is in a region that has gone dark is
        // suspended rather than routed. Checked here rather than inside
        // `mirror_facts_for` so the refusal is charted under its own gate —
        // "the router had no row for this" and "the cell on the other end is
        // not answering" send an operator to two different places.
        if let Some(refusal) = self.dark_mirror(&composition) {
            return RoutedOutcome::RegionDark(refusal);
        }
        // Read once and handed to both the router and the extension, because
        // they ask two questions of the same books and a second read between
        // them would let a cycle be assigned path 4 on a hedge the gate then
        // measures from a different snapshot.
        let hedges = match self.local_hedges_for(&composition, opportunity) {
            Ok(hedges) => hedges,
            Err(refusal) => return RoutedOutcome::RouterRefused(refusal),
        };
        let facts = match self.mirror_facts_for(&composition, &hedges) {
            Ok(facts) => facts,
            Err(refusal) => return RoutedOutcome::RouterRefused(refusal),
        };
        let assignment = match installed
            .router
            .route(installed.desk.graph(), edges, &facts)
        {
            Ok(assignment) => assignment,
            Err(refusal) => return RoutedOutcome::RouterRefused(refusal),
        };
        match self.check_extension_for(&composition, assignment.assigned(), &hedges, now) {
            Ok(verdict) => RoutedOutcome::Assigned(assignment, verdict),
            Err(refusal) => RoutedOutcome::ExtensionRefused(assignment, refusal),
        }
    }

    /// The refusal for the first mirror edge of this composition that reaches
    /// a dark region, if any does (§36.3).
    ///
    /// Both ends are examined rather than only the far one. A composition
    /// whose mirror edge has neither end at home is already refused by
    /// [`Self::mirror_ends`], and reaching for "the remote end" before that
    /// check would be this file deciding which end is remote twice, in two
    /// places, with one of them wrong the day a whitelist names two foreign
    /// venues.
    fn dark_mirror(&self, composition: &Composition) -> Option<Error> {
        let home = self.config.region.as_str();
        for index in composition.mirror_edges() {
            let Some(edge) = composition.edges().get(index) else {
                continue;
            };
            for end in [edge.from(), edge.to()] {
                let region = end.region.as_str();
                if region != home && self.is_region_dark(region) {
                    return Some(Error::denied(format!(
                        "the mirrored leg {} -> {} reaches region {region}, and {}; §36.3 \
                         suspends every mirror involving a dark region rather than taking one \
                         side of a trade whose other side is nobody. This cell's local \
                         strategies and its intra-venue cycles are unaffected, and the mirror \
                         resumes when that region does",
                        edge.from().label(),
                        edge.to().label(),
                        self.outlook.describe()
                    )));
                }
            }
        }
        None
    }

    /// Which end of a mirror edge this cell is standing on, and which way it
    /// therefore trades the mirrored asset locally.
    ///
    /// The direction is read off the traversal and is not a guess. A mirror
    /// edge whose `from` is local is the asset **leaving** this region, and
    /// it got here by being acquired — the conversion before it bought it —
    /// so locally this region buys. A mirror edge whose `to` is local is the
    /// asset **arriving**, and the conversion after it spends it, so locally
    /// this region sells. Inverting that inverts every band gate, which is
    /// why it is derived from the edge rather than configured.
    fn mirror_ends<'a>(&self, edge: &'a CompositionEdge) -> Result<(&'a PathEndpoint, Direction)> {
        let home = self.config.region.as_str();
        match (
            edge.from().region.as_str() == home,
            edge.to().region.as_str() == home,
        ) {
            (true, false) => Ok((edge.from(), Direction::Buy)),
            (false, true) => Ok((edge.to(), Direction::Sell)),
            // Neither end local is the reachable case: a whitelist naming
            // two foreign venues. Both ends local cannot happen —
            // `CompositionEdge::new` refuses a mirror whose ends share a
            // region — and the two share an arm rather than giving the
            // impossible one a branch no input reaches.
            (false, false) | (true, true) => Err(Error::denied(format!(
                "mirror edge {} -> {} has no end in this cell's region {home}; §31.1 gates each \
                 region's own side and this cell is on neither, so it cannot say which \
                 direction its band permits — route the cycle at a cell that is on one",
                edge.from().label(),
                edge.to().label()
            ))),
        }
    }

    /// A local hedge for one mirror edge, as this cell's own books show it.
    ///
    /// §30.2's row 4 and §33.1's path-4 check ask two different questions of
    /// the same book, and the split is the one §31.1 already makes for row 3:
    /// the router asks whether a hedge *exists* to bridge with, and the gate
    /// asks whether it is deep enough for the leg that will need it. Both are
    /// answered here, from this cell's own liquidity and nothing else — no
    /// venue tells the cell, no policy slot carries it, and nothing reads a
    /// clock, so a replay of the same books produces the same answer.
    ///
    /// Three conditions, each of which can be false on its own:
    ///
    /// * The venue is in **this cell's own region**. Path 4 is "execute
    ///   locally, hedge locally, complete remotely later"; a hedge across the
    ///   same boundary the cycle is bridging is the exposure again, not cover
    ///   for it.
    /// * The venue is **not the mirror edge's own local venue**. An
    ///   offsetting order in the same book at the same instant is not a
    ///   hedge, it is the local leg not being done — and admitting it would
    ///   make row 4 eligible for every cycle, which is the shape of control
    ///   this repository has shipped once already.
    /// * The book is **usable and absorbs something on the side the hedge
    ///   takes**, which is the side opposite the one the local leg trades:
    ///   a local buy is covered by a sale, and a sale consumes bids.
    ///   `CellLiquidity` answers nothing from a stale or unpriceable book, so
    ///   a hedge remembered from before a gap is never offered as one.
    ///
    /// The depth reported is what the book would actually **fill** at the
    /// size the first leg needs, from the sweep rather than from the touch:
    /// "available at depth" is a question about the book and not about its
    /// first level, and a touch of one lot above a hollow book would clear a
    /// gate that exists to refuse exactly that. Where several local venues
    /// qualify the deepest is taken, ties going to the first in the cell's
    /// configured venue order, so the choice is fixed at deployment rather
    /// than by whatever order a map happened to iterate in.
    fn local_hedges_for(
        &self,
        composition: &Composition,
        opportunity: &Opportunity,
    ) -> Result<BTreeMap<usize, LocalHedge>> {
        let mirrors = composition.mirror_edges();
        if mirrors.is_empty() {
            return Ok(BTreeMap::new());
        }
        // §33.1 words it "before the first leg", so the size hedged is the
        // first leg's own. A plan with no steps states no size, and a cell
        // that invented one would be gating the hedge against a number
        // nobody computed.
        let Some(required) = opportunity
            .planned
            .plan
            .steps()
            .first()
            .map(|step| step.quantity)
            .filter(|quantity| quantity.is_positive())
        else {
            return Ok(BTreeMap::new());
        };
        let Some(arrangement) = self.mirror.as_ref() else {
            return Ok(BTreeMap::new());
        };
        let home = self.config.region.as_str();
        let mut hedges = BTreeMap::new();
        for index in mirrors {
            let Some(edge) = composition.edges().get(index) else {
                return Err(Error::invalid(format!(
                    "the composition reports a mirror edge at {index} and holds {} edges; route \
                     the cycle against the composition it was built from",
                    composition.edges().len()
                )));
            };
            let (local, intended) = self.mirror_ends(edge)?;
            let Some(discipline) = arrangement.instrument(&local.object) else {
                continue;
            };
            let market = discipline.market();
            // The hedge offsets the local leg, so it takes the other side,
            // and a sale consumes the bids.
            let side = match intended {
                Direction::Buy => BookSide::Bid,
                Direction::Sell => BookSide::Ask,
            };
            let mut deepest: Option<LocalHedge> = None;
            for venue in &self.config.venues {
                if venue == &local.venue {
                    continue;
                }
                let region = self
                    .config
                    .venue_regions
                    .get(venue.as_str())
                    .map_or(home, String::as_str);
                if region != home {
                    continue;
                }
                let Some((_, filled)) = self.liquidity.sweep_cost(venue, market, side, required)
                else {
                    continue;
                };
                if deepest
                    .as_ref()
                    .is_none_or(|current| filled > current.depth)
                {
                    deepest = Some(LocalHedge {
                        venue: venue.clone(),
                        depth: filled,
                        required,
                    });
                }
            }
            if let Some(hedge) = deepest {
                hedges.insert(index, hedge);
            }
        }
        Ok(hedges)
    }

    /// The mirror-edge facts §30.2 tells rows 3 to 6 apart by, as this cell
    /// can honestly state them.
    ///
    /// Two of the five are `false` or `None` and each is a statement rather
    /// than a placeholder: the cell holds no connectivity fact about whether
    /// a remote venue accepts a resting order (row 5), and it receives no
    /// firm quote from one (row 6). **Rows 5 and 6 are therefore unreachable
    /// from a cell**, and that is the fail-closed answer rather than a
    /// delivered row: a cycle whose only possible path was one of the two is
    /// refused whole by the router.
    ///
    /// Row 3 is reached through `MirrorFacts::established_mirror`: the centre
    /// named an inventory target for the mirrored instrument and this cell's
    /// operator configured a band for it, which together are §31.1's SETUP.
    /// Where the local side sits inside that band is not asked here — that
    /// is §33.1's extension, after the path is assigned.
    ///
    /// Row 4 is reached through [`Self::local_hedges_for`]. This sentence
    /// read "a cell measures no hedge book beside the cycle's own
    /// instruments, so it cannot say a local hedge is available" until a
    /// mirrored cell had books for every venue its operator configured, which
    /// is more than the cycle's own; the literal `false` that outlived it
    /// made row 4 unreachable and §33.1's hedge-at-depth check a gate no
    /// input could ever put a fact in front of.
    fn mirror_facts_for(
        &self,
        composition: &Composition,
        hedges: &BTreeMap<usize, LocalHedge>,
    ) -> Result<BTreeMap<usize, MirrorFacts>> {
        let mirrors = composition.mirror_edges();
        if mirrors.is_empty() {
            return Ok(BTreeMap::new());
        }
        let Some(arrangement) = self.mirror.as_ref() else {
            return Err(Error::denied(
                "this cycle crosses a region boundary and no §31.1 mirror arrangement is \
                 installed; a cell with none cannot say what inventory it is meant to hold on \
                 its own side, so install the arrangement or do not place a venue in another \
                 region",
            ));
        };
        let targets = self.inventory_targets();
        let mut facts = BTreeMap::new();
        for index in mirrors {
            let Some(edge) = composition.edges().get(index) else {
                return Err(Error::invalid(format!(
                    "the composition reports a mirror edge at {index} and holds {} edges; route \
                     the cycle against the composition it was built from",
                    composition.edges().len()
                )));
            };
            let (local, _) = self.mirror_ends(edge)?;
            // The remote region is whichever end is not the local one, and
            // the round trip to it must have been measured. Refused rather
            // than defaulted: `MirrorFacts::new` refuses a round trip of
            // zero, and a default here would be a number nobody measured
            // sitting where §30.2's row 6 is decided.
            let remote = if local == edge.from() {
                edge.to()
            } else {
                edge.from()
            };
            let round_trip = arrangement.round_trip(remote.region.as_str())?;
            let established = arrangement.instrument(&local.object).is_some()
                && targets.is_some_and(|(targets, _)| {
                    targets.targets.contains_key(local.object.as_str())
                });
            facts.insert(
                index,
                MirrorFacts::new(false, hedges.contains_key(&index), false, None, round_trip)?
                    .established_mirror(established),
            );
        }
        Ok(facts)
    }

    /// §33.1's extension for the assigned path, over every mirror edge the
    /// cycle carries.
    ///
    /// Every mirror edge, not the first: a cycle with two mirrored legs is
    /// two sides of two bands, and passing on the easier one would gate the
    /// cycle against half of itself — the same argument `eligible_paths`
    /// makes for requiring every mirror edge to admit a path.
    fn check_extension_for(
        &self,
        composition: &Composition,
        path: ExecutionPath,
        hedges: &BTreeMap<usize, LocalHedge>,
        now: Timestamp,
    ) -> Result<ExtensionVerdict> {
        let mut verdict = None;
        for index in composition.mirror_edges() {
            // ADR 0079 decision five, before any band or hedge is read: a
            // mirror whose far venue sits in a region the centre has derived
            // dark is suspended whatever the path says about it, because
            // the cell on the other end may be nobody and the band gates
            // assume somebody is there to take the other side.
            self.refuse_mirror_into_centre_dark_region(composition, index)?;
            // The assigned path decides which facts are assembled, and the
            // match names all eight so a ninth cannot be added without a
            // decision here. Assembling the mirror facts whatever the path
            // was the earlier shape and it was wrong in a way that hid row 4
            // entirely: `mirror_extension_for` refuses when no inventory band
            // or target exists, which is precisely the state row 4 is
            // assigned in, so path 4 could only ever have been refused with a
            // message about a band it does not read.
            let extensions = match path {
                ExecutionPath::MirroredInventory => PathExtensions::new()
                    .with_mirror(self.mirror_extension_for(composition, index)?),
                ExecutionPath::HedgedBridging => match hedges.get(&index) {
                    // `read_this_pass` is true because the depth above was
                    // swept from `self.liquidity` inside this pass of `work`,
                    // and `CellLiquidity` serves nothing from a stale book —
                    // the two together are §33.1's "now, before the first
                    // leg". It is not a constant standing in for a fact
                    // nobody established.
                    Some(hedge) => PathExtensions::new().with_hedge(HedgeExtension::new(
                        hedge.depth,
                        hedge.required,
                        true,
                    )?),
                    // The router made this edge eligible for path 4 from the
                    // same map, so an absence here is the two disagreeing
                    // rather than a state a pass can be in. Empty facts are
                    // supplied and the gate refuses for want of them, which
                    // is the fail-closed reading; supplying an invented depth
                    // would be the other one.
                    None => PathExtensions::new(),
                },
                ExecutionPath::IntraVenue
                | ExecutionPath::CrossVenue
                | ExecutionPath::PassiveAnchoring
                | ExecutionPath::FirmQuoteBridging
                | ExecutionPath::RepresentationBasis
                | ExecutionPath::PayoffEquivalence => PathExtensions::new(),
            };
            // The mirrored instrument is prefixed onto the refusal here and
            // not inside the gate, because the gate is handed one side's
            // facts and does not know which of a cycle's legs they came from.
            // A cycle with two mirrored legs that refuses without naming one
            // leaves an operator re-deriving which band was the problem from
            // the band figures alone.
            let one = check_extension(path, &extensions, now).map_err(|refusal| {
                let named = composition.edges().get(index).map_or_else(
                    || format!("edge {index}"),
                    |edge| edge.from().object.as_str().to_string(),
                );
                // Path 4's refusal names the book that was too thin, for the
                // same reason the mirrored instrument is named at all: the
                // gate is handed sizes and no identity, so an operator told
                // only that a hedge was short would have to re-derive which
                // of the cell's local venues was measured.
                let book = match (path, hedges.get(&index)) {
                    (ExecutionPath::HedgedBridging, Some(hedge)) => {
                        format!(" against the hedge book at {}", hedge.venue.as_str())
                    }
                    _ => String::new(),
                };
                Error::denied(format!(
                    "the mirrored leg in {named} does not clear it{book}: {}",
                    refusal.message()
                ))
            })?;
            if verdict.is_none() {
                verdict = Some(one);
            }
        }
        match verdict {
            Some(verdict) => Ok(verdict),
            // No mirror edge: the path's own facts, none of which a cell
            // holds. Paths 1 and 2 return their no-row verdict here — which
            // is every cycle a single-region cell finds — and paths 4 to 8
            // refuse for facts nobody supplied.
            None => check_extension(path, &PathExtensions::new(), now),
        }
    }

    /// Refuse a mirror edge whose far venue's region the centre has derived
    /// dark, or whose far venue this cell holds no region annotation for.
    ///
    /// Read off policy slot 11's `dark_regions` — the centre's derivation
    /// from silence, subtract-only on the wire — against
    /// `CellConfig::venue_regions`, ADR 0073's operator-stated map, and not
    /// against the composition edge's own `region`: the edge's region was
    /// derived from that map at installation, so reading the map is
    /// reading the fact at its source, and a venue with no annotation is a
    /// missing fact, which ADR 0073 decision five says is a refusal rather
    /// than a home-region default. With no slot 11 applied there is nothing
    /// to read and nothing is refused here; the cell's own region wire
    /// (`dark_mirror`) still gates the same edge from its own reading.
    ///
    /// The refusal opens with [`GATE_CENTRE_DARK_REGION`]; see that
    /// constant for where it is charted.
    fn refuse_mirror_into_centre_dark_region(
        &self,
        composition: &Composition,
        index: usize,
    ) -> Result<()> {
        let Some(constraints) = self.feasibility_constraints() else {
            return Ok(());
        };
        let Some(edge) = composition.edges().get(index) else {
            // The extension assembly refuses a missing edge itself, with the
            // composition's edge count; a second refusal here would name the
            // wrong finding.
            return Ok(());
        };
        let (local, _) = self.mirror_ends(edge)?;
        let remote = if local == edge.from() {
            edge.to()
        } else {
            edge.from()
        };
        let Some(region) = self.config.venue_regions.get(remote.venue.as_str()) else {
            return Err(Error::denied(format!(
                "{GATE_CENTRE_DARK_REGION}: the mirrored leg {} -> {} reaches venue {} and this \
                 cell holds no region annotation for it, so whether the centre has derived \
                 that region dark cannot be read; annotate the venue's region in \
                 QIP_VENUE_REGIONS rather than mirroring into a region nobody named",
                edge.from().label(),
                edge.to().label(),
                remote.venue.as_str()
            )));
        };
        if constraints.dark_regions.contains(region) {
            return Err(Error::denied(format!(
                "{GATE_CENTRE_DARK_REGION}: the mirrored leg {} -> {} reaches region {region}, \
                 which the centre has derived dark — heard from once and from none of its \
                 cells within the operator's window (ADR 0079); every mirror into it is \
                 suspended until a cell there reports to the centre again, and this cell's \
                 local strategies and intra-venue cycles are unaffected",
                edge.from().label(),
                edge.to().label()
            )));
        }
        Ok(())
    }

    /// Everything §33.1's path-3 row needs for one mirror edge, assembled
    /// from the centre's tenth policy slot and this cell's own configuration
    /// and book.
    ///
    /// Every absence is a refusal. The failure this shape prevents is the
    /// one the risk rules name: a gate assembled from optional facts, each of
    /// which defaults to something permissive, reads as a control and admits
    /// everything.
    fn mirror_extension_for(
        &self,
        composition: &Composition,
        index: usize,
    ) -> Result<MirrorExtension> {
        let Some(edge) = composition.edges().get(index) else {
            return Err(Error::invalid(format!(
                "the composition reports a mirror edge at {index} and holds {} edges",
                composition.edges().len()
            )));
        };
        let (local, intended) = self.mirror_ends(edge)?;
        let Some(arrangement) = self.mirror.as_ref() else {
            return Err(Error::denied(
                "this cycle crosses a region boundary and no §31.1 mirror arrangement is \
                 installed",
            ));
        };
        let object = local.object.as_str();
        let discipline = arrangement.instrument(&local.object).ok_or_else(|| {
            Error::denied(format!(
                "{object} crosses a region boundary in this cycle and this cell holds no \
                 inventory band for it; §31.1 gates the direction from the band, and a mirrored \
                 asset with no band is one this region has no discipline for — configure the \
                 band or do not mirror it"
            ))
        })?;
        let (targets, produced_at) = self.inventory_targets().ok_or_else(|| {
            Error::denied(
                "no inventory targets have been applied, so this cell has no distributed target \
                 or reference for the asset it would mirror; §31.1 distributes both, and a \
                 region trading a mirror against neither is trading against its own opinion",
            )
        })?;
        let target = targets.targets.get(object).copied().ok_or_else(|| {
            Error::denied(format!(
                "the applied inventory targets name no target for {object}; the band is centred \
                 on the centre's target, and a region that invented its own would drift away \
                 from the one the other side is holding to"
            ))
        })?;
        let price = targets
            .reference_prices
            .get(object)
            .copied()
            .ok_or_else(|| {
                Error::denied(format!(
                    "the applied inventory targets name no reference price for {object}; §31.1's \
                 direction gating compares this region's own price against the distributed \
                 reference, and without one the two regions could read the same dislocation the \
                 same way and both take it"
                ))
            })?;
        let band = discipline.band_around(target)?;
        // The window is the slot's own — `PolicyItem::InventoryTargets`'
        // time to live — measured from when the centre produced it rather
        // than when it shipped. `Cell::inventory_targets` deliberately does
        // not pre-filter on freshness, so this is the one place the window is
        // checked and §33.1's "reference inside TTL" can actually fire.
        let reference = discipline.reference_at(
            price,
            produced_at,
            qip_contracts::policy::PolicyItem::InventoryTargets.time_to_live(),
        )?;
        let held = self.position(&local.venue, &local.object);
        let local_price = self.local_mid(&local.venue, discipline.market())?;
        Ok(MirrorExtension::new(
            band,
            held,
            reference,
            local_price,
            intended,
        ))
    }

    /// The mid of this cell's own book, for the market a mirrored instrument
    /// is priced on.
    ///
    /// Refused when either side is missing rather than falling back to the
    /// one that is there: a one-sided book has no mid, and taking the side
    /// that exists would compare a bid against a reference struck on a mid
    /// and read every thin book as a dislocation.
    fn local_mid(&self, venue: &VenueId, market: &ObjectId) -> Result<Decimal> {
        let missing = || {
            Error::denied(format!(
                "this cell's book for {} at {} is not two-sided, so it has no mid to compare \
                 against the distributed reference; a one-sided book read as a price would make \
                 every thin moment look like a dislocation",
                market.as_str(),
                venue.as_str()
            ))
        };
        let (bid, _) = self
            .liquidity
            .touch(venue, market, BookSide::Bid)
            .ok_or_else(missing)?;
        let (ask, _) = self
            .liquidity
            .touch(venue, market, BookSide::Ask)
            .ok_or_else(missing)?;
        bid.checked_add(ask)
            .and_then(|sum| sum.checked_div(Decimal::from_int(2)))
            .ok_or_else(|| {
                Error::numeric(format!(
                    "the mid of {bid} and {ask} at {} does not fit a Decimal",
                    venue.as_str()
                ))
            })
    }
    fn scan_cycles(
        &mut self,
        now: Timestamp,
        multiplier: Decimal,
        narrowing: &DegradationState,
        report: &mut WorkReport,
    ) -> Result<Vec<AdmittedCycle>> {
        let Some((cap, validity, strategy)) = self.desk.as_ref().map(|installed| {
            let desk = &installed.desk;
            (
                desk.max_cycles_per_pass(),
                desk.leg_validity(),
                desk.strategy().clone(),
            )
        }) else {
            return Ok(Vec::new());
        };
        if narrowing.pauses(StrategyClass::PriceOnly) {
            self.refuse(
                report,
                "degradation_pause",
                "the arbitrage desk pauses while its capability is degraded",
                now,
            );
            return Ok(Vec::new());
        }
        // A cycle is a claim about the order two venues' prices stood in at
        // one instant. With a venue's clock unplaceable against this cell's,
        // that order is unknown, so the desk opens no cycle: it is the
        // strategy class the clock row of §6.2 exists to switch off.
        if narrowing.pauses_cross_venue_ordering() {
            self.refuse(
                report,
                GATE_CLOCK_SKEW,
                "the arbitrage desk pauses while a venue's clock cannot be placed against this \
                 cell's: a cycle depends on the order two venues' prices stood in",
                now,
            );
            return Ok(Vec::new());
        }
        if multiplier < Decimal::ONE {
            self.refuse(
                report,
                "degradation_sizing",
                "the arbitrage desk opens no cycle while sizing is narrowed: a cycle re-priced \
                 at a narrower size is a different cycle, and the scanner priced this one at \
                 the policy's size",
                now,
            );
            return Ok(Vec::new());
        }

        let mut scanned = None;
        let mut invalid_borrow = None;
        {
            // Two fields of `self`, borrowed disjointly: the desk re-quotes
            // its graph from the liquidity it is handed and never reaches
            // for it, and lays the cell's measured funding over its stated
            // borrow on the same refresh (R12-MESH-5055, ADR 0681).
            let Some(desk) = self.desk.as_mut().map(|installed| &mut installed.desk) else {
                return Ok(Vec::new());
            };
            match desk.refresh_measured_borrow(&self.funding) {
                Ok(()) => {
                    let refresh = desk.refresh(&self.liquidity)?;
                    // Charted and reported the moment it is known. A count of
                    // affected edges computed and dropped would be the §30.1 row
                    // claiming an incremental update it does not make.
                    self.metrics.edge_refresh(refresh);
                    report.edge_refresh = Some(refresh);
                    scanned = Some(desk.scan(&self.liquidity, now));
                    // ADR 0502: the market reference is searched beside the
                    // whitelist, and what it finds outside the whitelist is reported
                    // here and nowhere else. A `DiscoveredCycle` holds no leg, so
                    // nothing below can send one; `scanned` — the whitelist's scan —
                    // is the only thing the send loop reads.
                    report.discovered_cycles = desk.discover(&self.liquidity, now)?;
                }
                Err(error) => {
                    invalid_borrow = Some(format!(
                        "the arbitrage desk refuses to scan while a measured funding rate is \
                         invalid: {}",
                        error.message()
                    ));
                }
            }
        }
        let Some(scanned) = scanned else {
            let reason = invalid_borrow.unwrap_or_else(|| "the desk produced no scan".to_string());
            self.refuse(report, GATE_MEASURED_BORROW, &reason, now);
            return Ok(Vec::new());
        };
        for discovered in &report.discovered_cycles {
            self.journal.record(
                Decision::CycleDiscovered {
                    cycle: discovered.label(),
                    outside: discovered.outside.clone(),
                    net: discovered.net.to_string(),
                },
                now,
            );
        }

        // §30.2's path router, over every cycle this scan found and in the
        // scan's own order (ADR 0068). Computed here, in one place, because
        // the loop below takes `&mut self` to journal and to refuse while the
        // router and the graph are two immutable borrows of `self` that have
        // to be live at the same time.
        //
        // One entry per opportunity, always, so the `zip` below cannot pair a
        // cycle with another cycle's assignment: a shorter vector would
        // silently drop the tail of the scan, and a cycle that reached a venue
        // carrying a path nobody assigned it is the failure this whole
        // classification exists to prevent.
        //
        // The router classifies and never routes. It names no venue, it
        // produces no order, and it cannot make a venue reachable that the
        // cell is not configured for — `install_arbitrage` has already refused
        // a graph touching a venue outside `config.venues`, and `Cell::send`
        // remains the one place a `Placer` is called.
        let routed: Vec<RoutedOutcome> = match self.desk.as_ref() {
            Some(installed) => scanned
                .opportunities
                .iter()
                .map(|opportunity| self.route_one(installed, opportunity, now))
                .collect(),
            // The desk was read at the top of this function and nothing since
            // could have removed it, so this arm is the `Option`'s shape and
            // not a state a pass can be in. Empty is safe here and only here:
            // the `zip` below is over the same `scanned` that a cell with no
            // desk cannot have filled, so there is no cycle to send
            // unclassified. There is deliberately no second arm asking whether
            // a router exists — `InstalledDesk` is why one cannot be missing.
            None => Vec::new(),
        };

        for rejection in &scanned.rejections {
            self.refuse(
                report,
                scan_gate(rejection.stage),
                &format!(
                    "{} cycle over edges {:?}: {}",
                    rejection.candidate.kind.as_str(),
                    rejection.candidate.edges,
                    rejection.detail
                ),
                now,
            );
        }

        // Grown as cycles are admitted, never past `cap`, which
        // `ArbitrageDesk::new` bounds by `MAX_CYCLES_PER_PASS`; nothing is
        // reserved from the scan's count.
        let mut cycles: Vec<AdmittedCycle> = Vec::new();
        // Notional admitted against the desk's envelope so far this pass, so
        // the second cycle is judged against what the first will spend.
        let mut pending = Decimal::ZERO;
        // Zipped rather than indexed. `routed` is built with one entry per
        // opportunity immediately above, so pairing them structurally removes
        // the index arithmetic that could pair a cycle with a neighbour's
        // assignment — and removes the out-of-range arm that would otherwise
        // be a branch no input reaches, reading as a control and guarding
        // nothing.
        for (position, (opportunity, routing)) in
            scanned.opportunities.iter().zip(routed).enumerate()
        {
            let cycle_id = opportunity.cycle_id(now);
            self.journal.record(
                Decision::EdgePriced {
                    opportunity: cycle_id.clone(),
                    net: opportunity.net().to_string(),
                    positive: true,
                },
                now,
            );
            if position >= cap {
                self.refuse(
                    report,
                    "arbitrage_cap",
                    &format!(
                        "cycle {cycle_id} is opportunity {} of this pass and the cap is {cap}; \
                         refused and counted rather than dropped, and the next pass will find \
                         it again if it is still there",
                        position + 1
                    ),
                    now,
                );
                // R12-MESH-5068: a cycle refused at the cap is as declined as
                // one refused whole, and what declining it cost is priced the
                // same way, so it carries its proposed legs. A cycle whose
                // legs cannot be formed has none to carry; `arbitrage_legs`
                // below is that case, and it carries none either.
                if let Ok(legs) =
                    opportunity.cycle_legs(&strategy, now, now.saturating_add(validity))
                {
                    let refused: Vec<RefusedLeg> = legs
                        .into_iter()
                        .map(Into::into)
                        .map(|intent: Intent| refused_leg(&intent))
                        .collect();
                    if refused.len() <= qip_contracts::wire::MAX_REFUSED_LEGS {
                        let index = report.refusals.len() - 1;
                        report.refused_legs.push((index, refused));
                    }
                }
                continue;
            }
            if self.autonomy.level() == AutonomyLevel::Observation {
                self.refuse(
                    report,
                    "autonomy",
                    "the cell is at observation and sends nothing",
                    now,
                );
                continue;
            }
            // §30.2's assignment, before a leg is planned. Placed after the
            // cap and autonomy gates so those keep the credit for the cycles
            // they bound — a past-cap cycle refused here instead would tell an
            // operator the router was the constraint when the cap was — and
            // before leg planning, because a cycle the platform cannot say how
            // it would execute is one no planning work should be spent on.
            //
            // The assignment is *used*: recorded on the chain and pushed onto
            // the report. A classification computed and dropped would be worse
            // than none, because a reader of this loop would take it for a
            // control.
            let (assignment, extension) = match routing {
                RoutedOutcome::Assigned(assignment, extension) => (assignment, extension),
                // §36.3. Refused whole and charted under its own gate: the
                // cycle was routable, and the reason it is not being taken is
                // an outage in another region.
                RoutedOutcome::RegionDark(refusal) => {
                    self.refuse(
                        report,
                        GATE_DARK_REGION,
                        &format!(
                            "cycle {cycle_id} has a mirrored leg into a region that has gone \
                             dark and is suspended whole: {}",
                            refusal.message()
                        ),
                        now,
                    );
                    continue;
                }
                RoutedOutcome::RouterRefused(refusal) => {
                    self.refuse(
                        report,
                        GATE_PATH_ROUTER,
                        &format!(
                            "cycle {cycle_id} is assigned no execution path and is refused \
                             whole: {}",
                            refusal.message()
                        ),
                        now,
                    );
                    continue;
                }
                // §33.1's extension refused. The assignment still happened
                // and still reaches the chain and the report below, because
                // "the router had no row for this" and "the router assigned
                // path 3 and this region's band forbade the direction" are
                // different findings and an operator needs to see which.
                // This is the one way a cycle leaves *both* marks, and the
                // `paths` field's own documentation says so.
                RoutedOutcome::ExtensionRefused(assignment, refusal) => {
                    let path = assignment.assigned();
                    self.journal
                        .record(path_assigned(&cycle_id, &assignment), now);
                    report.paths.push(RoutedCycle {
                        cycle_id: cycle_id.clone(),
                        assignment,
                    });
                    self.refuse(
                        report,
                        GATE_PATH_EXTENSION,
                        &format!(
                            "cycle {cycle_id} is assigned path {} ({}) and blueprint §33.1's \
                             extension for it does not hold: {}",
                            path.number(),
                            path.as_str(),
                            refusal.message()
                        ),
                        now,
                    );
                    continue;
                }
            };
            self.journal
                .record(path_assigned(&cycle_id, &assignment), now);
            // §33.1: "Every verdict, including silence, is logged." The
            // verdict that *held* is chained here; the verdict that refused
            // is journaled by `Cell::refuse` in the arm above, so both
            // outcomes reach the chain and neither is inferable from the
            // absence of the other.
            self.journal.record(
                Decision::PathExtensionChecked {
                    cycle_id: cycle_id.clone(),
                    path: assignment.assigned().number(),
                    has_row: extension.has_row(),
                    rationale: extension.rationale(),
                },
                now,
            );
            report.paths.push(RoutedCycle {
                cycle_id: cycle_id.clone(),
                assignment,
            });

            let legs = match opportunity.cycle_legs(&strategy, now, now.saturating_add(validity)) {
                Ok(legs) => legs,
                Err(error) => {
                    self.refuse(report, "arbitrage_legs", error.message(), now);
                    continue;
                }
            };
            if let Some(mut admitted) =
                self.admit_cycle(opportunity, &cycle_id, legs, pending, now, report)
            {
                admitted.signal = Some(self.raise_cycle_signal(&strategy, &admitted, now));
                pending += admitted.notional;
                cycles.push(admitted);
            }
        }
        Ok(cycles)
    }

    /// Take every leg of one cycle through the feasibility gate and the
    /// desk's capital envelope, or veto the cycle whole.
    ///
    /// Whole, because a cycle is an atomic set: a leg that cannot execute at
    /// its size leaves the rest as a position rather than a smaller cycle,
    /// and a leg the envelope would reduce is the same position by another
    /// route. The leg's own refusal is recorded by the gate that found it,
    /// and then the cycle's, so the series counts which rule bound and the
    /// journal says which cycle it bound.
    /// Journal the signal a book-found cycle stands on and remember its sequence
    /// (R12-GOV-6127, decision 33.401).
    ///
    /// A cycle the desk finds from books has no strategy that raised anything, so
    /// until now its legs carried a mandate and the books they were priced from,
    /// and nothing that is a reason other than the price. The desk is the author:
    /// it states the edge it computed and the cycle it found, as a `SignalRaised`
    /// entry a reader can re-read, and each opening leg cites that entry. The
    /// conviction is zero because nothing believed anything; the desk found a
    /// discrepancy by arithmetic and says so.
    fn raise_cycle_signal(
        &mut self,
        strategy: &StrategyId,
        cycle: &AdmittedCycle,
        now: Timestamp,
    ) -> u64 {
        let raised = self
            .journal
            .record(
                Decision::SignalRaised {
                    strategy: strategy.as_str().to_string(),
                    object: cycle.cycle_id.clone(),
                    kind: "arbitrage_cycle".to_string(),
                    conviction_shrunk_f64: 0.0,
                    expected_edge_bp: cycle.edge_bp.map(f64::from),
                },
                now,
            )
            .sequence;
        self.cycle_signals.insert(cycle.cycle_id.clone(), raised);
        while self.cycle_signals.len() > MAX_CYCLE_SIGNALS {
            let oldest = self
                .cycle_signals
                .iter()
                .min_by_key(|(_, sequence)| **sequence)
                .map(|(id, _)| id.clone());
            match oldest {
                Some(id) => {
                    self.cycle_signals.remove(&id);
                }
                None => break,
            }
        }
        raised
    }

    fn admit_cycle(
        &mut self,
        opportunity: &Opportunity,
        cycle_id: &str,
        legs: Vec<CycleLeg>,
        pending: Decimal,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Option<AdmittedCycle> {
        // The legs as intents up front, so the venues are known before any
        // of them is admitted: §32.1's gate is about the set, and a set
        // cannot be judged one member at a time.
        let proposed: Vec<Intent> = legs.into_iter().map(Into::into).collect();
        let refused_legs: Vec<RefusedLeg> = proposed.iter().map(refused_leg).collect();
        let before = report.refusals.len();
        let admitted = self.admit_cycle_legs(opportunity, cycle_id, proposed, pending, now, report);
        // R12-MESH-5068: a cycle refused whole carries what was proposed, so
        // the centre can price what declining it cost. Attached to the last
        // refusal this attempt recorded, because every refusing path ends
        // with the whole-cycle refusal (`veto_cycle` or a `refused whole`
        // line), after any leg-level refusal the gate that found it wrote.
        // One join point rather than a leg list threaded through each veto,
        // so a refusal added to the path later cannot ship without its legs.
        if admitted.is_none()
            && report.refusals.len() > before
            && refused_legs.len() <= qip_contracts::wire::MAX_REFUSED_LEGS
        {
            let index = report.refusals.len() - 1;
            report.refused_legs.push((index, refused_legs));
        }
        admitted
    }

    fn admit_cycle_legs(
        &mut self,
        opportunity: &Opportunity,
        cycle_id: &str,
        proposed: Vec<Intent>,
        pending: Decimal,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Option<AdmittedCycle> {
        let venues: Vec<VenueId> = proposed.iter().map(|leg| leg.venue.clone()).collect();
        // Before anything else is judged: a cycle with a leg at a venue the
        // cell cannot see, or one that is rejecting orders, is refused whole.
        // Sending the other legs would open the position the missing leg was
        // there to close.
        if let Some((gate, reason)) = venues
            .iter()
            .find_map(|venue| self.venue_withheld(venue, now))
        {
            self.refuse(
                report,
                gate,
                &format!("cycle {cycle_id} is refused whole: {reason}"),
                now,
            );
            return None;
        }
        // §32.1, before a leg exists. A cycle is one position until its last
        // leg fills, so the spread between its venues' fill times is the
        // window the cell is exposed for and the unwind cost is whatever the
        // market did inside it. Refused whole rather than sized down: a
        // cycle re-priced at a smaller size is a different cycle, which is
        // the same argument `scan_cycles` makes about the degradation
        // multiplier.
        //
        // An unmeasured set admits, and the crate documentation says why at
        // length: a venue has no fill times until it fills something, so
        // refusing on absence is the one place the cell's fail-closed rule
        // would close a loop on itself and stop a new cell trading forever.
        // `qip_edge_fill_time_unmeasured_venues` is what makes that silence
        // visible instead.
        if let DispersionVerdict::Exceeds {
            spread,
            bound,
            fastest,
            slowest,
        } = self.fill_times.assess(&venues)
        {
            self.refuse(
                report,
                GATE_FILL_DISPERSION,
                &format!(
                    "cycle {cycle_id} is refused whole: {slowest} fills {} ms after \
                     {fastest} typically, past the {} ms this desk will carry, and the \
                     cycle would be an open position for the difference",
                    spread.as_millis(),
                    bound.as_millis()
                ),
                now,
            );
            return None;
        }
        let mut intents: Vec<Intent> = Vec::with_capacity(proposed.len());
        let mut fixed_cost = Decimal::ZERO;
        let mut on_chain = false;
        let mut notional = Decimal::ZERO;
        for intent in proposed {
            if !self.admit_feasible(&intent, now, report) {
                self.veto_cycle(cycle_id, &intent, "is infeasible at its size", now, report);
                return None;
            }
            let cost = {
                let model = self.config.feasibility.get(intent.venue.as_str());
                on_chain |= model.is_some_and(|model| {
                    matches!(model.class(), VenueClass::DecentralisedExchange)
                });
                feasibility::fixed_cost_fraction(model, self.feasibility_constraints(), &intent)
            };
            match cost {
                Ok(fraction) => fixed_cost += fraction,
                Err(infeasible) => {
                    self.refuse(report, infeasible.gate, &infeasible.reason, now);
                    self.veto_cycle(
                        cycle_id,
                        &intent,
                        "has no notional to charge against",
                        now,
                        report,
                    );
                    return None;
                }
            }
            let Some(admitted) = self.admit_leg(&intent, pending + notional, now, report) else {
                self.veto_cycle(
                    cycle_id,
                    &intent,
                    "is not admitted by the capital envelope",
                    now,
                    report,
                );
                return None;
            };
            notional += admitted;
            intents.push(intent);
        }

        // The edge as a fraction of the start size, the unit the summed leg
        // costs are in. A start quantity the scanner priced at is positive by
        // construction; a division that fails anyway is a refusal, not a
        // pass.
        let edge_fraction = opportunity
            .net()
            .checked_div(opportunity.pricing.start_quantity);
        let Some(edge_fraction) = edge_fraction else {
            self.refuse(
                report,
                "arbitrage_cycle",
                &format!("cycle {cycle_id} is refused whole: its edge cannot be stated per unit of start size"),
                now,
            );
            return None;
        };
        if let Err(infeasible) = feasibility::assess_cycle_cost(fixed_cost, edge_fraction, on_chain)
        {
            self.refuse(report, infeasible.gate, &infeasible.reason, now);
            self.refuse(
                report,
                "arbitrage_cycle",
                &format!("cycle {cycle_id} is refused whole: its fixed costs consume its edge"),
                now,
            );
            return None;
        }
        // §56.2 rule 21: the reservation is settlement-aware. The hold below
        // is money out of settled capital, but a cycle is a chain — a leg
        // spends what the leg before it delivered at the same venue — and
        // whether that is usable when the leg fires is the venue's calendar's
        // business, not the ledger's. Projected here, before the hold, so a
        // cycle the calendar refuses never takes region capital it would
        // have to give straight back; refused whole, because a cycle short
        // one leg is a position. The projection dates every fill at `now`,
        // and `settlement::project` says why that is the conservative
        // reading rather than a shortcut.
        if !self.admit_settlement(cycle_id, &intents, &venues, now, report) {
            return None;
        }
        // The region's bound on the cycle, whole and after every leg was
        // admitted. Holding leg by leg would leave a partial hold behind when
        // a later leg is vetoed, and a cycle short one leg is a position
        // rather than a smaller cycle. A cycle whose legs admitted no notional
        // at all is refused here too: a cycle with nothing to hold against is
        // not a smaller cycle either.
        let pass = self.pass;
        if !self.hold_region_capital(
            region_hold_id_for_cycle(pass, cycle_id),
            notional,
            now,
            report,
        ) {
            self.refuse(
                report,
                "arbitrage_cycle",
                &format!(
                    "cycle {cycle_id} is refused whole: the region allocation cannot hold its \
                     {notional} notional"
                ),
                now,
            );
            return None;
        }
        // §29.2's budget, last and all-or-nothing. A cycle short one leg is a
        // position rather than a smaller cycle, so a rate limit that funded
        // three legs of four would convert a message budget into an open
        // position — which is the failure this gate exists to prevent, not a
        // side effect of it. Spent here, past every gate that could still
        // refuse, so the bucket records messages that ran; the region hold
        // taken above is given back when it cannot.
        if let Admission::Refused { reason } = self.budget.admit_all(&venues, now) {
            self.refuse(report, GATE_QUOTE_BUDGET, &reason, now);
            self.release_cycle_hold(cycle_id);
            return None;
        }
        for venue in &venues {
            self.metrics.message_sent(venue, MessageKind::Placement);
        }
        // Statistics, not money: a ratio of two quantities of one instrument,
        // crossed to whole basis points for the token's integer field.
        let priced = opportunity.net_edge.quantity();
        let edge_bp = priced
            .is_positive()
            .then(|| opportunity.net() * Decimal::from_int(10_000) / priced)
            .and_then(|bp| bp.truncate_dp(0).to_string().parse::<i32>().ok());
        Some(AdmittedCycle {
            cycle_id: cycle_id.to_string(),
            net: opportunity.net(),
            edge_bp,
            hold_id: region_hold_id_for_cycle(pass, cycle_id),
            legs: intents,
            notional,
            signal: None,
        })
    }

    /// Project a cycle's legs against their venues' settlement terms, or
    /// veto the cycle whole (§56.2 rule 21, §32.2).
    ///
    /// `false` when a leg would spend proceeds still in settlement at the
    /// instant it fires. The refusal names the leg, the leg it depends on,
    /// the venue's terms, the day the proceeds land and how long after the
    /// leg fires that is — a reader of the journal can re-derive the veto
    /// from the calendar alone, which is what makes it a decision rather
    /// than an assertion. A calendar that cannot be walked is refused under
    /// the same gate: a projection the cell could not make is a figure it
    /// could not evaluate.
    fn admit_settlement(
        &mut self,
        cycle_id: &str,
        intents: &[Intent],
        venues: &[VenueId],
        now: Timestamp,
        report: &mut WorkReport,
    ) -> bool {
        let unfunded = match settlement::project(venues, &self.config.settlement, now) {
            Ok(projection) => projection.first_unfunded(),
            Err(error) => {
                self.refuse(
                    report,
                    GATE_SETTLEMENT,
                    &format!(
                        "cycle {cycle_id} is refused whole: its legs' settlement could not be \
                         projected — {}",
                        error.message()
                    ),
                    now,
                );
                return false;
            }
        };
        let Some(unfunded) = unfunded else {
            return true;
        };
        let (Some(leg), Some(source)) = (intents.get(unfunded.leg), intents.get(unfunded.of_leg))
        else {
            // `venues` was built from `intents` one to one, so an index the
            // projection returned is an index into `intents`; refusing here
            // rather than indexing is what keeps that a fact the code holds
            // instead of one a comment asserts.
            self.refuse(
                report,
                GATE_SETTLEMENT,
                &format!(
                    "cycle {cycle_id} is refused whole: the settlement projection named leg {} \
                     of {}, which the cycle does not have",
                    unfunded.leg + 1,
                    intents.len()
                ),
                now,
            );
            return false;
        };
        let terms = self
            .config
            .settlement
            .get(leg.venue.as_str())
            .map_or("unstated", SettlementTerms::describe);
        let wait = unfunded.usable_at.since(now);
        let minutes = wait.as_millis() / 60_000;
        self.refuse(
            report,
            GATE_SETTLEMENT,
            &format!(
                "cycle {cycle_id}: leg {} ({} {} at {}) spends what leg {} ({} {} at {}) delivers \
                 there, and {} settles {terms}: a fill at {} is usable from {}, {} h {} min after \
                 the leg fires. This cell has no bridge that funds a leg from proceeds in \
                 settlement (§32.2), so the cycle waits for settlement or does not run",
                unfunded.leg + 1,
                leg.signed_size,
                leg.object_id.as_str(),
                leg.venue.as_str(),
                unfunded.of_leg + 1,
                source.signed_size,
                source.object_id.as_str(),
                source.venue.as_str(),
                leg.venue.as_str(),
                now.to_rfc3339(),
                unfunded.usable_at.to_rfc3339(),
                minutes / 60,
                minutes % 60,
            ),
            now,
        );
        self.veto_cycle(
            cycle_id,
            leg,
            "is funded by proceeds still in settlement when it fires",
            now,
            report,
        );
        false
    }

    fn veto_cycle(
        &mut self,
        cycle_id: &str,
        leg: &Intent,
        why: &str,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        self.refuse(
            report,
            "arbitrage_cycle",
            &format!(
                "cycle {cycle_id} is refused whole: its leg {} of {} at {} {why}, and a cycle \
                 short one leg is a position rather than a smaller cycle",
                leg.signed_size,
                leg.object_id.as_str(),
                leg.venue.as_str()
            ),
            now,
        );
    }

    /// One leg through the gates a directional intent meets in `intent_for`
    /// after pricing: the venue's status, the envelope's life, and capital.
    ///
    /// Returns the leg's notional on admission. `pending` is what this pass
    /// has already admitted against the desk's envelope, added to its
    /// utilisation for the check so a cycle cannot be admitted leg by leg
    /// into more than the envelope holds.
    ///
    /// A `Reduced` grant is a refusal here where `intent_for` takes the
    /// reduction: a directional order at a smaller size is a smaller
    /// position, and a cycle leg at a smaller size is a cycle that no longer
    /// closes.
    fn admit_leg(
        &mut self,
        intent: &Intent,
        pending: Decimal,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Option<Decimal> {
        let status = self
            .liquidity
            .get(&intent.venue, &intent.object_id)
            .map(VenueState::status);
        match status {
            None => {
                self.refuse(
                    report,
                    "book",
                    "the cell holds no book for the instrument",
                    now,
                );
                return None;
            }
            Some(status) if !status.accepts_orders() => {
                self.refuse(
                    report,
                    "venue_status",
                    &format!("the venue is {}", status.as_str()),
                    now,
                );
                return None;
            }
            Some(_) => {}
        }
        let Some(notional) = intent.signed_size.abs().checked_mul(intent.reference_price) else {
            self.refuse(
                report,
                "capital",
                "the leg's notional cannot be represented",
                now,
            );
            return None;
        };

        // A cycle leg meets the hedge narrowing a directional order does.
        if let Some(reason) =
            self.hedge_refusal(&intent.venue, &intent.object_id, intent.signed_size, now)
        {
            self.refuse(report, GATE_HEDGE_TARGET, &reason, now);
            return None;
        }

        // The desk is stopped on a fill it could not price exactly as a
        // strategy is, and for the same reason: its envelope reads only the
        // realised-loss number, which does not contain that fill.
        let latched = self.desk.as_ref().and_then(|installed| {
            let desk = &installed.desk;
            self.realised
                .latched(desk.strategy().as_str())
                .map(|unpriced| {
                    unpriced_refusal(
                        desk.strategy().as_str(),
                        true,
                        desk.envelope().signature(),
                        unpriced,
                    )
                })
        });
        if let Some(reason) = latched {
            self.refuse(report, "capital", &reason, now);
            return None;
        }
        // The desk's grant meets the same drawdown stop a strategy's does.
        let fallen = self.desk.as_ref().and_then(|installed| {
            let desk = &installed.desk;
            let owner = desk.strategy().as_str();
            drawdown_verdict(
                self.config.drawdown_stop_required,
                desk.envelope(),
                self.realised.realised_drawdown(owner),
            )
            .err()
            .map(|reason| {
                format!(
                    "desk {owner} under grant {}: {reason}",
                    desk.envelope().signature()
                )
            })
        });
        if let Some(reason) = fallen {
            self.refuse(report, GATE_ENVELOPE_DRAWDOWN, &reason, now);
            return None;
        }

        let grant = self.desk.as_ref().map(|installed| {
            let desk = &installed.desk;
            if !desk.envelope().is_live(now) {
                return None;
            }
            let mut used = desk.utilisation().clone();
            used.gross_committed += pending;
            Some(
                match desk.envelope().admit(&intent.venue, notional, &used, now) {
                    CapitalAdmission::Refused(reason) => {
                        CapitalAdmission::Refused(drawdown_refusal(
                            desk.strategy().as_str(),
                            desk.envelope(),
                            &used,
                            &intent.venue,
                            notional,
                            reason,
                            now,
                        ))
                    }
                    other => other,
                },
            )
        });
        match grant {
            None => {
                self.refuse(report, "deployment", "no arbitrage desk is installed", now);
                None
            }
            Some(None) => {
                self.refuse(
                    report,
                    "envelope_expiry",
                    "the desk's capital envelope has expired; the cell stops rather than continues",
                    now,
                );
                None
            }
            Some(Some(CapitalAdmission::Full)) => {
                // The desk's envelope meets the same liquidity and leverage
                // bounds a strategy's does (R12-CAPITAL-4088): a cycle leg
                // that takes a thin book whole is the unexitable position
                // the bound exists for, whoever sends it.
                let verdict = self.desk.as_ref().and_then(|installed| {
                    let desk = &installed.desk;
                    let mut used = desk.utilisation().clone();
                    used.gross_committed += pending;
                    let side = if intent.signed_size.is_positive() {
                        BookSide::Ask
                    } else {
                        BookSide::Bid
                    };
                    exposure_verdict(
                        &self.liquidity,
                        self.config.exposure_bounds_required,
                        desk.envelope(),
                        &intent.venue,
                        &intent.object_id,
                        side,
                        intent.signed_size.abs(),
                        Some(notional),
                        &used,
                    )
                });
                // ADR 0155 section 6, step three (R12-GOV-6120): the desk's
                // envelope meets the authority bounds a directional order's
                // does. A cycle leg is sent as routing, the mode `send`
                // derives for it, so a grant that names order taking only
                // refuses the cycle whole rather than let the desk perform a
                // function nobody signed for.
                let verdict = verdict.or_else(|| {
                    self.desk.as_ref().and_then(|installed| {
                        let desk = &installed.desk;
                        let mut used = desk.utilisation().clone();
                        used.gross_committed += pending;
                        authority_verdict(
                            self.config.authority_bounds_required,
                            &self.config.product_classes,
                            desk.envelope(),
                            &intent.object_id,
                            Some(notional),
                            &used,
                            qip_execution_engine::modes::ExecutionMode::Routing,
                        )
                    })
                });
                let leg_side = if intent.signed_size.is_positive() {
                    BookSide::Ask
                } else {
                    BookSide::Bid
                };
                let verdict = verdict.or_else(|| {
                    self.book_ownership_refusal(
                        &intent.object_id,
                        &intent.venue,
                        leg_side,
                        intent.signed_size.abs(),
                        now,
                    )
                    .map(|reason| (GATE_BOOK_OWNERSHIP, reason))
                });
                match verdict {
                    Some((gate, reason)) => {
                        self.refuse(report, gate, &reason, now);
                        None
                    }
                    None => Some(notional),
                }
            }
            Some(Some(CapitalAdmission::Reduced(cap))) => {
                self.refuse(
                    report,
                    "arbitrage_capital",
                    &format!(
                        "the envelope would reduce the leg to {cap} notional and a cycle leg cannot \
                         be reduced: a reduced leg is a position, not a smaller cycle"
                    ),
                    now,
                );
                None
            }
            Some(Some(CapitalAdmission::Refused(reason))) => {
                self.refuse(report, "capital", &reason, now);
                None
            }
        }
    }

    /// Send every leg of an admitted cycle, in plan order.
    ///
    /// # What this cannot promise, and what it does instead
    ///
    /// The blueprint's cycle is atomic-or-cancelled. This cell's
    /// [`Placer`] can place, can withdraw a *resting* order where the
    /// gateway has a cancel path ([`Placer::can_cancel`]), and cannot send
    /// a compensating order; a leg that has already filled is a position
    /// this seam has no way to reverse. The fills it does learn of arrive
    /// through [`Placer::execution_reports`] and are read by §32.1's size
    /// decomposition below, which sizes the legs *behind* a short one and
    /// can do nothing about the legs already away. So there is still
    /// nothing here a `LegGroup` could act on: the coordinator in
    /// `qip-execution-engine::multileg` decides what to unwind from fills
    /// and can place the compensating orders, and this seam cannot.
    /// Building one here would be a control with no output. (This
    /// paragraph said "cannot cancel" and "no fill reaches the cell until
    /// the drop-copy is reconciled" until 2026-09-19; both had been false
    /// since the withdrawal path and the execution-report channel landed.)
    ///
    /// That paragraph is now half history: since 2026-10-18 `break_cycle`
    /// calls [`Self::unwind_cycle`], which reads the fills the channel has
    /// delivered and sends, through [`Cell::send`], one offsetting order per
    /// book the cycle's filled legs left open, journaled as `Hedged`. What
    /// the seam still cannot do is take back a leg in flight; what it can do
    /// is refuse to carry on. A leg the venue refuses
    /// after an earlier leg went out leaves the cell holding a position it
    /// did not decide to take, which is the state the multi-leg module calls
    /// the one that "looks, to every downstream report, exactly like a
    /// position somebody chose". So the break is journaled naming the cycle
    /// and how many legs were sent, and the kill switch is tripped as a
    /// reconciliation break trips it: the cell stops until an operator has
    /// looked, and the error propagates so the caller knows the pass did not
    /// complete.
    ///
    /// A cycle that breaks that way leaves its region hold standing, because
    /// the error propagates out of `work` before anything could release it —
    /// and legs have already gone out, so the capital is genuinely spent. The
    /// sweep at the top of the next pass returns it; the halt means there is
    /// no next pass until an operator has looked.
    /// Send an admitted cycle — all at once, or its slow leg first (§32.1).
    ///
    /// The passive-first mechanism decides between those two, and it decides
    /// on measurement or it declines: see [`crate::passive`]. A cycle it
    /// declines goes out exactly as this function sent every cycle before the
    /// mechanism existed, which is what makes the decline safe rather than a
    /// silent change of behaviour.
    fn place_cycle(
        &mut self,
        cycle: &AdmittedCycle,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        // A cycle the cell already has resting is never opened a second time.
        // The scanner re-quotes the graph on every pass, and a cycle id names
        // the path and the instant it opened; a second admission under one id
        // would double the position the first is waiting to complete, at a
        // venue that has not answered the first yet.
        if self.suspended.contains_key(&cycle.cycle_id) {
            let reason = format!(
                "cycle {} already has a leg resting at a venue and the rest of it is waiting on \
                 that fill; nothing more of it is sent until the leg is answered or withdrawn",
                cycle.cycle_id
            );
            self.refuse(report, GATE_CYCLE_RESTING, &reason, now);
            // Nothing of this admission reaches a venue, so the hold it took
            // goes back rather than waiting for the sweep.
            self.release_cycle_hold(&cycle.cycle_id);
            return Ok(());
        }
        // Room for every leg before the first is sent: a cycle refused for
        // capacity between legs would be a broken cycle, and a broken cycle
        // is a position nobody chose. Checked against the whole cycle even
        // when only one leg is about to go out, because the cell has to be
        // able to finish what it starts.
        if !self.has_open_capacity(cycle.legs.len()) {
            self.refuse_for_capacity(report, now);
            // Nothing of this cycle reaches a venue, so the hold it took at
            // admission is given back rather than left to the sweep.
            self.release_cycle_hold(&cycle.cycle_id);
            return Ok(());
        }
        // §32.1's size decomposition, carried across the legs of this one
        // cycle and dropped with it. It starts whole, so a cycle whose venues
        // fill everything asked of them is sent exactly as it was admitted.
        // A cycle that rests a leg carries this in `suspended` instead, for
        // the same reason: the fraction belongs to the cycle, not the pass.
        let mut decomposition = Decomposition::new(self.config.decomposition);
        let venues: Vec<VenueId> = cycle.legs.iter().map(|leg| leg.venue.clone()).collect();
        let declined = match passive::choose(
            &venues,
            &self.venue_medians(),
            self.fill_times.policy().bound(),
        ) {
            // A leg may only rest where the cell could withdraw it. The same
            // guard `resolve_pricing` puts on a resting net, for the same
            // reason: an order nothing can take back sits at a price the
            // market has since left — and here it would strand the rest of
            // the cycle behind it for as long as the venue kept it.
            PassiveChoice::Rest {
                position,
                venue,
                median,
            } if gateway.can_cancel() => {
                return self.rest_cycle_leg(
                    cycle,
                    position,
                    &venue,
                    median,
                    decomposition,
                    now,
                    gateway,
                    report,
                );
            }
            PassiveChoice::Rest { .. } => WholeReason::NoWithdrawal,
            PassiveChoice::Whole(reason) => reason,
        };
        self.metrics.passive_cycle(PassiveOutcome::Whole(declined));
        // ADR 0084: one schedule for the whole cycle, computed once before
        // the first leg goes out, so every leg's release instant is a
        // function of the same window and the legs are expected to arrive
        // together. Computed after the passive choice above, because a
        // cycle that rests a leg sends that leg alone and the rest later.
        let schedule = self.fill_times.release_schedule(&venues);
        let mut orders: Vec<String> = Vec::with_capacity(cycle.legs.len());
        let mut sent: Vec<(usize, Decimal)> = Vec::with_capacity(cycle.legs.len());
        for position in 0..cycle.legs.len() {
            let (order_id, quantity) = self.send_cycle_leg(
                cycle,
                position,
                None,
                &schedule,
                &mut decomposition,
                now,
                gateway,
                report,
            )?;
            orders.push(order_id.clone());
            sent.push((position, quantity));
            self.observe_cycle_leg(
                cycle,
                position,
                &order_id,
                quantity,
                &mut decomposition,
                now,
                gateway,
                report,
            )?;
        }
        // Every leg is out, so the cycle's hold on the region is spend.
        let committed = self.commit_cycle_hold(&cycle.cycle_id);
        let token = opportunity_token(cycle, &sent, ExecutionPolicy::AllOrNone, committed, now);
        self.journal.record(
            Decision::CycleCommitted {
                cycle_id: cycle.cycle_id.clone(),
                orders,
                net: cycle.net.to_string(),
                token,
            },
            now,
        );
        Ok(())
    }

    /// What each venue's fill time has been measured at, for the venues with
    /// enough fills to have a median at all.
    ///
    /// A venue missing from the map is unmeasured, which [`crate::passive`]
    /// treats as "no opinion" and never as fast. Built per cycle rather than
    /// kept, because it is derived from `fill_times` and a second copy of a
    /// fact is a second thing that can be stale.
    fn venue_medians(&self) -> BTreeMap<String, Duration> {
        self.fill_times
            .summary()
            .into_iter()
            .filter_map(|state| state.median.map(|median| (state.venue, median)))
            .collect()
    }

    /// Send one leg of a cycle alone and leave it resting (§32.1).
    ///
    /// Nothing else of the cycle goes out. That is the whole mechanism: the
    /// fast legs are crossed on the next pass, against what this venue
    /// actually did, so the slow venue is out of the exposure window instead
    /// of setting its length.
    #[allow(clippy::too_many_arguments)]
    fn rest_cycle_leg(
        &mut self,
        cycle: &AdmittedCycle,
        position: usize,
        venue: &str,
        median: Duration,
        decomposition: Decomposition,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        let Some(leg) = cycle.legs.get(position) else {
            // `passive::choose` returns a position into the same slice, so
            // this cannot happen; stated as a refusal rather than an index,
            // because an out-of-range index on the order path is a panic and
            // this crate does not take that trade.
            let error = Error::invalid(format!(
                "cycle {} has no leg {position} to rest",
                cycle.cycle_id
            ));
            self.break_cycle(
                gateway,
                &cycle.cycle_id,
                0,
                cycle.legs.len(),
                &error,
                now,
                report,
            );
            return Err(error);
        };
        // The leg rests until the cycle's own legs expire, and not one instant
        // longer. `valid_until` is the desk's `leg_validity` measured from
        // where the cycle was priced, and the arbitrage crate calls it "the
        // deadline after which an unfilled leg is a stranded position rather
        // than a pending one". No second duration is introduced here on
        // purpose: a rest window of its own would be a second opinion about
        // when this cycle stops being one, and the two would disagree.
        let expires_at = leg.valid_until;
        let mut carried = decomposition;
        // A resting leg goes out alone, so its schedule is a single venue's:
        // offset zero, trivially equalised. The legs crossed against it later
        // get their own schedule on the pass that crosses them.
        let schedule = self
            .fill_times
            .release_schedule(std::slice::from_ref(&VenueId::new(venue)));
        let (order_id, quantity) = self.send_cycle_leg(
            cycle,
            position,
            Some(expires_at),
            &schedule,
            &mut carried,
            now,
            gateway,
            report,
        )?;
        // The cycle's region hold becomes spend here rather than when the last
        // leg goes out. A hold is pass-scoped — `work` sweeps any that outlive
        // their pass and journals it as a defect — and this cycle now spans
        // passes, so a hold left standing would be returned underneath an
        // order that is resting against it. Committed in full and returned in
        // full if the leg is withdrawn having filled nothing.
        let committed = self.commit_cycle_hold(&cycle.cycle_id);
        self.journal.record(
            Decision::CycleRested {
                cycle_id: cycle.cycle_id.clone(),
                leg: position,
                venue: venue.to_string(),
                order_id: order_id.clone(),
                // Statistics, not money: a measured duration crosses to an
                // integer of milliseconds here, where the journal needs a
                // number a reader can compare. Nothing prices off it.
                median_millis: median.as_millis(),
            },
            now,
        );
        self.metrics.passive_cycle(PassiveOutcome::Rested);
        self.suspended.insert(
            cycle.cycle_id.clone(),
            SuspendedCycle {
                cycle: cycle.clone(),
                position,
                order_id,
                sent: quantity,
                decomposition: carried,
                committed,
            },
        );
        Ok(())
    }

    /// Whether a rested cycle is still waiting on this order to decide what
    /// to do with its remaining legs.
    fn awaits_rested_leg(&self, order_id: &str) -> bool {
        self.suspended
            .values()
            .any(|rested| rested.order_id == order_id)
    }

    /// Finish, or give up on, every cycle whose slow leg was left resting
    /// (§32.1).
    fn resume_rested_cycles(
        &mut self,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        // Keys first: resuming one takes `&mut self`, and the order is the
        // map's, so a replay resumes them in the same order every time.
        let waiting: Vec<String> = self.suspended.keys().cloned().collect();
        for cycle_id in waiting {
            self.resume_rested_cycle(&cycle_id, now, gateway, report)?;
        }
        Ok(())
    }

    /// One rested cycle: cross the rest of it, abandon it, or keep waiting.
    fn resume_rested_cycle(
        &mut self,
        cycle_id: &str,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        let Some(rested) = self.suspended.get(cycle_id) else {
            return Ok(());
        };
        let order_id = rested.order_id.clone();
        let position = rested.position;
        let sent = rested.sent;
        let committed = rested.committed;
        let cycle = rested.cycle.clone();
        let mut decomposition = rested.decomposition;
        let total = cycle.legs.len();

        let Some(working) = self.working.get(&order_id) else {
            // `settle` passes over exactly this order while a cycle owes legs
            // against it, so its absence is the cell disagreeing with itself
            // about an order at a venue. There is no fraction to size the
            // rest of the cycle from, and inventing one would size the fast
            // legs against a number nobody measured.
            self.suspended.remove(cycle_id);
            let error = Error::invalid(format!(
                "cycle {cycle_id} left leg {position} resting as order {order_id} and the cell \
                 holds no open order under that id, so what that venue completed cannot be read"
            ));
            self.break_cycle(gateway, cycle_id, 1, total, &error, now, report);
            return Err(error);
        };
        let filled = working.order.filled;
        let closed = working.order.closed.clone();

        if closed.is_none() && filled < sent {
            // Still working, and not yet whole. The fraction the rest of the
            // cycle would be sized to can still move, and a leg sized against
            // a fraction that then grows leaves the cycle short on the other
            // side — which is the outright position the whole mechanism is
            // about. The wait is bounded by the leg's own time to live, and
            // `withdraw_expired` enforces it at the top of every pass.
            return Ok(());
        }
        self.suspended.remove(cycle_id);

        if filled.is_zero() {
            // Withdrawn having filled nothing. No leg of this cycle ever
            // became a position, which is the outcome the mechanism exists to
            // produce: under the all-at-once discipline the fast legs would
            // already be crossed against a slow leg that never arrived.
            self.return_cycle_capital(cycle_id, committed, now);
            self.journal.record(
                Decision::CycleAbandoned {
                    cycle_id: cycle_id.to_string(),
                    leg: position,
                    venue: cycle.legs[position].venue.as_str().to_string(),
                    reason: closed.unwrap_or_else(|| "unfilled".to_string()),
                },
                now,
            );
            self.metrics.passive_cycle(PassiveOutcome::Abandoned);
            return Ok(());
        }

        // From here the cell holds a position: the slow leg filled something.
        // Every path below either completes the cycle against it or halts.
        let completion = match decomposition.observe(sent, filled) {
            Ok(completion) => completion,
            Err(error) => {
                self.break_cycle(gateway, cycle_id, 1, total, &error, now, report);
                return Err(error);
            }
        };
        self.metrics.cycle_leg(completion);
        let remaining = total.saturating_sub(1);
        if !self.has_open_capacity(remaining) {
            let error = Error::denied(format!(
                "cycle {cycle_id} has {remaining} leg(s) left to send and the cell holds {} open \
                 order(s), the most it will track",
                self.working.len()
            ));
            self.break_cycle(gateway, cycle_id, 1, total, &error, now, report);
            return Err(error);
        }
        let mut orders = vec![order_id];
        let mut legs_sent: Vec<(usize, Decimal)> = vec![(position, sent)];
        // ADR 0084: the legs crossed against the rested one go out together
        // on this pass, so they are scheduled as a set of their own — the
        // rested leg is already at its venue and is not in it.
        let remaining: Vec<VenueId> = cycle
            .legs
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != position)
            .map(|(_, leg)| leg.venue.clone())
            .collect();
        let schedule = self.fill_times.release_schedule(&remaining);
        for other in 0..total {
            if other == position {
                continue;
            }
            // The remaining legs are priced where the scanner quoted them,
            // and past `valid_until` that price is one the market has left.
            // Crossing there would be the cell completing an arbitrage
            // against numbers that no longer exist, so it stops and says so
            // instead — a stranded position an operator is told about beats a
            // second position the cell took to tidy up the first.
            if cycle.legs[other].valid_until <= now {
                let error = Error::denied(format!(
                    "leg {other} of cycle {cycle_id} was priced to stand until {} and it is now \
                     {}; the leg that rested filled {filled} and the rest of the cycle is not \
                     sent at a price the market has left",
                    cycle.legs[other].valid_until.as_nanos(),
                    now.as_nanos()
                ));
                self.break_cycle(gateway, cycle_id, orders.len(), total, &error, now, report);
                return Err(error);
            }
            let (id, quantity) = self.send_cycle_leg(
                &cycle,
                other,
                None,
                &schedule,
                &mut decomposition,
                now,
                gateway,
                report,
            )?;
            orders.push(id.clone());
            legs_sent.push((other, quantity));
            self.observe_cycle_leg(
                &cycle,
                other,
                &id,
                quantity,
                &mut decomposition,
                now,
                gateway,
                report,
            )?;
        }
        let token = opportunity_token(
            &cycle,
            &legs_sent,
            ExecutionPolicy::Sequential,
            committed,
            now,
        );
        self.journal.record(
            Decision::CycleCommitted {
                cycle_id: cycle_id.to_string(),
                orders,
                net: cycle.net.to_string(),
                token,
            },
            now,
        );
        self.metrics.passive_cycle(PassiveOutcome::Completed);
        Ok(())
    }

    /// Give back the region capital a rested cycle committed, because its one
    /// leg was withdrawn having filled nothing.
    ///
    /// The amount is the one `commit_cycle_hold` returned and nothing
    /// recomputed, for the reason `return_region_capital_for_unfilled` keeps
    /// a net's commit on the order: two independent claims about the same
    /// spend will disagree, and the louder one will be wrong.
    fn return_cycle_capital(&mut self, cycle_id: &str, committed: Decimal, now: Timestamp) {
        if !committed.is_positive() {
            return;
        }
        let outcome = match self.region_allocation.as_ref() {
            None => return,
            Some(allocation) => allocation.return_committed(committed),
        };
        if let Err(error) = outcome {
            self.journal.record(
                Decision::Refused {
                    gate: "region_reservation_return".to_string(),
                    reason: format!(
                        "cycle {cycle_id} was abandoned with nothing filled and its {committed} \
                         could not be returned to the region allocation: {}",
                        error.message()
                    ),
                },
                now,
            );
        }
    }

    /// Size one leg of a cycle, send it, and record it as working.
    ///
    /// `expires_at` is `None` for a leg that takes the touch on acceptance —
    /// every leg of a cycle going out whole — and `Some` only for §32.1's
    /// resting leg. Returns the order id and the quantity that went to the
    /// venue, which is what the caller must observe the fill against: the
    /// planned size would attribute a decomposed leg's fills to a cycle that
    /// was never sent.
    ///
    /// Deliberately does **not** fold the venue's answer into the
    /// decomposition. That is [`Self::observe_cycle_leg`], because a resting
    /// leg is observed on a later pass and observing it here as well would
    /// count one leg's fill twice against the fraction.
    ///
    /// `schedule` is the release schedule of the set of legs this one goes
    /// out with; the leg is released no earlier than `now` plus its venue's
    /// offset on it (ADR 0084).
    #[allow(clippy::too_many_arguments)]
    fn send_cycle_leg(
        &mut self,
        cycle: &AdmittedCycle,
        position: usize,
        expires_at: Option<Timestamp>,
        schedule: &ReleaseSchedule,
        decomposition: &mut Decomposition,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<(String, Decimal)> {
        let Some(leg) = cycle.legs.get(position) else {
            let error = Error::invalid(format!(
                "cycle {} has no leg {position} to send",
                cycle.cycle_id
            ));
            self.break_cycle(
                gateway,
                &cycle.cycle_id,
                position,
                cycle.legs.len(),
                &error,
                now,
                report,
            );
            return Err(error);
        };
        let leg = leg.clone();
        // A buy takes the ask; the sign was fixed where the leg was made.
        let side = if leg.signed_size.is_positive() {
            BookSide::Ask
        } else {
            BookSide::Bid
        };
        // What the legs already out have completed decides the size of
        // this one. A leg sent at its planned size behind a leg that
        // filled six tenths is four tenths of an outright position at a
        // price chosen for an arbitrage that did not exist at that size.
        let planned = leg.signed_size.abs();
        let grid = self
            .config
            .feasibility
            .get(leg.venue.as_str())
            .map(|model| model.granularity_for(&leg.object_id));
        let quantity = match decomposition.size_for(planned, grid) {
            LegSize::Planned(size) => size,
            LegSize::Decomposed { planned, size } => {
                self.journal.record(
                    Decision::CycleDecomposed {
                        cycle_id: cycle.cycle_id.clone(),
                        leg: position,
                        planned: planned.to_string(),
                        size: size.to_string(),
                        fraction: decomposition.fraction().to_string(),
                    },
                    now,
                );
                size
            }
            LegSize::Unviable { planned, reason } => {
                // The legs already sent are a position nobody chose, and
                // there is no size at which finishing the cycle is worth
                // it. That is exactly the state `break_cycle` exists for.
                let error = Error::denied(format!(
                    "leg {position} of cycle {} cannot be completed at a viable size against \
                     its planned {planned}: {reason}",
                    cycle.cycle_id
                ));
                // Not counted on `qip_edge_cycle_legs_total`: that series
                // counts legs the cell *sent*, by what each completed,
                // and this one never went to a venue. The leg in front of
                // it is already counted `unviable` there, and the cell's
                // declining to send this one is counted where every other
                // refusal is, under the `arbitrage_cycle_broken` gate
                // `break_cycle` refuses through. Counting it in both
                // would make a single stopped cycle read as two.
                self.break_cycle(
                    gateway,
                    &cycle.cycle_id,
                    position,
                    cycle.legs.len(),
                    &error,
                    now,
                    report,
                );
                return Err(error);
            }
        };
        let price = leg.reference_price;
        let release_at = now.saturating_add(schedule.offset(&leg.venue));
        // A leg stands on the signal the desk journaled for the cycle it found
        // (R12-GOV-6127, decision 33.401), which is its anchor, and is
        // corroborated by the operator's mandate — the signed grant it was
        // admitted against, which `Cell::send` checks is the grant the
        // installed desk holds and is live — and by the books the cycle was
        // found over, each by the venue sequence of the last message the cell
        // applied to it (ADR 0200). Neither corroboration carries the leg:
        // the mandate is permission, the books are the price discrepancy, and
        // the cycle id names the trade, not a reason for it.
        let mandate = self.desk.as_ref().map(|installed| {
            Ground::Evidence(format!("grant:{}", installed.desk.envelope().signature()))
        });
        let signal = cycle
            .signal
            .map(|sequence| Ground::Evidence(format!("journal:signal_raised:{sequence}")));
        let grounds: Vec<Ground> = std::iter::once(Ground::ExpectedProfit)
            .chain(signal)
            .chain(mandate)
            .chain(cycle.legs.iter().filter_map(|member| {
                self.liquidity
                    .get(&member.venue, &member.object_id)
                    .and_then(VenueState::last_sequence)
                    .map(|sequence| {
                        Ground::Evidence(format!(
                            "book:{}:{}@{sequence}",
                            member.venue.as_str(),
                            member.object_id.as_str()
                        ))
                    })
            }))
            .collect();
        let justification = match Justification::of(grounds) {
            Ok(justification) => justification,
            Err(error) => {
                self.break_cycle(
                    gateway,
                    &cycle.cycle_id,
                    position,
                    cycle.legs.len(),
                    &error,
                    now,
                    report,
                );
                return Err(error);
            }
        };
        let sent = self.send(
            &leg.object_id,
            &leg.venue,
            side,
            quantity,
            price,
            now,
            release_at,
            qip_execution_engine::modes::ExecutionMode::Routing,
            &justification,
            gateway,
        );
        let (order_id, simulated) = match sent {
            Ok(sent) => sent,
            Err(error) => {
                self.break_cycle(
                    gateway,
                    &cycle.cycle_id,
                    position,
                    cycle.legs.len(),
                    &error,
                    now,
                    report,
                );
                return Err(error);
            }
        };
        // A leg is attributed like a net of one: `net` over a single
        // no-net intent yields one contributor, which is the leg's
        // strategy at the size that went to the venue. The size, not the
        // planned one: `NetIntent::split_fill` divides a fill across
        // contributors, and a contributor claiming a size the venue was
        // never asked for would attribute a decomposed leg's fills to a
        // cycle that was never sent.
        //
        // Cloned and resized rather than rebuilt: `Intent::netting` is
        // private precisely so that nothing can mint a leg without the
        // `NoNet` policy §27.2 requires, and a clone carries it through.
        let mut sent_leg = leg.clone();
        sent_leg.signed_size = if leg.signed_size.is_positive() {
            quantity
        } else {
            -quantity
        };
        let leg_net = net(vec![sent_leg.clone()]).into_iter().next();
        let Some(leg_net) = leg_net else {
            let error = Error::invalid(format!(
                "leg {position} of cycle {} nets to nothing and cannot be attributed",
                cycle.cycle_id
            ));
            self.break_cycle(
                gateway,
                &cycle.cycle_id,
                position.saturating_add(1),
                cycle.legs.len(),
                &error,
                now,
                report,
            );
            return Err(error);
        };
        // A leg was admitted against the arbitrage desk's envelope and is
        // charged to it below, so that is the grant the chain cites. Not the
        // leg's strategy looked up among the deployed: the desk is not
        // deployed, so that lookup cites nothing on every leg, and where a
        // deployed strategy shares the desk's id it cites a grant the leg
        // never drew on. One figure is both the charge and its record.
        let committed = quantity * price;
        let grants: Vec<(String, String)> = self
            .desk
            .as_ref()
            .map(|installed| {
                (
                    installed.desk.envelope().signature().to_string(),
                    committed.to_string(),
                )
            })
            .into_iter()
            .collect();
        self.record_sent(
            Working {
                order: OpenOrder {
                    order_id: order_id.clone(),
                    venue: leg.venue.clone(),
                    object_id: leg.object_id.clone(),
                    side,
                    quantity,
                    price,
                    filled: Decimal::ZERO,
                    simulated,
                    sent_at: now,
                    release_at,
                    // A leg of a cycle going out whole is priced at the touch
                    // the scanner quoted it from and takes it on acceptance;
                    // nothing rests. §32.1's passive leg is the exception and
                    // carries the cycle's own expiry, so the one thing that
                    // can end its wait is the deadline the cycle was priced
                    // against.
                    expires_at,
                    closed: None,
                },
                net: leg_net,
                // A cycle holds once for all its legs. The commit is the
                // caller's: a cycle going out whole commits when the last leg
                // is away, and one resting a leg commits when that leg is,
                // because a pass-scoped hold cannot outlive its pass. Either
                // way nothing here can expire and return capital, so this
                // stays zero and `return_region_capital_for_unfilled` passes
                // a cycle leg over.
                region_committed: Decimal::ZERO,
                grounds: Vec::new(),
                decision_sequence: None,
            },
            schedule.equalised(),
            grants,
            justification.rendered(),
            Some(cycle.cycle_id.clone()),
            now,
        );
        if let Some(desk) = self.desk.as_mut().map(|installed| &mut installed.desk) {
            let utilisation = desk.utilisation_mut();
            utilisation.gross_committed += committed;
            utilisation.orders_sent += 1;
        }
        report.orders.push(PlacedOrder {
            order_id: order_id.clone(),
            strategy: leg.strategy.clone(),
            contributors: vec![Contributor {
                strategy: leg.strategy.clone(),
                signed_size: sent_leg.signed_size,
                inputs: leg.inputs.clone(),
            }],
            object_id: leg.object_id.clone(),
            venue: leg.venue.clone(),
            side,
            quantity,
            price,
            simulated,
        });
        Ok((order_id, quantity))
    }

    /// Fold what one leg completed into the cycle's decomposition.
    #[allow(clippy::too_many_arguments)]
    fn observe_cycle_leg(
        &mut self,
        cycle: &AdmittedCycle,
        position: usize,
        order_id: &str,
        quantity: Decimal,
        decomposition: &mut Decomposition,
        now: Timestamp,
        gateway: &mut dyn Placer,
        report: &mut WorkReport,
    ) -> Result<()> {
        let confirmed = self.confirm_execution_reports(gateway, now);
        report.fills.extend(confirmed);
        // What this leg completed, from the cell's own record of it
        // rather than from the reports just drained: a report for an
        // order sent on an earlier pass is in that list too, and a leg
        // whose venue answered while an earlier leg was still being sent
        // is booked on the record and not in this drain.
        let filled = match self.working.get(order_id) {
            Some(working) => working.order.filled,
            None => {
                // `record_sent` put it there when the leg was sent. Its
                // absence is the cell disagreeing with itself about an
                // order that is already at a venue, which is a break and
                // never a fraction to size the next leg from.
                let error = Error::invalid(format!(
                    "leg {position} of cycle {} was sent as order {order_id} and the cell \
                     holds no open order under that id, so what it completed cannot be read",
                    cycle.cycle_id
                ));
                self.break_cycle(
                    gateway,
                    &cycle.cycle_id,
                    position.saturating_add(1),
                    cycle.legs.len(),
                    &error,
                    now,
                    report,
                );
                return Err(error);
            }
        };
        let completion = match decomposition.observe(quantity, filled) {
            Ok(completion) => completion,
            Err(error) => {
                self.break_cycle(
                    gateway,
                    &cycle.cycle_id,
                    position.saturating_add(1),
                    cycle.legs.len(),
                    &error,
                    now,
                    report,
                );
                return Err(error);
            }
        };
        self.metrics.cycle_leg(completion);
        Ok(())
    }

    /// A cycle stopped between legs. Record it and stop the cell.
    fn break_cycle(
        &mut self,
        gateway: &mut dyn Placer,
        cycle_id: &str,
        sent: usize,
        total: usize,
        error: &Error,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        // Document the saga: ArbitrageCycleBreak is detected and compensated
        // by halting the cell. See [`Saga::ArbitrageCycleBreak`].
        let saga = Saga::ArbitrageCycleBreak {
            cycle_id: cycle_id.to_string(),
            legs_sent: sent,
            legs_total: total,
        };
        // The saga is recorded implicitly through the refusal gate and halt,
        // verified by replay test: a reader of the journal sees
        // "arbitrage_cycle_broken" refusal + HaltChanged to understand the
        // compensation (halt until reviewed).
        drop(saga);
        self.refuse(
            report,
            "arbitrage_cycle_broken",
            &format!(
                "cycle {cycle_id} stopped after {sent} of {total} legs: {}; the legs already sent \
                 are a position nobody chose, and the cell halts until an operator has looked",
                error.message()
            ),
            now,
        );
        // `is_halted` rather than `halted_other_than_by_journal`, unlike
        // `break_on`, and the two are equivalent here: a cycle leg is sent
        // only inside `Cell::work` after the halt gate, and journal pressure
        // is applied only between passes, so a cell held by the journal wire
        // never reaches this line. A predicate distinction no input can
        // exercise would be a guard no test can prove.
        if sent > 0 {
            // The refusal just journaled is the break each offset answers.
            if let Some(entry) = self.journal.entries().last().map(|entry| entry.sequence) {
                self.unwinding_breaks.insert(cycle_id.to_string(), entry);
            }
            self.unwind_cycle(cycle_id, gateway, now);
            self.unwinding_breaks.remove(cycle_id);
        }
        if sent > 0 && !self.is_halted() {
            self.autonomy.kill_switch_mut().trip_global(
                now,
                "arbitrage",
                "a cycle stopped between legs and left a position the cell did not decide to take",
            );
            self.journal.record(
                Decision::HaltChanged {
                    halted: true,
                    reason: format!("cycle {cycle_id} broke after {sent} of {total} legs"),
                },
                now,
            );
            self.record_halt();
        }
    }

    /// Close what a broken cycle's filled legs left open, before the cell
    /// halts (§30's atomic-or-cancelled, as far as a cell can honour it).
    ///
    /// The fills the order-entry channel has not yet delivered are read
    /// first, so a leg that traded before the next one was refused is known
    /// to have traded. Then [`qip_arbitrage::legs::unwind_plan`] nets what
    /// the cycle's legs filled per venue and instrument and names the
    /// opposite order for each book left open; each goes through
    /// [`Cell::send`] like any other order — the live-venue refusal, the mode
    /// gate, the fence and the risk gate all apply, and nothing here can
    /// send to a venue they refuse — priced at the touch it takes, and is
    /// journaled as [`Decision::Hedged`]. A leg still resting is withdrawn by
    /// the mass cancel the halt brings, not offset here: offsetting a size
    /// that has not traded would open the position this exists to close.
    ///
    /// An offset the cell cannot price or the venue refuses is journaled as
    /// a break naming the book, and the halt that follows is unchanged: the
    /// operator still looks, now at a cell that tried to return to flat
    /// rather than one that left the position standing.
    fn unwind_cycle(&mut self, cycle_id: &str, gateway: &mut dyn Placer, now: Timestamp) {
        self.confirm_execution_reports(gateway, now);
        let filled: Vec<(VenueId, ObjectId, BookSide, Decimal)> = self
            .working
            .values()
            .filter(|working| working.net.cycle_id.as_deref() == Some(cycle_id))
            .filter(|working| working.order.filled.is_positive())
            .map(|working| {
                (
                    working.order.venue.clone(),
                    working.order.object_id.clone(),
                    working.order.side,
                    working.order.filled,
                )
            })
            .collect();
        for offset in qip_arbitrage::legs::unwind_plan(filled) {
            let price = self
                .liquidity
                .get(&offset.venue, &offset.object_id)
                .and_then(|state| match offset.side {
                    BookSide::Ask => state.best_ask(),
                    BookSide::Bid => state.best_bid(),
                })
                .map(|level| level.price);
            let Some(price) = price else {
                self.break_on(
                    format!(
                        "cycle {cycle_id} left {} {} open at {} and the book serves no touch to \
                         offset it at; the position stands until an operator closes it",
                        offset.quantity,
                        offset.object_id.as_str(),
                        offset.venue.as_str()
                    ),
                    now,
                );
                continue;
            };
            // The offset answers the broken cycle that left the position,
            // citing the refusal that broke it by sequence.
            let grounds = self
                .unwinding_breaks
                .get(cycle_id)
                .map(|entry| vec![Ground::Evidence(format!("journal:cycle_broken:{entry}"))])
                .unwrap_or_default();
            let justification = match Justification::of(grounds) {
                Ok(justification) => justification,
                Err(error) => {
                    self.break_on(
                        format!(
                            "cycle {cycle_id} left {} {} open at {} and the offset names no \
                             ground: {}; the position stands until an operator closes it",
                            offset.quantity,
                            offset.object_id.as_str(),
                            offset.venue.as_str(),
                            error.message()
                        ),
                        now,
                    );
                    continue;
                }
            };
            match self.send(
                &offset.object_id,
                &offset.venue,
                offset.side,
                offset.quantity,
                price,
                now,
                now,
                qip_execution_engine::modes::ExecutionMode::OrderTaking,
                &justification,
                gateway,
            ) {
                Ok((order_id, simulated)) => {
                    self.journal.record(
                        Decision::Hedged {
                            order_id,
                            venue: offset.venue.as_str().to_string(),
                            object: offset.object_id.as_str().to_string(),
                            quantity: offset.quantity.to_string(),
                            simulated,
                            grounds: justification.rendered(),
                        },
                        now,
                    );
                }
                Err(error) => self.break_on(
                    format!(
                        "cycle {cycle_id} left {} {} open at {} and the offsetting order was \
                         not sent: {}; the position stands until an operator closes it",
                        offset.quantity,
                        offset.object_id.as_str(),
                        offset.venue.as_str(),
                        error.message()
                    ),
                    now,
                ),
            }
        }
    }

    /// Work out the offsetting part of a net that should be crossed between its
    /// own contributors, or refuse it and say why (§27.1).
    ///
    /// Returns the cross rather than recording it: the caller seals it into the
    /// journal once the pass has an outcome, because a venue call can fail
    /// afterwards and take the whole report with it.
    ///
    /// The matched size is the smaller of the buying and selling sides, which
    /// is exactly the quantity that never needed a venue. It is computed as a
    /// minimum rather than as `(gross - |net|) / 2` so that no division enters
    /// a money path: the two are equal, and only one of them can introduce a
    /// remainder.
    ///
    /// **The cap refuses; it does not clamp.** Above forty percent of gross
    /// intent the blueprint's objection is that a persistent internal market
    /// forms whose marks drift from reality — and crossing the permitted forty
    /// percent and abandoning the rest would build exactly that market, just
    /// more slowly. Refusing the whole cross leaves the offsetting intents
    /// netted as before: nothing extra reaches the venue, and nothing is
    /// booked between strategies.
    ///
    /// # What the per-net cap cannot do, stated because the arithmetic is not obvious
    ///
    /// With no [`CrossingInterval`] configured the cap is measured against
    /// this net alone. The matched size is `min(buy, sell)` and the
    /// denominator is `buy + sell`, so the ratio can never exceed one half,
    /// and it reaches one half exactly when the two sides cancel completely.
    /// A forty percent cap therefore fires only in the narrow band above two
    /// fifths — and **a net that cancels to zero is always refused**, which
    /// is §27.1's own flagship case: "strategies that disagree cost nothing
    /// to run together because their disagreement never reaches a venue".
    /// Under the per-net measure that disagreement is never booked as a
    /// cross at all.
    ///
    /// That is the default, and it is deliberate. §27.1 caps crossing at
    /// forty percent of gross intent "per instrument **per interval**", and
    /// never says how long an interval is. The window length decides when a
    /// safety control fires, so this crate does not choose one: unset, the
    /// cap reads per net, which is safe and less than §27.1 asks for, and
    /// `a_fully_offsetting_net_is_out_of_cap_by_arithmetic_and_is_never_crossed`
    /// holds that default in place. Choosing the interval is the owner's
    /// decision (completion plan D3), taken by setting
    /// [`CellConfig::crossing_interval`].
    ///
    /// # With an interval
    ///
    /// The cap is then §27.1's: crossed size over gross intent, per
    /// instrument, accumulated over the trailing window — what the window
    /// has already crossed plus this cross, against what it has already
    /// seen plus this net. A full cancellation can sit inside a larger
    /// instrument-level gross and be admitted, and a run of them is refused
    /// once they are two fifths of the window, which is the persistent
    /// internal market the cap exists to prevent. The window's samples are
    /// written by [`Self::settle_cross`] only once the pass has an outcome,
    /// for the same reason the cross itself is.
    ///
    /// Crossing changes nothing about what is sent. It is a booking decision
    /// on top of netting, which has already decided what a venue sees.
    fn cross_internally(
        &mut self,
        net_intent: &NetIntent,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> Option<InternalCross> {
        let mut bought = Vec::new();
        let mut sold = Vec::new();
        let mut buy_size = Decimal::ZERO;
        let mut sell_size = Decimal::ZERO;
        for contributor in &net_intent.contributors {
            if contributor.signed_size.is_positive() {
                buy_size += contributor.signed_size;
                bought.push(contributor.strategy.clone());
            } else if contributor.signed_size.is_negative() {
                sell_size -= contributor.signed_size;
                sold.push(contributor.strategy.clone());
            }
        }
        // Nothing offset, so there is nothing to cross. The common case, and
        // not a refusal: a net every contributor agreed on has no internal
        // trade in it to record. It is journaled anyway, because a chain that
        // explains a cross but is silent about its absence leaves a reader
        // unable to tell "they agreed" from "the crossing step never ran".
        if buy_size.is_zero() || sell_size.is_zero() {
            self.journal.record(
                Decision::CrossedInternally {
                    object: net_intent.object_id.as_str().to_string(),
                    venue: net_intent.venue.as_str().to_string(),
                    quantity: Decimal::ZERO.to_string(),
                    price: String::new(),
                    bought: bought.iter().map(|id| id.as_str().to_string()).collect(),
                    sold: sold.iter().map(|id| id.as_str().to_string()).collect(),
                },
                now,
            );
            return None;
        }
        let crossed = if buy_size < sell_size {
            buy_size
        } else {
            sell_size
        };

        // What the window has already seen for this instrument. Nothing,
        // exactly, when no interval is configured — so the per-net reading
        // below is byte-for-byte the arithmetic this cell always had.
        let window = self.crossing_window(net_intent, now);
        if window.full {
            self.refuse(
                report,
                "internal_cross_window",
                &format!(
                    "the crossing window for {} on {} holds {MAX_CROSSING_WINDOW_SAMPLES} nets \
                     and its oldest gross has been dropped; the cap cannot be measured against \
                     a partial window and refuses until it drains",
                    net_intent.object_id.as_str(),
                    net_intent.venue.as_str()
                ),
                now,
            );
            return None;
        }

        // Forty percent of gross intent, compared without dividing: the cap is
        // two fifths, so `crossed * 5 > gross * 2` asks the same question in
        // exact arithmetic. The totals are the window's plus this net's. A
        // sum or multiply that cannot be represented refuses, because a cap
        // that silently answered "under" on overflow would be a control that
        // cannot fire.
        let over_cap = match (
            window
                .crossed
                .checked_add(crossed)
                .and_then(|total| total.checked_mul(Decimal::from_int(5))),
            window
                .gross
                .checked_add(net_intent.gross_size)
                .and_then(|total| total.checked_mul(Decimal::from_int(2))),
        ) {
            (Some(five_crossed), Some(two_gross)) => five_crossed > two_gross,
            _ => true,
        };
        if over_cap {
            self.refuse(
                report,
                "internal_cross_cap",
                &format!(
                    "crossing {crossed} of {} gross intent on {} exceeds the forty percent cap \
                     ({} already crossed of {} gross in the window); the cross is refused whole \
                     rather than trimmed to the cap, because a cross repeated at the cap every \
                     interval is the persistent internal market the cap exists to prevent",
                    net_intent.gross_size,
                    net_intent.object_id.as_str(),
                    window.crossed,
                    window.gross
                ),
                now,
            );
            return None;
        }

        // The prevailing mid at the netting instant, read from the book now
        // rather than taken from `reference_price` — that is the largest
        // contributor's own stamped price, and §27.1 requires a price neither
        // side chose. A book that serves no mid refuses the cross instead of
        // falling back to one, because the fallback is precisely the price the
        // rule forbids.
        let mid = self
            .liquidity
            .get(&net_intent.venue, &net_intent.object_id)
            .and_then(|state| state.mid());
        let Some(price) = mid else {
            self.refuse(
                report,
                "internal_cross_price",
                "the book serves no mid at the netting instant, and a cross has no price either \
                 side may choose",
                now,
            );
            return None;
        };

        // The record must settle itself. `book_cross` moves each side's lot
        // and cash from the record alone — one name a side, the size, the
        // mid — so a record that names two buyers or two sellers carries no
        // per-strategy size to move, and splitting it evenly would be a
        // guess dressed as a ledger. The centre refuses exactly this record
        // for exactly this reason (`CentralPlane::ingest`); refusing it here
        // means the two never disagree about a cross that one of them booked
        // and the other could not settle. Refused, not narrowed to a pair:
        // choosing which two of three strategies traded is another guess.
        if bought.len() != 1 || sold.len() != 1 {
            self.refuse(
                report,
                "internal_cross_attribution",
                &format!(
                    "crossing {crossed} on {} names {} buyer(s) and {} seller(s); the record \
                     carries no per-strategy size, so the cross cannot be settled to each book \
                     from the record alone and is refused rather than split by a guess",
                    net_intent.object_id.as_str(),
                    bought.len(),
                    sold.len()
                ),
                now,
            );
            return None;
        }
        // The notional the settlement will move. Judged now, before the
        // record exists, so that a cross the chain says happened can never be
        // one whose cash leg could not be represented.
        if crossed.checked_mul(price).is_none() {
            self.refuse(
                report,
                "internal_cross_price",
                &format!(
                    "crossing {crossed} at {price} on {} has a notional the ledger cannot \
                     represent, so the cross is refused rather than booked without its cash leg",
                    net_intent.object_id.as_str()
                ),
                now,
            );
            return None;
        }

        Some(InternalCross {
            object_id: net_intent.object_id.clone(),
            venue: net_intent.venue.clone(),
            quantity: crossed,
            price,
            bought,
            sold,
        })
    }

    /// Seal a cross into the chain, report it, and let the crossing window
    /// see the net it came from.
    ///
    /// One call for the two records because they must agree: a window that
    /// counted a cross the chain never sealed would refuse later crosses
    /// against a trade that did not happen, and one that missed a sealed
    /// cross would admit the persistent internal market the cap exists to
    /// prevent. Called only once the pass has an outcome, after the venue
    /// call that can fail — see `place_net`.
    ///
    /// The realised ledger is fed here too, from the cross the books took and
    /// only that one, and after the record is sealed — so a refusal naming a
    /// cross leg the cell could not price follows the record it names.
    /// `quote_unit` is the unit the placer states for the listing whose mid
    /// priced the cross.
    fn settle_cross(
        &mut self,
        net_intent: &NetIntent,
        crossed: Option<InternalCross>,
        quote_unit: Option<&str>,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        let quantity = crossed
            .as_ref()
            .map_or(Decimal::ZERO, |cross| cross.quantity);
        // `book_cross` moves both books or neither, and the realised ledger
        // keeps the same rule: a cross whose books did not move is not
        // priced, because its P&L would describe a trade no book holds.
        let settled = match &crossed {
            Some(cross) if self.book_cross(cross, now) => Some(cross.clone()),
            _ => None,
        };
        self.record_cross(crossed, now, report);
        if let Some(cross) = settled {
            self.book_cross_realised(&cross, quote_unit, now);
        }
        self.observe_crossing(net_intent, quantity, now);
    }

    /// Both legs of a settled cross into their owners' realised P&L at the
    /// cross price — the bought strategy as a buy, the sold one as a sell —
    /// each against its own entry.
    ///
    /// A cross conserves the cell's net position and neither strategy's P&L,
    /// and it moves each strategy's lot with no venue fill at all. Fed from
    /// fills alone, a lot a cross opened and a venue fill closed would be
    /// booked as the venue fill *opening* a position: the loss read zero and
    /// the drawdown limit fired late or never. The reverse is the same hole
    /// from the other side — a venue position closed by a cross at a worse
    /// mid realised nothing.
    fn book_cross_realised(
        &mut self,
        cross: &InternalCross,
        quote_unit: Option<&str>,
        now: Timestamp,
    ) {
        for (strategies, lot) in [
            (&cross.bought, cross.quantity),
            (&cross.sold, -cross.quantity),
        ] {
            for strategy in strategies {
                let position =
                    Self::strategy_position_key(strategy, &cross.venue, &cross.object_id);
                self.book_realised(
                    RealisedLeg {
                        owner: strategy.as_str(),
                        position: &position,
                        signed: lot,
                        price: cross.price,
                        unit: quote_unit,
                    },
                    || {
                        format!(
                            "internal cross of {} {} at {} at {}",
                            cross.quantity,
                            cross.object_id.as_str(),
                            cross.venue.as_str(),
                            cross.price
                        )
                    },
                    now,
                );
            }
        }
    }

    /// Move both sides' lots and cash by what the cross record says, and
    /// nothing else.
    ///
    /// The record is the one source: the buyer named in it gains `quantity`
    /// and pays `quantity × price`, the seller named in it loses `quantity`
    /// and receives the same, at the price the chain is about to seal. No
    /// contributor size, reference price or book read enters here — a
    /// settlement worked out a second time from the intents could disagree
    /// with the journal, and the journal is what a reader replays.
    ///
    /// Every arithmetic step is checked. A lot or cash balance that could
    /// not be represented, or a record naming other than one strategy a side
    /// — impossible from `cross_internally`, which refuses both before the
    /// record exists — is a reconciliation break: the chain would hold a
    /// cross the books do not, which is the disagreement `break_on` exists
    /// to stop the cell on. `positions`, the venue-facing aggregate, is left
    /// alone: the two lots sum to zero and the venue saw nothing.
    ///
    /// Returns whether both books moved, which is what `settle_cross` prices.
    fn book_cross(&mut self, cross: &InternalCross, now: Timestamp) -> bool {
        let ([buyer], [seller]) = (cross.bought.as_slice(), cross.sold.as_slice()) else {
            self.break_on(
                format!(
                    "a cross of {} {} at {} was booked naming {} buyer(s) and {} seller(s), and \
                     the ledger cannot settle it to one book a side",
                    cross.quantity,
                    cross.object_id.as_str(),
                    cross.price,
                    cross.bought.len(),
                    cross.sold.len()
                ),
                now,
            );
            return false;
        };
        let Some(notional) = cross.quantity.checked_mul(cross.price) else {
            self.break_on(
                format!(
                    "a cross of {} {} at {} was booked and its notional cannot be represented, \
                     so the cash legs were not moved",
                    cross.quantity,
                    cross.object_id.as_str(),
                    cross.price
                ),
                now,
            );
            return false;
        };
        // Buyer first, then seller; equal and opposite on both legs. Every
        // next balance is worked out before any is written, so a leg that
        // cannot be represented leaves neither book moved. This once wrote
        // leg by leg: a seller-side overflow was found after the buyer's lot
        // and cash were already booked, and "equal and opposite" was true of
        // the record and false of the books it was meant to describe.
        let legs = [
            (buyer.clone(), cross.quantity, -notional),
            (seller.clone(), -cross.quantity, notional),
        ];
        let mut settled = Vec::with_capacity(legs.len());
        for (strategy, lot, cash) in legs {
            let position_key =
                Self::strategy_position_key(&strategy, &cross.venue, &cross.object_id);
            let held = self
                .strategy_positions
                .get(&position_key)
                .copied()
                .unwrap_or(Decimal::ZERO);
            let balance = self
                .strategy_cash
                .get(strategy.as_str())
                .copied()
                .unwrap_or(Decimal::ZERO);
            let (Some(next_held), Some(next_balance)) =
                (held.checked_add(lot), balance.checked_add(cash))
            else {
                self.break_on(
                    format!(
                        "settling a cross of {} {} at {} to {} would overflow its lot or cash \
                         balance, so neither side's book was moved",
                        cross.quantity,
                        cross.object_id.as_str(),
                        cross.price,
                        strategy.as_str()
                    ),
                    now,
                );
                return false;
            };
            settled.push((position_key, strategy, next_held, next_balance));
        }
        for (position_key, strategy, next_held, next_balance) in settled {
            self.strategy_positions.insert(position_key, next_held);
            self.strategy_cash
                .insert(strategy.as_str().to_string(), next_balance);
        }
        true
    }

    /// The instrument key the crossing window is kept by: what `net` groups
    /// on, so one window per net key.
    fn crossing_key(net_intent: &NetIntent) -> String {
        format!(
            "{}/{}/{}",
            net_intent.venue.as_str(),
            net_intent.object_id.as_str(),
            net_intent.representation.as_str()
        )
    }

    /// Whether a sample is inside the configured window at `now`, this pass.
    fn in_crossing_window(&self, sample: &CrossingSample, now: Timestamp) -> bool {
        match self.config.crossing_interval {
            None => false,
            // The last `n` passes, this one included: a sample from pass
            // `p` is in while `p + n > current`.
            Some(CrossingInterval::Passes(passes)) => {
                sample.pass.saturating_add(u64::from(passes)) > self.pass
            }
            Some(CrossingInterval::Span(span)) => sample.at >= now.saturating_sub(span),
        }
    }

    /// What the window has seen for this net's instrument, before this net.
    ///
    /// Samples that have left the window are dropped here, so a history is
    /// as long as its window and no longer. With no interval configured the
    /// history is never written and this is zero, zero, not full.
    fn crossing_window(&mut self, net_intent: &NetIntent, now: Timestamp) -> CrossingWindow {
        let mut window = CrossingWindow::default();
        if self.config.crossing_interval.is_none() {
            return window;
        }
        let key = Self::crossing_key(net_intent);
        let Some(history) = self.crossing_history.get(&key) else {
            return window;
        };
        let live: Vec<CrossingSample> = history
            .iter()
            .filter(|sample| self.in_crossing_window(sample, now))
            .copied()
            .collect();
        if let Some(history) = self.crossing_history.get_mut(&key) {
            history.clear();
            history.extend(live.iter().copied());
        }
        // A history at the bound has had its oldest sample dropped by
        // `observe_crossing`, so what it holds is not the whole window.
        window.full = live.len() >= MAX_CROSSING_WINDOW_SAMPLES;
        for sample in &live {
            // Saturating in the safe direction: a total that cannot be
            // summed reads as the largest representable, so the cap's own
            // checked sum over it overflows and refuses rather than
            // trusting a wrapped number.
            window.gross = window
                .gross
                .checked_add(sample.gross)
                .unwrap_or(Decimal::MAX);
            window.crossed = window
                .crossed
                .checked_add(sample.crossed)
                .unwrap_or(Decimal::MAX);
        }
        window
    }

    /// Record one settled net in its instrument's window.
    ///
    /// Written only when an interval is configured, so the per-net default
    /// allocates nothing. At the bound the oldest sample is dropped rather
    /// than the newest: the newest is the one the next evaluation must see,
    /// and `crossing_window` reports the truncation as `full`.
    fn observe_crossing(&mut self, net_intent: &NetIntent, crossed: Decimal, now: Timestamp) {
        if self.config.crossing_interval.is_none() {
            return;
        }
        let history = self
            .crossing_history
            .entry(Self::crossing_key(net_intent))
            .or_default();
        if history.len() >= MAX_CROSSING_WINDOW_SAMPLES {
            history.pop_front();
        }
        history.push_back(CrossingSample {
            pass: self.pass,
            at: now,
            gross: net_intent.gross_size,
            crossed,
        });
    }

    /// Seal a cross into the hash-chained journal and report it.
    ///
    /// Separate from working the cross out, so that the record is written only
    /// once the pass it belongs to has actually produced its outcome.
    fn record_cross(
        &mut self,
        crossed: Option<InternalCross>,
        now: Timestamp,
        report: &mut WorkReport,
    ) {
        let Some(cross) = crossed else {
            return;
        };
        self.journal.record(
            Decision::CrossedInternally {
                object: cross.object_id.as_str().to_string(),
                venue: cross.venue.as_str().to_string(),
                quantity: cross.quantity.to_string(),
                price: cross.price.to_string(),
                bought: cross
                    .bought
                    .iter()
                    .map(|id| id.as_str().to_string())
                    .collect(),
                sold: cross
                    .sold
                    .iter()
                    .map(|id| id.as_str().to_string())
                    .collect(),
            },
            now,
        );
        self.metrics.internal_cross(&cross.venue);
        report.crosses.push(cross);
    }

    /// Judge one intent against the feasibility gate, refusing and counting
    /// it under the rule that bound.
    ///
    /// The book is read here, at the netting instant, and the gate itself is
    /// a pure function of what it is handed — so the fact judged is the one
    /// the journal can replay. The size resting at the touch is read on the
    /// side the intent *takes*: a buy takes the ask, so it is the ask's size
    /// that bounds it.
    fn admit_feasible(&mut self, intent: &Intent, now: Timestamp, report: &mut WorkReport) -> bool {
        let touch = self
            .liquidity
            .get(&intent.venue, &intent.object_id)
            .and_then(|state| {
                if intent.signed_size.is_positive() {
                    state.best_ask()
                } else {
                    state.best_bid()
                }
            })
            .map(|level| level.size);
        let verdict = feasibility::assess(
            self.config.feasibility.get(intent.venue.as_str()),
            self.feasibility_constraints(),
            intent,
            touch,
        );
        match verdict {
            Ok(()) => true,
            Err(infeasible) => {
                self.refuse(report, infeasible.gate, &infeasible.reason, now);
                // The one refusal that is about a venue carries it, keyed
                // on the entry `refuse` just pushed, so the centre's window
                // can say where the lot gate fired and not only that it did.
                report
                    .feasibility_venues
                    .push((report.refusals.len() - 1, intent.venue.clone()));
                false
            }
        }
    }

    /// Item 11 of the applied policy payload, if the centre has produced it.
    ///
    /// Read whatever its freshness: a venue's minimum order and tick change
    /// on the order of months, the slot's own time-to-live is a day, and a
    /// constraint that has gone stale is still the last thing the centre
    /// knew rather than nothing. The degradation table already narrows the
    /// cell's sizing on the slot's staleness; refusing to read the slot as
    /// well would be a second control on the same fact with a different
    /// threshold.
    /// ADR 0080's slot as the applied payload carries it, if the applied
    /// payload carries one. Read from the payload `apply_policy` swapped in,
    /// so a payload refused there — replayed, re-addressed, unverified — is
    /// never read here.
    pub fn dispositions(&self) -> Option<&Dispositions> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().dispositions.value())
    }

    /// The feasibility constraints the applied payload carries, as served:
    /// whatever their freshness, because a stale minimum order or tick is
    /// still the last the centre stated and refusing below it is the safe
    /// direction; absent reads as none (R12-RES-8026, `SlotReading::AsServed`).
    pub fn feasibility_constraints(
        &self,
    ) -> Option<&qip_contracts::policy::FeasibilityConstraints> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().feasibility_constraints.value())
    }

    /// The model manifest the applied payload carries, as served: a stale
    /// manifest is still the last set the centre signed, so a strategy whose
    /// model is outside it is refused whatever its age; absent reads as none,
    /// and a strategy carrying a model is then refused outright
    /// (`check_models_promoted`; R12-RES-8026, `SlotReading::AsServed`).
    pub fn trained_models(&self) -> Option<&qip_contracts::policy::ModelManifest> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().trained_models.value())
    }

    /// The grant manifest the applied payload carries, as served: the region
    /// share is re-derived from the grants it lists whatever its age; absent,
    /// no share is derived (`derive_region_share`; R12-RES-8026,
    /// `SlotReading::AsServed`).
    pub fn capital_grants(&self) -> Option<&qip_contracts::policy::GrantManifest> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().capital_grants.value())
    }

    /// The adversary profiles the applied payload carries, as served: charted
    /// whatever their age, and read by nothing that decides
    /// (`adversary_posture`; R12-RES-8026, `SlotReading::AsServed`).
    pub fn adversary_profiles(&self) -> Option<&qip_contracts::policy::AdversaryProfiles> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().adversary_profiles.value())
    }

    /// The build set the applied payload carries, as served: a cell whose
    /// build is outside it halts whatever the set's age; absent, nothing is
    /// excluded (`deployment_halted`; R12-RES-8026, `SlotReading::AsServed`).
    pub fn acceptable_builds(&self) -> Option<&qip_contracts::policy::BuildSet> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().acceptable_builds.value())
    }

    /// The credential schedule the applied payload carries, as served: a venue
    /// inside its lead halts the cell whatever the schedule's age, and an
    /// absent schedule halts nothing (`credential_halted`; ADR 0155 section
    /// 15, `SlotReading::AsServed`).
    pub fn venue_credentials(&self) -> Option<&qip_contracts::policy::CredentialSchedule> {
        self.policy
            .as_ref()
            .and_then(|policy| policy.payload().venue_credentials.value())
    }

    /// The books the applied policy assigns this cell (ADR 0136), only while
    /// the slot is fresh: a stale assignment is one the centre may since have
    /// given to another cell, so it reads as none and the cell may only
    /// reduce (`FreshOnly`, as the degradation envelope's row states).
    pub fn books(&self, now: Timestamp) -> Option<&qip_contracts::policy::BookOwnership> {
        let policy = self.policy.as_ref()?;
        if policy
            .payload()
            .freshness(qip_contracts::policy::PolicyItem::Books, now)
            != qip_contracts::degradation::Freshness::Fresh
        {
            return None;
        }
        policy.payload().books.value()
    }

    /// The venue a signal on `object` is reasoned at, chosen before the
    /// intent exists (ADR 0078).
    ///
    /// This is §27.2's consolidation: every strategy's signal on one
    /// instrument in one pass resolves here to the same venue, lands on the
    /// same netting key and becomes one order. "Best" is the tightest quoted
    /// top-of-book spread among the configured venues whose book is usable
    /// at this instant — present, not stale, accepting orders, serving a mid
    /// — compared in `Decimal`, ties broken by `VenueId` order rather than
    /// configured order so two cells configured in different orders choose
    /// alike. The choice is journaled with every candidate and the spread it
    /// was compared on, so the pick is reproducible from the chain alone.
    /// The spread is the one cost the cell measures itself on every pass;
    /// a fee floor from policy slot 11 may join later and may never override
    /// a staleness refusal. Nothing here calls the centre (ADR 0008).
    ///
    /// **When no book is usable, the first venue holding any book at all is
    /// returned rather than `None`, and no choice is journaled.** That is
    /// not a substitution: the gates in `intent_for` then refuse it under
    /// the specific reason — `stale_book`, `venue_status`, `pricing` — which
    /// an operator can act on, where a `venue_selection` refusal would say
    /// only that nothing was chosen. `None`, and that refusal, is for a cell
    /// holding no book for the instrument at any venue it may reach.
    fn venue_for(&mut self, object: &ObjectId, now: Timestamp) -> Option<VenueId> {
        // A `BTreeMap` because the candidate order reaches the journal and
        // decides the tie-break.
        let mut candidates: BTreeMap<VenueId, Decimal> = BTreeMap::new();
        let mut fallback: Option<VenueId> = None;
        for venue in &self.config.venues {
            let Some(state) = self.liquidity.get(venue, object) else {
                continue;
            };
            if state.status() == VenueStatus::Unreachable {
                continue;
            }
            if fallback.is_none() {
                fallback = Some(venue.clone());
            }
            if state.is_stale() || !state.status().accepts_orders() || state.mid().is_none() {
                continue;
            }
            // A silent or quarantined venue is not a candidate, so flow goes
            // to a venue the cell can still see and that still takes orders.
            // It stays the fallback: with nowhere else to go, `route_for`
            // refuses under the gate that says which of the two it was.
            if self.venue_withheld(venue, now).is_some() {
                continue;
            }
            let Some(spread) = state.spread() else {
                continue;
            };
            candidates.insert(venue.clone(), spread);
        }
        let chosen = candidates
            .iter()
            .min_by(|(venue_a, spread_a), (venue_b, spread_b)| {
                spread_a.cmp(spread_b).then(venue_a.cmp(venue_b))
            })
            .map(|(venue, _)| venue.clone());
        let Some(chosen) = chosen else {
            return fallback;
        };
        self.journal.record(
            Decision::VenueChosen {
                object: object.as_str().to_string(),
                venue: chosen.as_str().to_string(),
                candidates: candidates
                    .iter()
                    .map(|(venue, spread)| (venue.as_str().to_string(), spread.to_string()))
                    .collect(),
            },
            now,
        );
        Some(chosen)
    }

    /// Take the region hold for an admitted size, or refuse it.
    ///
    /// Returns `false` when the caller must abandon what it was building.
    /// The hold is taken *before* the `Intent` exists, which is what makes
    /// this a reservation rather than a check: there is no way to learn the
    /// allocation covers this notional without simultaneously holding it, so
    /// a second strategy in the same pass cannot also pass against it. §28
    /// puts strategy-level limits before netting for the same reason the
    /// envelope check is here — a strategy that has exhausted the region's
    /// budget must not contribute to a net at all.
    ///
    /// Refused whole, never reduced. `CapitalAdmission::Reduced` narrows an order
    /// to what one strategy's envelope has left; a region allocation short of
    /// what a strategy asked for is a different fact — the capital is
    /// somewhere else — and trimming would spend a remainder the centre may
    /// have promised elsewhere.
    fn hold_region_capital(
        &mut self,
        id: String,
        notional: Decimal,
        now: Timestamp,
        report: &mut WorkReport,
    ) -> bool {
        let pass = self.pass;
        // The borrow ends with the match, so the refusal path below can take
        // `&mut self` to journal why it refused.
        let outcome = match self.region_allocation.as_ref() {
            None => return true,
            Some(allocation) => allocation.reserve(&self.config.cell_id, id, notional, pass),
        };
        match outcome {
            Ok(()) => true,
            Err(error) => {
                self.refuse(report, "region_reservation", error.message(), now);
                false
            }
        }
    }

    /// Give back one strategy's region hold, because its intent is not
    /// becoming an order.
    fn release_region_hold_for(&mut self, strategy: &str) {
        let pass = self.pass;
        if let Some(allocation) = self.region_allocation.as_ref() {
            // The amount returns to the free balance inside the ledger; this
            // path has nothing to charge it against.
            let _ = allocation.release(&self.config.cell_id, &region_hold_id(pass, strategy));
        }
    }

    /// Give back the holds a net's contributors took.
    ///
    /// Called on every path in [`Self::place_net`] that returns without
    /// sending. A contributor whose hold is already gone is passed over: the
    /// only things that remove a hold mid-pass are this and the commit below,
    /// and both are terminal for the net.
    fn release_region_holds(&mut self, contributors: &[Contributor]) {
        for contributor in contributors {
            self.release_region_hold_for(contributor.strategy.as_str());
        }
    }

    /// Turn a net's holds into spend, and say how much that was.
    ///
    /// The whole hold is committed, not the contributor's share of the sent
    /// order. A strategy whose intent partly cancelled inside the net
    /// therefore spends slightly more of the region's budget than reached the
    /// venue. That is the conservative direction, and it is what putting the
    /// bound before netting buys: the alternative gives a strategy that
    /// offset against another its budget back to bid for again in the same
    /// pass.
    ///
    /// The sum is kept on the order so that an expiry with nothing filled
    /// returns exactly this and nothing recomputed.
    fn commit_region_holds(&mut self, contributors: &[Contributor]) -> Decimal {
        let pass = self.pass;
        let mut committed = Decimal::ZERO;
        if let Some(allocation) = self.region_allocation.as_ref() {
            for contributor in contributors {
                // `None` is unreachable here: the key is derived from the same
                // (pass, strategy) that took the hold, and the only thing that
                // could remove it in between is the sweep, which runs at the
                // top of a pass and cannot run inside one.
                if let Some(amount) = allocation.commit(
                    &self.config.cell_id,
                    &region_hold_id(pass, contributor.strategy.as_str()),
                ) {
                    committed += amount;
                }
            }
        }
        committed
    }

    /// Give back a cycle's region hold, because the cycle is not going out.
    fn release_cycle_hold(&mut self, cycle_id: &str) {
        let pass = self.pass;
        if let Some(allocation) = self.region_allocation.as_ref() {
            let _ = allocation.release(
                &self.config.cell_id,
                &region_hold_id_for_cycle(pass, cycle_id),
            );
        }
    }

    /// Turn a cycle's region hold into spend, and say how much that was.
    ///
    /// The amount is returned rather than discarded because a cycle that
    /// rests a leg commits here and may still be abandoned without ever
    /// becoming a position — and the capital it gets back then must be
    /// exactly what it spent, not a figure recomputed from the legs. The same
    /// reason `Working::region_committed` keeps a net's commit on the order.
    fn commit_cycle_hold(&mut self, cycle_id: &str) -> Decimal {
        let pass = self.pass;
        let mut committed = Decimal::ZERO;
        if let Some(allocation) = self.region_allocation.as_ref()
            && let Some(amount) = allocation.commit(
                &self.config.cell_id,
                &region_hold_id_for_cycle(pass, cycle_id),
            )
        {
            committed = amount;
        }
        committed
    }

    fn refuse(&mut self, report: &mut WorkReport, gate: &str, reason: &str, now: Timestamp) {
        // Every gate a *pass* can refuse at funnels through here, so one
        // recording site covers all of them. `gate` is a string literal at
        // each call, and that is what bounds this series' cardinality. The
        // refusals that journal directly — a replayed halt, a release that
        // predates its barrier, a net that cancelled to zero, and a fill or
        // cross leg the realised ledger could not price (`book_realised`) —
        // are not pass-time gates and are deliberately not counted here: the
        // first two are control-plane events with no "why was the cell
        // quiet" reading, the third is counted as a cancellation, and the
        // fourth is counted by the `capital` refusals its latch causes on
        // every pass after it.
        self.metrics.refusal(gate);
        report.refusals.push((gate.to_string(), reason.to_string()));
        self.journal.record(
            Decision::Refused {
                gate: gate.to_string(),
                reason: reason.to_string(),
            },
            now,
        );
    }

    /// Refuse an intent the cell had fully reasoned — instrument, venue,
    /// side, size and price all known — and keep that proposal on the
    /// refusal, so the centre can price what declining it cost
    /// (R12-MODEL-7210, ADR 0448).
    ///
    /// Until this existed only a whole arbitrage cycle carried what it would
    /// have sent; a directional signal refused at the capital envelope, the
    /// drawdown stop, the hedge target, the exposure or authority bounds,
    /// observation autonomy or the net-edge gate reached the centre as a
    /// gate and a sentence, so the LEARN stage scored every veto the desk
    /// made and none a cell made. A loop that learns only from what it was
    /// allowed to do is biased toward its own gates. The leg is what was
    /// proposed, never an order; it goes into the same side table
    /// `admit_cycle` writes, keyed by this refusal's index, so the join in
    /// [`Self::state_delta`] attaches it to this refusal and no other.
    fn refuse_proposed(
        &mut self,
        report: &mut WorkReport,
        gate: &str,
        reason: &str,
        now: Timestamp,
        leg: RefusedLeg,
    ) {
        let index = report.refusals.len();
        self.refuse(report, gate, reason, now);
        report.refused_legs.push((index, vec![leg]));
    }

    /// Book one position change into its owner's realised P&L, and write the
    /// owner's `realised_loss` from the result.
    ///
    /// A change the ledger cannot price is journaled as a `capital` refusal
    /// naming it and latches its owner. Journaled directly rather than
    /// through [`Self::refuse`]: this runs wherever a fill is confirmed,
    /// including outside a pass, so there is no report to carry it and it is
    /// not a pass gate for the refusal series to count. The refusals the
    /// latch then causes are pass gates, and are counted there.
    fn book_realised(
        &mut self,
        leg: RealisedLeg<'_>,
        describe: impl FnOnce() -> String,
        now: Timestamp,
    ) {
        if let Booking::Unpriced(why) = self.realised.book(leg, now) {
            let described = describe();
            let clear = clear_for(leg.owner, self.is_desk(leg.owner), now);
            self.journal.record(
                Decision::Refused {
                    gate: "capital".to_string(),
                    reason: format!(
                        "the {described} could not be priced into {owner}'s realised loss: \
                         {why}. It books nothing, and nothing more is committed for {owner} \
                         {clear}",
                        owner = leg.owner
                    ),
                },
                now,
            );
            self.realised.latch(
                leg.owner,
                Unpriced {
                    leg: described,
                    why,
                    at: now,
                },
            );
        }
        self.write_realised_loss(leg.owner);
    }

    /// Write `owner`'s realised loss where its envelope reads it: the
    /// deployed strategy's `Utilisation`, or the desk's.
    ///
    /// The ledger is the one source and this is its projection — every
    /// booking and every redeploy ends here — so the figure `admit` reads, the
    /// figure the state delta reports and the figure the ledger holds are one
    /// number and cannot disagree.
    fn write_realised_loss(&mut self, owner: &str) {
        let loss = self.realised.realised_loss(owner);
        if let Some(deployed) = self.deployed.get_mut(owner) {
            deployed.utilisation.realised_loss = loss;
        }
        if let Some(desk) = self.desk.as_mut().map(|installed| &mut installed.desk)
            && desk.strategy().as_str() == owner
        {
            desk.utilisation_mut().realised_loss = loss;
        }
    }

    /// Whether `owner` is the installed arbitrage desk, whose one clear is a
    /// renewal: it cannot be installed a second time, so "redeployed" names
    /// a remedy a desk can never receive.
    fn is_desk(&self, owner: &str) -> bool {
        self.desk
            .as_ref()
            .is_some_and(|installed| installed.desk.strategy().as_str() == owner)
    }

    // --- the mesh seam ------------------------------------------------------

    /// Describe this cell to the central plane.
    ///
    /// Assembled from what the cell already holds rather than accumulated as it
    /// goes, so a delta is a *view* and building one twice with the same report
    /// produces the same value. That matters because the transport underneath
    /// is at-least-once: a delta that is rebuilt and re-sent after a failed
    /// attempt has to be the same fact, not a second one.
    ///
    /// `cell`, `region` and `sequence` are filled in by
    /// [`crate::mesh::CellUplink::publish`], which owns the stream's numbering.
    /// A cell that numbered its own deltas would eventually skip one, and the
    /// centre cannot tell a skipped sequence from a lost delta.
    pub fn state_delta(&self, report: &WorkReport, at: Timestamp) -> CellStateDelta {
        let mut delta = CellStateDelta {
            cell: self.config.cell_id.clone(),
            region: self.config.region.clone(),
            sequence: 0,
            at,
            halted: self.is_halted(),
            utilisation: self
                .deployed
                .values()
                .map(|deployed| StrategyUtilisation {
                    strategy: deployed.envelope.strategy().clone(),
                    utilisation: deployed.utilisation.clone(),
                    envelope_expires_at: deployed.envelope.expires_at(),
                })
                // The desk spends an envelope too, and the centre that issued
                // it hears how much the same way.
                .chain(
                    self.desk
                        .as_ref()
                        .map(|installed| &installed.desk)
                        .map(|desk| StrategyUtilisation {
                            strategy: desk.strategy().clone(),
                            utilisation: desk.utilisation().clone(),
                            envelope_expires_at: desk.envelope().expires_at(),
                        }),
                )
                .collect(),
            orders: report
                .orders
                .iter()
                .map(|order| DeltaOrder {
                    order_id: order.order_id.clone(),
                    strategy: order.strategy.clone(),
                    object_id: order.object_id.clone(),
                    venue: order.venue.clone(),
                    side: order.side,
                    quantity: order.quantity,
                    price: order.price,
                    simulated: order.simulated,
                    contributors: order.contributors.clone(),
                })
                .collect(),
            // From the fills the venue reported this pass and nothing else.
            // The list above is what was sent; deriving a fill from it is the
            // reading that charged the centre for resting orders.
            fills: report
                .fills
                .iter()
                .map(|fill| qip_contracts::wire::FillRecord {
                    order_id: fill.order_id.clone(),
                    object_id: fill.object_id.clone(),
                    venue: fill.venue.clone(),
                    side: fill.side,
                    quantity: fill.quantity,
                    price: fill.price,
                    simulated: fill.simulated,
                    at: fill.at,
                    shares: fill
                        .shares
                        .iter()
                        .map(|(strategy, quantity)| qip_contracts::wire::FillShare {
                            strategy: strategy.clone(),
                            quantity: *quantity,
                        })
                        .collect(),
                })
                .collect(),
            // Set by `bound_refusals` below, like the other two counters.
            fills_omitted: 0,
            refusals: report
                .refusals
                .iter()
                .enumerate()
                .map(|(index, (gate, reason))| DeltaRefusal {
                    gate: gate.clone(),
                    reason: reason.clone(),
                    // Joined by the index `admit_feasible` recorded, so a
                    // feasibility refusal carries its venue and nothing
                    // else does.
                    venue: report
                        .feasibility_venues
                        .iter()
                        .find(|(at, _)| *at == index)
                        .map(|(_, venue)| venue.as_str().to_string()),
                    legs: report
                        .refused_legs
                        .iter()
                        .find(|(at, _)| *at == index)
                        .map(|(_, legs)| legs.clone())
                        .unwrap_or_default(),
                })
                .collect(),
            // Set by `bound_refusals` below; the caller does not get to claim
            // a truncation that did not happen.
            refusals_omitted: 0,
            reconciliation_breaks: self.breaks.clone(),
            reconciliation_breaks_omitted: self.breaks_omitted,
            crosses: report
                .crosses
                .iter()
                .map(|cross| qip_contracts::wire::CrossRecord {
                    object_id: cross.object_id.clone(),
                    venue: cross.venue.clone(),
                    quantity: cross.quantity,
                    price: cross.price,
                    bought: cross.bought.clone(),
                    sold: cross.sold.clone(),
                })
                .collect(),
            // Set by `bound_refusals` below, like the refusal counter: the
            // caller does not get to claim a truncation that did not happen.
            crosses_omitted: 0,
            // The ring as it stands, oldest first; `bound_refusals` keeps the
            // newest that fit and counts the rest (ADR 0207).
            episodes: self.episodes.clone(),
            episodes_omitted: 0,
            // The book as the venue's confirmed fills built it (ADR 0208):
            // every non-zero signed quantity, in the map's own venue-then-
            // instrument order. A key the cell cannot read back into a venue
            // and an instrument is counted as omitted rather than guessed.
            positions: self
                .positions
                .iter()
                .filter(|(_, quantity)| !quantity.is_zero())
                .filter_map(|(key, quantity)| {
                    let (venue, object) = key.split_once('/')?;
                    Some(qip_contracts::wire::AdvisoryPosition {
                        object_id: ObjectId::from_string(object),
                        venue: VenueId::new(venue),
                        quantity: *quantity,
                    })
                })
                .collect(),
            positions_omitted: u32::try_from(
                self.positions
                    .iter()
                    .filter(|(key, quantity)| !quantity.is_zero() && !key.contains('/'))
                    .count(),
            )
            .unwrap_or(u32::MAX),
            positions_as_of: self
                .journal
                .entries()
                .last()
                .map_or(0, |entry| entry.sequence),
        };
        delta.bound_refusals();
        delta
    }

    /// Install a capital envelope the centre issued for a strategy already
    /// deployed here.
    ///
    /// Takes the verified type, so there is no path from a frame off the wire
    /// to a live grant that does not go through
    /// [`crate::VerifiedEnvelope::verify`]. Arriving over the mesh buys an
    /// envelope nothing; this signature is what says so.
    ///
    /// Three things this deliberately does not do:
    ///
    /// * **It does not deploy.** A grant names a strategy; it does not carry
    ///   the compiled strategy or the program its plan indexes into, and a cell
    ///   that started running something because capital arrived for it would be
    ///   promoting its own strategy — the thing ADR 0008 says a cell never
    ///   does. An envelope for a strategy that is not deployed is refused.
    /// * **It does not reset what was committed.** What a strategy has
    ///   committed is measured against positions that are still open, and a
    ///   renewal that zeroed it would hand the strategy its whole gross limit
    ///   again while the previous commitment was still live. Carrying it
    ///   across is the conservative direction, and it is the one that is
    ///   right.
    /// * **It does not widen anything by itself.** The new envelope replaces
    ///   the old one entirely — wider or narrower — because that is what the
    ///   centre signed. A cell that merged the two would be constructing a
    ///   grant nobody approved.
    ///
    /// One thing it does clear, and only under a grant issued after it: the
    /// owner's realised loss and any latch on a fill the cell could not price
    /// (`RealisedLedger::redeployed`, the rule `install` applies). A grant
    /// signed after the loss is a decision somebody made knowing the loss
    /// could exist; one signed before it cannot have been, so a renewal under
    /// an older grant clears nothing. This is the clear an owner actually
    /// receives while the process runs: the node routes every fresh grant for
    /// an installed desk or a deployed strategy here, and a desk cannot be
    /// installed twice. Without it a stopped desk stayed stopped until a
    /// restart — and a restart forgets every owner's loss, so the only remedy
    /// left to an operator was the one that fails open.
    pub fn renew_capital(&mut self, envelope: VerifiedEnvelope, now: Timestamp) -> Result<()> {
        // `verify` has already checked the cell, and this checks it again
        // against the cell's own identity rather than against the string a
        // caller passed to the verifier. The two are the same today; a
        // downlink misconfigured with another cell's name is the case where
        // they would not be, and that is exactly the case worth catching.
        if envelope.cell() != self.config.cell_id {
            return Err(Error::denied(format!(
                "an envelope for cell {} cannot renew capital at {}",
                envelope.cell(),
                self.config.cell_id
            )));
        }
        let key = envelope.strategy().as_str().to_string();
        let approver = envelope.approver().to_string();
        let expires_at = envelope.expires_at();
        let is_desk = self.is_desk(&key);
        if !is_desk && !self.deployed.contains_key(&key) {
            return Err(Error::not_found(format!(
                "no strategy {key} is deployed at this cell, so there is nothing for the grant to \
                 fund; a cell does not deploy a strategy because capital arrived for it"
            )));
        }
        // Asked of the grant's own window, as `install` asks it: the envelope
        // states no issue instant a cell can read, and an instant before its
        // expiry at which it is not live is an instant before it was granted.
        self.realised.redeployed(&key, |at| {
            at < envelope.expires_at() && !envelope.is_live(at)
        });
        if is_desk {
            // The desk is renewed by the same rules as a strategy: the grant
            // replaces the old one whole and what it committed carries across.
            if let Some(installed) = self.desk.as_mut() {
                installed.desk.replace_envelope(envelope);
            }
            self.write_realised_loss(&key);
            self.journal.record(
                Decision::CapitalRenewed {
                    strategy: key,
                    approver,
                    expires_at,
                },
                now,
            );
            return Ok(());
        }
        if let Some(deployed) = self.deployed.get_mut(&key) {
            deployed.envelope = envelope;
        }
        self.write_realised_loss(&key);
        self.journal.record(
            Decision::CapitalRenewed {
                strategy: key,
                approver,
                expires_at,
            },
            now,
        );
        // The grant under this name has a new signature. If the applied
        // manifest names it the share widens to what the centre already
        // checked; if it names only the old one the share narrows, until
        // the next payload names the renewal. Either way the sum is of
        // grants the centre signed, never of a number the cell chose.
        self.rederive_region_share(now);
        Ok(())
    }

    /// Reconciliation breaks this cell has recorded, oldest first.
    /// What each venue's message budget holds, in venue order (§29.2).
    ///
    /// The idle reading is the point: a cell that has sent nothing reports
    /// a full bucket, an unnarrowed monitor and zero messages, which is a
    /// different state from a cell that has spent its rate limit and a
    /// different state again from one with no venue at all.
    pub fn quote_budget(&self) -> Vec<crate::quoting::VenueBudgetState> {
        self.budget.summary()
    }

    /// The message limits in force at `venue` — its own where the
    /// configuration stated them, the cell's fallback otherwise — or `None`
    /// for a venue this cell holds no budget for (EXEC-004).
    ///
    /// Read from the budget the cell spends rather than from the
    /// configuration it was built from, so what a composition root reports
    /// as a venue's limit is the figure that will refuse.
    pub fn quote_limits_at(&self, venue: &VenueId) -> Option<RateLimits> {
        self.budget.limits_at(venue.as_str())
    }

    /// How depleted `venue`'s message budget is (§29.2's threshold
    /// adaptation).
    ///
    /// The requoter asks this before it asks whether an order is stale, and
    /// widens the threshold it judges staleness on by
    /// [`Depletion::widen_ticks`] and [`Depletion::widen_bps`]. The failure
    /// that motivates it is the one the whole budget exists for, arriving by
    /// a different door: quote traffic dominates order traffic, so a session
    /// is far likelier to be cut off by its repricing than by its sending,
    /// and a cell that repriced at the same threshold all the way down to an
    /// empty bucket would spend its last messages on whichever instrument
    /// ticked first and have none left for the orders that had moved
    /// furthest — nor for the mass cancel.
    ///
    /// Unwidened while the budget is [`Depletion::Ample`], which is what
    /// makes this an adaptation rather than a new limit: a cell with a full
    /// bucket reprices exactly as it did before this existed.
    pub fn quote_depletion(&self, venue: &str) -> Depletion {
        self.budget.depletion(venue)
    }

    /// Whether `venue`'s budget could fund a whole requote at `now`.
    ///
    /// Spends nothing. Asked before the repricer is consulted so that the
    /// repricer's own throttle budgets — which count instructions sent —
    /// are never spent on an instruction the venue session could not carry.
    ///
    /// Not fundable at all while the journal spool is exhausted (red-team
    /// M16). A requote is a cancel and a *new* order, and requotes run
    /// before [`Cell::work`], so a halt checked only in `work` never saw
    /// them: an exhausted cell would go on replacing resting orders with no
    /// record of the replacements. Answering `false` here means the order is
    /// not replaced; the mass cancel [`Cell::withdraw_expired`] runs on a
    /// halted cell withdraws it.
    pub fn requote_fundable(&mut self, venue: &VenueId, now: Timestamp) -> bool {
        if self.journal_exhausted() {
            return false;
        }
        self.budget.requote_fundable(venue, now)
    }

    /// Spend a requote's two messages at `venue`, both or neither.
    ///
    /// This is the seam that makes the §29.2 budget able to fire at all for
    /// the traffic it was written about. Until it existed the node's
    /// requoter sent its cancel and its replacement straight at the venue
    /// gateway, so every requote was two messages the budget never saw: the
    /// cell believed in headroom it had already spent, and the disconnect
    /// the budget exists to pre-empt would have arrived with the bucket
    /// reading full.
    ///
    /// A refusal is recorded on [`GATE_QUOTE_BUDGET`] here rather than
    /// pushed onto a [`WorkReport`], because a requote happens outside
    /// [`Cell::work`] and there is no report to push onto — the same reason
    /// [`Cell::send`] records directly.
    ///
    /// Refused while the journal spool is exhausted, for the reason
    /// [`Self::requote_fundable`] answers `false`: this is the spend a
    /// caller that skipped the peek would reach, and the peek alone is not
    /// the guarantee. Journaled under [`GATE_JOURNAL_PRESSURE`] and spends
    /// nothing.
    pub fn spend_requote(&mut self, venue: &VenueId, now: Timestamp) -> Admission {
        if self.journal_exhausted() {
            let reason = format!(
                "the journal spool is exhausted; a requote at {} would place a new order the \
                 cell cannot record, so the order is withdrawn and not replaced",
                venue.as_str()
            );
            self.journal.record(
                Decision::Refused {
                    gate: GATE_JOURNAL_PRESSURE.to_string(),
                    reason: reason.clone(),
                },
                now,
            );
            return Admission::Refused { reason };
        }
        let admission = self.budget.admit_requote(venue, now);
        if !admission.is_admitted() {
            self.metrics.refusal(GATE_QUOTE_BUDGET);
        }
        admission
    }

    /// Seal a requote's first half: the venue acknowledged withdrawing the
    /// order the cell holds as `order_id`.
    ///
    /// A requote happens beneath the cell's placer seam, and until this
    /// existed it left nothing in the chain: the cancel, its
    /// acknowledgement and the replacement were a line on stderr and a
    /// counter. The withdrawal is recorded on its own, before anything is
    /// known about a replacement, because the case that most needs a record
    /// is the one where none follows — an order the cell still holds open
    /// that no venue holds at all.
    pub fn record_requote_withdrawal(
        &mut self,
        order_id: &str,
        venue: &VenueId,
        withdrawn: &str,
        acknowledged: Decimal,
        now: Timestamp,
    ) {
        self.journal.record(
            Decision::RequoteWithdrawn {
                order_id: order_id.to_string(),
                venue: venue.as_str().to_string(),
                withdrawn: withdrawn.to_string(),
                acknowledged: acknowledged.to_string(),
            },
            now,
        );
    }

    /// Whether a requote from `from` to `to` moved an order on `side` away
    /// from the touch, judged against the cell's own book (ADR 0285
    /// decision 4). A buy (an order on the ask, in this cell's convention)
    /// rests against the best bid and a sell against the best ask; a
    /// requote is away when it made the order less aggressive and left it
    /// strictly behind that touch. One that stayed or moved closer, or that
    /// the cell has no usable book to judge, is not.
    fn requote_moved_away(
        &self,
        venue: &VenueId,
        object_id: &ObjectId,
        side: BookSide,
        from: Decimal,
        to: Decimal,
    ) -> bool {
        let Some(book) = self.liquidity.get(venue, object_id) else {
            return false;
        };
        match side {
            BookSide::Ask => book
                .best_bid()
                .is_some_and(|touch| to < from && to < touch.price),
            BookSide::Bid => book
                .best_ask()
                .is_some_and(|touch| to > from && to > touch.price),
        }
    }

    /// Seal a requote's second half, and move the open order to where it
    /// now rests.
    ///
    /// The venue accepted `quantity` at `price` under `replacement`. The
    /// cell keeps its one id for the intention; what changes is the limit,
    /// which [`OpenOrder::price`] reports from here on. Left at the limit
    /// the order was first sent with, the cell's own account of its resting
    /// orders named a price nothing rested at, and whatever ranked them by
    /// how far behind the touch they were ranked a just-replaced order as
    /// the furthest behind.
    pub fn record_replacement(
        &mut self,
        order_id: &str,
        venue: &VenueId,
        replacement: &str,
        quantity: Decimal,
        price: Decimal,
        now: Timestamp,
    ) {
        // A requote is a withdrawal and a placement on the same side of the
        // same book (R12-GOV-6126): counted in the conduct window the pass
        // and `admit_replacement` read, the withdrawal as unfilled when
        // nothing of the order had traded. Until this was counted, repeated
        // cancel-and-replace was invisible to that window.
        if let Some(working) = self.working.get(order_id) {
            let order = &working.order;
            let (object_id, side) = (order.object_id.clone(), order.side);
            if order.filled.is_zero() {
                self.conduct
                    .cancelled_unfilled(venue, &object_id, side, now);
                // ADR 0285: the requote also counts toward the layering arm,
                // as away from the touch only when it moved the order further
                // behind the touch it rests against.
                let away = self.requote_moved_away(venue, &object_id, side, order.price, price);
                self.conduct.requoted(venue, &object_id, side, away, now);
            }
            self.conduct.placed(venue, &object_id, side, now);
        }
        if let Some(working) = self.working.get_mut(order_id) {
            working.order.price = price;
        }
        self.journal.record(
            Decision::OrderReplaced {
                order_id: order_id.to_string(),
                venue: venue.as_str().to_string(),
                replacement: replacement.to_string(),
                quantity: quantity.to_string(),
                price: price.to_string(),
            },
            now,
        );
    }

    /// What each venue's fill-time history holds, in venue order (§32.1).
    pub fn fill_times(&self) -> Vec<crate::dispersion::VenueFillTimeState> {
        self.fill_times.summary()
    }

    pub fn reconciliation_breaks(&self) -> &[String] {
        &self.breaks
    }

    // --- reconciliation and the mirror --------------------------------------

    /// Absorb a fill from the independent drop-copy channel.
    pub fn observe_drop_copy(&mut self, fill: DropCopyFill) {
        self.dropcopy.observe(fill);
    }

    /// Compare the two records and halt on any disagreement.
    ///
    /// The cell's side is its *confirmed* fills — what the order-entry
    /// channel reported — never what it sent. An order resting unfilled is
    /// on neither side and is not a break; a fill on either side alone is.
    /// A clean comparison settles every closed order, which is what keeps
    /// both records bounded by the orders still working.
    pub fn reconcile(&mut self, now: Timestamp) -> Vec<Discrepancy> {
        let fills: Vec<CellFill> = self
            .confirmed
            .iter()
            .map(|fill| CellFill {
                order_id: fill.order_id.clone(),
                venue: fill.venue.clone(),
                quantity: fill.quantity,
                price: fill.price,
            })
            .collect();
        let breaks = self.dropcopy.reconcile(&fills);
        for discrepancy in &breaks {
            self.break_on(discrepancy.describe(), now);
        }
        if breaks.is_empty() {
            self.settle();
        }
        breaks
    }

    /// Ship the journal to durable storage.
    ///
    /// The only call in the cell that may block, and deliberately outside both
    /// [`Cell::on_bytes`] and [`Cell::work`].
    pub fn flush(&mut self, mirror: &mut dyn Mirror, now: Timestamp) -> Result<usize> {
        let watermarks = self
            .sequencer
            .watermarks()
            .into_iter()
            .map(|mark| (mark.stream, mark.position))
            .collect();
        crate::journal::ship(
            &mut self.journal,
            mirror,
            &self.config.cell_id,
            watermarks,
            now,
        )
    }
}

/// What the polled halt flag read as, on one poll (§46.2's second wire).
///
/// Built from the flag's bytes by [`Self::from_content`] and from the
/// failure to obtain them by the node, which is the only thing that touches
/// the file. The cell never reads a path: it is handed the reading, so the
/// same seam is driven by a test with no file at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolledHalt {
    /// No flag exists. Not halted: the deployment shape is a file the
    /// operator creates to halt and removes to release, and a node whose
    /// operator has never written one is running. A *missing mount* is not
    /// this — see [`crate::cell::PolledHalt::Unreadable`].
    Absent,
    /// The flag exists and reads `released`. Not halted: the managed-store
    /// shape keeps a key that always exists, and this is its off state.
    Released,
    /// The flag is engaged, with the reason it carried.
    Engaged(String),
    /// The flag could not be read or could not be understood: a permission
    /// error, a missing directory, more bytes than a flag may hold, bytes
    /// that are not text, or text that is neither word. Halted, because a
    /// wire whose state is unknown is a wire that has failed, and a kill
    /// switch fails engaged.
    Unreadable(String),
}

impl PolledHalt {
    /// The most bytes a flag may hold. A flag is a word and a short reason;
    /// a file larger than this is not the flag, whatever put it there.
    pub const MAX_CONTENT_BYTES: usize = 256;

    /// Read the flag's bytes.
    ///
    /// Two words are understood: `released`, and `engaged` optionally
    /// followed by a colon and a reason. An empty file is engaged — its
    /// presence is the signal in the file-per-halt shape. Anything else
    /// halts as unreadable; the content is not echoed into the reason,
    /// because whatever ended up in the file is not a fact the chain should
    /// carry.
    pub fn from_content(bytes: &[u8]) -> Self {
        if bytes.len() > Self::MAX_CONTENT_BYTES {
            return Self::Unreadable(format!(
                "the flag holds {} bytes and a flag may hold at most {}",
                bytes.len(),
                Self::MAX_CONTENT_BYTES
            ));
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            return Self::Unreadable("the flag is not text".to_string());
        };
        let text = text.trim();
        if text.is_empty() || text == "engaged" {
            return Self::Engaged("the flag is present".to_string());
        }
        if let Some(reason) = text.strip_prefix("engaged:") {
            let reason = reason.trim();
            return Self::Engaged(if reason.is_empty() {
                "the flag is present".to_string()
            } else {
                reason.to_string()
            });
        }
        if text == "released" {
            return Self::Released;
        }
        Self::Unreadable("the flag holds text that is neither `engaged` nor `released`".to_string())
    }

    /// Whether this reading stops the cell.
    pub const fn halts(&self) -> bool {
        matches!(self, Self::Engaged(_) | Self::Unreadable(_))
    }

    /// One bounded word per arm, for a health body or a label.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Absent => "absent",
            Self::Released => "released",
            Self::Engaged(_) => "engaged",
            Self::Unreadable(_) => "unreadable",
        }
    }

    /// The reading, for the journal.
    pub fn describe(&self) -> String {
        match self {
            Self::Absent => "is absent".to_string(),
            Self::Released => "reads released".to_string(),
            Self::Engaged(reason) => format!("is engaged: {reason}"),
            Self::Unreadable(reason) => format!("is unreadable and reads as engaged: {reason}"),
        }
    }
}

/// One net as the crossing window saw it: when, and how much of its gross
/// was crossed.
#[derive(Clone, Copy, Debug)]
struct CrossingSample {
    pass: u64,
    at: Timestamp,
    gross: Decimal,
    crossed: Decimal,
}

/// The window's totals for one instrument, before the net being judged.
#[derive(Clone, Copy, Debug, Default)]
struct CrossingWindow {
    gross: Decimal,
    crossed: Decimal,
    /// The history was truncated at its bound, so these totals understate
    /// the window and the cap must refuse rather than measure.
    full: bool,
}

/// An arbitrage desk and the path router built for it, as one thing.
///
/// A pair rather than two `Option` fields on the cell, and that is the whole
/// point of the type: a desk without a router would be a cell that scans
/// cycles it cannot classify, and the only honest thing such a cell could do
/// is refuse every cycle it finds — a branch no input could reach, reading in
/// the source as a control and guarding nothing. Holding both in one `Option`
/// makes the pairing something the type system keeps rather than something
/// [`Cell::install_arbitrage`] is trusted to have kept.
///
/// The router is built once, where the desk is installed. Rebuilding it per
/// pass would re-read configuration on the hot path, and configuration read on
/// the hot path is how a pass comes to depend on when it ran.
/// The origin desk's record of a committed cycle as an [`OpportunityToken`]
/// (R12-CONTRACT-7068, ADR 0154 decision 7), or `None` when the contract
/// refuses it — an edge below one basis point is one the token cannot
/// describe, and the cycle's own entry still records it.
///
/// Built from what went out, never from the plan: `sent` is each leg's
/// position in the cycle and the quantity sent for it, so a decomposed leg
/// is described at the size the venue was asked for. `execution` is how the
/// cell worked the legs — all at once, or the rested leg first. The unwind is
/// the cell's own: flatten at the touch, with no loss bound, because none is
/// enforced. The reservation is the region hold, when one was committed.
fn opportunity_token(
    cycle: &AdmittedCycle,
    sent: &[(usize, Decimal)],
    execution: ExecutionPolicy,
    committed: Decimal,
    now: Timestamp,
) -> Option<Box<OpportunityToken>> {
    let legs = sent
        .iter()
        .filter_map(|(position, quantity)| {
            let leg = cycle.legs.get(*position)?;
            Some(TokenLeg {
                venue: leg.venue.clone(),
                instrument: leg.object_id.as_str().to_string(),
                side: if leg.signed_size.is_positive() {
                    LegSide::Buy
                } else {
                    LegSide::Sell
                },
                quantity: *quantity,
            })
        })
        .collect();
    let expires_at = cycle.legs.iter().map(|leg| leg.valid_until).min()?;
    OpportunityToken::new(OpportunityTokenFields {
        schema_version:
            <OpportunityTokenFields as qip_contracts::validated::Contract>::SCHEMA_VERSION,
        opportunity: qip_contracts::signal::OpportunityId::new(cycle.cycle_id.clone()),
        cycle_id: cycle.cycle_id.clone(),
        version: 1,
        lineage: TokenLineage::Original,
        legs,
        size: cycle.notional,
        edge_bp: cycle.edge_bp?,
        issued_at: now,
        expires_at,
        reservations: if committed.is_positive() {
            vec![cycle.hold_id.clone()]
        } else {
            Vec::new()
        },
        execution,
        // The cell's own unwind: `unwind_cycle` offsets each filled leg at
        // the touch the book serves, and enforces no loss bound. So none is
        // stated — the plan's residual exposure is an exposure, possibly a sum
        // across currencies, and calling it a loss bound would be a claim the
        // cell does not keep.
        unwind: UnwindPolicy::FlattenAtMarket,
    })
    .ok()
    .map(Box::new)
}

/// What one evidence reference is worth at the send seam (ADR 0200).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resolution {
    /// A reason that is not the price, held by the cell: it carries an order.
    Anchors,
    /// True as far as the cell can tell, and never enough alone.
    Corroborates,
    /// Names nothing the cell holds, or is in no known form: refuses.
    Fails,
}

#[derive(Debug)]
struct InstalledDesk {
    desk: ArbitrageDesk,
    /// Blueprint §30.2's path router (ADR 0068). It classifies and cannot
    /// route: it names no venue, produces no order, and holds no `Decimal`.
    router: CycleRouter,
}

/// A cycle past every gate and waiting for the nets to go out first.
#[derive(Clone, Debug)]
struct AdmittedCycle {
    cycle_id: String,
    /// The scanner's net edge, in units of the start instrument.
    net: Decimal,
    /// The same net edge in basis points of the quantity it was priced for
    /// (both in units of the start instrument, so the ratio has no unit),
    /// truncated toward zero; `None` when that quantity is not positive.
    edge_bp: Option<i32>,
    /// The region hold this cycle was admitted under.
    hold_id: String,
    /// In plan order. Every one carries `NettingPolicy::NoNet` by
    /// construction, which is what `CycleLeg` exists to guarantee.
    legs: Vec<Intent>,
    /// The sum of the legs' notionals, admitted against the desk's envelope.
    notional: Decimal,
    /// The journal sequence of the signal the desk raised for this cycle, which
    /// each opening leg cites (R12-GOV-6127). `None` only between admission and
    /// the caller raising it; a leg sent without one cites nothing that anchors
    /// it and is refused.
    signal: Option<u64>,
}

/// A cycle whose slow leg is resting while the rest of it waits (§32.1).
///
/// Everything needed to finish the cycle on a later pass, and nothing that
/// could be re-derived from somewhere else: the admitted cycle as it was
/// gated, which leg rested and as which order, what that leg was actually
/// asked for, the decomposition it carries, and what the cycle committed of
/// the region's capital. The last two are held rather than recomputed for the
/// same reason — a fraction re-derived on the completing pass and a commit
/// recomputed from the legs are both second claims about a fact the cell
/// already has, and the two would disagree.
#[derive(Clone, Debug)]
struct SuspendedCycle {
    cycle: AdmittedCycle,
    /// Index into `cycle.legs` of the leg that is resting.
    position: usize,
    order_id: String,
    /// What the venue was asked for on that leg, which is what its fill is a
    /// fraction of — never the planned size, which a decomposition may
    /// already have reduced.
    sent: Decimal,
    decomposition: Decomposition,
    /// The region capital the cycle spent when the leg went out, returned in
    /// full if the leg is withdrawn having filled nothing.
    committed: Decimal,
}

/// The gate literal a scan rejection is counted under.
///
/// One literal per stage of the scanner, so §30.1's question — which stage
/// refuses most of what the search proposes — is a series rather than a
/// grep of the journal. Bounded by the enum.
/// The key one strategy's region hold is taken under.
///
/// The pass is part of the key so a hold leaked from an earlier pass cannot
/// be mistaken for this pass's and committed by it. Phase one admits at most
/// one intent per strategy, so the strategy is the rest of the key.
fn region_hold_id(pass: u64, strategy: &str) -> String {
    format!("{pass}:strategy:{strategy}")
}

/// The envelope's liquidity and leverage verdict on one order
/// (R12-CAPITAL-4088): `None` to admit, or the gate and reason to refuse.
///
/// A free function over the pieces it reads so the caller can journal the
/// refusal through `&mut self` without holding a borrow of the envelope.
/// `notional` is `None` when it could not be represented, which refuses
/// under the leverage gate: a gross the cell cannot compute is not one it
/// may assume fits. An envelope with no bounds is admitted here only when
/// the cell does not require them; the money limits have already run.
#[allow(clippy::too_many_arguments)]
fn exposure_verdict(
    liquidity: &CellLiquidity,
    required: bool,
    envelope: &VerifiedEnvelope,
    venue: &VenueId,
    object: &ObjectId,
    side: BookSide,
    quantity: Decimal,
    notional: Option<Decimal>,
    used: &Utilisation,
) -> Option<(&'static str, String)> {
    if envelope.exposure().is_none() && !required {
        return None;
    }
    let Some(notional) = notional else {
        return Some((
            GATE_ENVELOPE_LEVERAGE,
            "the order's notional cannot be represented, so its leverage cannot be checked"
                .to_string(),
        ));
    };
    // The whole visible side the order takes: what is resting there for it
    // to trade against, and so what an exit on the other side of the same
    // book would have to find again.
    let depth = liquidity
        .get(venue, object)
        .map_or(Decimal::ZERO, |state| state.book().total_size(side));
    match envelope.check_exposure(quantity, depth, notional, used) {
        Ok(()) => None,
        Err(qip_contracts::ExposureBreach::Unbounded(reason)) => {
            Some((GATE_ENVELOPE_UNBOUNDED, reason))
        }
        Err(qip_contracts::ExposureBreach::Liquidity(reason)) => {
            Some((GATE_ENVELOPE_LIQUIDITY, reason))
        }
        Err(qip_contracts::ExposureBreach::Leverage(reason)) => {
            Some((GATE_ENVELOPE_LEVERAGE, reason))
        }
    }
}

/// The envelope's authority bounds against one order (ADR 0155 section 2 to
/// 4): `None` admits it. Unarmed and unbounded admits, because the library
/// default must not refuse every envelope minted before the block existed;
/// bounds an envelope *does* carry are enforced whatever the switch says.
fn authority_verdict(
    required: bool,
    classes: &BTreeMap<ObjectId, String>,
    envelope: &VerifiedEnvelope,
    object: &ObjectId,
    notional: Option<Decimal>,
    used: &Utilisation,
    mode: qip_execution_engine::modes::ExecutionMode,
) -> Option<(&'static str, String)> {
    if !envelope.has_authority_bounds() && !required {
        return None;
    }
    let Some(class) = classes.get(object) else {
        return Some((
            GATE_ENVELOPE_PRODUCT,
            format!(
                "{} has no product class on this cell, so its authority bounds cannot be \
                 checked; declare one rather than have it read as the first class listed",
                object.as_str()
            ),
        ));
    };
    // The one leverage measure: gross committed after the order over capital
    // less realised loss, as `check_exposure` computes it.
    let leverage = envelope.exposure().and_then(|bounds| {
        let equity = bounds
            .capital
            .checked_sub(used.realised_loss)
            .filter(|equity| equity.is_positive())?;
        let gross_after = used.gross_committed.checked_add(notional?)?;
        gross_after.checked_div(equity)
    });
    let Some(leverage) = leverage else {
        return Some((
            GATE_ENVELOPE_LEVERAGE,
            "the order's leverage cannot be measured against the envelope's authority bounds \
             (no exposure bounds, no equity, or an unrepresentable notional)"
                .to_string(),
        ));
    };
    match envelope.check_authority(class, leverage, Some(mode.as_str())) {
        Ok(()) => None,
        Err(qip_contracts::AuthorityBreach::Product(reason)) => {
            Some((GATE_ENVELOPE_PRODUCT, reason))
        }
        Err(qip_contracts::AuthorityBreach::Leverage(reason)) => {
            Some((GATE_ENVELOPE_LEVERAGE, reason))
        }
        Err(
            qip_contracts::AuthorityBreach::Function(reason)
            | qip_contracts::AuthorityBreach::Unbounded(reason),
        ) => Some((GATE_ENVELOPE_UNBOUNDED, reason)),
    }
}

/// The `capital` refusal of a commitment by an owner latched on a leg the
/// cell could not price: whose, under which grant, which leg and why, and
/// what clears it.
fn unpriced_refusal(owner: &str, is_desk: bool, signature: &str, unpriced: &Unpriced) -> String {
    format!(
        "strategy {owner} under grant {signature} holds a {} the cell could not price ({}); its \
         realised loss is unknown, so nothing is committed for it {}",
        unpriced.leg,
        unpriced.why,
        clear_for(owner, is_desk, unpriced.at)
    )
}

/// What releases `owner` from a latch set at `at`, in the words of the
/// remedy that owner can actually receive.
///
/// The journal is hash-chained and nothing in it can be corrected, so a
/// reason naming a clear that does not exist stays wrong for good. A draft
/// of this refusal told the desk it would resume once redeployed, which a
/// desk cannot be; review caught it before it shipped. The desk's only clear
/// is a renewal (`Cell::renew_capital`).
fn clear_for(owner: &str, is_desk: bool, at: Timestamp) -> String {
    if is_desk {
        format!("until a renewal of {owner}'s capital under a grant issued after {at}")
    } else {
        format!("until {owner} is renewed or redeployed under a grant issued after {at}")
    }
}

/// The reason for a `capital` refusal, naming the owner and its grant when
/// the grant's drawdown limit is what refused.
///
/// `admit`'s own reason for that arm names the loss and the limit and nothing
/// else, and "realised loss 240 reached the 200 limit" does not say whose, or
/// under which grant — the two facts an operator needs before a fresh grant
/// can be argued for. Whether the loss decided it is asked of the envelope
/// rather than read from its wording: the same order against the same use
/// with no loss booked. A different answer means the loss is what refused.
/// Every other refusal keeps its reason exactly as the envelope gave it.
/// The drawdown gate (ADR 0126 decision 2): a cell that requires a stop
/// refuses an envelope without one, and any stop refuses once the strategy's
/// realised drawdown within the grant has reached it.
fn drawdown_verdict(
    required: bool,
    envelope: &VerifiedEnvelope,
    drawdown: Decimal,
) -> std::result::Result<(), String> {
    if required && envelope.drawdown().is_none() {
        return Err(format!(
            "the envelope for {} carries no drawdown stop and this cell requires one; ask the \
             centre for an envelope signed with its stop",
            envelope.strategy().as_str()
        ));
    }
    envelope.check_drawdown(drawdown)
}

fn drawdown_refusal(
    owner: &str,
    envelope: &VerifiedEnvelope,
    used: &Utilisation,
    venue: &VenueId,
    notional: Decimal,
    reason: String,
    now: Timestamp,
) -> String {
    let without_loss = Utilisation {
        realised_loss: Decimal::ZERO,
        ..used.clone()
    };
    if envelope.admit(venue, notional, &without_loss, now)
        == CapitalAdmission::Refused(reason.clone())
    {
        return reason;
    }
    format!(
        "strategy {owner} under grant {}: {reason}; the grant's drawdown limit has fired",
        envelope.signature()
    )
}

/// The key one cycle's region hold is taken under. A cycle is admitted and
/// refused whole, so it holds once for the sum of its legs.
fn region_hold_id_for_cycle(pass: u64, cycle_id: &str) -> String {
    format!("{pass}:cycle:{cycle_id}")
}

const fn scan_gate(stage: RejectionStage) -> &'static str {
    match stage {
        // A cycle longer than the maximum leg count in force (MESH-010).
        // Its own literal, so "the desk found a cycle and it was too long"
        // is a series an operator can tell from "the desk found nothing".
        RejectionStage::Length => "arbitrage_scan_length",
        RejectionStage::Unsized => "arbitrage_scan_unsized",
        RejectionStage::ExactArithmetic => "arbitrage_scan_exact_arithmetic",
        RejectionStage::Unpriceable => "arbitrage_scan_unpriceable",
        RejectionStage::Depth => "arbitrage_scan_depth",
        RejectionStage::Book => "arbitrage_scan_book",
        RejectionStage::NetEdge => "arbitrage_scan_net_edge",
        RejectionStage::Plan => "arbitrage_scan_plan",
    }
}

/// What a venue's listing states about the unit an instrument is priced in.
///
/// A type rather than a bare currency so that what the venue states and what
/// the cell writes stay one field apart: the fee a venue charges belongs to
/// the execution report, not to the listing, and is deliberately not here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteTerms {
    /// The currency the listing quotes the instrument's price in, validated
    /// by [`Currency`]'s own parse — never a default the cell supplied.
    pub quote_unit: Currency,
}

/// Where a cell sends an order.
///
/// Narrower than the routing crate's `Gateway` on purpose: the cell needs to
/// place and to know whether the venue is simulated, and a wider surface here
/// would be a wider surface to get wrong.
pub trait Placer: std::fmt::Debug {
    /// Whether this is a simulated venue. The cell sets every order's
    /// `simulated` flag from this rather than from anything the caller says.
    fn is_simulated(&self) -> bool;

    /// Accept an order for the venue.
    ///
    /// `at` is the instant before which the gateway must not release the
    /// order — "release no earlier than", not "when it was sent" (ADR 0084).
    /// The cell stamps it from the cycle's release schedule so that the legs
    /// of a multi-venue cycle arrive together; a gateway that releases
    /// immediately whatever `at` says was correct before that record and is
    /// wrong after it. A gateway that finds `at` further in the past than it
    /// will send late withdraws the order and reports it through
    /// [`Self::unreleased`] rather than sending it late.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()>;

    /// Try to accept an order for the venue without blocking.
    ///
    /// Non-blocking handoff: returns Ok(true) if queued, Ok(false) if the
    /// broker queue is at capacity and cannot accept more orders this pass.
    /// This is the primary path for Cell.work() to use (SLICE-04, ADR 0100).
    ///
    /// Defaults to calling [`Self::place`] and returning Ok(true) on success,
    /// or propagating errors. Gateways with bounded queues should override
    /// this to return Ok(false) when full rather than blocking or erroring.
    ///
    /// `at` is the instant before which the gateway must not release the
    /// order — "release no earlier than", not "when it was sent" (ADR 0084).
    /// The cell stamps it from the cycle's release schedule so that the legs
    /// of a multi-venue cycle arrive together; a gateway that releases
    /// immediately whatever `at` says was correct before that record and is
    /// wrong after it. A gateway that finds `at` further in the past than it
    /// will send late withdraws the order and reports it through
    /// [`Self::unreleased`] rather than sending it late.
    #[allow(clippy::too_many_arguments)]
    fn try_place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<bool> {
        self.place(order_id, object_id, venue, side, quantity, price, at)?;
        Ok(true)
    }

    /// Orders the gateway withdrew without sending since the last call,
    /// because their release instant had passed by more than it will send
    /// late (ADR 0084 §4).
    ///
    /// Defaults to nothing, which is right for a gateway that releases every
    /// order on the pass it is placed and so never holds one to be late with.
    fn unreleased(&mut self) -> Vec<UnreleasedOrder> {
        Vec::new()
    }

    /// The terms the venue quotes `object_id` in, as its listing states
    /// them, for the fills the cell journals (LEDGER-021).
    ///
    /// Defaults to `None`, which the cell journals as an absent quote unit
    /// rather than a guessed one: a gateway with no listing record has
    /// nothing to state, and a default currency here would put every fill
    /// it reports into a unit no venue named. A gateway that wraps another
    /// must delegate, or the terms vanish at the wrapper.
    fn quote_terms(&self, _object_id: &ObjectId, _venue: &VenueId) -> Option<QuoteTerms> {
        None
    }

    /// What a production deployment must supply, empty when usable as is.
    fn required_configuration(&self) -> Vec<String> {
        Vec::new()
    }

    /// Everything the order-entry channel has reported filled since the
    /// last call: the fills the venue returned on acceptance, and later
    /// reports on orders that rested.
    ///
    /// Defaults to nothing, which is the honest answer for a gateway that
    /// has no such channel — its orders are then accepted and never filled,
    /// and the cell holds them open rather than assuming. A gateway must not
    /// synthesise a report from the order it was handed; the report is the
    /// venue's answer or it is nothing.
    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        Vec::new()
    }

    /// Every settlement the venue has reported since the last call (ADR
    /// 0530): one per order whose fills' proceeds the venue now says are
    /// usable.
    ///
    /// Defaults to nothing, which is right for a venue that credits on the
    /// fill — its cash is booked at the fill and nothing waits — and the
    /// honest answer for a gateway with no settlement channel. A gateway
    /// that wraps another must delegate, or the venue's settlements vanish
    /// at the wrapper and every fill at a cycle venue is held in settlement
    /// for ever.
    fn settlements(&mut self) -> Vec<SettlementReport> {
        Vec::new()
    }

    /// Whether [`Self::cancel`] reaches the venue. The cell reads this
    /// before it lets an order rest; a gateway answering `false` gets no
    /// resting orders at all.
    fn can_cancel(&self) -> bool {
        false
    }

    /// Withdraw what remains of an order, returning the quantity the venue
    /// says was still open. The default refuses, and a gateway that has a
    /// venue cancel path overrides both this and [`Self::can_cancel`]
    /// together: one without the other is a promise the cell would act on.
    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        _at: Timestamp,
    ) -> Result<Decimal> {
        Err(Error::denied(format!(
            "this gateway cannot withdraw order {order_id} from {}; it has no cancel path to the \
             venue",
            venue.as_str()
        )))
    }
}

/// Every capability a reading leaves less than fresh, as the journal names
/// them: `capability:freshness`, in the table's own order.
fn narrowed_names(state: &DegradationState) -> Vec<String> {
    // The cognitive rows only. The dependency rows (ledger, fabric) are in
    // the table [`Cell::narrowing`] returns and are not named here: this list
    // is hashed into the chain, and the ledger row moves with the journal
    // wire, so naming it would make a wired cell's chain differ from an
    // unwired one's for the same session — the leak the wire's tests refuse.
    state
        .narrowed()
        .iter()
        .filter(|(capability, _)| !capability.is_dependency())
        .map(|(capability, freshness)| format!("{}:{}", capability.as_str(), freshness.as_str()))
        .collect()
}

/// The gap events worth journalling, and what to say about each.
///
/// An opened gap may still fill, so it is recorded as an observation. An
/// abandoned one has already produced a reset and invalidated a book, which is
/// the event an incident review is looking for. A hole that filled is
/// recorded too, as the reorder it turned out to be: without it a journal
/// that says a gap opened never says whether the cell traded through it or
/// recovered, and the two are different mornings. Each detail leads with its
/// own word so the kinds can be counted without reading the sentence.
///
/// A duplicate answers `None` here because [`Cell::absorb_sequenced`] sums
/// them per stream rather than recording each.
fn gap_detail(event: &qip_sequencing::tracker::SequenceEvent) -> Option<(String, String)> {
    use qip_sequencing::tracker::SequenceEvent;
    match event {
        SequenceEvent::GapOpened {
            stream,
            missing_from,
            missing_to,
        } => Some((
            stream.clone(),
            format!(
                "gap: sequences {missing_from}..={missing_to} are missing; holding for reorder"
            ),
        )),
        SequenceEvent::GapFilled {
            stream,
            recovered_through,
        } => Some((
            stream.clone(),
            format!(
                "reorder: the missing sequences arrived late and everything held was released \
                 in sequence order through {recovered_through}"
            ),
        )),
        SequenceEvent::GapAbandoned {
            stream,
            missing_from,
            missing_to,
            reason,
        } => Some((
            stream.clone(),
            format!(
                "abandoned: sequences {missing_from}..={missing_to} will not arrive \
                 ({reason:?}); every book at the venue is reset and awaits a snapshot"
            ),
        )),
        SequenceEvent::StreamStarted { .. } | SequenceEvent::Duplicate { .. } => None,
    }
}

/// The leg an intent proposed, as a refusal carries it: a positive size buys
/// on the ask and a negative one sells on the bid, the convention every
/// order the cell sends uses.
fn refused_leg(intent: &Intent) -> RefusedLeg {
    RefusedLeg {
        object_id: intent.object_id.clone(),
        venue: intent.venue.clone(),
        side: if intent.signed_size.is_negative() {
            BookSide::Bid
        } else {
            BookSide::Ask
        },
        quantity: intent.signed_size.abs(),
        reference_price: intent.reference_price,
    }
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod crossing_tests {
    //! §27.1's crossing price, tested where the two candidate prices differ.
    //!
    //! The behavioural tests in `qip-edge-node` cannot tell the book's mid from
    //! `NetIntent::reference_price`, because a cell prices every intent off the
    //! same mid in the same pass and the two numbers are equal there. A
    //! mutation that priced crosses from the reference price survived those
    //! tests for exactly that reason. These drive the private seam with a net
    //! intent whose reference price is deliberately nothing like the book, so
    //! "the prevailing mid at the netting instant, never a price either side
    //! chose" becomes an assertion instead of a coincidence.

    use super::*;
    use qip_contracts::message::{MarketMessage, MessageBody};
    use qip_contracts::venue::{Origin, VenueStatus};
    use qip_feature_dag::engine::FeatureEngine;
    use qip_feature_dag::state::MarketState;
    use qip_orderbook::venue::VenueState;

    const CELL: &str = "london-1";

    fn object() -> ObjectId {
        ObjectId::from_string("ACME")
    }

    fn venue() -> VenueId {
        VenueId::new("XLON")
    }

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_secs(1_700_000_000).saturating_add(qip_core::Duration::from_secs(seconds))
    }

    /// A book quoting 99 / 101, so the mid is 100.
    fn book() -> VenueState {
        let mut state = VenueState::aggregated(object(), venue(), VenueStatus::Open);
        for (index, (side, price, size)) in
            [(BookSide::Bid, "99", "900"), (BookSide::Ask, "101", "300")]
                .iter()
                .enumerate()
        {
            let message = MarketMessage::new(
                object(),
                Origin::new(venue(), "feed-a", 0, index as u64),
                MessageBody::LevelSet {
                    side: *side,
                    price: Decimal::parse(price).expect("a decimal literal"),
                    quantity: Decimal::parse(size).expect("a decimal literal"),
                    order_count: None,
                },
                at(index as i64),
                at(index as i64),
            );
            state.apply(&message).expect("a well-formed level");
        }
        state
    }

    fn cell_with_book() -> Result<Cell> {
        let config = CellConfig::new(CELL, "europe-west2").with_venue(venue());
        let features = FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
        let mut cell = Cell::new(config, features)?;
        cell.track(book());
        Ok(cell)
    }

    /// Deploy `id` with a marketable pricing policy, so a net it contributes
    /// to can be priced and reach the venue. The nets these tests build by
    /// hand name strategies; a net whose contributors are not deployed is
    /// refused under `pricing` before any venue is called, which is right,
    /// and not what a test of the venue path is looking at.
    fn deploy_marketable(cell: &mut Cell, id: &str) -> Result<()> {
        use qip_contracts::capital::CapitalEnvelope;
        use qip_strategy::catalogue::FeatureCatalogue;
        use qip_strategy::compile::StrategyCompiler;
        use qip_strategy::ir::{Expr, Rule, StrategySpec};

        let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
        let spec = StrategySpec::new(
            StrategyId::new(id),
            object(),
            qip_core::Duration::from_secs(30),
        )
        .with_rule(Rule::new(
            "always",
            SignalKind::Enter,
            Expr::Flag(true),
            Expr::Exact(Decimal::ONE),
            Expr::Statistic(0.5),
            10,
        ));
        let compiled = compiler.compile(&spec)?;
        let key = b"a-unit-test-envelope-key";
        let build = |signature: &str| {
            CapitalEnvelope::new(
                StrategyId::new(id),
                CELL,
                Decimal::from_int(1_000_000),
                Decimal::from_int(100_000),
                Decimal::from_int(50_000),
                vec![venue()],
                at(0),
                at(3600),
                "alice@example.com",
                signature,
            )
        };
        let unsigned = build("unsigned")?;
        let signature = crate::envelope::sign_payload(key, &unsigned.signing_payload());
        let envelope = VerifiedEnvelope::verify(build(&signature)?, key, CELL, at(1))?;
        cell.deploy_with_pricing(
            compiled,
            compiler.into_program(),
            envelope,
            PricingPolicy::Marketable,
        )
    }

    /// Net the given `(strategy, signed size)` pairs on the fixture instrument
    /// through [`net`] itself, every intent stamped with `reference_price`.
    ///
    /// Not a literal. `NetIntent` is sealed to `net` so that nobody can
    /// assemble a vector of contributors `net` would have refused, and these
    /// tests were the one caller still forging one by hand — a fixture that
    /// bypasses the seam it is meant to drive is a second construction path
    /// with a friendlier name. Going through `net` also means the net's own
    /// reference price is whatever `net` chose, which is what the crossing
    /// test needs to be sure of before it can claim the mid was chosen over
    /// it.
    fn netted(sizes: &[(&str, &str)], reference_price: Decimal) -> NetIntent {
        let intents = sizes
            .iter()
            .map(|(strategy, size)| {
                Intent::new(
                    StrategyId::new(*strategy),
                    object(),
                    venue(),
                    Decimal::parse(size).expect("a decimal literal"),
                    reference_price,
                    at(60),
                )
                .expect("a fixture size is never zero")
                // Reasoned from a feature, as every signal's intent is, so
                // the net carries the evidence `Cell::send` requires.
                .with_inputs(vec![("mid".to_string(), 1)])
            })
            .collect();
        let mut nets = net(intents);
        assert_eq!(
            nets.len(),
            1,
            "directional intents on one instrument and venue net to one group"
        );
        nets.pop().expect("exactly one net was just asserted")
    }

    /// A net of a 100 buy against a 20 sell: 20 crosses, which is a sixth of
    /// the 120 gross and so comfortably under the forty percent cap.
    fn offsetting_net(reference_price: Decimal) -> NetIntent {
        netted(&[("alpha", "100"), ("beta", "-20")], reference_price)
    }

    #[test]
    fn a_cross_is_priced_at_the_book_mid_and_not_at_a_price_either_side_chose() -> Result<()> {
        let mut cell = cell_with_book()?;
        // A reference price nothing in the book could produce. If the cross
        // were priced from the net intent, this is the number that would
        // appear — and it is one contributor's own stamped price, which §27.1
        // forbids by name.
        let chosen = Decimal::parse("12345").expect("a decimal literal");
        let net_intent = offsetting_net(chosen);
        // The premise, in two halves: the net `net` built really carries the
        // chosen price — otherwise the assertion below that the cross did not
        // take it would be true of any implementation — and the two candidate
        // prices really do differ here, which is the whole reason this test
        // exists rather than the behavioural one.
        assert_eq!(
            net_intent.reference_price, chosen,
            "the fixture net does not carry the price it was built from"
        );
        let mid = cell
            .liquidity()
            .get(&venue(), &object())
            .and_then(|state| state.mid())
            .expect("the fixture book serves a mid");
        assert_ne!(mid, chosen, "the fixture cannot distinguish the two prices");

        let mut report = WorkReport::default();
        let crossed = cell.cross_internally(&net_intent, at(10), &mut report);
        cell.settle_cross(&net_intent, crossed, None, at(10), &mut report);

        assert_eq!(report.crosses.len(), 1, "nothing was crossed: {report:?}");
        assert_eq!(
            report.crosses[0].price, mid,
            "the cross was priced at {} rather than at the mid",
            report.crosses[0].price
        );
        assert_ne!(
            report.crosses[0].price, chosen,
            "the cross took the reference price, which is a price one side chose"
        );
        assert_eq!(
            report.crosses[0].quantity,
            Decimal::parse("20").expect("a decimal literal"),
            "the matched size is the smaller side, not the net or the gross"
        );
        Ok(())
    }

    /// A venue that refuses everything, so `place_net` returns `Err` and the
    /// caller loses the report.
    #[derive(Debug)]
    struct RefusingGateway;

    impl Placer for RefusingGateway {
        fn is_simulated(&self) -> bool {
            true
        }

        fn place(
            &mut self,
            _order_id: &str,
            _object_id: &ObjectId,
            _venue: &VenueId,
            _side: BookSide,
            _quantity: Decimal,
            _price: Decimal,
            _at: Timestamp,
        ) -> Result<()> {
            Err(qip_core::error::Error::io("the venue refused the order"))
        }
    }

    #[test]
    fn a_venue_that_fails_leaves_no_cross_in_the_chain() -> Result<()> {
        // The journal is hash-chained and is the record. `gateway.place`
        // propagates its error out of `place_net` and out of `work`, and the
        // caller loses the report with it — so a cross written before that call
        // would leave the chain asserting that two strategies traded during a
        // pass that produced nothing at all. Nobody can unwrite it afterwards.
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        let net_intent = offsetting_net(Decimal::parse("100").expect("a decimal literal"));
        let mut report = WorkReport::default();

        let before = cell.journal().entries().len();
        let outcome = cell.place_net(&net_intent, at(10), &mut RefusingGateway, &mut report);

        // Premise: the venue really did fail, so what follows is about the
        // failure path and not about a quiet success.
        assert!(
            outcome.is_err(),
            "the premise failed: the refusing gateway placed an order"
        );
        let crosses: Vec<_> = cell
            .journal()
            .entries()
            .iter()
            .skip(before)
            .filter(|entry| entry.decision.kind() == "crossed_internally")
            .collect();
        assert!(
            crosses.is_empty(),
            "the chain records a cross for a pass that placed nothing: {crosses:?}"
        );
        Ok(())
    }

    /// A gateway whose class the test chooses, recording what it was asked to
    /// place. `Placer::is_simulated` is a trait method any implementation may
    /// answer `false` to — `qip-edge-node`'s two gateways both read it from
    /// the adapter's own `Broker`, never from configuration — which is what
    /// makes the refusal below a control that can fire rather than one held
    /// shut by construction.
    #[derive(Debug)]
    struct ClassedGateway {
        simulated: bool,
        placed: Vec<String>,
    }

    impl Placer for ClassedGateway {
        fn is_simulated(&self) -> bool {
            self.simulated
        }

        fn place(
            &mut self,
            order_id: &str,
            _object_id: &ObjectId,
            _venue: &VenueId,
            _side: BookSide,
            _quantity: Decimal,
            _price: Decimal,
            _at: Timestamp,
        ) -> Result<()> {
            self.placed.push(order_id.to_string());
            Ok(())
        }
    }

    /// Two strategies wanting the same side, so the net does not cancel and
    /// an order really is due at the venue.
    fn one_sided_net(reference_price: Decimal) -> NetIntent {
        netted(&[("alpha", "100"), ("beta", "40")], reference_price)
    }

    /// Journal a signal for `strategy` as a pass would before netting, so a
    /// net driven straight into `place_net` stands on what a pass's net
    /// stands on: `Cell::send` resolves a net's grounds against the signals
    /// raised this pass (ADR 0200), and a fixture net with features alone
    /// is refused there by design.
    fn raise_signal(cell: &mut Cell, strategy: &str) {
        let raised = cell
            .journal
            .record(
                Decision::SignalRaised {
                    strategy: strategy.to_string(),
                    object: "ACME".to_string(),
                    kind: "entry".to_string(),
                    conviction_shrunk_f64: 0.5,
                    expected_edge_bp: None,
                },
                at(10),
            )
            .sequence;
        cell.signal_sequences.insert(strategy.to_string(), raised);
    }

    #[test]
    fn the_send_seam_refuses_a_live_class_venue_and_the_gateway_is_never_called() -> Result<()> {
        // `Cell::work` refuses a live-class gateway for the whole pass, so
        // this drives `place_net` directly: the guarantee is that the *seam*
        // holds, for any path that reaches a `Placer`, not that one caller
        // happens to check first. The cell's order path had no refusal keyed
        // on the venue class at all — it read `is_simulated` only to stamp
        // the journal — while `qip-execution-engine`'s order manager has
        // refused on the same bit since it was written.
        let price = Decimal::parse("100").expect("a decimal literal");
        let net_intent = one_sided_net(price);

        // Premise: with a simulated gateway this very net reaches the venue.
        // Without this the assertions below would pass against a cell that
        // sends nothing for some entirely unrelated reason.
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let mut simulated = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };
        let mut report = WorkReport::default();
        let sent = cell.place_net(&net_intent, at(10), &mut simulated, &mut report)?;
        assert!(
            sent.is_some() && simulated.placed.len() == 1,
            "the premise failed: the simulated gateway saw {:?} for a net that should send one \
             order, refusals {:?}",
            simulated.placed,
            report.refusals
        );

        // The same net, the same cell shape, a gateway that says it is live.
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let mut live = ClassedGateway {
            simulated: false,
            placed: Vec::new(),
        };
        let mut report = WorkReport::default();
        let before = cell.journal().entries().len();
        let outcome = cell.place_net(&net_intent, at(10), &mut live, &mut report);

        let error = match outcome {
            Ok(placed) => panic!("a live-class gateway was handed an order: {placed:?}"),
            Err(error) => error.to_string(),
        };
        assert!(
            live.placed.is_empty(),
            "the venue was called anyway: {:?}",
            live.placed
        );
        assert_eq!(
            cell.order_sequence, 0,
            "a refused order burned an order number, so the sequence no longer records what \
             the cell sent"
        );
        assert!(
            error.contains("live trading is disabled") && error.contains("paper_trading"),
            "the refusal does not name the venue class or the ceiling in force: {error}"
        );
        // The gate is matched whole rather than by substring: a chain entry
        // filed under `live_venue_something` must not read as this one.
        let gates: Vec<String> = cell
            .journal()
            .entries()
            .iter()
            .skip(before)
            .filter_map(|entry| match &entry.decision {
                Decision::Refused { gate, .. } => Some(gate.clone()),
                _ => None,
            })
            .collect();
        assert!(
            gates.iter().any(|gate| gate == GATE_LIVE_VENUE),
            "the chain does not name the {GATE_LIVE_VENUE} gate: {gates:?}"
        );
        Ok(())
    }

    /// Send one order of `object()` at `venue()` straight through the seam,
    /// on `grounds`, as any caller of `Cell::send` would.
    fn send_on(
        cell: &mut Cell,
        grounds: Vec<Ground>,
        gateway: &mut ClassedGateway,
    ) -> Result<(String, bool)> {
        let justification = Justification::of(grounds)?;
        cell.send(
            &object(),
            &venue(),
            BookSide::Bid,
            Decimal::from_int(1),
            Decimal::parse("100").expect("a decimal literal"),
            at(10),
            at(10),
            qip_execution_engine::modes::ExecutionMode::OrderTaking,
            &justification,
            gateway,
        )
    }

    fn justification_refusals(cell: &Cell, before: usize) -> usize {
        cell.journal()
            .entries()
            .iter()
            .skip(before)
            .filter(|entry| {
                matches!(&entry.decision, Decision::Refused { gate, .. } if gate == GATE_JUSTIFICATION)
            })
            .count()
    }

    #[test]
    fn an_order_citing_evidence_the_cell_does_not_hold_is_refused_at_the_send_seam() -> Result<()> {
        // ADR 0200. `Justification::of` proves a reference was named, not
        // that it is true: before this seam resolved references, an order
        // citing a signal nobody raised went to the venue on the strength
        // of the text alone, which is a profit-only order wearing a label.
        //
        // Premise: the same seam, the same order, citing the signal the
        // cell did raise, reaches the venue — so the refusals below are the
        // citation's and not some other gate's.
        let mut cell = cell_with_book()?;
        raise_signal(&mut cell, "alpha");
        let raised = cell.signal_sequences["alpha"];
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };
        send_on(
            &mut cell,
            vec![
                Ground::ExpectedProfit,
                Ground::Evidence(format!("journal:signal_raised:{raised}")),
            ],
            &mut gateway,
        )?;
        assert_eq!(
            gateway.placed.len(),
            1,
            "the premise failed: the true citation was refused"
        );

        let held_sequence = cell
            .liquidity
            .get(&venue(), &object())
            .and_then(VenueState::last_sequence)
            .expect("the premise: the fixture book has applied a message");
        let refused: [(&str, Vec<Ground>); 7] = [
            (
                "a signal never raised",
                vec![Ground::Evidence(format!(
                    "journal:signal_raised:{}",
                    raised + 1000
                ))],
            ),
            (
                "a corroborating feature alone",
                vec![
                    Ground::ExpectedProfit,
                    Ground::Evidence("feature:mid@1".to_string()),
                ],
            ),
            (
                "a true signal beside a book the cell does not hold",
                vec![
                    Ground::Evidence(format!("journal:signal_raised:{raised}")),
                    Ground::Evidence(format!("book:{}:NOT-HELD@1", venue().as_str())),
                ],
            ),
            (
                "the books alone, which are the price itself",
                vec![
                    Ground::ExpectedProfit,
                    Ground::Evidence(format!(
                        "book:{}:{}@{}",
                        venue().as_str(),
                        object().as_str(),
                        held_sequence
                    )),
                ],
            ),
            (
                "a grant the cell holds no desk for",
                vec![Ground::Evidence("grant:not-a-held-signature".to_string())],
            ),
            (
                "a held book cited at a message it never applied",
                vec![Ground::Evidence(format!(
                    "book:{}:{}@{}",
                    venue().as_str(),
                    object().as_str(),
                    u64::MAX
                ))],
            ),
            (
                "a reference in no known form",
                vec![Ground::Evidence("because the desk said so".to_string())],
            ),
        ];
        for (case, grounds) in refused {
            let before = cell.journal().entries().len();
            let sequence = cell.order_sequence;
            let error = match send_on(&mut cell, grounds, &mut gateway) {
                Ok(placed) => panic!("{case}: the order was sent: {placed:?}"),
                Err(error) => error,
            };
            assert_eq!(error.code(), "denied", "{case}: {error}");
            assert_eq!(
                gateway.placed.len(),
                1,
                "{case}: the venue was called anyway"
            );
            assert_eq!(
                cell.order_sequence, sequence,
                "{case}: a refusal burned an order number"
            );
            assert_eq!(
                justification_refusals(&cell, before),
                1,
                "{case}: the refusal was not journaled under {GATE_JUSTIFICATION}"
            );
        }
        Ok(())
    }

    /// Install an arbitrage desk funded by a grant live until `expires`, and
    /// return the grant's signature: the desk's mandate a cycle leg cites.
    fn install_desk(cell: &mut Cell, expires: Timestamp) -> Result<String> {
        use qip_arbitrage::{
            ArbitrageGraph, EdgeAssumptions, OpportunityScanner, PlanSettings, SearchSettings,
            SizePolicy, VenueFacts,
        };
        use qip_contracts::capital::CapitalEnvelope;
        use qip_contracts::venue::VenueClass;

        let key = b"a-unit-test-envelope-key";
        let build = |signature: &str| {
            CapitalEnvelope::new(
                StrategyId::new("arb"),
                CELL,
                Decimal::from_int(1_000_000),
                Decimal::from_int(100_000),
                Decimal::from_int(50_000),
                vec![venue()],
                at(0),
                expires,
                "alice@example.com",
                signature,
            )
        };
        let unsigned = build("unsigned")?;
        let signature = crate::envelope::sign_payload(key, &unsigned.signing_payload());
        let envelope = VerifiedEnvelope::verify(build(&signature)?, key, CELL, at(1))?;
        let mut graph = ArbitrageGraph::new();
        graph.register_venue(
            venue(),
            VenueFacts::new(VenueClass::CryptoExchange, VenueStatus::Open),
        );
        // One trade edge, on the fixture book: a desk with none is refused.
        graph.add_trade(
            qip_arbitrage::Node::new(ObjectId::from_string("USD"), venue()),
            qip_arbitrage::Node::new(object(), venue()),
            Decimal::ONE,
            Decimal::parse("0.0004").expect("a decimal literal"),
            object(),
            BookSide::Ask,
            at(0),
            0,
        )?;
        let desk = ArbitrageDesk::new(
            StrategyId::new("arb"),
            OpportunityScanner::new(
                SearchSettings::default(),
                EdgeAssumptions::default(),
                PlanSettings::with_budget(Decimal::from_int(50_000)),
            ),
            graph,
            SizePolicy::uniform(Decimal::from_int(10_000)),
            envelope,
            4,
            qip_core::Duration::from_secs(30),
        )?;
        cell.install_arbitrage(desk)?;
        Ok(signature)
    }

    #[test]
    fn a_leg_on_its_desks_mandate_is_sent_only_while_that_grant_is_the_desks_and_live() -> Result<()>
    {
        // ADR 0200, decision 33.401. A cycle leg's books are the price
        // discrepancy, so they corroborate and cannot carry it, and the
        // mandate is permission, not a reason: the anchor is the signal the
        // desk journaled for the cycle. The mandate is still checked, because a
        // false citation is a false record: a grant the desk does not hold, or
        // one that has lapsed, refuses the leg even beside a true signal.
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };

        // Premise: the cycle's own signal beside the desk's live grant carries
        // an order.
        let mut cell = cell_with_book()?;
        let mandate = install_desk(&mut cell, at(3600))?;
        let signal = journal_cycle_signal(&mut cell);
        send_on(
            &mut cell,
            vec![signal.clone(), Ground::Evidence(format!("grant:{mandate}"))],
            &mut gateway,
        )?;
        assert_eq!(
            gateway.placed.len(),
            1,
            "the premise failed: the signal and mandate were refused"
        );

        // The mandate alone is no longer an anchor.
        let before = cell.journal().entries().len();
        let bare = send_on(
            &mut cell,
            vec![Ground::Evidence(format!("grant:{mandate}"))],
            &mut gateway,
        );
        assert!(bare.is_err(), "a mandate alone carried an order");
        assert_eq!(justification_refusals(&cell, before), 1);

        let before = cell.journal().entries().len();
        let forged = send_on(
            &mut cell,
            vec![
                signal.clone(),
                Ground::Evidence(format!("grant:{mandate}x")),
            ],
            &mut gateway,
        );
        assert!(
            forged.is_err(),
            "a grant the desk does not hold carried an order"
        );
        assert_eq!(justification_refusals(&cell, before), 1);

        // A grant lapsed by the send instant is no mandate.
        let mut lapsed = cell_with_book()?;
        let mandate = install_desk(&mut lapsed, at(5))?;
        let signal = journal_cycle_signal(&mut lapsed);
        let before = lapsed.journal().entries().len();
        let late = send_on(
            &mut lapsed,
            vec![signal, Ground::Evidence(format!("grant:{mandate}"))],
            &mut gateway,
        );
        assert!(late.is_err(), "a lapsed grant carried an order");
        assert_eq!(justification_refusals(&lapsed, before), 1);
        assert_eq!(gateway.placed.len(), 1, "a refused order reached the venue");
        Ok(())
    }

    /// Journal the signal a book-found cycle stands on, as `raise_cycle_signal`
    /// does, and return the ground that cites it. The fixture the downstream
    /// tests drive from (decision 33.401).
    fn journal_cycle_signal(cell: &mut Cell) -> Ground {
        let raised = cell
            .journal
            .record(
                Decision::SignalRaised {
                    strategy: "arb".to_string(),
                    object: "cycle-fixture".to_string(),
                    kind: "arbitrage_cycle".to_string(),
                    conviction_shrunk_f64: 0.0,
                    expected_edge_bp: Some(10.0),
                },
                at(1),
            )
            .sequence;
        cell.cycle_signals
            .insert("cycle-fixture".to_string(), raised);
        Ground::Evidence(format!("journal:signal_raised:{raised}"))
    }

    #[test]
    fn a_net_order_is_journaled_with_the_grounds_the_send_seam_resolved() -> Result<()> {
        // ADR 0200: the chain says why an order went, not only that it went.
        // `OrderSent` carried no reason before, so a reader auditing
        // R12-GOV-6127 had to re-derive the grounds from the signals around
        // it and could not tell a profit-only order from a grounded one.
        let price = Decimal::parse("100").expect("a decimal literal");
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let (alpha, beta) = (
            cell.signal_sequences["alpha"],
            cell.signal_sequences["beta"],
        );
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };
        let mut report = WorkReport::default();
        let sent = cell.place_net(&one_sided_net(price), at(10), &mut gateway, &mut report)?;
        assert!(
            sent.is_some(),
            "the premise failed: refusals {:?}",
            report.refusals
        );
        let grounds: Vec<Vec<String>> = cell
            .journal()
            .entries()
            .iter()
            .filter_map(|entry| match &entry.decision {
                Decision::OrderSent { grounds, .. } => Some(grounds.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(grounds.len(), 1, "the premise failed: {grounds:?}");
        for expected in [
            "expected_profit".to_string(),
            format!("journal:signal_raised:{alpha}"),
            format!("journal:signal_raised:{beta}"),
        ] {
            assert!(
                grounds[0].contains(&expected),
                "the order's record does not name {expected}: {:?}",
                grounds[0]
            );
        }
        Ok(())
    }

    #[test]
    fn a_requote_stands_on_the_grounds_its_order_went_out_on_and_none_is_refused() -> Result<()> {
        // ADR 0200. `qip-edge-node`'s repricer sends a replacement after
        // `Cell::admit_replacement` and never through `Cell::send`, so until
        // the replacement was checked a new price reached the venue on the
        // fence and the risk gate alone — a price move nothing justified,
        // which is R12-GOV-6127's own example.
        let price = Decimal::parse("100").expect("a decimal literal");
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };
        let mut report = WorkReport::default();
        cell.place_net(&one_sided_net(price), at(10), &mut gateway, &mut report)?;
        let order_id = gateway
            .placed
            .first()
            .cloned()
            .expect("the premise: one order went out");
        let requote = |cell: &mut Cell| {
            cell.admit_replacement(
                &order_id,
                &object(),
                &venue(),
                BookSide::Bid,
                Decimal::from_int(1),
                price,
                at(11),
            )
        };
        // Premise: the grounded order is requoted.
        let _admitted = requote(&mut cell)?;

        for (case, grounds) in [
            ("no grounds recorded", vec![]),
            (
                "profit, price impact and a feature only",
                vec![
                    "expected_profit".to_string(),
                    "desired_price_impact".to_string(),
                    "feature:mid@1".to_string(),
                ],
            ),
        ] {
            if let Some(working) = cell.working.get_mut(&order_id) {
                working.grounds = grounds;
            }
            let before = cell.journal().entries().len();
            let error = match requote(&mut cell) {
                Ok(_) => panic!("{case}: the replacement was admitted"),
                Err(error) => error,
            };
            assert_eq!(error.code(), "denied", "{case}: {error}");
            assert_eq!(
                justification_refusals(&cell, before),
                1,
                "{case}: the refusal was not journaled under {GATE_JUSTIFICATION}"
            );
        }
        Ok(())
    }

    /// A gateway that accepts every order and reports, when told, a fill.
    #[derive(Debug, Default)]
    struct ReportingGateway {
        placed: Vec<(String, BookSide)>,
        reports: Vec<ExecutionReport>,
    }

    impl Placer for ReportingGateway {
        fn is_simulated(&self) -> bool {
            true
        }

        fn place(
            &mut self,
            order_id: &str,
            _object_id: &ObjectId,
            _venue: &VenueId,
            side: BookSide,
            _quantity: Decimal,
            _price: Decimal,
            _at: Timestamp,
        ) -> Result<()> {
            self.placed.push((order_id.to_string(), side));
            Ok(())
        }

        fn execution_reports(&mut self) -> Vec<ExecutionReport> {
            std::mem::take(&mut self.reports)
        }
    }

    /// Four bids placed, the first requoted four times, each time further
    /// below the best bid of 99; the requote after that is put to
    /// `admit_replacement`. With `asks_fill`, a sell the cell sent first was
    /// filled by the venue, through the cell's own fill confirmation.
    fn layer_bids(asks_fill: bool) -> Result<(Cell, Result<ReplacementAdmitted>)> {
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let mut gateway = ReportingGateway::default();
        let mut report = WorkReport::default();
        let reference = Decimal::from_int(100);
        if asks_fill {
            let sell = netted(&[("alpha", "-100"), ("beta", "-40")], reference);
            cell.place_net(&sell, at(10), &mut gateway, &mut report)?;
            let (sold, side) = gateway.placed.last().cloned().expect("the sell went out");
            assert_eq!(
                side,
                BookSide::Bid,
                "premise: a sell is an order on the bid"
            );
            gateway.reports.push(ExecutionReport {
                order_id: sold,
                venue: venue(),
                quantity: Decimal::from_int(140),
                price: Decimal::from_int(99),
                at: at(10),
            });
            let fills = cell.confirm_execution_reports(&mut gateway, at(10));
            assert_eq!(fills.len(), 1, "premise: the sell filled");
        }
        let first = gateway.placed.len();
        for second in 11..15 {
            cell.place_net(
                &one_sided_net(reference),
                at(second),
                &mut gateway,
                &mut report,
            )?;
        }
        assert_eq!(
            gateway.placed.len() - first,
            4,
            "premise: four bids went out"
        );
        let (bid, side) = gateway.placed[first].clone();
        assert_eq!(side, BookSide::Ask, "premise: a buy is an order on the ask");
        let quantity = Decimal::from_int(140);
        for (second, price) in [(20, "98"), (21, "97"), (22, "96"), (23, "95")] {
            let price = Decimal::parse(price).expect("a decimal literal");
            let _admitted = cell.admit_replacement(
                &bid,
                &object(),
                &venue(),
                side,
                quantity,
                price,
                at(second),
            )?;
            cell.record_replacement(&bid, &venue(), "r", quantity, price, at(second));
        }
        let fifth = cell.admit_replacement(
            &bid,
            &object(),
            &venue(),
            side,
            quantity,
            Decimal::from_int(94),
            at(24),
        );
        Ok((cell, fifth))
    }

    /// ADR 0285, R12-EXEC-1068. Four requotes of a bid, each moving it
    /// further behind the touch and none filled, are four withdrawals against
    /// eight placements on that side: a half, under the cancel-before-fill
    /// bound of three in four, so that gate admits the next one and always
    /// would. What marks the layering is the other side: the cell's sell
    /// filled meanwhile. With that fill the next bid requote is refused under
    /// the conduct gate, journaled; without it the same requotes are a
    /// market maker repricing and are admitted.
    ///
    /// Mutation: ignore the opposite-side fill in `layering_refusal` (treat
    /// the fills as always present, or never), and one of the two halves
    /// fails.
    #[test]
    fn a_cell_that_layers_its_bids_by_requoting_them_away_from_the_touch_while_its_asks_fill_is_refused_a_further_bid()
    -> Result<()> {
        // Premise: with no fill on the other side the same pattern is
        // admitted, so the cancel-before-fill gate does not refuse it and
        // the refusal below is the layering arm's alone.
        let (_, admitted) = layer_bids(false)?;
        assert!(
            admitted.is_ok(),
            "the cancel-before-fill gate refused a pattern under its bound: {admitted:?}"
        );

        let (cell, refused) = layer_bids(true)?;
        let error = match refused {
            Ok(_) => panic!("a bid layered while the asks filled was requoted again"),
            Err(error) => error,
        };
        assert_eq!(error.code(), "denied", "{error}");
        assert!(
            error.message().contains("layering")
                && error
                    .message()
                    .contains("requoted 4 of its last 4 buy order(s)"),
            "{error}"
        );
        assert!(
            cell.journal().entries().iter().any(|entry| matches!(
                &entry.decision,
                Decision::Refused { gate, reason }
                    if gate == GATE_CONDUCT_SPOOFING && reason.contains("layering")
            )),
            "the layering refusal was not journaled under {GATE_CONDUCT_SPOOFING}"
        );
        Ok(())
    }

    #[test]
    fn repeated_unfilled_requotes_on_one_side_of_a_book_refuse_the_next_replacement_before_risk()
    -> Result<()> {
        // R12-GOV-6126. The repricer's requote is a withdrawal and a new
        // placement sent outside `Cell::work`, so a desk that requoted an
        // unfilled order fast enough was the place-and-cancel pattern the
        // pass refuses, on the one path the conduct window never saw.
        let price = Decimal::parse("100").expect("a decimal literal");
        let mut cell = cell_with_book()?;
        deploy_marketable(&mut cell, "alpha")?;
        deploy_marketable(&mut cell, "beta")?;
        raise_signal(&mut cell, "alpha");
        raise_signal(&mut cell, "beta");
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };
        let mut report = WorkReport::default();
        cell.place_net(&one_sided_net(price), at(10), &mut gateway, &mut report)?;
        let order_id = gateway
            .placed
            .first()
            .cloned()
            .expect("the premise: one order went out");
        // The side the order rests on, which a requote keeps.
        let side = cell
            .working
            .get(&order_id)
            .map(|working| working.order.side)
            .expect("the premise: the order is working");
        let other = match side {
            BookSide::Ask => BookSide::Bid,
            BookSide::Bid => BookSide::Ask,
        };
        let requote = |cell: &mut Cell, second: i64| {
            cell.admit_replacement(
                &order_id,
                &object(),
                &venue(),
                side,
                Decimal::from_int(1),
                price,
                at(second),
            )
        };
        // Premise: requotes under the policy's minimum are admitted, each
        // recorded as the venue accepted it.
        for second in 11..14 {
            let _admitted = requote(&mut cell, second)?;
            cell.record_replacement(
                &order_id,
                &venue(),
                "r",
                Decimal::from_int(1),
                price,
                at(second),
            );
        }
        let _admitted = requote(&mut cell, 14)?;
        cell.record_replacement(
            &order_id,
            &venue(),
            "r",
            Decimal::from_int(1),
            price,
            at(14),
        );
        // Four unfilled withdrawals against five placements inside a minute:
        // past three in four, so the fifth requote is refused, journaled.
        let before = cell.journal().entries().len();
        let error = match requote(&mut cell, 15) {
            Ok(_) => panic!("a requote continuing a place-and-cancel pattern was admitted"),
            Err(error) => error,
        };
        assert_eq!(error.code(), "denied", "{error}");
        let refused = cell
            .journal()
            .entries()
            .iter()
            .skip(before)
            .filter(|entry| {
                matches!(&entry.decision, Decision::Refused { gate, .. } if gate == GATE_CONDUCT_SPOOFING)
            })
            .count();
        assert_eq!(
            refused, 1,
            "the refusal was not journaled under {GATE_CONDUCT_SPOOFING}"
        );
        // The other side of the same book has no such record.
        let _admitted = cell.admit_replacement(
            &order_id,
            &object(),
            &venue(),
            other,
            Decimal::from_int(1),
            price,
            at(15),
        )?;
        Ok(())
    }

    #[test]
    fn a_second_short_sale_that_would_exceed_the_stated_borrow_once_the_first_resting_sell_is_counted_is_refused_under_gate_borrow()
    -> Result<()> {
        // R12-REFLEX-5038. The borrow check judged each sale alone against
        // the venue's statement, so two sales each within it went out
        // together and borrowed twice what the venue said it would lend. The
        // venue states three; each net below sells two, and the first rests
        // unfilled.
        use crate::funding::{BorrowAvailability, FundingRate};
        use qip_core::dec;
        let instrument = object().as_str().to_string();
        let armed = || -> Result<Cell> {
            let config = CellConfig::new(CELL, "europe-west2")
                .with_venue(venue())
                .with_borrow_required();
            let features =
                FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
            let mut cell = Cell::new(config, features)?;
            cell.track(book());
            deploy_marketable(&mut cell, "alpha")?;
            deploy_marketable(&mut cell, "beta")?;
            raise_signal(&mut cell, "alpha");
            raise_signal(&mut cell, "beta");
            cell.set_borrow_availability(
                instrument.clone(),
                BorrowAvailability::available(dec!("3")),
            );
            cell.set_funding_rate(instrument.clone(), FundingRate::new(Decimal::ZERO));
            Ok(cell)
        };
        let sale = || netted(&[("alpha", "-1"), ("beta", "-1")], Decimal::from_int(100));
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };

        // Premise: one sale of two, within the three stated, goes, and rests
        // as an open sell the cell holds.
        let mut cell = armed()?;
        let mut report = WorkReport::default();
        cell.place_net(&sale(), at(10), &mut gateway, &mut report)?;
        assert_eq!(gateway.placed.len(), 1, "premise: {:?}", report.refusals);
        assert_eq!(
            cell.resting_sells(&venue(), &object()),
            Decimal::from_int(2),
            "premise: the first sale rests unfilled"
        );

        // The second sale is within the statement alone and past it with the
        // first counted: four borrowed against three.
        let before = cell.journal().entries().len();
        let second = cell.place_net(&sale(), at(11), &mut gateway, &mut report);
        assert_eq!(
            gateway.placed.len(),
            1,
            "a second sale past the stated borrow reached the venue: {second:?}"
        );
        let gates: Vec<String> = cell
            .journal()
            .entries()
            .iter()
            .skip(before)
            .filter_map(|entry| match &entry.decision {
                Decision::Refused { gate, reason } if gate == GATE_BORROW => Some(reason.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(gates.len(), 1, "not refused under {GATE_BORROW}: {gates:?}");
        assert!(gates[0].contains("needs 4 borrowed"), "{}", gates[0]);
        Ok(())
    }

    #[test]
    fn a_short_sale_is_refused_when_the_venue_states_no_borrow() -> Result<()> {
        // R12-REFLEX-5038. The cell held funding and borrow state that
        // nothing wrote and nothing read: a sale needing borrow the venue
        // said it could not lend went out on the strength of the cell never
        // having asked. `send_on` sells one unit and the cell holds none, so
        // every send below needs one unit borrowed.
        use crate::funding::{BorrowAvailability, FundingRate};
        use qip_core::dec;
        let armed = || -> Result<Cell> {
            let config = CellConfig::new(CELL, "europe-west2")
                .with_venue(venue())
                .with_borrow_required();
            let features =
                FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
            let mut cell = Cell::new(config, features)?;
            cell.track(book());
            raise_signal(&mut cell, "alpha");
            Ok(cell)
        };
        let grounds = |cell: &Cell| {
            vec![Ground::Evidence(format!(
                "journal:signal_raised:{}",
                cell.signal_sequences["alpha"]
            ))]
        };
        let instrument = object().as_str().to_string();
        let mut gateway = ClassedGateway {
            simulated: true,
            placed: Vec::new(),
        };

        // Premise: with borrow and funding stated, the sale goes.
        let mut cell = armed()?;
        cell.set_borrow_availability(
            instrument.clone(),
            BorrowAvailability::available(dec!("10")),
        );
        cell.set_funding_rate(instrument.clone(), FundingRate::new(Decimal::ZERO));
        let held = grounds(&cell);
        send_on(&mut cell, held, &mut gateway)?;
        assert_eq!(
            gateway.placed.len(),
            1,
            "the premise failed: the stated sale was refused"
        );

        type Statement = (Option<BorrowAvailability>, Option<FundingRate>);
        let refused: [(&str, Statement); 4] = [
            ("nothing stated", (None, None)),
            (
                "the venue states it lends none",
                (
                    Some(BorrowAvailability::unavailable()),
                    Some(FundingRate::new(Decimal::ZERO)),
                ),
            ),
            (
                "the venue lends less than the sale needs",
                (
                    Some(BorrowAvailability::available(dec!("0.5"))),
                    Some(FundingRate::new(Decimal::ZERO)),
                ),
            ),
            (
                "borrow stated and no funding rate",
                (Some(BorrowAvailability::available(dec!("10"))), None),
            ),
        ];
        for (case, (borrow, funding)) in refused {
            let mut cell = armed()?;
            if let Some(borrow) = borrow {
                cell.set_borrow_availability(instrument.clone(), borrow);
            }
            if let Some(funding) = funding {
                cell.set_funding_rate(instrument.clone(), funding);
            }
            let before = cell.journal().entries().len();
            let grounds = grounds(&cell);
            let error = match send_on(&mut cell, grounds, &mut gateway) {
                Ok(placed) => panic!("{case}: the sale was sent: {placed:?}"),
                Err(error) => error,
            };
            assert_eq!(error.code(), "denied", "{case}: {error}");
            assert_eq!(
                gateway.placed.len(),
                1,
                "{case}: the venue was called anyway"
            );
            let gates: Vec<String> = cell
                .journal()
                .entries()
                .iter()
                .skip(before)
                .filter_map(|entry| match &entry.decision {
                    Decision::Refused { gate, .. } => Some(gate.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(gates, vec![GATE_BORROW.to_string()], "{case}");
        }
        Ok(())
    }

    #[test]
    fn a_fully_offsetting_net_is_out_of_cap_by_arithmetic_and_is_never_crossed() -> Result<()> {
        // §27.1's flagship case, and the one this cap cannot admit. The matched
        // size is `min(buy, sell)` over a denominator of `buy + sell`, so the
        // ratio tops out at one half and hits it exactly when the two sides
        // cancel — always above forty percent. The test exists so the
        // divergence is asserted rather than merely described in a comment
        // somebody may later delete as stale.
        let mut cell = cell_with_book()?;
        let opposed = netted(
            &[("alpha", "100"), ("beta", "-100")],
            Decimal::parse("100").expect("a decimal literal"),
        );
        // Premise: the sides really do cancel, so this is the full-offset case
        // and not merely a large partial one.
        assert!(
            opposed.net_size.is_zero(),
            "the premise needs a total offset"
        );

        let mut report = WorkReport::default();
        let crossed = cell.cross_internally(&opposed, at(10), &mut report);
        cell.settle_cross(&opposed, crossed, None, at(10), &mut report);

        assert!(
            report.crosses.is_empty(),
            "a fully offsetting net was crossed, so the cap arithmetic has \
             changed and the comment explaining it is now wrong"
        );
        assert!(
            report
                .refusals
                .iter()
                .any(|(gate, _)| gate == "internal_cross_cap"),
            "the full offset was neither crossed nor refused by the cap: {:?}",
            report.refusals
        );
        Ok(())
    }

    #[test]
    fn a_book_with_no_mid_refuses_the_cross_rather_than_pricing_it_from_the_intent() -> Result<()> {
        // The fallback §27.1 forbids is exactly the one a careless
        // implementation reaches for when the book is silent. There is no
        // price neither side chose available, so there is no cross.
        let config = CellConfig::new(CELL, "europe-west2").with_venue(venue());
        let features = FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
        let mut cell = Cell::new(config, features)?;
        cell.track(VenueState::aggregated(object(), venue(), VenueStatus::Open));
        // Premise: this book genuinely serves no mid, so the refusal below is
        // about the price and not about something else.
        assert!(
            cell.liquidity()
                .get(&venue(), &object())
                .and_then(|state| state.mid())
                .is_none(),
            "the fixture book serves a mid, so nothing would be refused"
        );

        let mut report = WorkReport::default();
        let net_intent = offsetting_net(Decimal::parse("12345").expect("a decimal literal"));
        let crossed = cell.cross_internally(&net_intent, at(10), &mut report);
        cell.settle_cross(&net_intent, crossed, None, at(10), &mut report);

        assert!(report.crosses.is_empty(), "a cross was priced with no mid");
        assert!(
            report
                .refusals
                .iter()
                .any(|(gate, _)| gate == "internal_cross_price"),
            "the refusal did not name the pricing gate: {:?}",
            report.refusals
        );
        Ok(())
    }

    #[test]
    fn a_cross_whose_seller_leg_would_overflow_books_nothing_on_either_side() -> Result<()> {
        // The seller's cash sits at the top of the representable range, so
        // receiving the notional overflows. The buyer's leg is fine on its
        // own — and that is the trap: booked leg by leg, the buyer would be
        // long a lot and short the cash before the seller's overflow was
        // found, and the two books would no longer sum to zero. Neither side
        // may move, and the cell must halt on the disagreement.
        let mut cell = cell_with_book()?;
        let alpha = StrategyId::new("alpha");
        let beta = StrategyId::new("beta");
        cell.strategy_cash
            .insert(beta.as_str().to_string(), Decimal::MAX);
        let cross = InternalCross {
            object_id: object(),
            venue: venue(),
            quantity: Decimal::parse("10").expect("a decimal literal"),
            price: price(),
            bought: vec![alpha.clone()],
            sold: vec![beta.clone()],
        };
        // Premise: the seller's leg really cannot be represented, and the
        // buyer's really can — so what follows is about atomicity and not
        // about a cross that would have failed on the first leg.
        let notional = cross
            .quantity
            .checked_mul(cross.price)
            .expect("the fixture notional is representable");
        assert!(
            Decimal::MAX.checked_add(notional).is_none(),
            "the premise failed: the seller's cash does not overflow"
        );
        assert!(
            Decimal::ZERO.checked_add(cross.quantity).is_some()
                && Decimal::ZERO.checked_add(-notional).is_some(),
            "the premise failed: the buyer's leg overflows on its own"
        );

        cell.book_cross(&cross, at(10));

        assert!(
            cell.strategy_position(&alpha, &venue(), &object())
                .is_zero(),
            "the buyer's lot was booked although the seller's leg could not be"
        );
        assert!(
            cell.strategy_cash(&alpha).is_zero(),
            "the buyer's cash was moved although the seller's leg could not be"
        );
        assert!(
            cell.strategy_position(&beta, &venue(), &object()).is_zero(),
            "the seller's lot was moved on a leg that overflowed"
        );
        assert_eq!(
            cell.strategy_cash(&beta),
            Decimal::MAX,
            "the seller's cash moved on a leg that overflowed"
        );
        assert!(
            cell.is_halted(),
            "a cross the books could not settle did not halt the cell"
        );
        Ok(())
    }

    // --- the interval (§27.1 "per instrument per interval") -----------------

    fn cell_with_interval(interval: CrossingInterval) -> Result<Cell> {
        let config = CellConfig::new(CELL, "europe-west2")
            .with_venue(venue())
            .with_crossing_interval(interval)?;
        let features = FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
        let mut cell = Cell::new(config, features)?;
        cell.track(book());
        Ok(cell)
    }

    fn price() -> Decimal {
        Decimal::parse("100").expect("a decimal literal")
    }

    /// Run one net through the crossing seam as `place_net` would, on a
    /// fresh pass, and return what was crossed.
    fn judge(cell: &mut Cell, net_intent: &NetIntent, now: Timestamp) -> WorkReport {
        cell.pass = cell.pass.saturating_add(1);
        let mut report = WorkReport::default();
        let crossed = cell.cross_internally(net_intent, now, &mut report);
        cell.settle_cross(net_intent, crossed, None, now, &mut report);
        report
    }

    fn refused_under(report: &WorkReport, gate: &str) -> bool {
        report.refusals.iter().any(|(g, _)| g == gate)
    }

    #[test]
    fn with_an_interval_two_strategies_cancelling_completely_inside_a_larger_window_both_fill_at_the_mid()
    -> Result<()> {
        // §27.1's flagship case, reachable once the cap is measured per
        // interval. Pass one is a one-sided 400 on the instrument; pass two
        // is a 100 against a 100. Over the two-pass window that is 100
        // crossed of 600 gross — a sixth, well under two fifths — so the
        // full cancellation crosses, at the mid, and both sides are named.
        let mut cell = cell_with_interval(CrossingInterval::Passes(3))?;
        let mid = cell
            .liquidity()
            .get(&venue(), &object())
            .and_then(|state| state.mid())
            .expect("the fixture book serves a mid");

        let one_sided = netted(&[("alpha", "400")], price());
        let first = judge(&mut cell, &one_sided, at(10));
        assert!(
            first.crosses.is_empty(),
            "a one-sided net has nothing to cross"
        );

        let opposed = netted(&[("alpha", "100"), ("beta", "-100")], price());
        // Premise: the sides really cancel, and without the interval this
        // very net is refused — the default the cited test holds — so what
        // admits it below is the window and nothing else.
        assert!(
            opposed.net_size.is_zero(),
            "the premise needs a total offset"
        );
        let mut per_net = cell_with_book()?;
        let refused = judge(&mut per_net, &opposed, at(11));
        assert!(
            refused.crosses.is_empty() && refused_under(&refused, "internal_cross_cap"),
            "the premise failed: the per-net default admitted a full cancellation"
        );

        let second = judge(&mut cell, &opposed, at(11));
        assert_eq!(
            second.crosses.len(),
            1,
            "the full cancellation was not crossed inside the window: {:?}",
            second.refusals
        );
        let cross = &second.crosses[0];
        assert_eq!(
            cross.quantity,
            Decimal::parse("100").expect("a decimal literal")
        );
        assert_eq!(cross.price, mid, "the cross was not priced at the mid");
        assert_eq!(cross.bought, vec![StrategyId::new("alpha")]);
        assert_eq!(cross.sold, vec![StrategyId::new("beta")]);
        Ok(())
    }

    #[test]
    fn a_run_of_full_cancellations_is_refused_once_it_is_two_fifths_of_the_window() -> Result<()> {
        // The persistent internal market the cap exists to prevent, built
        // one pass at a time. Passes one to three: 100 against 100 each. The
        // first is refused (100 of 200), the second admitted (100 of 400),
        // the third admitted (200 of 600). The fourth sees passes two to
        // four only — 300 crossed of 600 gross, half — and is refused. If
        // pass one were still counted the fourth would read 300 of 800 and
        // pass, so this also holds that a `Passes` window forgets.
        let mut cell = cell_with_interval(CrossingInterval::Passes(3))?;
        let opposed = netted(&[("alpha", "100"), ("beta", "-100")], price());
        let outcomes: Vec<bool> = (1..=4)
            .map(|pass| {
                let report = judge(&mut cell, &opposed, at(pass));
                !report.crosses.is_empty()
            })
            .collect();
        assert_eq!(
            outcomes,
            vec![false, true, true, false],
            "crossed-per-pass did not follow the rolling cap"
        );
        Ok(())
    }

    #[test]
    fn a_span_interval_forgets_nets_older_than_the_span() -> Result<()> {
        let mut cell =
            cell_with_interval(CrossingInterval::Span(qip_core::Duration::from_secs(10)))?;
        let one_sided = netted(&[("alpha", "400")], price());
        let opposed = netted(&[("alpha", "100"), ("beta", "-100")], price());
        judge(&mut cell, &one_sided, at(0));
        // Premise: inside the span the one-sided gross admits the cross.
        let inside = judge(&mut cell, &opposed, at(5));
        assert_eq!(
            inside.crosses.len(),
            1,
            "the premise failed: {:?}",
            inside.refusals
        );
        // Thirty seconds on, both earlier nets are outside the ten-second
        // span and the same cancellation is judged on its own again.
        let outside = judge(&mut cell, &opposed, at(35));
        assert!(
            outside.crosses.is_empty() && refused_under(&outside, "internal_cross_cap"),
            "a net outside the span still counted towards the window: {outside:?}"
        );
        Ok(())
    }

    #[test]
    fn with_no_interval_the_window_is_never_written() -> Result<()> {
        // The default must be today's behaviour exactly, and "exactly"
        // includes allocating nothing: a history that accumulated while
        // unread would be a bound with nothing behind it.
        let mut cell = cell_with_book()?;
        assert!(
            cell.config().crossing_interval.is_none(),
            "the premise is the default"
        );
        judge(&mut cell, &offsetting_net(price()), at(10));
        judge(&mut cell, &offsetting_net(price()), at(11));
        assert!(
            cell.crossing_history.is_empty(),
            "the per-net default kept a crossing history: {:?}",
            cell.crossing_history
        );
        Ok(())
    }

    #[test]
    fn a_window_that_hit_its_bound_refuses_rather_than_measuring_part_of_itself() -> Result<()> {
        // A `Span` long enough to hold everything, fed one net per pass past
        // the bound. The 1,025th net finds a truncated history and is
        // refused under the window gate — not admitted against a gross that
        // is missing its oldest sample, and not silently trimmed.
        let mut cell =
            cell_with_interval(CrossingInterval::Span(qip_core::Duration::from_hours(1)))?;
        let one_sided = netted(&[("alpha", "400")], price());
        for pass in 0..MAX_CROSSING_WINDOW_SAMPLES {
            judge(&mut cell, &one_sided, at(pass as i64));
        }
        let opposed = netted(&[("alpha", "100"), ("beta", "-100")], price());
        let report = judge(&mut cell, &opposed, at(MAX_CROSSING_WINDOW_SAMPLES as i64));
        assert!(
            report.crosses.is_empty(),
            "a cross was admitted against a partial window"
        );
        assert!(
            refused_under(&report, "internal_cross_window"),
            "the refusal did not name the window gate: {:?}",
            report.refusals
        );
        Ok(())
    }

    #[test]
    fn an_empty_or_oversized_interval_is_refused_at_configuration() {
        for interval in [
            CrossingInterval::Passes(0),
            CrossingInterval::Span(qip_core::Duration::ZERO),
            CrossingInterval::Span(qip_core::Duration::from_secs(-1)),
            CrossingInterval::Passes(u32::try_from(MAX_CROSSING_WINDOW_SAMPLES + 1).expect("fits")),
        ] {
            assert!(
                CellConfig::new(CELL, "europe-west2")
                    .with_crossing_interval(interval)
                    .is_err(),
                "{interval:?} was accepted, and would measure the cap against nothing or \
                 against less than it names"
            );
        }
        assert!(
            CellConfig::new(CELL, "europe-west2")
                .with_crossing_interval(CrossingInterval::Passes(1))
                .is_ok(),
            "a one-pass interval is the per-net reading with accounting on, and is valid"
        );
    }
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod polled_halt_tests {
    //! §46.2's second wire, at the seam the node drives: what each reading
    //! of the flag does to the cell, and that no other wire releases it.

    use super::*;
    use qip_feature_dag::engine::FeatureEngine;
    use qip_feature_dag::state::MarketState;

    fn cell() -> Result<Cell> {
        // A venue, because `CellConfig::validate` refuses a cell that has
        // none: these tests are about the halt wire, not about assembly.
        let config = CellConfig::new("london-1", "europe-west2").with_venue(VenueId::new("XLON"));
        let features = FeatureEngine::new(MarketState::default(), qip_core::Duration::from_secs(5));
        Cell::new(config, features)
    }

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_secs(1_700_000_000).saturating_add(qip_core::Duration::from_secs(seconds))
    }

    #[test]
    fn every_content_the_flag_can_hold_reads_the_way_the_wire_needs() {
        // The two words, the empty file, and everything else. Everything
        // else halts: a flag whose content cannot be understood is a wire
        // whose state is unknown, and a kill switch fails engaged.
        assert_eq!(
            PolledHalt::from_content(b""),
            PolledHalt::Engaged("the flag is present".to_string())
        );
        assert_eq!(
            PolledHalt::from_content(b"engaged\n"),
            PolledHalt::Engaged("the flag is present".to_string())
        );
        assert_eq!(
            PolledHalt::from_content(b"engaged: drill 7\n"),
            PolledHalt::Engaged("drill 7".to_string())
        );
        assert_eq!(
            PolledHalt::from_content(b" released \n"),
            PolledHalt::Released
        );
        assert!(
            matches!(
                PolledHalt::from_content(b"release"),
                PolledHalt::Unreadable(_)
            ),
            "a near-miss of the release word must not release"
        );
        assert!(matches!(
            PolledHalt::from_content(b"\xff\xfe"),
            PolledHalt::Unreadable(_)
        ));
        let oversized = vec![b'e'; PolledHalt::MAX_CONTENT_BYTES + 1];
        assert!(matches!(
            PolledHalt::from_content(&oversized),
            PolledHalt::Unreadable(_)
        ));
        for (reading, halts) in [
            (PolledHalt::Absent, false),
            (PolledHalt::Released, false),
            (PolledHalt::Engaged("x".to_string()), true),
            (PolledHalt::Unreadable("x".to_string()), true),
        ] {
            assert_eq!(reading.halts(), halts, "{reading:?}");
        }
    }

    #[test]
    fn an_unreadable_flag_halts_and_an_absent_one_releases_and_the_chain_says_which() -> Result<()>
    {
        let mut cell = cell()?;
        assert!(!cell.is_halted(), "the premise is a running cell");

        cell.apply_polled_halt(
            PolledHalt::Unreadable("permission denied".to_string()),
            at(1),
        );
        assert!(cell.is_halted(), "an unreadable flag did not halt the cell");
        assert!(
            cell.polled_halt()
                .is_some_and(|reason| reason.contains("permission denied")),
            "the halt does not carry the read failure: {:?}",
            cell.polled_halt()
        );
        // Re-reading the same state is one halt, not a second chain entry.
        let entries = cell.journal().entries().len();
        cell.apply_polled_halt(PolledHalt::Engaged("still".to_string()), at(2));
        assert_eq!(
            cell.journal().entries().len(),
            entries,
            "a re-read was journaled as a new halt"
        );

        cell.apply_polled_halt(PolledHalt::Absent, at(3));
        assert!(
            !cell.is_halted(),
            "an absent flag did not release the polled halt"
        );
        let last = cell
            .journal()
            .entries()
            .last()
            .expect("the release was journaled");
        assert_eq!(last.decision.kind(), "halt_changed");
        assert!(
            format!("{:?}", last.decision).contains("polled halt flag is absent"),
            "the release entry does not name the wire: {:?}",
            last.decision
        );
        Ok(())
    }

    #[test]
    fn the_polled_wire_and_the_kill_switch_release_each_other_never() -> Result<()> {
        // Two wires that shared a release would share a failure. With both
        // engaged, clearing one leaves the cell exactly as halted, and the
        // chain entry for the polled release says so rather than reading as
        // a resumed cell.
        let mut cell = cell()?;
        cell.apply_polled_halt(PolledHalt::Engaged("drill".to_string()), at(1));
        cell.autonomy_mut()
            .kill_switch_mut()
            .trip_global(at(2), "operator", "drill");
        assert!(cell.is_halted(), "the premise needs both wires engaged");

        cell.apply_polled_halt(PolledHalt::Released, at(3));
        assert!(
            cell.is_halted(),
            "releasing the polled wire released a kill switch it does not own"
        );
        let last = cell.journal().entries().last().expect("journaled");
        assert!(
            matches!(last.decision, Decision::HaltChanged { halted: true, .. }),
            "the polled release entry claims the cell resumed: {:?}",
            last.decision
        );
        Ok(())
    }
}
