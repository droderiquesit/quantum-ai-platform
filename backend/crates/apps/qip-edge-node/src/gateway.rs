//! The node's venue seam: where the cell's orders meet a matching engine, and
//! where a deployment chooses which one.
//!
//! Until this module existed the node held a [`Cell`] and no gateway at all —
//! the venue adapter framework lived in `qip-brokers` and shipped in nothing.
//! [`SimulatedGateway`] was the composition that fixed that: it implements the
//! cell's [`Placer`] on top of [`SimulatedExchange`], so an order the cell
//! places clears the same price-time matching, the same lot and tick
//! admission, the same commission arithmetic and the same rejection draw the
//! broker test suite proves.
//!
//! [`RestGateway`] is the second composition, and the one that changes what
//! this binary is. It implements the same [`Placer`] on top of
//! [`RestOrderEntryAdapter`], which opens a socket. [`NodeGateway`] is the
//! choice between them, and [`crate::venue`] is where that choice is made,
//! refused and announced.
//!
//! # What carries over from the pieces, and what does not
//!
//! * **Fills reach the cell on two channels, and the channels are different
//!   code.** The order-entry channel is [`Placer::execution_reports`]: the
//!   fills the venue returned on acceptance, and — for the simulated venue —
//!   what `query_order` says has since traded on an order that rested. That
//!   is what turns a sent order into a fill inside the cell. The drop copy is
//!   [`SimulatedGateway::drain_drop_copies`], read from the venue's *clearing
//!   ledger* rather than from its acknowledgements, so the reconciler compares
//!   two records the venue built separately. Until this split existed the
//!   gateway handed the acknowledgement's fills to the drop-copy channel and
//!   the cell wrote a fill on acceptance, so the two channels agreed with each
//!   other by construction and disagreed with the book: an order that rested
//!   was a break on the pass it was sent.
//! * **`is_simulated` is read from the adapter, never from configuration.**
//!   The flag that decides whether a fill is paper comes from the thing that
//!   produced the fill. What that flag *means* differs between the two, and the
//!   difference is the most important sentence in this module: for
//!   [`SimulatedGateway`] it is a fact about a book held in this process, and
//!   for [`RestGateway`] it is a claim about an endpoint that nothing here can
//!   check. See [`RestGateway`].
//! * **A listing invented here says so** — and only the simulated venue invents
//!   one. An instrument the simulator has not seen is listed on demand with
//!   provenance stamped synthetic, because a listing a simulator made up must
//!   never read as market data. A real venue has its own reference data and
//!   there is nothing here that would add to it.
//! * **And it is invented only where governance permits it**
//!   (R12-COVERAGE-5107). Listing on demand brings an instrument into
//!   existence at the venue, so it asks the gateway's own
//!   `CreationPermissions` register for an admission to create and an
//!   admission to list exactly that instrument here, each of which needs a
//!   recorded venue, product and jurisdiction permission. Until 2026-10-24
//!   it asked for `List` alone, and the venue invented the instrument's
//!   record under no permission to create it. [`SimulatedGateway::new`] gives it no
//!   register at all, so a gateway nobody has handed permissions to refuses
//!   every instrument it does not already list, whether it arrives by
//!   placement, by a seeded touch or from a tape.
//! * **A listing is not a standing permission.** Every placement, every
//!   release of a held order and every seed against an instrument already
//!   listed is admitted again, against the register the gateway holds at
//!   that moment. Until this was so, the admission was asked for once, at
//!   the listing, and an instrument whose permission
//!   [`SimulatedGateway::permit_listings`] had since withdrawn kept trading
//!   and kept taking seeded depth on the strength of a register nobody held
//!   any more. A lapsed permission is now refused as `denied`, before the
//!   venue sees anything.
//! * **Permission to list is not permission to seed.** A seeded touch puts
//!   liquidity into the market, which is EXEC-007's `Seed` and not its
//!   `List`, so [`SimulatedGateway::seed_touch`] asks for a `Seed` admission
//!   for exactly that instrument here as well as the `List` one, and asks
//!   for it first, so a refused seed lists nothing either.
//!
//! [`Cell`]: qip_edge::cell::Cell

use crate::feed::{FEED_VARIABLE, SIMULATED_FEED};
use crate::venue::{ADAPTER_VARIABLE, LiveVenueChoice, VenueChoice};
use qip_brokers::adapter::{NativeInstruction, PositionSnapshot, VenueAdapter};
use qip_brokers::connection::ConnectionPhase;
use qip_brokers::credential::{
    RequirementKind, VenueCredential, requirements_of_kind, standard_requirements,
};
use qip_brokers::exchange::{ExchangeSettings, POST_ONLY, SimulatedDepth, SimulatedExchange};
use qip_brokers::rest::{RestOrderEntryAdapter, RestOrderStats};
use qip_contracts::message::BookSide;
use qip_contracts::replay::ReplayAssumptions;
use qip_contracts::venue::{VenueId, VenueStatus};
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::ids::{ObjectId, OrderId};
use qip_core::time::{Duration, Timestamp};
use qip_edge::cell::{ExecutionReport, Placer, QuoteTerms, SettlementReport, UnreleasedOrder};
use qip_edge::dispersion::DEFAULT_DISPERSION_BOUND;
use qip_edge::dropcopy::DropCopyFill;
use qip_edge::resume::VenueAccount;
use qip_edge::settlement::SettlementTerms;
use qip_execution_engine::broker::Broker;
use qip_execution_engine::creation::{
    CreationAction, CreationAdmission, CreationPermissions, CreationRequest,
};
use qip_execution_engine::order::{Order, OrderType, Side};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use std::collections::{BTreeMap, BTreeSet};

/// The finest step the synthetic listing trades in.
///
/// One billionth — the smallest representable `Decimal` step — so any positive
/// price and quantity the cell computes is admissible. A real venue's lot and
/// tick come from its reference data; a synthetic listing has none, and
/// inventing a coarser step would refuse orders for a reason the venue never
/// stated.
const SYNTHETIC_STEP: Decimal = Decimal::from_raw(1);

/// What a listing this process invented says about leaving the position.
///
/// The step above is chosen in the permissive direction because a coarser grid
/// would refuse orders the venue never refused, and that is safe: a lot size is
/// inert outside the matching engine. A liquidity profile is not. It is read by
/// `MinLiquidity` and `MaxDaysToLiquidate`, whose whole job is to veto, and by
/// the liquidity ladder that prices an exit — so the permissive direction here
/// is the direction that lets a control fail to fire. This listing is invented
/// on demand for an instrument nobody in this process has measured, so every
/// figure is chosen so that the record can only ever tighten a control:
///
/// * **No volume at all**, so [`LiquidityProfile::days_to_exit`] returns
///   `None` rather than a fast estimate, and `days_to_liquidate` below is the
///   only guide anything has. A depth of zero beside it, because a book with
///   depth at the touch and no volume behind it is a measurement contradicting
///   itself.
/// * **Twenty-five basis points and three sessions**, the figures the
///   committed catalogue states for the two records no tape in this repository
///   covers. Same situation, same answer, and stated in one register so an
///   operator reading a risk report cannot tell from the numbers which file
///   the caution came from.
/// * **Five percent participation**, half the house rate, for the same reason.
/// * **Not negotiated**: the venue matches it on a price-time book in this
///   process, and saying otherwise would misplace it on the ladder's private
///   rung.
///
/// Nothing reads this today — `SimulatedExchange` uses a listing's symbol, lot
/// and tick and nothing else — and that is exactly why it is stated rather than
/// defaulted. The next reader inherits whichever it is.
fn invented_listing_liquidity() -> LiquidityProfile {
    LiquidityProfile {
        average_daily_volume: Decimal::ZERO,
        typical_spread_bps: 25.0,
        top_of_book_depth: Decimal::ZERO,
        days_to_liquidate: 3.0,
        max_participation_rate: 0.05,
        is_negotiated: false,
    }
}

/// How many resting orders the gateway will follow at the venue.
///
/// The cell holds at most `qip_edge::MAX_OPEN_ORDERS` open, so this bound is
/// never the binding one in the assembled node; it is here so the gateway's
/// own memory is bounded by its own rule rather than by a caller's. At the
/// bound `place` refuses before the venue sees the order, because an order
/// the gateway could not follow is an order whose later fill it could not
/// report.
pub const MAX_WORKING_ORDERS: usize = 1_024;

/// The most lag the simulated gateway will release a held order under
/// (ADR 0084 §3 and §4).
///
/// The same number the cell's dispersion gate admits a cycle on, and for the
/// reason it is that number: a leg released more than the bound after its
/// instant has arrived outside the window its cycle was admitted on, and
/// sending it anyway is the exposure the release schedule was computed to
/// prevent. It is withdrawn instead and reported through
/// [`Placer::unreleased`]. A deployment that has measured its venues sets a
/// tighter one with [`SimulatedGateway::with_release_tolerance`].
///
/// **What this means on the simulated arm.** The gateway is driven by the
/// pass instant and can release a held order only on a pass, so a held order
/// is released late by however long the node waited between passes. With no
/// latency model every offset is zero, nothing is held and nothing is late;
/// the day a latency model makes an offset non-zero, a node whose passes are
/// further apart than this tolerance will withdraw every held leg, and the
/// cell will halt on the first. That is the honest state — refuse rather
/// than send late — and it is stated here so nobody reads a withdrawal as a
/// venue's fault.
pub const DEFAULT_RELEASE_TOLERANCE: Duration = DEFAULT_DISPERSION_BOUND;

/// An order the cell placed for release at an instant the gateway had not
/// reached yet, held until a pass reaches it.
#[derive(Debug)]
struct HeldOrder {
    order_id: String,
    object_id: ObjectId,
    venue: VenueId,
    side: BookSide,
    quantity: Decimal,
    price: Decimal,
    /// Sent only to rest: through the venue's declared `post_only`
    /// extension, so the venue rejects it rather than letting it take.
    resting_only: bool,
}

/// An order the venue accepted and has not finished with, as the gateway
/// follows it.
#[derive(Debug)]
struct WorkingOrder {
    /// What has been reported to the cell so far, so a later poll reports
    /// only the difference.
    reported: Decimal,
    /// The limit the order rests at. A resting order trades at its own
    /// price — it is the maker — so the difference a poll finds traded is
    /// reported at this price.
    limit: Decimal,
    /// Whether the venue took it through its native `post_only` door.
    resting_only: bool,
}

/// The variable naming the settlement terms the simulated venue settles on
/// (ADR 0530): `instant`, `T+0`, `T+1` or `T+2` on the weekday calendar.
pub const SETTLEMENT_VARIABLE: &str = "QIP_VENUE_SETTLEMENT";

/// Read [`SETTLEMENT_VARIABLE`]. Unset or blank is `instant`, which is what
/// the simulator was before it had a settlement clock and what every venue
/// this node drives still is unless an operator states a cycle; anything
/// [`SettlementTerms::parse`] does not accept stops the process naming the
/// forms it does.
pub fn parse_settlement(value: Option<&str>) -> Result<SettlementTerms> {
    match value.map(str::trim) {
        None | Some("") => Ok(SettlementTerms::instant()),
        Some(text) => SettlementTerms::parse(text).map_err(|error| {
            Error::invalid(format!(
                "configuration: {SETTLEMENT_VARIABLE}={text:?} is not `instant`, `T+0`, `T+1` or \
                 `T+2`: {}",
                error.message()
            ))
        }),
    }
}

#[derive(Debug)]
pub struct SimulatedGateway {
    exchange: SimulatedExchange,
    venue: VenueId,
    /// Reports awaiting collection by the order-entry channel.
    reports: Vec<ExecutionReport>,
    /// Orders that rested, followed until the venue closes them. Bounded by
    /// [`MAX_WORKING_ORDERS`].
    working: BTreeMap<String, WorkingOrder>,
    /// The latest pass instant this gateway has been handed through
    /// [`Self::advance_to`] — the assembly instant until the first pass.
    /// Never a clock: the node's loop reads the clock once per turn and
    /// hands the same `now` here and to the cell, so a replay of the same
    /// passes releases the same orders in the same order (ADR 0084 §3).
    now: Timestamp,
    /// Orders placed for release at an instant past `now`, keyed on that
    /// instant so a pass releases them in instant order. Counted against
    /// [`MAX_WORKING_ORDERS`] with the working set, because a held order is
    /// one this gateway has promised to follow.
    held: BTreeMap<Timestamp, Vec<HeldOrder>>,
    /// See [`DEFAULT_RELEASE_TOLERANCE`].
    release_tolerance: Duration,
    /// Whether the venue is withholding its custody statement (R12-RES-7099).
    /// Set by the node from its custody-silence flag before each pass and
    /// recorded in the pass marker, so a replay withholds it on the same
    /// passes. False on a venue nobody has silenced: it states every pass.
    custody_silenced: bool,
    /// What every listing, placement and seed is admitted against, at the
    /// moment it is made. `None` until [`Self::permit_listings`] supplied
    /// it, and while it is `None` every one of them is refused. Boxed so the
    /// gateway, and the
    /// `NodeGateway` variant holding it, grow by a pointer rather than by a
    /// register.
    listing: Option<Box<ListingAuthority>>,
    /// The trading status this venue declares per instrument, where it has
    /// declared one other than open (R12-TICK-2044): what the feed
    /// publishes as a status line beside the depth. Bounded by the listed
    /// instruments, since only a listed instrument has a status to declare.
    /// Held in [`Notices`] with the unreleased orders.
    notices: Box<Notices>,
}

/// What the venue holds for the cell outside the order path: orders
/// withdrawn at release, and the statuses it has declared. Boxed together
/// so the `NodeGateway` variant holding the gateway grows by a pointer.
#[derive(Debug, Default)]
struct Notices {
    /// Orders withdrawn at release because their instant was further past
    /// than the gateway's `release_tolerance`, awaiting collection by
    /// the cell.
    unreleased: Vec<UnreleasedOrder>,
    statuses: BTreeMap<ObjectId, VenueStatus>,
    /// The venue's settlement clock (ADR 0530).
    settlement: SettlementClock,
}

/// When this venue settles what it filled, and what it has filled and not
/// yet settled (ADR 0530).
///
/// The simulator's own fact, as its matching is: a venue on instant terms
/// credits proceeds when it reports the fill and holds nothing here, which
/// is what every simulated venue was before this record. A venue on a cycle
/// remembers each order whose fills it has reported, and when the pass
/// clock reaches the instant [`SettlementTerms::available_at`] gives for the
/// order's latest fill it reports the order settled, once.
///
/// Keyed by the order and dated from its *latest* reported fill, so the
/// earlier fills of an order that filled across days settle with the last
/// one: cash late rather than early, never the reverse, and one `Settled`
/// per order is what the ledger books (ADR 0440 decision 5). A fill on the
/// order after its settlement starts a new entry, and a second `Settled`.
/// Bounded by the orders filled inside one settlement cycle, which the
/// terms' own roll bound limits; nothing here grows with history.
#[derive(Debug, Default)]
struct SettlementClock {
    terms: Option<SettlementTerms>,
    /// Order id, as the cell knows it, to the latest fill reported on it.
    unsettled: BTreeMap<String, Timestamp>,
    /// Settlements reported by a pass and not yet collected by the cell.
    settled: Vec<SettlementReport>,
}

impl SettlementClock {
    fn on_cycle(&self) -> Option<&SettlementTerms> {
        self.terms.as_ref().filter(|terms| !terms.is_instant())
    }

    fn filled(&mut self, order_id: &str, at: Timestamp) {
        if self.on_cycle().is_none() {
            return;
        }
        let latest = self.unsettled.entry(order_id.to_string()).or_insert(at);
        if at > *latest {
            *latest = at;
        }
    }
}

/// The recorded permissions a gateway lists on demand under, and the
/// jurisdiction its requests name. The jurisdiction is matched exactly
/// against the register, so it is the deployment's to state and never
/// inferred.
#[derive(Debug)]
struct ListingAuthority {
    permissions: CreationPermissions,
    jurisdiction: String,
}

impl SimulatedGateway {
    /// Bring up a session against a freshly assembled venue.
    ///
    /// The credential carries *references* to the standard requirements —
    /// which environment variables would hold the session values — and no
    /// secret material, which is all a simulated venue authenticates against
    /// and all this binary is permitted to hold.
    pub fn new(venue: VenueId, seed: u64, at: Timestamp) -> Result<Self> {
        Self::with_settings(venue, Self::default_settings(), seed, at)
    }

    /// The settings [`Self::new`] builds the venue with — one function so the
    /// node's configuration digest and the venue it runs cannot name two
    /// different fill models (ADR 0155 section 16).
    pub fn default_settings() -> ExchangeSettings {
        ExchangeSettings::orderly()
    }

    /// The assumptions a replay manifest states for this gateway, rendered
    /// from the settings it was built with and never written as prose.
    pub fn replay_assumptions(&self) -> ReplayAssumptions {
        assumptions_of(&self.exchange.settings())
    }

    /// The model versions a replay manifest names for this gateway, by
    /// component.
    pub fn replay_model_versions() -> BTreeMap<String, String> {
        BTreeMap::from([
            (
                "fill".to_string(),
                "qip_brokers::exchange::SimulatedExchange".to_string(),
            ),
            (
                "latency".to_string(),
                "seeded base plus uniform jitter".to_string(),
            ),
        ])
    }

    /// The same, with a venue that refuses a share of orders for no stated
    /// reason — which real venues do, and which a paper session that never
    /// experiences it is not a rehearsal for.
    pub fn with_rejection_probability(
        venue: VenueId,
        seed: u64,
        rejection_probability: f64,
        at: Timestamp,
    ) -> Result<Self> {
        let settings = ExchangeSettings {
            rejection_probability,
            ..ExchangeSettings::orderly()
        };
        Self::with_settings(venue, settings, seed, at)
    }

    fn with_settings(
        venue: VenueId,
        settings: ExchangeSettings,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        // The venue declares its native post-only order type (EXEC-012), so
        // an order the node means only to rest — a requote's replacement —
        // reaches it through `VenueAdapter::submit_native` and keeps that
        // meaning at the venue instead of being sent as a plain limit that
        // could take on arrival. Declaring it changes nothing for a plain
        // order: those still go through the common contract.
        let mut exchange =
            SimulatedExchange::new(venue.clone(), settings, seed, at).with_post_only();
        let enforced = requirements_of_kind(
            &standard_requirements(&venue),
            &[RequirementKind::Account, RequirementKind::SessionCredential],
        );
        let credential = VenueCredential::satisfying(
            venue.as_str(),
            format!("{}-paper", venue.as_str()),
            &enforced,
        )?;
        exchange.bring_up(&credential, at)?;
        Ok(Self {
            exchange,
            venue,
            reports: Vec::new(),
            working: BTreeMap::new(),
            now: at,
            held: BTreeMap::new(),
            release_tolerance: DEFAULT_RELEASE_TOLERANCE,
            custody_silenced: false,
            listing: None,
            notices: Box::default(),
        })
    }

    /// The same gateway, listing on demand only what `permissions` admits for
    /// `jurisdiction` (R12-COVERAGE-5107).
    ///
    /// Refused without a jurisdiction: a request naming none cannot match any
    /// recorded permission, and a gateway that silently refused everything
    /// would read as one that had been configured.
    pub fn with_listing_permissions(
        mut self,
        permissions: CreationPermissions,
        jurisdiction: &str,
    ) -> Result<Self> {
        self.permit_listings(permissions, jurisdiction)?;
        Ok(self)
    }

    /// [`Self::with_listing_permissions`] on a gateway already held, such as
    /// the one inside a [`NodeGateway`]. Replaces the register rather than
    /// merging into it, so what this gateway may list is exactly what the
    /// last caller recorded — and that includes what it has listed already:
    /// an instrument the new register no longer admits is refused at its
    /// next placement or seed, because each one is admitted against the
    /// register held when it is made.
    pub fn permit_listings(
        &mut self,
        permissions: CreationPermissions,
        jurisdiction: &str,
    ) -> Result<()> {
        if jurisdiction.trim().is_empty() {
            return Err(Error::invalid(format!(
                "listing permissions were offered to the simulated venue {} with no jurisdiction; \
                 name the jurisdiction the recorded permissions were granted in",
                self.venue.as_str()
            )));
        }
        self.listing = Some(Box::new(ListingAuthority {
            permissions,
            jurisdiction: jurisdiction.trim().to_string(),
        }));
        Ok(())
    }

    /// The same gateway under a release tolerance the deployment chooses.
    ///
    /// Refused rather than clamped below zero: a negative tolerance would
    /// withdraw an order released exactly on time, which is a gate that
    /// refuses everything and reads as one that is working.
    pub fn with_release_tolerance(mut self, tolerance: Duration) -> Result<Self> {
        if tolerance.as_nanos() < 0 {
            return Err(Error::invalid(format!(
                "a release tolerance of {} nanoseconds withdraws an order released on its own \
                 instant; name how far past its release instant an order may still be sent",
                tolerance.as_nanos()
            )));
        }
        self.release_tolerance = tolerance;
        Ok(self)
    }

    /// Move the gateway to the pass instant, releasing what is due (ADR 0084
    /// §3).
    ///
    /// The venue session is heartbeated first, on every pass: nothing else
    /// in this node keeps it answering, and a session left unanswered for
    /// thirty seconds refuses every order (`heartbeat`, below).
    ///
    /// Called by the pass before anything else touches the venue, with the
    /// same `now` the cell is handed. An order held for an instant at or
    /// before `now` is submitted on this pass if `now` is within the release
    /// tolerance of it, and withdrawn — reported through
    /// [`Placer::unreleased`], never sent late — if not. An order the
    /// gateway refuses at its release, because the register it is admitted
    /// against no longer admits its instrument, is withdrawn through the same
    /// seam carrying the refusal, and the pass goes on. Held orders are
    /// released in instant order, and within one instant in the order they
    /// were placed.
    ///
    /// A pass instant earlier than the last is refused: the gateway's held
    /// orders are keyed on instants the cell computed from an earlier pass,
    /// and a pass that ran backwards would release them against a `now`
    /// that predates the decision.
    pub fn advance_to(&mut self, now: Timestamp) -> Result<()> {
        if now < self.now {
            return Err(Error::invalid(format!(
                "the pass instant {} is earlier than the {} this gateway last ran at; passes \
                 run forward, and one that does not is a clock nobody should release orders on",
                now.to_rfc3339(),
                self.now.to_rfc3339()
            )));
        }
        self.now = now;
        // Before the release below, so a held order meets a session the venue
        // answered on this pass rather than one last heard from a pass ago.
        self.heartbeat(now);
        let due: Vec<Timestamp> = self.held.range(..=now).map(|(at, _)| *at).collect();
        // A refusal at release neither ends the release nor stops the pass.
        // Until 2026-10-24 the first one returned here with the rest of its
        // instant already out of the hold, so the orders behind it were
        // neither sent nor reported; the next fix released them and returned
        // the refusal as error text, which `run_pass` propagated — the pass
        // stopped before the cell was asked anything, and the cell's record
        // kept the refused order open as sent, with no refusal journaled and
        // nothing on its series. Each refused order is now withdrawn through
        // the same structured seam a late one is, [`Placer::unreleased`],
        // carrying the gateway's refusal, so the cell closes it, journals it
        // under its own gate, counts it and stops (R12-COVERAGE-5107).
        for scheduled in due {
            let Some(orders) = self.held.remove(&scheduled) else {
                continue;
            };
            let lag = now.since(scheduled);
            for order in orders {
                if lag > self.release_tolerance {
                    self.notices.unreleased.push(UnreleasedOrder {
                        order_id: order.order_id,
                        venue: order.venue,
                        scheduled,
                        lag,
                        tolerance: self.release_tolerance,
                        refused: None,
                    });
                    continue;
                }
                // Submitted at the pass instant and not at the scheduled
                // one: the venue matched it now, and a fill stamped with an
                // instant nobody matched at would make the fill time read as
                // zero on a leg the gateway held for a whole pass.
                let order_id = order.order_id.clone();
                let venue = order.venue.clone();
                if let Err(refusal) = self.submit_now(order, now) {
                    self.notices.unreleased.push(UnreleasedOrder {
                        order_id,
                        venue,
                        scheduled,
                        lag,
                        tolerance: self.release_tolerance,
                        refused: Some(refusal.message().to_string()),
                    });
                }
            }
        }
        self.settle_due(now)
    }

    /// Heartbeat the venue session at the pass instant, through the venue's
    /// own heartbeat.
    ///
    /// Until 2026-11-23 nothing did after start-up. `bring_up` heartbeated
    /// the session once, when the gateway was built, and the venue allows
    /// thirty seconds between heartbeats (`ExchangeSettings::orderly`); from
    /// then on `ConnectionState::ready_ticket` refused every placement and
    /// every held release with "has not answered a heartbeat", for the life
    /// of the process. [`RestGateway`] re-proves a stale session before an
    /// order and its doc names a timer as the production answer; this
    /// gateway had neither, and every pass-loop test kept its timeline inside
    /// thirty seconds rather than find out. The pass is this node's timer:
    /// heartbeated on every pass, a session turned at one-second intervals
    /// never goes stale, so it never cycles through degraded and back, each
    /// cycle a new session number and two more recorded transitions.
    ///
    /// Through `VenueAdapter::heartbeat` and nothing beneath it. A venue
    /// silenced by [`Self::stop_heartbeat`] refuses the heartbeat, its
    /// session degrades once the gap passes the interval, and placements and
    /// releases are refused as they were before — a heartbeat that wrote the
    /// session's last-heard instant itself would read a dead venue as alive.
    ///
    /// The answer is not returned, and that is not a decision dropped: the
    /// venue records it in its session, and the session is what
    /// `ready_ticket` reads at every placement and release, naming the gap
    /// when it refuses. Returning the refusal would stop the pass, and with
    /// it the cancels, expiries and halt a degraded venue still needs —
    /// cancels need no ticket.
    ///
    /// Draws nothing from the seed: the round trip is jittered only when
    /// the settings carry a jitter, and every constructor here builds on
    /// `ExchangeSettings::orderly`, which carries none. A replay therefore
    /// heartbeats at the same instants and draws the same rejections. The
    /// venue's own `VenueObservation` tally counts each answer as an
    /// acknowledgement, as it documents; the cell's per-order
    /// acknowledgement latency is read from execution reports, which a
    /// heartbeat never produces, and nothing in this node reads the tally.
    fn heartbeat(&mut self, now: Timestamp) {
        let _answered = self.exchange.heartbeat(now);
    }

    /// Stop the venue answering heartbeats, without telling anyone.
    ///
    /// A fault, for rehearsing a venue that goes quiet; nothing in the binary
    /// calls it. The session degrades once its gap passes the interval, and
    /// [`Self::advance_to`]'s heartbeat does not revive it.
    pub fn stop_heartbeat(&mut self) {
        self.exchange.stop_heartbeat();
    }

    /// Report settled every unsettled order whose proceeds the venue's terms
    /// make usable by `now` (ADR 0530).
    ///
    /// A date the terms cannot give — a calendar with no settlement day left
    /// in its roll bound — stops the pass rather than leaving the order
    /// unsettled in silence: an order that can never settle is cash held for
    /// ever, and the place to find that out is the pass that tried.
    fn settle_due(&mut self, now: Timestamp) -> Result<()> {
        let clock = &mut self.notices.settlement;
        let Some(terms) = clock.on_cycle().cloned() else {
            return Ok(());
        };
        let mut due = Vec::new();
        for (order_id, latest) in &clock.unsettled {
            let settlement_date = terms.available_at(*latest)?;
            if settlement_date <= now {
                due.push((order_id.clone(), settlement_date));
            }
        }
        for (order_id, settlement_date) in due {
            clock.unsettled.remove(&order_id);
            clock.settled.push(SettlementReport {
                order_id,
                venue: self.venue.clone(),
                settlement_date,
            });
        }
        Ok(())
    }

    /// The venue's clock: the latest pass instant this gateway has been
    /// advanced to, and the assembly instant before the first.
    ///
    /// What the feed stamps on each line as the venue's own time. It exists
    /// on the simulated gateway alone, for the reason [`Self::quotes`] does:
    /// a real venue states its time on its own wire.
    pub fn now(&self) -> Timestamp {
        self.now
    }

    /// State when this venue settles what it fills (ADR 0530).
    ///
    /// Refused once the venue has accepted an order: a fill booked under one
    /// calendar and settled under another would date its cash by terms the
    /// cell never judged it against. A venue left unstated settles on the
    /// fill, which is what [`Self::settlement_terms`] then reports.
    pub fn install_settlement_terms(&mut self, terms: SettlementTerms) -> Result<()> {
        if self.submitted_count() > 0 || self.held_count() > 0 {
            return Err(Error::denied(format!(
                "{} has already accepted orders under its current settlement terms; state the \
                 terms before the first order, not after it",
                self.venue.as_str()
            )));
        }
        self.notices.settlement.terms = Some(terms);
        Ok(())
    }

    /// The terms this venue settles on: instant unless
    /// [`Self::install_settlement_terms`] stated a cycle. What the feed
    /// states to the cell, so the cell's settlement gate and the venue's
    /// clock read one fact.
    pub fn settlement_terms(&self) -> SettlementTerms {
        self.notices
            .settlement
            .terms
            .clone()
            .unwrap_or_else(SettlementTerms::instant)
    }

    /// Orders whose fills this venue has reported and not yet settled.
    pub fn unsettled_count(&self) -> usize {
        self.notices.settlement.unsettled.len()
    }

    /// Re-key an unsettled order from the id the venue filled it under to
    /// the id the cell knows it by.
    ///
    /// The requoter's seam: a replacement child fills at the venue under its
    /// own id and is reported to the cell under the parent's, and a
    /// settlement naming the child would name an order the ledger holds
    /// nothing for. Merged with any entry already under `to`, keeping the
    /// later fill, for the reason [`SettlementClock`] dates from it.
    pub fn relabel_unsettled(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let clock = &mut self.notices.settlement;
        if let Some(at) = clock.unsettled.remove(from) {
            clock.filled(to, at);
        }
    }

    /// Orders held for an instant no pass has reached yet.
    pub fn held_count(&self) -> usize {
        self.held.values().map(Vec::len).sum()
    }

    /// Hand `order` to the matching engine at `at`, and follow what rests.
    fn submit_now(&mut self, order: HeldOrder, at: Timestamp) -> Result<()> {
        let HeldOrder {
            order_id,
            object_id,
            venue,
            side,
            quantity,
            price,
            resting_only,
        } = order;
        // The cell names the side of the book it takes: hitting the ask is a
        // buy, hitting the bid is a sell.
        let taking = match side {
            BookSide::Ask => Side::Buy,
            BookSide::Bid => Side::Sell,
        };
        self.ensure_listed(&object_id, price, at)?;
        let order = Order::new(
            OrderId::from_string(&order_id),
            object_id,
            taking,
            quantity,
            OrderType::Limit { price },
            price,
            format!("cell-order-{order_id}"),
            vec![format!("placed by the edge cell as {order_id}")],
            venue.as_str(),
            at,
        );
        let fills = if resting_only {
            // Through the venue's own door for its native feature, never the
            // plain one: `submit_native` refuses an extension the venue did
            // not declare, and the venue rejects a post-only order that would
            // take rather than executing it. Sending it plain would let a
            // replacement meant to rest cross the spread and trade something
            // the requote never decided to trade.
            let ticket = self.exchange.ready(at)?;
            self.exchange
                .submit_native(&ticket, &order, &NativeInstruction::new(POST_ONLY), at)?
                .fills
        } else {
            self.exchange.submit(&order, at)?
        };
        let mut reported = Decimal::ZERO;
        for fill in fills {
            debug_assert!(fill.simulated, "a simulated venue produced a live fill");
            reported += fill.quantity;
            self.reports.push(ExecutionReport {
                order_id: fill.order_id.as_str().to_string(),
                venue: venue.clone(),
                quantity: fill.quantity,
                price: fill.price,
                at: fill.at,
            });
        }
        if reported < quantity {
            self.working.insert(
                order_id,
                WorkingOrder {
                    reported,
                    limit: price,
                    resting_only,
                },
            );
        }
        Ok(())
    }

    /// The venue this gateway reaches.
    pub fn venue(&self) -> &str {
        self.exchange.name()
    }

    /// The adapter class, read from the venue itself.
    pub fn class(&self) -> &'static str {
        if self.exchange.is_simulated() {
            "simulated"
        } else {
            "sandbox"
        }
    }

    pub fn submitted_count(&self) -> u64 {
        self.exchange.submitted_count()
    }

    pub fn rejected_count(&self) -> u64 {
        self.exchange.rejected_count()
    }

    /// Rest contra liquidity at a touch, listing the instrument if needed.
    ///
    /// This is how a test or a replay gives the venue something to trade
    /// against; the gateway itself never invents depth on the order path,
    /// because a venue that quotes whatever the taker asks for fills
    /// everything and proves nothing.
    ///
    /// Refused as `denied` unless the register this gateway holds now
    /// admits both seeding and listing `object_id` here (R12-COVERAGE-5107).
    /// Until 2026-10-24 a `List` admission alone was enough, so a register
    /// that had permitted an instrument to be listed had, without anybody
    /// recording it, permitted liquidity to be put into it — the widening
    /// `qip_execution_engine::creation` names when it says permission to
    /// list is not permission to seed.
    pub fn seed_touch(
        &mut self,
        object_id: &ObjectId,
        side: Side,
        price: Decimal,
        quantity: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        // Seed before list: a seed the register refuses must not leave the
        // instrument listed behind it. The admission is carried to the venue,
        // whose seed path demands it too (R12-EXEC-5079), so this line is no
        // longer the whole of the control — but it still runs first.
        let seeding = self.admission(CreationAction::Seed, object_id)?;
        self.ensure_listed(object_id, price, at)?;
        self.exchange
            .seed_liquidity(object_id, side, price, quantity, at, &seeding)
    }

    /// Take from the book with flow belonging to somebody else, returning
    /// what traded.
    ///
    /// The other half of [`Self::seed_touch`], and the only way a resting
    /// order of the cell's fills at this venue: seeded liquidity only rests,
    /// and the cell refuses to trade with itself. Like seeding, this exists
    /// for a test or a replay and is never on the order path.
    ///
    /// Flow taken against a listed instrument is a trade in that market, and
    /// can fill the cell's own resting order there, so it is admitted against
    /// the current register as a placement is: an instrument whose
    /// permission to be listed here has lapsed takes no flow. It needs no
    /// `Seed` admission, because it removes liquidity rather than putting
    /// any in. An instrument the venue does not list is left to the venue to
    /// refuse, since taking from a book that does not exist creates nothing.
    pub fn seed_aggressor(
        &mut self,
        object_id: &ObjectId,
        side: Side,
        price: Decimal,
        quantity: Decimal,
        at: Timestamp,
    ) -> Result<Decimal> {
        if !self.exchange.is_listed(object_id) {
            return Err(Error::not_found(format!(
                "{} does not list {}, so there is no book to take from",
                self.venue.as_str(),
                object_id.as_str()
            )));
        }
        let admission = self.admission(CreationAction::List, object_id)?;
        self.exchange
            .seed_aggressor(object_id, side, price, quantity, at, &admission)
    }

    /// The venue's own account of what it holds for the cell, from the
    /// clearing ledger — the number the cell's position is checked against.
    pub fn positions(&self) -> Vec<PositionSnapshot> {
        self.exchange.ledger().positions()
    }

    /// The venue's custody statement for the cell (ADR 0130 decision 4, ADR
    /// 0494): the units its clearing ledger holds, per instrument, from
    /// [`Self::positions`] — the venue's own record, never the cell's — and
    /// the cash units it does not state custody of.
    ///
    /// The cash units are the clearing account's currency and the quote
    /// currency of every instrument the venue lists that the statement
    /// names: the ledger books a fill's cash leg in the listing's currency,
    /// and a statement that left one out would read the cash leg as a
    /// holding the venue denies.
    pub fn custody_holdings(&self) -> (BTreeMap<String, Decimal>, BTreeSet<String>) {
        let mut holdings = BTreeMap::new();
        let mut cash = BTreeSet::new();
        let balance = self.exchange.ledger().cash();
        cash.insert(balance.currency.as_str().to_string());
        for position in self.positions() {
            if let Some(listing) = self.listing(&position.object_id) {
                cash.insert(listing.currency.as_str().to_string());
            }
            holdings.insert(position.object_id.as_str().to_string(), position.quantity);
        }
        // The venue's cash in its clearing currency, as movement since the
        // account was funded and before the venue's costs (R12-LEDGER-10185):
        // the ledger books no opening deposit, and no fee either — a
        // `Filled` entry carries none — so the balance less the opening plus
        // the cumulative costs is the trade cash the ledger can agree or
        // disagree with. Fee custody stays a named gap; stating the balance
        // after fees would read every fill as a break the ledger cannot
        // close. Stated under `cash:<currency>`, which
        // `CustodyStatement::from_entry` reads as a cash balance rather than
        // an instrument. Left out when nothing has moved at all, so a venue
        // that never traded still states nothing (ADR 0494 decision 2), and
        // left out rather than guessed if the subtraction overflows.
        if let Some(moved) = balance
            .settled
            .checked_sub(balance.opening)
            .and_then(|moved| moved.checked_add(balance.costs))
            && (!moved.is_zero() || !holdings.is_empty())
        {
            holdings.insert(
                format!(
                    "{}{}",
                    qip_contracts::ledger::custody::CASH_BALANCE_PREFIX,
                    balance.currency.as_str()
                ),
                moved,
            );
        }
        (holdings, cash)
    }

    /// Everything the venue has booked to the clearing account since the
    /// last drain, as the independent channel reports it.
    ///
    /// Read from the exchange's own ledger path — the fills it booked to the
    /// account, including a resting order's fills as maker — and never from
    /// the acknowledgements `place` received. The two are different code in
    /// the venue, which is what makes comparing them a check.
    pub fn drain_drop_copies(&mut self) -> Vec<DropCopyFill> {
        self.exchange
            .drain_bookable_fills()
            .into_iter()
            .map(|bookable| DropCopyFill {
                order_id: bookable.fill.order_id.as_str().to_string(),
                venue: self.venue.clone(),
                quantity: bookable.fill.quantity,
                price: bookable.fill.price,
                at: bookable.fill.at,
            })
            .collect()
    }

    /// Resting orders this gateway is still following at the venue.
    pub fn working_count(&self) -> usize {
        self.working.len()
    }

    /// Orders the venue holds open, from the venue's own book.
    ///
    /// The one observation that tells a buy from a sell at the matching
    /// engine without reading the order back: a buy rests against bids and
    /// fills against offers, and a test that only counts fills against the
    /// liquidity it happened to seed cannot tell the two apart.
    pub fn resting_count(&self) -> usize {
        self.exchange.resting_count()
    }

    /// The venue's own record for an instrument, once something has caused it
    /// to be listed.
    ///
    /// Read from the venue rather than from anything this gateway kept,
    /// because the question it answers is what the *listing* says — and the
    /// listing this gateway invents through [`invented_listing_liquidity`] is
    /// a `FinancialObject` a risk engine would read like any other. A caller
    /// with no way to see it could not tell a stated liquidity from a
    /// defaulted one, which is how the defaulted one survived.
    pub fn listing(&self, object_id: &ObjectId) -> Option<&FinancialObject> {
        self.exchange.listing(object_id)
    }

    /// The venue's own account of what it is holding open for the cell
    /// (§36.3, §48's "resting orders and quotes").
    ///
    /// Read back from the matching engine one order at a time rather than
    /// from this gateway's own follow set: the follow set is what this
    /// process believes it sent, and a cell reconciling after a restart is
    /// asking the venue, not itself. The follow set only decides which ids
    /// to *ask* about.
    ///
    /// **Two honest limits, because this account is only as good as the
    /// venue behind it.** The simulated venue lives in this process, so it
    /// dies with the process a restart is recovering from: after a genuine
    /// restart this gateway has no ids to ask about and the venue has no
    /// orders, and the account is empty because both sides are empty rather
    /// than because they were compared. It is a real comparison against a
    /// venue that outlives the cell, which this one does not; a node pointed
    /// at a venue that does outlive it — `RestGateway` — has no account
    /// channel at all and so never satisfies the discipline, which is the
    /// fail-closed direction and is stated in `qip_edge::resume`. And
    /// `quotes` is zero because this venue holds no quote for the cell that
    /// is not a resting order already counted above; reporting the resting
    /// orders twice would be a reconciliation break on one fact.
    pub fn venue_account(&self, at: Timestamp) -> Result<VenueAccount> {
        let mut account = VenueAccount::empty(self.venue.clone(), at);
        for order_id in self.working.keys() {
            let Ok(order) = self.exchange.query_order(&OrderId::from_string(order_id)) else {
                // The venue has no record of an order this gateway followed.
                // Not reported as an open order — it is the absence of one —
                // and not swallowed either: the cell's own side of the
                // comparison names it, because the account it is compared
                // against does not.
                continue;
            };
            if order.state.is_terminal() || !order.remaining().is_positive() {
                continue;
            }
            account = account.with_open(order_id.clone(), order.remaining())?;
        }
        Ok(account)
    }

    /// Whether the venue's own order record still holds `order_id` open.
    ///
    /// Read from the matching engine, not from the gateway's working set:
    /// the working set is what this gateway *follows*, and the question a
    /// requote test has to ask is what the venue holds — which is the only
    /// witness to "one intention, one live order" that the gateway's own
    /// bookkeeping cannot fake.
    pub fn venue_holds_open(&self, order_id: &str) -> bool {
        self.exchange
            .query_order(&OrderId::from_string(order_id))
            .is_ok_and(|order| !order.state.is_terminal())
    }

    /// The venue's resting depth for every instrument it lists, from the
    /// venue itself.
    ///
    /// What `crate::feed` publishes to the cell each pass. It exists on the
    /// simulated gateway alone: a real venue publishes its own feed, and a
    /// method here that returned depth for one would be this process
    /// inventing a market.
    pub fn quotes(&self) -> Vec<SimulatedDepth> {
        self.exchange.quotes()
    }

    /// Declare `object_id`'s trading status at this venue: a halt, a
    /// circuit breaker, an auction, or open again (R12-TICK-2044).
    ///
    /// The simulated venue's own announcement, published by `crate::feed`
    /// as a typed status line the cell decodes like any venue's status
    /// message, so a breaker reaches the book and the tick lake through the
    /// same capture path a depth change does. Like seeding, this exists for
    /// a test or a replay and is never on the order path; it refuses an
    /// instrument the venue does not list, because a status for a market
    /// that does not exist is an announcement nobody could have made.
    pub fn declare_status(&mut self, object_id: &ObjectId, status: VenueStatus) -> Result<()> {
        if !self
            .exchange
            .quotes()
            .iter()
            .any(|depth| &depth.object_id == object_id)
        {
            return Err(Error::invalid(format!(
                "{} does not list {object_id}; a status is declared for a listed instrument",
                self.venue
            )));
        }
        if status == VenueStatus::Open {
            self.notices.statuses.remove(object_id);
        } else {
            self.notices.statuses.insert(object_id.clone(), status);
        }
        Ok(())
    }

    /// The status this venue declares for `object_id`: open unless declared
    /// otherwise.
    pub fn status_of(&self, object_id: &ObjectId) -> VenueStatus {
        self.notices
            .statuses
            .get(object_id)
            .copied()
            .unwrap_or(VenueStatus::Open)
    }

    /// Admit `action` on `object_id` at this venue, in this gateway's
    /// jurisdiction, against the register it holds *now*.
    ///
    /// Asked on every placement and every seed, never remembered: a
    /// remembered answer is the register as it stood when the instrument
    /// was first listed, and [`Self::permit_listings`] exists to change it.
    fn admission(&self, action: CreationAction, object_id: &ObjectId) -> Result<CreationAdmission> {
        let Some(listing) = self.listing.as_deref() else {
            return Err(Error::denied(format!(
                "no market may be created here: the simulated venue {} holds no listing \
                 permissions, so nothing may {} {} here. Record the venue, product and \
                 jurisdiction permissions and supply them with \
                 SimulatedGateway::with_listing_permissions; nothing was sent to the venue",
                self.venue.as_str(),
                action.as_str(),
                object_id.as_str()
            )));
        };
        let request = CreationRequest::new(
            action,
            self.venue.as_str(),
            object_id.as_str(),
            listing.jurisdiction.as_str(),
        );
        let admitted = listing.permissions.admit(&request);
        if !self.exchange.is_listed(object_id) {
            return admitted;
        }
        // Said in as many words, because an operator who finds an
        // instrument listed and its order refused will otherwise look for
        // the fault at the venue.
        admitted.map_err(|refusal| {
            let reason = format!(
                "{} is listed at {}, but a listing is not a standing permission: each \
                 placement and seed is admitted against the register this gateway holds now, \
                 and that register refuses it. {}",
                object_id.as_str(),
                self.venue.as_str(),
                refusal.message()
            );
            refusal.relabelled(reason)
        })
    }

    /// List `object_id` on demand if the venue does not list it yet — and,
    /// either way, refuse unless the current register admits listing it
    /// here, and, when the listing would invent it, creating it too.
    fn ensure_listed(
        &mut self,
        object_id: &ObjectId,
        reference: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        // The admission first and the venue second, listed or not: a refused
        // instrument returns here, before anything is built, written or sent.
        // An instrument already listed used to return before this line, so
        // a permission withdrawn by `permit_listings` never reached a
        // placement against something it had once admitted.
        let admission = self.admission(CreationAction::List, object_id)?;
        if self.exchange.is_listed(object_id) {
            return Ok(());
        }
        // Not listed, so the listing below invents the instrument, and that
        // is `create` as well as `list` (R12-COVERAGE-5107).
        let creation = self.admission(CreationAction::Create, object_id)?;
        self.exchange.list_synthetic(
            object_id.clone(),
            object_id.as_str(),
            reference,
            SYNTHETIC_STEP,
            SYNTHETIC_STEP,
            invented_listing_liquidity(),
            at,
            &creation,
            &admission,
        )
    }
}

impl SimulatedGateway {
    /// Send an order the node means only to rest, through the venue's
    /// native `post_only` extension (EXEC-012).
    ///
    /// The requoter's replacement is the caller: it is minted at the
    /// resting side of the touch to sit in the book, and a replacement that
    /// took on arrival would be a trade the requote never decided. Every
    /// check [`Placer::place`] makes is made here too — the venue named, the
    /// bound on followed orders, the release schedule — because both go
    /// through one body and differ only in which venue door they use.
    #[allow(clippy::too_many_arguments)]
    pub fn place_resting(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.place_order(order_id, object_id, venue, side, quantity, price, at, true)
    }

    /// Whether the venue took a working order through its native
    /// `post_only` door, or `None` for an order this gateway does not
    /// follow. The witness a test asks that a replacement kept its meaning.
    pub fn rests_only(&self, order_id: &str) -> Option<bool> {
        self.working.get(order_id).map(|order| order.resting_only)
    }

    #[allow(clippy::too_many_arguments)]
    fn place_order(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
        resting_only: bool,
    ) -> Result<()> {
        // The venue this order names must be the venue this gateway reaches.
        //
        // `cancel` below has refused exactly this since it was written, and
        // the send path did not — an asymmetry found by a lane auditing
        // `VenueProfile`'s readership, not by a failure. Without it an order
        // the cell decided for venue B is submitted to venue A's exchange,
        // and then reported back under B by `submit_now` while
        // `execution_reports` reports it under `self.venue`: two records of
        // one order naming two venues, and the louder one wrong.
        //
        // Unreachable in today's node, because only the gateway's own venue
        // has a book and `Cell::venue_for` resolves against that. That is
        // exactly why it is worth writing down: the guard costs one
        // comparison, and the configuration that makes it reachable — a
        // second venue in one process — is a change nobody would expect to
        // need to re-check a send path for. A refusal present on the cancel
        // path and absent on the send path is a guard that reads as a pair
        // and is not one.
        if venue != &self.venue {
            return Err(Error::denied(format!(
                "order {order_id} names {} and this gateway reaches {}; it was not sent",
                venue.as_str(),
                self.venue.as_str()
            )));
        }
        // Before the venue sees it: a refusal after acceptance would be an
        // order at the venue that nothing follows. Held orders count, because
        // each is one this gateway has promised to follow once released.
        if self.working.len().saturating_add(self.held_count()) >= MAX_WORKING_ORDERS {
            return Err(Error::denied(format!(
                "the gateway follows {MAX_WORKING_ORDERS} resting orders at {} and cannot take \
                 another until the venue closes one; order {order_id} was not sent",
                self.venue.as_str()
            )));
        }
        let order = HeldOrder {
            order_id: order_id.to_string(),
            object_id: object_id.clone(),
            venue: venue.clone(),
            side,
            quantity,
            price,
            resting_only,
        };
        // "Release no earlier than" (ADR 0084 §2). An instant past the pass
        // this gateway is on is a hold, released by the first `advance_to`
        // that reaches it; anything else is released now. The listing is
        // made at placement either way, so a held order's instrument exists
        // at the venue before the pass that matches it — and is admitted
        // again when the order is released, because the register may have
        // changed in between.
        if at > self.now {
            self.ensure_listed(object_id, price, self.now)?;
            self.held.entry(at).or_default().push(order);
            return Ok(());
        }
        self.submit_now(order, at)
    }
}

impl Placer for SimulatedGateway {
    fn is_simulated(&self) -> bool {
        // From the venue's own Broker implementation, never from configuration:
        // the flag that decides whether a fill is paper comes from the thing
        // that produced the fill.
        self.exchange.is_simulated()
    }

    // No `try_place` override, on purpose. `Cell::send` calls `try_place`,
    // and the trait's default calls `place` below; an override answering
    // `Ok(true)` without calling it (ad79d50) had the cell book an open order
    // for every placement while the matching engine received none, so no
    // order ever filled or rested at the simulated venue. Override it only
    // when this gateway has a bounded queue that can say "full" — and then
    // place through it.
    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.place_order(order_id, object_id, venue, side, quantity, price, at, false)
    }

    fn unreleased(&mut self) -> Vec<UnreleasedOrder> {
        std::mem::take(&mut self.notices.unreleased)
    }

    /// The currency the venue's own listing quotes the instrument in, read
    /// from the matching engine's record through [`Self::listing`] — the
    /// same record a risk engine would read — and never from anything this
    /// gateway assumes. `None` for another venue, which this gateway does
    /// not reach and so cannot speak for, and for an instrument the venue
    /// has not listed.
    fn quote_terms(&self, object_id: &ObjectId, venue: &VenueId) -> Option<QuoteTerms> {
        if venue != &self.venue {
            return None;
        }
        self.listing(object_id).map(|listing| QuoteTerms {
            quote_unit: listing.currency,
        })
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        let mut reports = std::mem::take(&mut self.reports);
        // What the venue says about each order that rested, from its own
        // order record: a difference in `filled` since the last poll is a
        // fill as maker, at the resting price. An order the venue reports
        // closed leaves the working set. This is a read of memory in this
        // process, not a call that leaves it.
        let mut closed = Vec::new();
        for (order_id, working) in &mut self.working {
            let Ok(order) = self
                .exchange
                .query_order(&OrderId::from_string(order_id.as_str()))
            else {
                // The venue does not know the order it accepted. Nothing is
                // reported and the order stays followed, so the next poll
                // asks again; a report invented here would be a fill nobody
                // saw.
                continue;
            };
            if order.filled > working.reported {
                reports.push(ExecutionReport {
                    order_id: order_id.clone(),
                    venue: self.venue.clone(),
                    quantity: order.filled - working.reported,
                    price: working.limit,
                    at: order.updated_at,
                });
                working.reported = order.filled;
            }
            if order.state.is_terminal() {
                closed.push(order_id.clone());
            }
        }
        for order_id in closed {
            self.working.remove(&order_id);
        }
        // Every fill handed to the cell starts, or extends, its order's wait
        // on a cycle venue. Recorded here, at the hand-over, so a settlement
        // can never be reported for a fill the cell has not been told of.
        for report in &reports {
            self.notices.settlement.filled(&report.order_id, report.at);
        }
        reports
    }

    fn settlements(&mut self) -> Vec<SettlementReport> {
        std::mem::take(&mut self.notices.settlement.settled)
    }

    fn can_cancel(&self) -> bool {
        // The venue's own cancel path, `VenueAdapter::cancel_order`, which
        // the broker suite proves withdraws a resting order and refuses a
        // closed one. This is the same in-process matching engine `place`
        // reaches, so the answer is a fact about the venue and not a claim.
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        at: Timestamp,
    ) -> Result<Decimal> {
        if venue != &self.venue {
            return Err(Error::denied(format!(
                "order {order_id} was placed on {} and this gateway reaches {}",
                venue.as_str(),
                self.venue.as_str()
            )));
        }
        let ack = self
            .exchange
            .cancel_order(&OrderId::from_string(order_id), at)?;
        // The venue has closed it, so nothing more will be reported on it
        // and the next poll would only drop it; dropped here so the working
        // set reads as the venue's.
        self.working.remove(order_id);
        Ok(ack.remaining)
    }

    fn required_configuration(&self) -> Vec<String> {
        // The simulated venue is complete as it stands. What production still
        // needs — a real feed, a real order-entry session, a real drop-copy —
        // is reported by the node at startup, not hidden here.
        Vec::new()
    }
}

/// The cell's live gateway: one REST order-entry session against a real venue.
///
/// The composition mirrors [`SimulatedGateway`] exactly — same [`Placer`], same
/// drop-copy drain, same synthetic-listing rule does *not* apply because a real
/// venue has its own reference data — and differs in the one way that matters:
/// the orders leave the process.
///
/// # What it inherits, and does not re-argue
///
/// Everything about *how* an order is sent belongs to
/// [`RestOrderEntryAdapter`] and is proven by that crate's suite: the
/// idempotency key over the order's material terms, the refusal to retry an
/// ambiguous submit unless the venue documents that it deduplicates, the rule
/// that a fill is never inferred, and the unknown-order list that is the number
/// to alert on. This type adds no policy of its own to any of that. What it
/// adds is the plumbing: an [`Order`] built from the cell's intent, a session
/// re-proven before each send, and the venue's fills handed to the independent
/// drop-copy channel.
///
/// # `is_simulated` answers `true`, and that is not a claim about the money
///
/// [`Placer::is_simulated`] reads the adapter's own [`Broker::is_simulated`],
/// which is derived from `AdapterClass::is_paper` — and there is no
/// `AdapterClass::Live`, so it is `true` for every adapter in `qip-brokers`
/// including this one. Point the endpoint at a production host and the orders
/// are real while this method still answers `true`.
///
/// That is not papered over here and it is not a bug this type could fix: the
/// class is a claim about the endpoint the deployment supplied, and nothing in
/// this process can check it. It is surfaced instead — [`crate::venue`] refuses
/// to construct this gateway without an operator naming the endpoint, and the
/// node's start-up banner states the consequence in as many words.
///
/// # It does not seed liquidity, and there is nothing to seed
///
/// [`SimulatedGateway::seed_touch`] exists because a simulated venue has an
/// empty book until a test fills it. A real venue has a real book, and a method
/// here that appeared to rest contra liquidity would be inventing depth on a
/// market this process does not own.
pub struct RestGateway {
    adapter: RestOrderEntryAdapter,
    venue: VenueId,
    /// Fills the venue acknowledged, awaiting the order-entry channel.
    reports: Vec<ExecutionReport>,
    /// Orders this gateway handed to the adapter. Counted here rather than read
    /// from the adapter's own `submits_sent` so the health surface reports the
    /// same quantity for both gateways.
    submitted: u64,
    rejected: u64,
}

/// Written by hand because the adapter holds a session secret. `Secret`
/// redacts and `RestOrderEntryAdapter`'s own `Debug` reports only whether one
/// is present; this keeps that property rather than re-deriving past it.
impl std::fmt::Debug for RestGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestGateway")
            .field("venue", &self.venue.as_str())
            .field("adapter", &self.adapter)
            .field("pending_reports", &self.reports.len())
            .field("submitted", &self.submitted)
            .field("rejected", &self.rejected)
            .finish()
    }
}

impl RestGateway {
    /// Bring a session up: connect, authenticate, and prove it heartbeats.
    ///
    /// All three, in that order, before the node serves anything. A REST venue
    /// has no session to hold open, so "authenticated" here means the venue
    /// accepted one real request carrying the credential — which is the only
    /// way to learn that a secret is wrong at start-up rather than at the first
    /// order. The heartbeat is what promotes the session to ready; an adapter
    /// that has authenticated and never been heard from is not ready, it is
    /// merely new, and `ConnectionState` will refuse to mint a ticket for it.
    ///
    /// Every failure here is fatal to start-up on purpose. A node that came up
    /// with a dead venue session would serve a healthy liveness probe while
    /// refusing every order the cell produced.
    pub fn connect(choice: &LiveVenueChoice, at: Timestamp) -> Result<Self> {
        let venue = choice.venue.clone();
        let mut adapter = RestOrderEntryAdapter::new(venue.clone(), choice.adapter_config(), at)?;

        // The credential carries the *resolved* secret, not a reference to the
        // variable it came from: this adapter has to write the value into a
        // header, and a reference is what a simulator takes.
        let enforced = requirements_of_kind(
            &standard_requirements(&venue),
            &[RequirementKind::Account, RequirementKind::SessionCredential],
        );
        let mut credential = VenueCredential::new(venue.as_str(), &choice.account)?;
        for requirement in &enforced {
            credential = if requirement.kind == RequirementKind::SessionCredential {
                credential.with_secret(
                    &requirement.name,
                    &requirement.env_var,
                    choice.credential.clone(),
                )
            } else {
                credential.with_reference(&requirement.name, &requirement.env_var)
            };
        }

        adapter.connect(at)?;
        adapter.authenticate(&credential, at)?;
        adapter.heartbeat(at)?;
        Ok(Self {
            adapter,
            venue,
            reports: Vec::new(),
            submitted: 0,
            rejected: 0,
        })
    }

    /// The venue this gateway reaches.
    pub fn venue(&self) -> &str {
        self.venue.as_str()
    }

    /// The adapter class, read from the adapter rather than from this node's
    /// configuration. See [`RestGateway`]'s documentation for what it does and
    /// does not settle.
    pub fn class(&self) -> &'static str {
        self.adapter.class().as_str()
    }

    pub fn submitted_count(&self) -> u64 {
        self.submitted
    }

    pub fn rejected_count(&self) -> u64 {
        self.rejected
    }

    /// Orders whose state nobody knows, and the number to alert on.
    ///
    /// Each one may be working at the venue, may have filled, or may never have
    /// arrived. Published rather than kept internal because an unknown order is
    /// a position the platform cannot account for, and the only thing worse
    /// than having one is not knowing how many there are.
    pub fn unknown_orders(&self) -> usize {
        self.adapter.unknown_orders().len()
    }

    /// The adapter's own counters, for the health surface.
    pub fn stats(&self) -> RestOrderStats {
        self.adapter.stats()
    }

    /// Nothing, always: this gateway holds no drop-copy session.
    ///
    /// The fills the venue acknowledges go to the order-entry channel, where
    /// they belong. They used to be handed to this one as well, so the
    /// reconciler compared the acknowledgement with itself and found nothing
    /// — a check that could not fail. Now a fill confirmed through this
    /// gateway has nothing on the venue's channel to match and reconciles as
    /// unknown to the venue, which halts the cell on its first trade. That is
    /// the correct behaviour for a venue nobody has a second record from,
    /// and [`Placer::required_configuration`] says so at start-up.
    pub fn drain_drop_copies(&mut self) -> Vec<DropCopyFill> {
        Vec::new()
    }

    /// Re-prove the session if it has gone stale, before an order is sent.
    ///
    /// This node has no scheduler — the liveness probe is its only periodic
    /// event — so nothing else asks the venue whether it is still there. That
    /// leaves two choices at the moment an order is placed: send into a session
    /// last confirmed some unknown time ago, or spend a round trip proving it
    /// first. This spends the round trip, and that is a real cost on the
    /// latency-sensitive path, named here rather than hidden: a production cell
    /// heartbeats on a timer and this call is then almost always a no-op.
    fn ensure_ready(&mut self, at: Timestamp) -> Result<()> {
        if self.adapter.connection().effective_phase(at) == ConnectionPhase::Ready {
            return Ok(());
        }
        self.adapter.heartbeat(at).map(|_| ())
    }
}

impl Placer for RestGateway {
    fn is_simulated(&self) -> bool {
        // From the adapter's own `Broker` implementation, never from this
        // node's configuration. It answers `true` for every adapter class this
        // crate has; see the type's documentation for why that is a claim about
        // the endpoint rather than a guarantee about the money.
        self.adapter.is_simulated()
    }

    // No `try_place` override: the default calls `place`. An override that
    // refused every order as unavailable (ad79d50) was not a paper-trading
    // guard, and neither is `is_simulated` above: it answers `true` for every
    // adapter class this gateway can hold, so `Cell::send`'s `GATE_LIVE_VENUE`
    // check never fires on it. What keeps this gateway out of the cell's pass
    // is structural, in three places: `run_pass` takes only
    // `&mut SimulatedGateway` (`pass.rs`), so no `RestGateway` can be named
    // there; start-up refuses a simulated feed combined with this gateway
    // (`NodeGateway::simulated_for_feed`, called from `main.rs`), so no node
    // with this gateway has a pass loop; and the pass loop narrows with
    // `NodeGateway::simulated_mut`, which is `None` for this variant. The
    // override only made this gateway's sandbox path unreachable.
    // `tests/venue.rs::a_rest_gateway_cannot_reach_the_pass_path_although_it_reports_itself_simulated`
    // holds the last two.
    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        // `at` is "release no earlier than" since ADR 0084, and this gateway
        // releases immediately whatever it says — which that record calls
        // correct before it and wrong after it. It is not wrong *here*
        // because nothing scheduled can reach this gateway: `run_pass` is
        // typed to the simulated gateway and a live gateway is refused at
        // start-up. The release thread that would honour the instant for a
        // real venue is ADR 0084 §4's, in this crate, and is not built;
        // the day it is, this gateway hands the order to it rather than to
        // the adapter.
        //
        // A cell that reached a venue it was not configured for would be
        // sending an order for an account nobody chose. Refused before the
        // session is touched.
        if venue != &self.venue {
            return Err(Error::denied(format!(
                "the cell placed order {order_id} on {} and this gateway holds a session with {}. \
                 An order is not re-routed to whatever venue happens to be connected",
                venue.as_str(),
                self.venue.as_str()
            )));
        }
        let taking = match side {
            BookSide::Ask => Side::Buy,
            BookSide::Bid => Side::Sell,
        };
        self.ensure_ready(at)?;
        let order = Order::new(
            OrderId::from_string(order_id),
            object_id.clone(),
            taking,
            quantity,
            OrderType::Limit { price },
            price,
            format!("cell-order-{order_id}"),
            vec![format!("placed by the edge cell as {order_id}")],
            venue.as_str(),
            at,
        );

        // `Broker::submit` mints its own readiness ticket, so this path cannot
        // reach a venue whose session is not ready even if `ensure_ready`
        // above were wrong.
        self.submitted = self.submitted.saturating_add(1);
        let fills = match self.adapter.submit(&order, at) {
            Ok(fills) => fills,
            Err(error) => {
                self.rejected = self.rejected.saturating_add(1);
                return Err(error);
            }
        };
        for fill in fills {
            self.reports.push(ExecutionReport {
                order_id: fill.order_id.as_str().to_string(),
                venue: venue.clone(),
                quantity: fill.quantity,
                price: fill.price,
                at: fill.at,
            });
        }
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        // Only what the venue acknowledged. An order that rested is not
        // polled: that would be a request leaving the process on the pass,
        // and its fills as maker are exactly what a drop copy is for.
        std::mem::take(&mut self.reports)
    }

    fn can_cancel(&self) -> bool {
        // The adapter's own cancel, over the same session `place` uses.
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        at: Timestamp,
    ) -> Result<Decimal> {
        if venue != &self.venue {
            return Err(Error::denied(format!(
                "order {order_id} was placed on {} and this gateway holds a session with {}",
                venue.as_str(),
                self.venue.as_str()
            )));
        }
        // A cancel is a request that leaves the process, like the submit it
        // withdraws; the adapter bounds its wait the same way.
        let ack = self
            .adapter
            .cancel_order(&OrderId::from_string(order_id), at)?;
        Ok(ack.remaining)
    }

    fn required_configuration(&self) -> Vec<String> {
        // The adapter's own standing requirements, verbatim and in full. The
        // first of them is that nothing in the code can tell a sandbox host
        // from a production one, which is the reason this node has a banner and
        // an acknowledgement variable at all — so it is reported through the
        // same channel every other unmet production requirement is, rather than
        // being considered discharged by the start-up text.
        let mut requirements = self.adapter.missing_configuration();
        requirements.extend(
            RestOrderEntryAdapter::REQUIREMENTS
                .iter()
                .map(|requirement| (*requirement).to_string()),
        );
        requirements.push(
            "a drop-copy session from the venue: this gateway has none, so every fill it \
             confirms reconciles as unknown to the venue and halts the cell on its first trade"
                .to_string(),
        );
        requirements
    }
}

/// The venue seam the node actually holds, whichever was selected.
///
/// An enum rather than a `Box<dyn Placer>` for one reason: the health surface
/// and the banner ask questions — which class, which venue, how many unknown
/// orders — that are not on the [`Placer`] trait and should not be, because
/// they are the node's reporting rather than the cell's contract. Keeping the
/// two variants nameable is also what lets a test assert *which* was chosen,
/// which is the property task one exists to establish.
#[derive(Debug)]
pub enum NodeGateway {
    /// The in-process matching engine.
    Simulated(SimulatedGateway),
    /// A real venue over HTTP.
    Live(RestGateway),
}

impl NodeGateway {
    /// The venue this gateway reaches, by name.
    pub fn venue(&self) -> &str {
        match self {
            Self::Simulated(gateway) => gateway.venue(),
            Self::Live(gateway) => gateway.venue(),
        }
    }

    /// The adapter class, always read from the adapter that would produce the
    /// fills.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Simulated(gateway) => gateway.class(),
            Self::Live(gateway) => gateway.class(),
        }
    }

    /// Whether an order placed through this gateway leaves the process.
    ///
    /// The question `class` cannot answer: both classes report themselves
    /// paper, and only one of them opens a socket.
    pub const fn reaches_a_socket(&self) -> bool {
        matches!(self, Self::Live(_))
    }

    pub fn submitted_count(&self) -> u64 {
        match self {
            Self::Simulated(gateway) => gateway.submitted_count(),
            Self::Live(gateway) => gateway.submitted_count(),
        }
    }

    pub fn rejected_count(&self) -> u64 {
        match self {
            Self::Simulated(gateway) => gateway.rejected_count(),
            Self::Live(gateway) => gateway.rejected_count(),
        }
    }

    /// Orders whose state nobody knows. Always zero for the simulated venue,
    /// which cannot lose an order because it never sends one.
    pub fn unknown_orders(&self) -> usize {
        match self {
            Self::Simulated(_) => 0,
            Self::Live(gateway) => gateway.unknown_orders(),
        }
    }

    pub fn drain_drop_copies(&mut self) -> Vec<DropCopyFill> {
        match self {
            Self::Simulated(gateway) => gateway.drain_drop_copies(),
            Self::Live(gateway) => gateway.drain_drop_copies(),
        }
    }

    /// The simulated gateway, when that is what was chosen.
    ///
    /// The pass loop takes the simulated gateway by its own type, so this is
    /// the one place the choice is narrowed — and `None` for the live
    /// gateway is what keeps the simulated feed from ever pricing a real
    /// order.
    pub fn simulated_mut(&mut self) -> Option<&mut SimulatedGateway> {
        match self {
            Self::Simulated(gateway) => Some(gateway),
            Self::Live(_) => None,
        }
    }

    /// The simulated gateway a simulated feed prices passes against, or the
    /// start-up refusal when the node's order entry is anything else.
    ///
    /// A simulated feed on a REST gateway would send orders to a socket priced
    /// off a book nobody trades, and the node must not come up to find that
    /// out. This is the refusal, kept here rather than inline in `main.rs` so
    /// a test can reach it; it does not consult [`Placer::is_simulated`],
    /// which is `true` for the REST variant as well and so cannot tell the
    /// two apart.
    pub fn simulated_for_feed(&mut self) -> Result<&mut SimulatedGateway> {
        match self {
            Self::Simulated(gateway) => Ok(gateway),
            Self::Live(gateway) => Err(Error::denied(format!(
                "configuration: {FEED_VARIABLE}={SIMULATED_FEED} prices passes off the \
                 in-process venue, and this node's order entry is {} on {}; a simulated \
                 feed does not drive a live gateway. Unset {ADAPTER_VARIABLE} or unset \
                 {FEED_VARIABLE}",
                gateway.class(),
                gateway.venue()
            ))),
        }
    }

    /// Build the gateway the choice names.
    ///
    /// The simulated venue is assembled in process and cannot fail for a reason
    /// outside it. The live one opens a socket, authenticates and heartbeats,
    /// and any of the three failing stops the node — see
    /// [`RestGateway::connect`].
    pub fn open(choice: &VenueChoice, venue: VenueId, at: Timestamp) -> Result<Self> {
        match choice {
            VenueChoice::Simulated { seed } => {
                SimulatedGateway::new(venue, *seed, at).map(Self::Simulated)
            }
            VenueChoice::Live(live) => RestGateway::connect(live, at).map(Self::Live),
        }
    }
}

impl Placer for NodeGateway {
    fn is_simulated(&self) -> bool {
        match self {
            Self::Simulated(gateway) => gateway.is_simulated(),
            Self::Live(gateway) => gateway.is_simulated(),
        }
    }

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
        match self {
            Self::Simulated(gateway) => {
                gateway.try_place(order_id, object_id, venue, side, quantity, price, at)
            }
            Self::Live(gateway) => {
                gateway.try_place(order_id, object_id, venue, side, quantity, price, at)
            }
        }
    }

    fn place(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        match self {
            Self::Simulated(gateway) => {
                gateway.place(order_id, object_id, venue, side, quantity, price, at)
            }
            Self::Live(gateway) => {
                gateway.place(order_id, object_id, venue, side, quantity, price, at)
            }
        }
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        match self {
            Self::Simulated(gateway) => gateway.execution_reports(),
            Self::Live(gateway) => gateway.execution_reports(),
        }
    }

    fn quote_terms(&self, object_id: &ObjectId, venue: &VenueId) -> Option<QuoteTerms> {
        match self {
            Self::Simulated(gateway) => gateway.quote_terms(object_id, venue),
            // Delegated rather than defaulted, so the REST gateway's answer
            // is its own: today it keeps no listing record and so states
            // none, and its fills are journaled without a quote unit.
            Self::Live(gateway) => gateway.quote_terms(object_id, venue),
        }
    }

    fn unreleased(&mut self) -> Vec<UnreleasedOrder> {
        match self {
            Self::Simulated(gateway) => gateway.unreleased(),
            // The REST gateway holds nothing (see its `place`), so it has
            // nothing to have withdrawn.
            Self::Live(_) => Vec::new(),
        }
    }

    fn settlements(&mut self) -> Vec<SettlementReport> {
        match self {
            Self::Simulated(gateway) => gateway.settlements(),
            // The REST gateway's venue reports no settlement on any channel
            // this process reads; delegated so the answer is its own.
            Self::Live(gateway) => gateway.settlements(),
        }
    }

    fn can_cancel(&self) -> bool {
        match self {
            Self::Simulated(gateway) => gateway.can_cancel(),
            Self::Live(gateway) => gateway.can_cancel(),
        }
    }

    fn cancel(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        at: Timestamp,
    ) -> Result<Decimal> {
        match self {
            Self::Simulated(gateway) => gateway.cancel(order_id, object_id, venue, at),
            Self::Live(gateway) => gateway.cancel(order_id, object_id, venue, at),
        }
    }

    fn required_configuration(&self) -> Vec<String> {
        match self {
            Self::Simulated(gateway) => gateway.required_configuration(),
            Self::Live(gateway) => gateway.required_configuration(),
        }
    }
}

/// Render [`ReplayAssumptions`] from the settings a simulated venue was built
/// with (ADR 0155 section 16). "None" is stated where a setting is zero, and
/// a changed setting changes the text, which is what makes the manifest a
/// statement about the run and not about the binary.
pub fn assumptions_of(settings: &ExchangeSettings) -> ReplayAssumptions {
    let latency = if settings.latency == Duration::ZERO && settings.latency_jitter == Duration::ZERO
    {
        "none: acknowledgements arrive with no round trip".to_string()
    } else if settings.latency_jitter == Duration::ZERO {
        format!(
            "a fixed round trip of {} ms and no jitter",
            settings.latency.as_millis()
        )
    } else {
        format!(
            "a base round trip of {} ms plus uniform jitter up to {} ms drawn from the seed",
            settings.latency.as_millis(),
            settings.latency_jitter.as_millis()
        )
    };
    let rejection = if settings.rejection_probability == 0.0 {
        "no order is refused for no stated reason".to_string()
    } else {
        format!(
            "{} of orders are refused for no stated reason, drawn from the seed",
            settings.rejection_probability
        )
    };
    ReplayAssumptions {
        clock: "none read: pass instants are handed in by the node loop, so a replay sees the \
                instants the run was given"
            .to_string(),
        latency,
        queue: "orders queue behind each other at a price in arrival order on the venue's own \
                matching engine; an amendment that adds size loses its place"
            .to_string(),
        fill: format!(
            "matched against the venue's own simulated book across levels, a market order that \
             outruns the book has its remainder cancelled; {rejection}; fees {:?}",
            settings.fees
        ),
        impact: "none beyond consuming the displayed levels of the simulated book; no \
                 market-impact model"
            .to_string(),
    }
}

/// The node's configuration digest widened to cover the gateway's settings,
/// so a manifest built under different settings refuses on a digest mismatch
/// instead of reproducing under a fill model nobody can name (ADR 0155
/// section 16). A value, not a schema: the pass marker is untouched.
pub fn widen_config_digest(cell_digest: &str, settings: &ExchangeSettings) -> String {
    qip_core::sha256_hex(format!("{cell_digest}|gateway:{settings:?}").as_bytes())
}

impl SimulatedGateway {
    /// Withhold, or resume, this venue's custody statement.
    pub fn silence_custody(&mut self, silent: bool) {
        self.custody_silenced = silent;
    }

    /// The venue's custody statement as of `now`, or nothing while it is
    /// silenced. Nothing, and not a statement dated earlier: the cell reads
    /// custody's freshness from the newest statement it was handed, and a
    /// venue that stops answering has to be able to leave that statement to
    /// age (ADR 0242, R12-RES-7099).
    pub fn custody_statement(&self, now: Timestamp) -> Option<qip_edge::custody::CustodyStatement> {
        if self.custody_silenced {
            return None;
        }
        Some(qip_edge::custody::CustodyStatement {
            venue: self.venue.clone(),
            as_of: now,
        })
    }
}
