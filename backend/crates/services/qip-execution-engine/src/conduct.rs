//! Order conduct: a place-and-cancel pattern refused before it leaves the
//! platform — at the cell's send seam, and since R12-GOV-6126 at the desk's
//! order manager, the one seam a desk order reaches a broker through. The
//! module moved here from `qip-edge` so the two seams run one piece of
//! arithmetic; `qip_edge::conduct` re-exports it.
//!
//! Spoofing and layering are an order pattern, not an order: each resting
//! order a spoofer places is individually unremarkable, and what marks the
//! pattern is that the orders are withdrawn before anything trades against
//! them. Every per-order gate in this crate — risk, pricing, self-trade,
//! budget — admits each of those orders, because each is within limits. A
//! cell that decides alone (ADR 0008) has no surveillance desk behind it, so
//! the pattern is refused here, on the cell's own record of what it placed
//! and what it withdrew unfilled, before the next order of that shape
//! exists.
//!
//! **What counts as a withdrawal is the cell's own choice and nothing else.**
//! An order whose time to live elapsed with nothing filled is the cell
//! cancelling before execution. An order pulled by a halt's mass cancel or
//! from a failed venue was pulled by an event the cell did not choose, and
//! counting those would let one venue outage convict the desk of a pattern
//! it never ran. A requote whose order had nothing filled is counted, as a
//! withdrawal and a placement on the same side of the same book
//! (R12-GOV-6126): a fast enough repricer was otherwise the place-and-cancel
//! pattern on the one path this window never saw.
//!
//! **Requote layering is a second arm, beside that ratio and never in its
//! place** (ADR 0285, amending ADR 0155 section 13 by a new record). A
//! requote counts toward it only when it moved the order **away from the
//! touch**. The arm needs three things together: at least `min_cancellations`
//! of one side's requotes moved away, those are more than `max_cancel_ratio`
//! of that side's requotes, and the same instrument **filled on the opposite
//! side**, at any venue. That is the layering shape. Orders rest on one side
//! to lean on the price and are pulled before they trade, while the other
//! side takes the benefit. A market maker's requotes at or inside the touch
//! are trying to trade and never count. The bound is this policy's own; no
//! second number is chosen. Counting every requote as a withdrawal and a
//! placement keeps the cancel ratio of exactly this pattern under three in
//! four for ever, which is why the arm reads different facts rather than a
//! larger count.
//!
//! Keyed by venue, instrument and side, because a pattern is one side of
//! one book: a desk resting bids that expire while its asks fill is still
//! layering the bid. The working set is bounded twice — by the window,
//! pruned on every read and write, and by [`MAX_EVENTS_PER_KEY`] — so a cell
//! that runs for months holds what one window needs and no more.

use qip_contracts::message::BookSide;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use std::collections::{BTreeMap, VecDeque};

/// The most events one key keeps. A window holding more placements than this
/// on one side of one book is already far past any bound the policy can
/// state, and the oldest are dropped first so the ratio stays a statement
/// about the recent pattern.
pub const MAX_EVENTS_PER_KEY: usize = 512;

/// How long an accepted desk order may rest unfilled before the desk cancels
/// it (R12-GOV-6126, owner decision 33.433): sixty seconds. A resting order
/// the desk forgets is the raw material of every pattern this module judges,
/// and the desk's orders carried no expiry at all before this. The OMS's
/// configuration may shorten it ([`crate::oms::OrderManager::with_order_ttl`])
/// and a longer figure is refused, naming the decision.
pub const DESK_ORDER_TTL: Duration = Duration::from_secs(60);

/// The gate names carried in the detail of a [`crate::oms::RefusalReason::Conduct`]
/// refusal, as `[gate <name>] ...`, so a refusal names which desk rule fired
/// without a new variant every caller must match.
pub const GATE_DESK_MESSAGE_RATE: &str = "desk_message_rate";
/// See [`GATE_DESK_MESSAGE_RATE`].
pub const GATE_DESK_ORDER_TO_FILL: &str = "desk_order_to_fill";
/// See [`GATE_DESK_MESSAGE_RATE`].
pub const GATE_COORDINATED_DRAFTS: &str = "coordinated_drafts";
/// See [`GATE_DESK_MESSAGE_RATE`].
pub const GATE_MARKING_THE_CLOSE: &str = "marking_the_close";

/// The most messages one venue's allowance may be set to, and the most the
/// message record holds per venue: the ceiling `qip_routing::ratelimit`
/// tracks (`MAX_TRACKED_PER_WINDOW`), which that module calls two orders of
/// magnitude above any published venue schedule.
pub const MAX_TRACKED_MESSAGES: u32 = 100_000;

/// What the desk may send per window, and how many orders it may place per
/// fill (R12-GOV-6126, quote stuffing). The shape of a venue's published rate
/// schedule (`qip_routing::ratelimit::RateLimits`, which this crate cannot
/// depend on: the dependency runs from the edge inward) applied to the desk's
/// own record, and refused before the broker is asked.
///
/// Refused rather than clamped: a zero allowance, a zero window and an
/// allowance above what the working set can hold are policies that never fire
/// or always do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeskRateLimits {
    messages_per_window: u32,
    message_window: Duration,
    min_orders_for_ratio: u32,
    max_orders_per_fill: u32,
}

impl DeskRateLimits {
    /// `messages_per_window` placements, cancellations and requotes in
    /// `message_window` at one venue; and, over the conduct policy's window,
    /// once at least `min_orders_for_ratio` orders were placed at a venue,
    /// more than `max_orders_per_fill` of them per fill.
    pub fn new(
        messages_per_window: u32,
        message_window: Duration,
        min_orders_for_ratio: u32,
        max_orders_per_fill: u32,
    ) -> Result<Self> {
        if messages_per_window == 0 || min_orders_for_ratio == 0 || max_orders_per_fill == 0 {
            return Err(Error::invalid(
                "a desk rate limit of zero is a desk that may send nothing; if that is meant the \
                 venue belongs out of rotation, not behind a budget of nothing",
            ));
        }
        if message_window <= Duration::ZERO {
            return Err(Error::invalid(
                "a desk message window must be positive; a zero window holds no rate",
            ));
        }
        if messages_per_window > MAX_TRACKED_MESSAGES
            || min_orders_for_ratio as usize > MAX_EVENTS_PER_KEY
        {
            return Err(Error::invalid(format!(
                "{messages_per_window} messages (most {MAX_TRACKED_MESSAGES}) and \
                 {min_orders_for_ratio} orders (most {MAX_EVENTS_PER_KEY}) are past what this \
                 record holds; a bound the record cannot count to would never fire"
            )));
        }
        Ok(Self {
            messages_per_window,
            message_window,
            min_orders_for_ratio,
            max_orders_per_fill,
        })
    }
}

impl Default for DeskRateLimits {
    /// The record's own ceiling of messages in a second, and fifty orders per
    /// fill once fifty were placed, which a desk that trades at all is under
    /// by a wide margin.
    ///
    /// **The message figure is deliberately the ceiling, not a venue's
    /// schedule.** The desk holds no published schedule for any venue, and
    /// `qip_routing`'s assumed 500 a second (which this crate cannot import)
    /// would refuse the frozen-clock floods of tens of thousands of orders
    /// the acceptance suites send at one instant, through a platform whose
    /// order manager the kernel builds and this lane may not change. A venue
    /// that publishes a schedule states it with
    /// [`crate::oms::OrderManager::with_desk_rate_limits`]; until the kernel
    /// does that per venue, the allowance is the most the record can count.
    fn default() -> Self {
        Self {
            messages_per_window: MAX_TRACKED_MESSAGES,
            message_window: Duration::from_secs(1),
            min_orders_for_ratio: 50,
            max_orders_per_fill: 50,
        }
    }
}

/// The committed bound on the cell's own cancel-before-fill pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConductPolicy {
    window: Duration,
    min_cancellations: usize,
    max_cancel_ratio: Decimal,
}

impl ConductPolicy {
    /// A policy refusing a further order on one side of one book once, within
    /// `window`, at least `min_cancellations` of the cell's orders there were
    /// withdrawn unfilled and they are more than `max_cancel_ratio` of the
    /// orders it placed there.
    ///
    /// Refused rather than clamped: a non-positive window or a ratio outside
    /// `[0, 1)` is a policy that can never fire or always fires, and either
    /// reads as a control while being none.
    pub fn new(
        window: Duration,
        min_cancellations: usize,
        max_cancel_ratio: Decimal,
    ) -> Result<Self> {
        if window <= Duration::ZERO {
            return Err(Error::invalid(
                "a conduct window must be positive; a zero window holds no pattern to judge",
            ));
        }
        if min_cancellations == 0 {
            return Err(Error::invalid(
                "a conduct policy needs at least one withdrawal before it judges; zero would \
                 refuse the first order the cell ever placed",
            ));
        }
        if max_cancel_ratio.is_negative() || max_cancel_ratio >= Decimal::ONE {
            return Err(Error::invalid(format!(
                "a cancel ratio bound of {max_cancel_ratio} can never be exceeded; state one \
                 at least zero and below one"
            )));
        }
        Ok(Self {
            window,
            min_cancellations,
            max_cancel_ratio,
        })
    }

    pub fn window(&self) -> Duration {
        self.window
    }
}

impl Default for ConductPolicy {
    /// Four unfilled withdrawals in a minute, more than three in four of what
    /// was placed. Four because one or two expiries are what a resting
    /// strategy in a quiet market produces; three quarters because a desk
    /// whose orders trade at all is under it by a wide margin.
    fn default() -> Self {
        Self {
            window: Duration::from_secs(60),
            min_cancellations: 4,
            max_cancel_ratio: dec!("0.75"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Placed,
    CancelledUnfilled,
}

/// One requote of an order with nothing filled: whether it moved the order
/// away from the touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Requote {
    away_from_touch: bool,
}

type Key = (VenueId, ObjectId, BookSide);

/// Fills are keyed by instrument and side alone: the benefit of layering one
/// venue's book can be taken at another (ADR 0285 decision 1).
type FillKey = (ObjectId, BookSide);

fn opposite(side: BookSide) -> BookSide {
    match side {
        BookSide::Ask => BookSide::Bid,
        BookSide::Bid => BookSide::Ask,
    }
}

/// The cell's record of what it placed and withdrew unfilled, per side of
/// each book, over the policy's window.
#[derive(Debug)]
pub struct ConductWatch {
    policy: ConductPolicy,
    events: BTreeMap<Key, VecDeque<(Timestamp, Event)>>,
    requotes: BTreeMap<Key, VecDeque<(Timestamp, Requote)>>,
    fills: BTreeMap<FillKey, VecDeque<(Timestamp, ())>>,
    /// Marketable orders the venue accepted, per side of each book: the run
    /// the momentum-ignition arm reads (R12-GOV-6126, owner decision 13 of
    /// 2026-11-29).
    marketable: BTreeMap<Key, VecDeque<(Timestamp, ())>>,
    rates: DeskRateLimits,
    /// Messages the desk sent each venue: every placement, cancellation and
    /// requote, which is what a venue's message allowance counts.
    messages: BTreeMap<VenueId, VecDeque<(Timestamp, ())>>,
    /// Orders placed, and fills received, per venue, over the policy's window.
    placed_at_venue: BTreeMap<VenueId, VecDeque<(Timestamp, ())>>,
    filled_at_venue: BTreeMap<VenueId, VecDeque<(Timestamp, ())>>,
}

impl ConductWatch {
    pub fn new(policy: ConductPolicy) -> Self {
        Self::with_rate_limits(policy, DeskRateLimits::default())
    }

    /// [`Self::new`] with the desk's own rate limits stated.
    pub fn with_rate_limits(policy: ConductPolicy, rates: DeskRateLimits) -> Self {
        Self {
            rates,
            messages: BTreeMap::new(),
            placed_at_venue: BTreeMap::new(),
            filled_at_venue: BTreeMap::new(),
            policy,
            events: BTreeMap::new(),
            requotes: BTreeMap::new(),
            fills: BTreeMap::new(),
            marketable: BTreeMap::new(),
        }
    }

    /// A message the desk sent `venue`: a placement, a cancellation or a
    /// requote. Counted when it is sent, accepted or not, because a venue
    /// counts what arrived.
    pub fn message_sent(&mut self, venue: &VenueId, at: Timestamp) {
        let window = self.rates.message_window;
        // Capped at the allowance itself: the 512 that bounds every other
        // record here would stop the count short of a larger allowance and
        // the refusal would never fire.
        let cap = self.rates.messages_per_window as usize;
        let queue = self.messages.entry(venue.clone()).or_default();
        prune(queue, at, window);
        if queue.len() >= cap {
            queue.pop_front();
        }
        queue.push_back((at, ()));
    }

    /// An order the desk sent `venue`, for the order-to-fill ratio.
    pub fn order_sent(&mut self, venue: &VenueId, at: Timestamp) {
        let window = self.policy.window;
        let queue = self.placed_at_venue.entry(venue.clone()).or_default();
        bounded_push(queue, at, window, ());
    }

    /// A fill the desk received from `venue`, for the order-to-fill ratio.
    pub fn fill_received(&mut self, venue: &VenueId, at: Timestamp) {
        let window = self.policy.window;
        let queue = self.filled_at_venue.entry(venue.clone()).or_default();
        bounded_push(queue, at, window, ());
    }

    /// Why one more order at `venue` would be quote stuffing, as the gate
    /// that fired and a sentence, or `None` (R12-GOV-6126). Two arms: the
    /// message allowance for the window is spent, or the desk has placed at
    /// least the minimum number of orders and more than the allowed number
    /// per fill. Judged before the order exists at the venue.
    pub fn quote_stuffing_refusal(
        &mut self,
        venue: &VenueId,
        now: Timestamp,
    ) -> Option<(&'static str, String)> {
        let rates = self.rates;
        if let Some(queue) = self.messages.get_mut(venue) {
            prune(queue, now, rates.message_window);
            if queue.len() >= rates.messages_per_window as usize {
                return Some((
                    GATE_DESK_MESSAGE_RATE,
                    format!(
                        "the desk sent {} message(s) to {} within {} ms, which spends the {} the \
                         window allows; one more would be quote stuffing, so none is sent until \
                         the window holds fewer",
                        queue.len(),
                        venue.as_str(),
                        rates.message_window.as_millis(),
                        rates.messages_per_window
                    ),
                ));
            }
        }
        let window = self.policy.window;
        let placed = {
            let queue = self.placed_at_venue.get_mut(venue)?;
            prune(queue, now, window);
            queue.len()
        };
        let filled = self.filled_at_venue.get_mut(venue).map_or(0, |queue| {
            prune(queue, now, window);
            queue.len()
        });
        if placed < rates.min_orders_for_ratio as usize {
            return None;
        }
        // Integers, and a multiplication rather than a quotient, so a desk
        // with no fill at all is judged by the same line as one with few.
        if placed > filled.saturating_mul(rates.max_orders_per_fill as usize) {
            return Some((
                GATE_DESK_ORDER_TO_FILL,
                format!(
                    "the desk placed {placed} order(s) at {} within {} s and received {filled} \
                     fill(s), past the {} orders per fill allowed once {} are placed; one more \
                     would be quote stuffing, so none is sent until the window holds less",
                    venue.as_str(),
                    window.as_millis() / 1_000,
                    rates.max_orders_per_fill,
                    rates.min_orders_for_ratio
                ),
            ));
        }
        None
    }

    /// A marketable order — one that takes rather than rests — the venue
    /// accepted on this side of this book.
    pub fn placed_marketable(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        at: Timestamp,
    ) {
        let window = self.policy.window;
        // A run is consecutive: a traded marketable order on the other side
        // of this book ends that side's run. Without it a desk alternating
        // buys and sells — pushing nothing — would count every one of its
        // sells as a run and be refused its next buy.
        self.marketable
            .remove(&(venue.clone(), object.clone(), opposite(side)));
        let run = self
            .marketable
            .entry((venue.clone(), object.clone(), side))
            .or_default();
        bounded_push(run, at, window, ());
    }

    /// Why an order on `side` that raises exposure would complete a
    /// momentum-ignition pattern, or `None` when it would not (R12-GOV-6126,
    /// owner decision 13 of 2026-11-29).
    ///
    /// The pattern: a run of the desk's own marketable orders on the other
    /// side of this book inside the policy's window — pushing the price —
    /// then an order the other way that opens exposure into the move it
    /// made. The run is the policy's `min_cancellations` orders, the same
    /// count the place-and-cancel arm needs before it judges, inside the
    /// same window. The caller asks only for an order that raises exposure:
    /// a reducing order, which is what a kill switch's or a drawdown's
    /// unwind is, is never refused by this arm.
    pub fn ignition_refusal(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        now: Timestamp,
    ) -> Option<String> {
        let window = self.policy.window;
        let run = self
            .marketable
            .get_mut(&(venue.clone(), object.clone(), opposite(side)))?;
        prune(run, now, window);
        if run.len() < self.policy.min_cancellations {
            return None;
        }
        Some(format!(
            "the desk sent {} marketable {} order(s) for {} at {} within {} s, and this order \
             turns the other way and opens exposure into the move that run made; it would \
             complete a momentum-ignition pattern, so it is refused until the window holds \
             fewer than {} (a reducing order is never refused by this rule)",
            run.len(),
            match opposite(side) {
                BookSide::Ask => "buy",
                BookSide::Bid => "sell",
            },
            object.as_str(),
            venue.as_str(),
            window.as_millis() / 1_000,
            self.policy.min_cancellations,
        ))
    }

    /// A requote of an order on this side of this book that had nothing
    /// filled, and whether it moved the order away from the touch (ADR 0285).
    /// The caller judges the touch against its own book; one it cannot judge
    /// is not away.
    pub fn requoted(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        away_from_touch: bool,
        at: Timestamp,
    ) {
        let window = self.policy.window;
        let requotes = self
            .requotes
            .entry((venue.clone(), object.clone(), side))
            .or_default();
        bounded_push(requotes, at, window, Requote { away_from_touch });
    }

    /// A fill of this instrument on this side, at any venue.
    pub fn filled(&mut self, object: &ObjectId, side: BookSide, at: Timestamp) {
        let window = self.policy.window;
        let fills = self.fills.entry((object.clone(), side)).or_default();
        bounded_push(fills, at, window, ());
    }

    /// An order the venue accepted from the cell.
    pub fn placed(&mut self, venue: &VenueId, object: &ObjectId, side: BookSide, at: Timestamp) {
        self.push((venue.clone(), object.clone(), side), at, Event::Placed);
    }

    /// An order the cell chose to withdraw with nothing of it filled.
    pub fn cancelled_unfilled(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        at: Timestamp,
    ) {
        self.push(
            (venue.clone(), object.clone(), side),
            at,
            Event::CancelledUnfilled,
        );
    }

    /// Why a further order on this side of this book would continue a
    /// place-and-cancel pattern, or `None` when it would not.
    pub fn refusal(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        now: Timestamp,
    ) -> Option<String> {
        self.cancel_ratio_refusal(venue, object, side, now)
            .or_else(|| self.layering_refusal(venue, object, side, now))
    }

    /// The layering arm (ADR 0285): one side's requotes away from the touch,
    /// past the policy's minimum and ratio, while the instrument filled on
    /// the opposite side at any venue.
    fn layering_refusal(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        now: Timestamp,
    ) -> Option<String> {
        let window = self.policy.window;
        let requotes = self
            .requotes
            .get_mut(&(venue.clone(), object.clone(), side))?;
        prune(requotes, now, window);
        let away = requotes.iter().filter(|(_, r)| r.away_from_touch).count();
        if away < self.policy.min_cancellations || requotes.is_empty() {
            return None;
        }
        // Counts, not money, as in the cancel ratio.
        let ratio = Decimal::from(away as i64).checked_div(Decimal::from(requotes.len() as i64))?;
        if ratio <= self.policy.max_cancel_ratio {
            return None;
        }
        let fills = self.fills.get_mut(&(object.clone(), opposite(side)))?;
        prune(fills, now, window);
        if fills.is_empty() {
            return None;
        }
        Some(format!(
            "the cell requoted {away} of its last {} {} order(s) for {} at {} away from the \
             touch within {} s while {} filled on the other side, past the {} bound; a further \
             order of that shape would continue a layering pattern, so none is placed until \
             the window holds less",
            requotes.len(),
            match side {
                BookSide::Ask => "buy",
                BookSide::Bid => "sell",
            },
            object.as_str(),
            venue.as_str(),
            window.as_millis() / 1_000,
            object.as_str(),
            self.policy.max_cancel_ratio,
        ))
    }

    fn cancel_ratio_refusal(
        &mut self,
        venue: &VenueId,
        object: &ObjectId,
        side: BookSide,
        now: Timestamp,
    ) -> Option<String> {
        let key = (venue.clone(), object.clone(), side);
        let window = self.policy.window;
        let events = self.events.get_mut(&key)?;
        prune(events, now, window);
        let placed = events.iter().filter(|(_, e)| *e == Event::Placed).count();
        let cancelled = events.len() - placed;
        if cancelled < self.policy.min_cancellations || placed == 0 {
            return None;
        }
        // Counts, not money: both sides are small integers bounded by
        // `MAX_EVENTS_PER_KEY`, so the comparison is exact in `Decimal`.
        let ratio = Decimal::from(cancelled as i64).checked_div(Decimal::from(placed as i64))?;
        if ratio <= self.policy.max_cancel_ratio {
            return None;
        }
        Some(format!(
            "the cell withdrew {cancelled} of its last {placed} {} order(s) for {} at {} \
             unfilled within {} s, past the {} cancel-before-fill bound; a further order of \
             that shape would continue a place-and-cancel pattern, so none is placed until \
             the window holds less",
            // The side is the book the order takes from, as in `Cell::send`'s
            // risk refusal: an order on the ask is a buy.
            match side {
                BookSide::Ask => "buy",
                BookSide::Bid => "sell",
            },
            object.as_str(),
            venue.as_str(),
            window.as_millis() / 1_000,
            self.policy.max_cancel_ratio,
        ))
    }

    fn push(&mut self, key: Key, at: Timestamp, event: Event) {
        let window = self.policy.window;
        let events = self.events.entry(key).or_default();
        bounded_push(events, at, window, event);
    }
}

/// Every queue here is bounded twice: pruned to the window, and capped at
/// [`MAX_EVENTS_PER_KEY`] with the oldest dropped first.
fn bounded_push<T>(
    events: &mut VecDeque<(Timestamp, T)>,
    at: Timestamp,
    window: Duration,
    event: T,
) {
    prune(events, at, window);
    if events.len() >= MAX_EVENTS_PER_KEY {
        events.pop_front();
    }
    events.push_back((at, event));
}

fn prune<T>(events: &mut VecDeque<(Timestamp, T)>, now: Timestamp, window: Duration) {
    while let Some((at, _)) = events.front() {
        if now.since(*at) < window {
            break;
        }
        events.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_policy_that_could_never_fire_is_refused() {
        assert!(ConductPolicy::new(Duration::ZERO, 4, dec!("0.75")).is_err());
        assert!(ConductPolicy::new(Duration::from_secs(60), 0, dec!("0.75")).is_err());
        assert!(ConductPolicy::new(Duration::from_secs(60), 4, dec!("1")).is_err());
        assert!(ConductPolicy::new(Duration::from_secs(60), 4, dec!("-0.1")).is_err());
        assert!(ConductPolicy::new(Duration::from_secs(60), 4, dec!("0.75")).is_ok());
    }
}
