//! Dynamic repricing on the node's venue seam: the caller
//! `qip_routing::reprice` was written for.
//!
//! That module decides that a resting limit child is stale and mints its
//! replacement — and sends nothing, on purpose. Its header names this loop
//! as the caller: once per book update, *after* the gateway's events have
//! been drained into the parent, so that a fill which arrived this pass is
//! booked before staleness is judged and the replacement carries the
//! remainder rather than a quantity that no longer exists. This module is
//! that caller, and nothing more: no quoting strategy, no fair value, no
//! inventory skew. A resting order the cell already sent gets withdrawn when
//! the touch moves past the declared threshold and its remainder re-sent at
//! the touch, once the venue has acknowledged the withdrawal.
//!
//! # Where it sits, and why beneath the cell
//!
//! The cell holds an intention as one [`OpenOrder`] under one id, and has no
//! path of its own to cancel a particular order or to place a replacement
//! for one; the only cancel it knows is the time-to-live withdrawal, and the
//! only placement is a strategy firing. The cell's record must also remain
//! *the* record — a replacement placed beside it would be an order the cell
//! never sent, which the reconciler rightly calls a break. So the wiring
//! sits beneath the cell's [`Placer`] seam. [`RequotingPlacer`] wraps the
//! simulated gateway; a repriced intention is a [`ParentOrder`] whose
//! children are the venue-level orders. The venue sees the cell's own id for
//! the original order and a fresh id for each replacement — the simulated
//! exchange refuses a reused client id outright, and `reprice.rs` explains
//! why a real venue would dedupe the replacement away as a retry — and the
//! wrapper maps the fresh ids back to the cell's id on every channel the
//! cell reads: execution reports, cancels, and the drop copy. The cell keeps
//! one id per intention; the venue's account and the cell's record still
//! describe the same fill.
//!
//! # One intention, one live order
//!
//! Three things hold it. The repricer refuses to mint a replacement until
//! the child is terminal; the parent's conservation arithmetic refuses to
//! attach a replacement whose quantity is still working; and this loop is
//! synchronous — the venue's cancel acknowledgement is in hand before the
//! replacement is constructed, on the same pass. The venue's own order
//! record is the witness a test asks, through
//! [`SimulatedGateway::venue_holds_open`].
//!
//! # What is refused rather than guessed
//!
//! * A cancel the venue refuses leaves the order exactly as it was and is
//!   reported as [`Requote::CancelRefused`]. Nothing new is sent.
//! * A cancel whose acknowledged remainder disagrees with what the drain
//!   booked means a fill the order-entry channel has not reported. The child
//!   is closed as the venue says, no replacement is minted, and the
//!   disagreement is reported as [`Requote::CancelDisagreed`]; the drop copy
//!   will surface the fill and the reconciler will halt the cell, which is
//!   the correct answer to a venue whose channels disagree.
//! * A replacement the venue rejects is reported as
//!   [`Requote::ReplacementRefused`] and its quantity released back to the
//!   parent. The intention is then held by the cell with nothing at the
//!   venue until its time to live; this loop does not retry, because a
//!   retry is a sending decision and this module makes none.
//! * A halted cell reprices nothing. `run_pass` reaches this module only
//!   past its halt check, so a halted node's requote count is flat by the
//!   same path that keeps its order count flat.

use crate::gateway::SimulatedGateway;
use qip_contracts::message::BookSide;
use qip_contracts::venue::VenueId;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::ids::{ObjectId, OrderId};
use qip_core::time::Timestamp;
use qip_edge::cell::{
    Cell, ExecutionReport, OpenOrder, Placer, QuoteTerms, SettlementReport, UnreleasedOrder,
};
use qip_edge::dropcopy::DropCopyFill;
use qip_edge::priority::{Candidate, allocate, worth};
use qip_edge::telemetry::CellMetrics;
use qip_edge::{Admission, Depletion};
use qip_routing::children::{ChildOrder, ParentOrder};
use qip_routing::ordertype::{RoutedOrderType, Touch};
use qip_routing::reprice::{RepriceDecision, RepricePolicy, Repricer, ThrottleScope};
use std::collections::BTreeMap;

/// The requote policy, as the deployment declares it:
/// `<tick>:<max drift in ticks>:<max drift in basis points>`.
pub const REPRICE_VARIABLE: &str = "QIP_REPRICE";

/// Read the requote policy, refusing anything but the stated form.
///
/// `None` is unset or blank: resting orders stay where they were sent until
/// their time to live, and the node says so in its production requirements.
/// The three numbers are the policy's own — the instrument's price
/// increment and the two drift thresholds — and the requote budgets keep
/// `RepricePolicy::new`'s conservative defaults. Every value is validated by
/// the policy itself, so a zero threshold or a zero tick is refused here at
/// start-up with the repricer's own reason rather than at the first pass.
pub fn parse_reprice(value: Option<&str>) -> Result<Option<RepricePolicy>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let form = || {
        Error::invalid(format!(
            "configuration: {REPRICE_VARIABLE}={value} is not `<tick>:<ticks>:<bps>`; write \
             `0.01:5:50` for a one-cent tick, stale at five ticks or fifty basis points behind \
             the touch, whichever binds first"
        ))
    };
    let mut parts = value.split(':');
    let (Some(tick), Some(ticks), Some(bps), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(form());
    };
    let tick = Decimal::parse(tick.trim()).ok_or_else(form)?;
    let ticks = ticks.trim().parse::<u32>().map_err(|_| form())?;
    let bps = bps.trim().parse::<f64>().map_err(|_| form())?;
    let policy = RepricePolicy::new(tick, ticks, bps);
    policy.validate().map_err(|error| {
        Error::invalid(format!(
            "configuration: {REPRICE_VARIABLE}={value} is refused: {}",
            error.message()
        ))
    })?;
    Ok(Some(policy))
}

/// What the requoter did to one intention on one pass. Holds are not
/// reported — an order left resting is the ordinary case — and everything
/// else is, because each of these is a sentence somebody has to be able to
/// finish about an order that is no longer where the cell sent it.
#[derive(Clone, Debug, PartialEq)]
pub enum Requote {
    /// The stale order was withdrawn and its remainder re-sent at the touch.
    Replaced {
        order_id: String,
        withdrawn: String,
        replacement: String,
        quantity: Decimal,
        price: Decimal,
    },
    /// The order filled entirely while its cancel was acknowledged, so
    /// there was no remainder to re-send.
    Completed { order_id: String, withdrawn: String },
    /// Stale, and the budget is spent. The named decision, not a skip.
    Throttled {
        order_id: String,
        scope: ThrottleScope,
        used: u32,
        budget: u32,
    },
    /// The venue refused the cancel; the order is exactly as it was.
    CancelRefused { order_id: String, reason: String },
    /// The venue's acknowledged remainder is not what the drain booked. No
    /// replacement was sent; the reconciler will find the fill.
    CancelDisagreed {
        order_id: String,
        booked: Decimal,
        acknowledged: Decimal,
    },
    /// The cancel was acknowledged and the replacement could not be sent.
    ReplacementRefused { order_id: String, reason: String },
    /// The cancel was acknowledged and the cell's deterministic Risk Gate
    /// refused the replacement, so nothing rests for the intention until
    /// its time to live. Deliberately not `ReplacementRefused`: that is the
    /// venue declining, this is the cell's own limit, and an operator who
    /// read one as the other would look at the venue for a limit breach.
    RiskRefused { order_id: String, reason: String },
    /// The cell's record could not be modelled as a parent order, so the
    /// order was left alone rather than repriced from a guess.
    Unmodelled { order_id: String, reason: String },
    /// Stale against the declared threshold and not against the wider one
    /// this venue's depleted message budget imposes (§29.2). The order rests
    /// so that the messages left go to whatever has drifted further.
    ThresholdWidened {
        order_id: String,
        depletion: Depletion,
        ticks_f64: f64,
        widened_ticks: u32,
    },
    /// Stale, and the venue's message budget cannot carry the cancel and the
    /// replacement together. Deliberately not `Throttled`: that is the
    /// repricer refusing to chase, this is the venue session having nothing
    /// left to say, and an operator reading one as the other would tune the
    /// wrong number.
    BudgetRefused { order_id: String, reason: String },
}

impl Requote {
    pub fn order_id(&self) -> &str {
        match self {
            Self::Replaced { order_id, .. }
            | Self::Completed { order_id, .. }
            | Self::Throttled { order_id, .. }
            | Self::CancelRefused { order_id, .. }
            | Self::CancelDisagreed { order_id, .. }
            | Self::ReplacementRefused { order_id, .. }
            | Self::RiskRefused { order_id, .. }
            | Self::Unmodelled { order_id, .. }
            | Self::ThresholdWidened { order_id, .. }
            | Self::BudgetRefused { order_id, .. } => order_id,
        }
    }

    /// One line for the log.
    pub fn describe(&self) -> String {
        match self {
            Self::Replaced {
                order_id,
                withdrawn,
                replacement,
                quantity,
                price,
            } => format!(
                "order {order_id}: withdrew {withdrawn} and re-sent {quantity} at {price} as \
                 {replacement}"
            ),
            Self::Completed {
                order_id,
                withdrawn,
            } => format!(
                "order {order_id}: {withdrawn} filled entirely as its cancel was acknowledged; \
                 nothing to re-send"
            ),
            Self::Throttled {
                order_id,
                scope,
                used,
                budget,
            } => format!(
                "order {order_id}: stale, and the {} requote budget is spent ({used} of \
                 {budget}); it rests where it is",
                scope.as_str()
            ),
            Self::CancelRefused { order_id, reason } => {
                format!("order {order_id}: the venue refused the cancel and it stands: {reason}")
            }
            Self::CancelDisagreed {
                order_id,
                booked,
                acknowledged,
            } => format!(
                "order {order_id}: the cell had {booked} unfilled and the venue withdrew \
                 {acknowledged}; no replacement was sent and the drop copy will say what traded"
            ),
            Self::ReplacementRefused { order_id, reason } => format!(
                "order {order_id}: withdrawn, and the replacement was refused, so nothing rests \
                 for it until its time to live: {reason}"
            ),
            Self::RiskRefused { order_id, reason } => format!(
                "order {order_id}: withdrawn, and the cell's risk gate refused the replacement, \
                 so nothing rests for it until its time to live: {reason}"
            ),
            Self::Unmodelled { order_id, reason } => {
                format!("order {order_id}: left alone; its record could not be modelled: {reason}")
            }
            Self::ThresholdWidened {
                order_id,
                depletion,
                ticks_f64,
                widened_ticks,
            } => format!(
                "order {order_id}: resting {ticks_f64:.2} tick(s) behind the touch, inside the \
                 {widened_ticks} tick(s) this venue's {} message budget widens the threshold \
                 to; it rests so the budget that is left goes to what has moved further",
                depletion.as_str()
            ),
            Self::BudgetRefused { order_id, reason } => format!(
                "order {order_id}: stale, and the venue's message budget cannot carry both the \
                 cancel and the replacement, so neither was sent and the order stands: {reason}"
            ),
        }
    }
}

/// A repriced intention: the cell's order as a parent, its venue-level
/// orders as children, and which child is at the venue now.
#[derive(Debug)]
struct Tracked {
    parent: ParentOrder,
    /// The child the venue holds open, or `None` once a replacement was
    /// refused — nothing rests for the intention until the cell withdraws it.
    live: Option<String>,
}

/// The requoter the pass loop holds: the repricer, the intentions it has
/// modelled, and the id map that keeps the cell's record whole.
#[derive(Debug)]
pub struct Requoter {
    repricer: Repricer,
    metrics: CellMetrics,
    /// Intentions modelled as parents, keyed by the cell's order id. Pruned
    /// to the cell's open orders on every pass, so it is bounded by the
    /// cell's own open-order cap.
    tracked: BTreeMap<String, Tracked>,
    /// Replacement id at the venue to the cell's order id. Only replacements
    /// appear here: an original order carries the cell's id at the venue.
    by_child: BTreeMap<String, String>,
}

impl Requoter {
    /// A requoter under `policy`, recording into the cell's registry.
    pub fn new(policy: RepricePolicy, metrics: CellMetrics) -> Result<Self> {
        Ok(Self {
            repricer: Repricer::new(policy)?,
            metrics,
            tracked: BTreeMap::new(),
            by_child: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &RepricePolicy {
        self.repricer.policy()
    }

    /// The cell's order id a venue-level id belongs to, and the child it
    /// names, when this requoter has modelled it.
    fn locate(&self, venue_order_id: &str) -> Option<(String, String)> {
        if let Some(parent) = self.by_child.get(venue_order_id) {
            return Some((parent.clone(), venue_order_id.to_string()));
        }
        self.tracked
            .contains_key(venue_order_id)
            .then(|| (venue_order_id.to_string(), venue_order_id.to_string()))
    }

    /// Book a venue report into the parent and rename it to the cell's id.
    ///
    /// The report reaches the cell whatever the child's arithmetic says: a
    /// fill the venue reports is a fill, and the cell's own over-fill check
    /// is the one that breaks on it. What is refused here is only the
    /// parent's bookkeeping, and the report says so by its id alone.
    fn book(&mut self, report: &mut ExecutionReport) {
        let Some((order_id, child_id)) = self.locate(&report.order_id) else {
            return;
        };
        if let Some(child) = self
            .tracked
            .get_mut(&order_id)
            .and_then(|tracked| tracked.parent.child_mut(&child_id))
        {
            // A child already closed — cancelled this pass, filled past its
            // size — refuses the fill; the cell still books it, and the
            // disagreement is the cell's to find.
            let _ = child.apply_fill(report.quantity, report.price);
        }
        report.order_id = order_id;
    }

    /// The cell withdraws an intention by its own id; the venue is asked to
    /// withdraw whichever child it holds.
    fn cancel(
        &mut self,
        venue: &mut SimulatedGateway,
        order_id: &str,
        object_id: &ObjectId,
        venue_id: &VenueId,
        at: Timestamp,
    ) -> Result<Decimal> {
        let Some(tracked) = self.tracked.get_mut(order_id) else {
            return venue.cancel(order_id, object_id, venue_id, at);
        };
        let Some(live) = tracked.live.clone() else {
            // Nothing rests: the replacement was refused and reported when
            // it happened. What the cell has unfilled is what was never
            // re-sent, and that is what "withdrawn" honestly means here.
            return Ok(tracked.parent.outstanding());
        };
        let remaining = venue.cancel(&live, object_id, venue_id, at)?;
        if let Some(child) = tracked.parent.child_mut(&live) {
            let _ = child.cancel("withdrawn by the cell");
        }
        tracked.live = None;
        Ok(remaining)
    }

    /// Model an open order the cell holds as a parent with one working
    /// child at the venue, seeded with what the cell has already booked.
    fn model(order: &OpenOrder) -> Result<Tracked> {
        let mut parent = ParentOrder::new(
            OrderId::from_string(&order.order_id),
            order.object_id.clone(),
            order.side,
            order.quantity,
        )?;
        let mut child = ChildOrder::new(
            order.order_id.clone(),
            parent.order_id.clone(),
            order.venue.clone(),
            order.object_id.clone(),
            order.side,
            order.quantity,
            RoutedOrderType::Limit { price: order.price },
        )?;
        child.mark_working()?;
        if order.filled.is_positive() {
            // The cell's record carries the total and not the prices; the
            // child's consideration is never read here, so the sent price
            // stands in for it.
            child.apply_fill(order.filled, order.price)?;
        }
        parent.attach(child)?;
        Ok(Tracked {
            parent,
            live: Some(order.order_id.clone()),
        })
    }

    /// §29.2's priority allocation: the cell's resting orders in the order
    /// the messages that are left should be offered to them.
    ///
    /// Richest update first, where worth is `qip_edge::priority::worth` — the
    /// quantity still working times how far behind the touch the order rests.
    /// A book that prices nothing gives the order no worth rather than
    /// removing it: the ranking never refuses, it only decides who is asked
    /// first, and the loop below still takes every order through every gate.
    /// That is what makes it safe to rank on this cheaper arithmetic than
    /// `Repricer::drift_of`, which needs a modelled child — an order that
    /// cannot be modelled must still get a place in the queue, and it is the
    /// loop that reports it as `Unmodelled`.
    ///
    /// The one thing duplicated from the repricer is the sign convention: a
    /// buy consumes the ask and therefore *rests* on the bid, so it falls
    /// behind when the bid rises above it. `Touch::resting` is the repricer's
    /// own, called here rather than re-derived, and only the subtraction's
    /// direction is written twice.
    pub fn allocate(cell: &Cell, open: &[OpenOrder]) -> Vec<OpenOrder> {
        let mut by_id: BTreeMap<String, OpenOrder> = BTreeMap::new();
        let mut candidates = Vec::new();
        for order in open
            .iter()
            .filter(|order| order.closed.is_none() && order.expires_at.is_some())
        {
            let behind_by = cell
                .liquidity()
                .get(&order.venue, &order.object_id)
                .and_then(|state| {
                    Some(Touch {
                        bid: state.best_bid()?.price,
                        ask: state.best_ask()?.price,
                    })
                })
                .map(|touch| {
                    let reference = touch.resting(order.side);
                    match order.side {
                        BookSide::Ask => reference - order.price,
                        BookSide::Bid => order.price - reference,
                    }
                })
                .unwrap_or(Decimal::ZERO);
            candidates.push(Candidate::new(
                order.order_id.clone(),
                worth(order.remaining(), behind_by),
            ));
            by_id.insert(order.order_id.clone(), order.clone());
        }
        allocate(candidates)
            .into_iter()
            .filter_map(|candidate| by_id.remove(candidate.order_id()))
            .collect()
    }

    /// Consider every resting order the cell holds against the book it
    /// holds, once. Call after the gateway's events have been drained into
    /// the cell and never on a halted cell — see the module documentation.
    pub fn reprice(
        &mut self,
        cell: &mut Cell,
        venue: &mut SimulatedGateway,
        now: Timestamp,
    ) -> Vec<Requote> {
        let open = cell.open_orders();
        // Bounded by the cell: an intention the cell has settled is gone
        // from here on the same pass, with the replacement ids it minted.
        self.tracked
            .retain(|order_id, _| open.iter().any(|order| &order.order_id == order_id));
        self.by_child
            .retain(|_, order_id| self.tracked.contains_key(order_id));

        let mut requotes = Vec::new();
        // §29.2's priority allocation, before the first order is considered.
        // The budget decides how many messages there are; this decides which
        // orders get asked for them. Without it the answer was the order the
        // cell holds its open orders in, which is the order their ids sort
        // in, so a session with budget for one requote spent it on whichever
        // instrument was alphabetically first.
        for order in Self::allocate(cell, &open) {
            let order = &order;
            if !self.tracked.contains_key(&order.order_id) {
                match Self::model(order) {
                    Ok(tracked) => {
                        self.tracked.insert(order.order_id.clone(), tracked);
                    }
                    Err(error) => {
                        requotes.push(Requote::Unmodelled {
                            order_id: order.order_id.clone(),
                            reason: error.message().to_string(),
                        });
                        continue;
                    }
                }
            }
            let Some(tracked) = self.tracked.get_mut(&order.order_id) else {
                continue;
            };
            let Some(live) = tracked.live.clone() else {
                continue;
            };
            if tracked.parent.filled() != order.filled {
                // The parent's arithmetic and the cell's record disagree
                // about the same intention. Repricing from either would be
                // a guess at the remainder; the order stays where it is.
                requotes.push(Requote::Unmodelled {
                    order_id: order.order_id.clone(),
                    reason: format!(
                        "the cell has {} filled and the parent's children account for {}",
                        order.filled,
                        tracked.parent.filled()
                    ),
                });
                continue;
            }
            let Some(touch) = cell
                .liquidity()
                .get(&order.venue, &order.object_id)
                .and_then(|state| {
                    Some(Touch {
                        bid: state.best_bid()?.price,
                        ask: state.best_ask()?.price,
                    })
                })
            else {
                // A one-sided or unusable book prices nothing; the order
                // rests until the book can say where the touch is.
                continue;
            };
            let Some(child) = tracked.parent.child(&live).cloned() else {
                continue;
            };

            // §29.2's threshold adaptation, before the repricer is asked
            // anything. Two refusals in a deliberate order.
            //
            // First the widened threshold. The declared threshold is what a
            // cell with room to speak judges staleness on; as the venue's
            // message budget drains, the drift an order must show to be
            // worth two of the messages that are left rises with it, and at
            // `Exhausted` no drift is worth them. Judging this *before*
            // `consider` matters: `consider` spends the per-order and
            // per-instrument throttle budgets the moment it decides, and
            // those count instructions sent, so widening afterwards would
            // leave the throttle counting chases that never happened.
            let depletion = cell.quote_depletion(order.venue.as_str());
            let widened_ticks = depletion.widen_ticks(self.repricer.policy().max_drift_ticks);
            let widened_bps = depletion.widen_bps(self.repricer.policy().max_drift_bps_f64);
            if let Some(drift) = self.repricer.drift_of(&child, touch) {
                // The same predicate `Repricer::consider` uses — stale at or
                // past either bound — with both bounds widened. At
                // `Depletion::Ample` the multiple is one and this is exactly
                // `consider`'s own test, so a full budget reprices as it did
                // before this gate existed.
                let clears = match (widened_ticks, widened_bps) {
                    (Some(ticks), Some(bps)) => {
                        drift.ticks_f64 >= f64::from(ticks) || drift.bps_f64 >= bps
                    }
                    // `Exhausted`: nothing clears, whatever the drift.
                    _ => false,
                };
                if !clears {
                    // Only worth reporting when the widening is what held it.
                    // Inside the *declared* threshold the order is simply
                    // fresh, which is the ordinary case and not a decision.
                    let stale_declared = drift.ticks_f64
                        >= f64::from(self.repricer.policy().max_drift_ticks)
                        || drift.bps_f64 >= self.repricer.policy().max_drift_bps_f64;
                    if stale_declared {
                        requotes.push(Requote::ThresholdWidened {
                            order_id: order.order_id.clone(),
                            depletion,
                            ticks_f64: drift.ticks_f64,
                            widened_ticks: widened_ticks.unwrap_or(0),
                        });
                    }
                    continue;
                }
            }

            // Then the money question: can this venue session carry a cancel
            // and a replacement at all? Peeked rather than spent, because
            // `consider` may still decline on a throttle it owns.
            if !cell.requote_fundable(&order.venue, now) {
                requotes.push(Requote::BudgetRefused {
                    order_id: order.order_id.clone(),
                    reason: format!(
                        "the quote budget at {} cannot fund the {} message(s) a requote costs",
                        order.venue.as_str(),
                        qip_edge::REQUOTE_MESSAGES
                    ),
                });
                continue;
            }

            match self.repricer.consider(&child, touch, now) {
                RepriceDecision::Hold { .. } => {}
                RepriceDecision::Throttled {
                    scope,
                    used,
                    budget,
                    ..
                } => requotes.push(Requote::Throttled {
                    order_id: order.order_id.clone(),
                    scope,
                    used,
                    budget,
                }),
                RepriceDecision::CancelAndReplace { client_id, .. } => {
                    // The messages, charged where the fact becomes known:
                    // the cell is about to speak twice to this venue. A
                    // refusal here is a race against the peek above rather
                    // than the ordinary path, and it abandons the pending
                    // cancel so the repricer does not believe one is in
                    // flight at a venue that was never told.
                    if let Admission::Refused { reason } = cell.spend_requote(&order.venue, now) {
                        self.repricer.abandon(&client_id);
                        requotes.push(Requote::BudgetRefused {
                            order_id: order.order_id.clone(),
                            reason,
                        });
                        continue;
                    }
                    let mut acknowledged = None;
                    let requote = Self::replace(
                        cell,
                        &mut self.repricer,
                        &mut self.by_child,
                        &self.metrics,
                        tracked,
                        venue,
                        order,
                        &client_id,
                        touch,
                        now,
                        &mut acknowledged,
                    );
                    // Into the cell's chain, each half where it became
                    // known. The withdrawal is sealed whatever followed it:
                    // a cancel the venue acknowledged and a replacement it
                    // then refused is an order the cell holds open and no
                    // venue holds, and before this the only record of that
                    // was a line on stderr.
                    if let Some(acknowledged) = acknowledged {
                        cell.record_requote_withdrawal(
                            &order.order_id,
                            &order.venue,
                            &client_id,
                            acknowledged,
                            now,
                        );
                    }
                    if let Requote::Replaced {
                        replacement,
                        quantity,
                        price,
                        ..
                    } = &requote
                    {
                        cell.record_replacement(
                            &order.order_id,
                            &order.venue,
                            replacement,
                            *quantity,
                            *price,
                            now,
                        );
                    }
                    requotes.push(requote);
                }
            }
        }
        requotes
    }

    /// Carry one cancel-and-replace instruction to the venue: cancel, apply
    /// the acknowledgement to the child, and only then mint and send the
    /// replacement.
    ///
    /// `withdrawal` is left holding the remainder the venue acknowledged
    /// withdrawing, the moment it has — whichever way the rest of the
    /// instruction goes — so the caller can seal it into the cell's journal.
    ///
    /// The replacement passes the cell's Risk Gate
    /// ([`Cell::admit_replacement`]) after it is minted and before the venue
    /// hears of it. Before, it was the one route to a venue the gate never
    /// saw: it cannot add quantity, but a new price is a new notional, and a
    /// requote chasing a moving touch could carry the cell's book past a
    /// limit `Cell::send` would have refused. Checked after the cancel rather
    /// than before because the replacement's price is the repricer's, minted
    /// only once the withdrawal is acknowledged; a refusal therefore leaves
    /// the intention withdrawn and unreplaced, which sheds exposure and is
    /// the direction a gate is allowed to err in.
    #[allow(clippy::too_many_arguments)]
    fn replace(
        cell: &mut Cell,
        repricer: &mut Repricer,
        by_child: &mut BTreeMap<String, String>,
        metrics: &CellMetrics,
        tracked: &mut Tracked,
        venue: &mut SimulatedGateway,
        order: &OpenOrder,
        client_id: &str,
        touch: Touch,
        now: Timestamp,
        withdrawal: &mut Option<Decimal>,
    ) -> Requote {
        let order_id = order.order_id.clone();
        let acknowledged = match venue.cancel(client_id, &order.object_id, &order.venue, now) {
            Ok(remaining) => remaining,
            Err(error) => {
                repricer.abandon(client_id);
                return Requote::CancelRefused {
                    order_id,
                    reason: error.message().to_string(),
                };
            }
        };
        *withdrawal = Some(acknowledged);
        let booked = tracked
            .parent
            .child(client_id)
            .map_or(Decimal::ZERO, ChildOrder::remaining);
        // The venue has said its final word on the child whatever the
        // number was; nothing more will be reported on it.
        if let Some(child) = tracked.parent.child_mut(client_id) {
            let _ = child.cancel("repriced");
        }
        tracked.live = None;
        if acknowledged != booked {
            repricer.abandon(client_id);
            return Requote::CancelDisagreed {
                order_id,
                booked,
                acknowledged,
            };
        }
        let replacement =
            match repricer.on_cancel_acknowledged(&mut tracked.parent, client_id, touch) {
                Ok(Some(replacement)) => replacement,
                Ok(None) => {
                    return Requote::Completed {
                        order_id,
                        withdrawn: client_id.to_string(),
                    };
                }
                Err(error) => {
                    return Requote::ReplacementRefused {
                        order_id,
                        reason: error.message().to_string(),
                    };
                }
            };
        let RoutedOrderType::Limit { price } = replacement.order_type else {
            // The repricer mints limit children and nothing else; a venue
            // order of any other type is not one this loop knows how to send.
            release(tracked, &replacement.client_id, "not a limit order");
            return Requote::ReplacementRefused {
                order_id,
                reason: format!(
                    "the replacement {} is a {} order and only a limit rests",
                    replacement.client_id,
                    replacement.order_type.kind().as_str()
                ),
            };
        };
        let side: BookSide = replacement.side;
        if let Err(error) = cell.admit_replacement(
            &order_id,
            &order.object_id,
            &order.venue,
            side,
            replacement.quantity,
            price,
            now,
        ) {
            release(tracked, &replacement.client_id, error.message());
            return Requote::RiskRefused {
                order_id,
                reason: error.message().to_string(),
            };
        }
        // Through the venue's native post-only door: the replacement is
        // priced at the resting side of the touch to sit in the book, and a
        // venue that let it take on arrival would trade what the requote
        // never decided to trade (EXEC-012). A venue that declares no such
        // extension refuses it, and that refusal is reported below like any
        // other — never retried as a plain limit.
        if let Err(error) = venue.place_resting(
            &replacement.client_id,
            &order.object_id,
            &order.venue,
            side,
            replacement.quantity,
            price,
            now,
        ) {
            release(tracked, &replacement.client_id, error.message());
            return Requote::ReplacementRefused {
                order_id,
                reason: error.message().to_string(),
            };
        }
        if let Some(child) = tracked.parent.child_mut(&replacement.client_id) {
            let _ = child.mark_working();
        }
        by_child.insert(replacement.client_id.clone(), order_id.clone());
        tracked.live = Some(replacement.client_id.clone());
        metrics.order_repriced(&order.venue);
        Requote::Replaced {
            order_id,
            withdrawn: client_id.to_string(),
            replacement: replacement.client_id,
            quantity: replacement.quantity,
            price,
        }
    }
}

/// A replacement that never reached the venue gives its quantity back to
/// the parent, so the intention's arithmetic still accounts for every share.
fn release(tracked: &mut Tracked, client_id: &str, reason: &str) {
    if let Some(child) = tracked.parent.child_mut(client_id) {
        let _ = child.reject(reason);
    }
}

/// The simulated gateway as the cell sees it through the requoter.
///
/// Every call the cell makes passes through here so that a replacement's
/// fresh venue id is mapped back to the cell's own on every channel. The
/// pass loop builds one per pass over the gateway and the requoter it
/// holds; with no requoter configured it forwards everything unchanged,
/// and no replacement id can exist for it to map.
#[derive(Debug)]
pub struct RequotingPlacer<'a> {
    venue: &'a mut SimulatedGateway,
    requoter: Option<&'a mut Requoter>,
}

impl<'a> RequotingPlacer<'a> {
    pub fn new(venue: &'a mut SimulatedGateway, requoter: Option<&'a mut Requoter>) -> Self {
        Self { venue, requoter }
    }

    /// The simulated venue underneath, for what it states about itself
    /// rather than about an order: its custody statement (ADR 0494) names
    /// instruments and quantities, never an order id, so no replacement id
    /// needs mapping on the way out.
    pub fn simulated(&self) -> &SimulatedGateway {
        self.venue
    }

    /// The venue's clearing-ledger fills, with replacement ids mapped to
    /// the cell's — the drop copy must name the order the cell knows, or
    /// every fill on a replacement reconciles as a fill on an order the cell
    /// never sent.
    pub fn drain_drop_copies(&mut self) -> Vec<DropCopyFill> {
        let mut fills = self.venue.drain_drop_copies();
        if let Some(requoter) = self.requoter.as_deref() {
            for fill in &mut fills {
                if let Some((order_id, _)) = requoter.locate(&fill.order_id) {
                    fill.order_id = order_id;
                }
            }
        }
        fills
    }

    /// One round of repricing against the cell's books. Empty with no
    /// requoter.
    pub fn reprice(&mut self, cell: &mut Cell, now: Timestamp) -> Vec<Requote> {
        match self.requoter.as_deref_mut() {
            Some(requoter) => requoter.reprice(cell, &mut *self.venue, now),
            None => Vec::new(),
        }
    }
}

impl Placer for RequotingPlacer<'_> {
    fn is_simulated(&self) -> bool {
        self.venue.is_simulated()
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
        self.venue
            .try_place(order_id, object_id, venue, side, quantity, price, at)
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
        // The cell's own id goes to the venue unchanged; only a replacement
        // ever carries a different one.
        self.venue
            .place(order_id, object_id, venue, side, quantity, price, at)
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        let mut reports = self.venue.execution_reports();
        if let Some(requoter) = self.requoter.as_deref_mut() {
            for report in &mut reports {
                let filled_as = report.order_id.clone();
                requoter.book(report);
                // The venue's settlement clock heard the child's id; the
                // cell and the ledger know the parent's (ADR 0530).
                self.venue.relabel_unsettled(&filled_as, &report.order_id);
            }
        }
        reports
    }

    fn settlements(&mut self) -> Vec<SettlementReport> {
        // Delegated, already in the cell's ids: the clock is re-keyed above
        // as each fill is handed over, so nothing is mapped here.
        self.venue.settlements()
    }

    fn quote_terms(&self, object_id: &ObjectId, venue: &VenueId) -> Option<QuoteTerms> {
        // Delegated: the pass loop hands the cell this wrapper and not the
        // gateway, so a wrapper answering the trait's default would journal
        // every simulated fill without the unit its listing states.
        self.venue.quote_terms(object_id, venue)
    }

    fn unreleased(&mut self) -> Vec<UnreleasedOrder> {
        // Passed through unmapped: a replacement child is placed at the pass
        // instant and so is never held, and an unreleased order therefore
        // always carries the cell's own id.
        self.venue.unreleased()
    }

    fn can_cancel(&self) -> bool {
        self.venue.can_cancel()
    }

    fn cancel(
        &mut self,
        order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        at: Timestamp,
    ) -> Result<Decimal> {
        match self.requoter.as_deref_mut() {
            Some(requoter) => requoter.cancel(&mut *self.venue, order_id, object_id, venue, at),
            None => self.venue.cancel(order_id, object_id, venue, at),
        }
    }

    fn required_configuration(&self) -> Vec<String> {
        self.venue.required_configuration()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_requote_policy_is_read_in_one_form_and_refused_in_every_other() {
        // Unset and blank are a node that never requotes, announced. The
        // stated form is accepted with the repricer's own validation behind
        // it, so `0.01:0:50` — a zero-tick threshold, which is chasing — is
        // refused at start-up with the repricer's reason rather than at the
        // first pass. Every other shape is refused naming the form.
        assert_eq!(parse_reprice(None).expect("unset is allowed"), None);
        assert_eq!(parse_reprice(Some("  ")).expect("blank is unset"), None);
        let policy = parse_reprice(Some("0.01:5:50"))
            .expect("the stated form is accepted")
            .expect("a value was given");
        assert_eq!(policy.max_drift_ticks, 5);
        for value in [
            "0.01",
            "0.01:5",
            "0.01:5:50:1",
            "cent:5:50",
            "0.01:five:50",
            "0.01:5:wide",
        ] {
            let error = match parse_reprice(Some(value)) {
                Ok(policy) => panic!("{REPRICE_VARIABLE}={value} was accepted as {policy:?}"),
                Err(error) => error,
            };
            assert!(
                error.message().starts_with("configuration:"),
                "{value}: {}",
                error.message()
            );
            assert!(
                error.message().contains("<tick>:<ticks>:<bps>"),
                "the refusal of {value} does not name the form: {}",
                error.message()
            );
        }
        let chasing = match parse_reprice(Some("0.01:0:50")) {
            Ok(policy) => panic!("a zero-tick threshold was accepted as {policy:?}"),
            Err(error) => error,
        };
        assert!(
            chasing.message().contains("chasing"),
            "the refusal does not carry the repricer's own reason: {}",
            chasing.message()
        );
    }
}
