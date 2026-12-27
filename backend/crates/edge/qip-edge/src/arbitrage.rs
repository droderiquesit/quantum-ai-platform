//! The arbitrage desk: the scanner, its whitelist and its capital, as one
//! thing the cell can be handed.
//!
//! Blueprint §30 makes arbitrage one family of ten with the cleanest
//! correctness properties, and §27.2 makes its legs the one thing netting
//! must never touch. Both were true of the types before this module existed
//! — `qip-arbitrage` produced `CycleLeg`s that cannot be built nettable, and
//! `net` gave each one a group of its own — and false of the platform,
//! because nothing deployed ever called the scanner. The cell's work loop ran
//! compiled strategy programs and consulted no graph; a placement audit found
//! the scanner constructed by no composition root. This module is what the
//! cell holds so that it can.
//!
//! # What the desk consumes
//!
//! The cell's own books, and nothing else. [`ArbitrageDesk::refresh`]
//! re-quotes every trade edge from the touch the cell's
//! [`crate::seam::CellLiquidity`] serves — through the
//! [`LiquiditySource`] seam `qip-arbitrage` defined for exactly this — and
//! the scan then walks the same books at size. A book that is stale or
//! empty re-quotes its edge at zero, which the search refuses, so a gap on
//! one feed takes that edge out of every cycle for as long as the gap lasts
//! and puts it back the moment the book resynchronises. No remote call, no
//! ambient clock: `now` is a parameter, and two passes over the same books
//! at the same instant find the same cycles in the same order.
//!
//! # What bounds it
//!
//! Three explicit numbers, every one refused where it would propose nothing.
//! The search's own `max_candidates` and `max_cycle_edges` bound how many
//! cycles one scan can propose and how long each may be;
//! [`ArbitrageDesk::new`] refuses `max_candidates` at zero and
//! `max_cycle_edges` below two, the fewest legs a cycle can have, because a
//! scanner that proposes nothing is a desk that reads as quiet rather than
//! as misconfigured. `max_cycle_edges` is the maximum leg count in force
//! (MESH-010): a cycle past it is refused by the scan under
//! `arbitrage_scan_length`, naming the limit, and a desk built past the
//! engine's ceiling of twenty is still held to it by the path router. The desk's own cap,
//! `max_cycles_per_pass`, bounds how many surviving opportunities the cell
//! will commit in one pass, and every opportunity past it is refused and
//! counted rather than dropped. Per-pass allocation is therefore bounded by
//! `max_candidates × max_cycle_edges` legs plus the cap's worth of cycles,
//! and nothing the desk holds grows from one pass to the next: the graph is
//! re-quoted in place, and the scan's report is dropped with the pass.
//!
//! # What the desk does not do
//!
//! It does not send. Every leg it produces goes through the cell's own
//! feasibility gate, the desk's capital envelope, and the cell's one order
//! path, in that order — the chain §33 names, with netting skipped because
//! §27.2 forbids it for a leg. And it does not coordinate: the cell's
//! [`crate::cell::Placer`] can place, and can withdraw a resting order only
//! where the gateway says it has a cancel path (`Placer::can_cancel`), but
//! it cannot send a compensating order — so a cycle whose later leg the
//! venue refuses after an earlier one filled cannot be unwound from here.
//! This sentence said "can place and cannot cancel" until 2026-09-19, which
//! stopped being true when `Cell::withdraw_expired` and the resting leg of
//! §32.1's passive-first arrived. What the cell does instead is stated at
//! `Cell::place_cycle`. Since 2026-10-18 that includes offsetting what a
//! broken cycle's legs filled (`Cell::unwind_cycle`, planned by
//! `qip_arbitrage::legs::unwind_plan`) before the halt, so "cannot be
//! unwound from here" is no longer true of a leg that has filled.

//!
//! # What the desk discovers, and why it never sends on it (ADR 0502)
//!
//! Discovery proposes and the operator permits. A desk built with
//! [`ArbitrageDesk::with_discovery`] also holds a second graph, built from
//! the operator's signed market reference over every book the operator
//! named, and [`ArbitrageDesk::discover`] searches it with the same scanner
//! at the same sizes. Every cycle it finds with an edge the whitelist does
//! not carry comes back as a [`DiscoveredCycle`] — a path, the edges
//! outside the whitelist, and the priced net — and the type holds no leg,
//! no plan and no `Opportunity`, so nothing built from it can reach
//! `Cell::place_cycle`. Only the whitelist graph's scan feeds the send path.

use crate::envelope::VerifiedEnvelope;
use qip_arbitrage::graph::{EdgeCosts, EdgeKind};
use qip_arbitrage::{
    ArbitrageGraph, LiquiditySource, MIN_CYCLE_EDGES, OpportunityScanner, ScanReport, SizePolicy,
};
use qip_contracts::capital::Utilisation;
use qip_contracts::message::BookSide;
use qip_contracts::signal::StrategyId;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, Timestamp};

/// The most cycles a desk may admit in one pass. Every admitted cycle is
/// journaled, reserved against the envelope and sent inside the pass, so the
/// cap bounds the pass's work; one configured beyond this is refused rather
/// than honoured as a limit no pass could reach in time.
pub const MAX_CYCLES_PER_PASS: usize = 256;

/// The scanner, its whitelist of conversions, the sizes it prices at, and
/// the capital its legs are admitted against.
#[derive(Debug)]
pub struct ArbitrageDesk {
    strategy: StrategyId,
    scanner: OpportunityScanner,
    graph: ArbitrageGraph,
    sizes: SizePolicy,
    envelope: VerifiedEnvelope,
    utilisation: Utilisation,
    max_cycles_per_pass: usize,
    leg_validity: Duration,
    /// Per edge index, the `(observed_at, observations)` pair the edge was
    /// last re-quoted from, or `None` for an edge never re-quoted. The
    /// affected-edge filter of blueprint §30.1: a book whose pair has not
    /// moved has not moved, so its edge keeps the rate it holds.
    last_seen: Vec<Option<(Timestamp, u32)>>,
    /// Each edge's stated costs as the whitelist gave them, before a measured
    /// funding rate raised the borrow line (R12-MESH-5055, ADR 0681). Kept
    /// separately so a lower or absent later measurement returns the edge to
    /// the operator's stated floor rather than ratcheting a past measurement
    /// upward forever.
    stated_costs: Vec<EdgeCosts>,
    /// The graph over the operator's market reference, when the payload
    /// carried one (ADR 0502). Searched for reporting only.
    discovery: Option<Discovery>,
}

/// The discovery graph and its own affected-edge record, kept apart from
/// the whitelist graph's so a re-quote of one never marks the other read.
#[derive(Debug)]
struct Discovery {
    graph: ArbitrageGraph,
    last_seen: Vec<Option<(Timestamp, u32)>>,
    /// The discovery graph's costs before measured borrow was laid over them.
    stated_costs: Vec<EdgeCosts>,
}

/// A cycle the desk found over the operator's market reference that uses
/// at least one conversion the signed whitelist does not carry (ADR 0502).
///
/// Deliberately a report and nothing more: it carries labels and a priced
/// net, and no leg, plan or `Opportunity`, so the cell's order path has
/// nothing in it to send. The operator reads it and decides whether to
/// permit the conversions; the cell never decides that for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredCycle {
    /// Every edge of the cycle, in the order the search walked it.
    pub path: Vec<String>,
    /// The edges of the cycle the whitelist does not carry. Never empty: a
    /// cycle wholly inside the whitelist is the whitelist scan's to find.
    pub outside: Vec<String>,
    /// The net edge the scanner priced, at the desk's own sizes.
    pub net: Decimal,
}

impl DiscoveredCycle {
    /// The path as one string, for the journal.
    pub fn label(&self) -> String {
        self.path.join(" | ")
    }
}

/// Which book side a trade edge consumes, as a key that ignores the nodes'
/// region and representation: a whitelisted conversion is permitted by the
/// book and side it trades against, and the discovery graph is built from
/// a reference that states neither.
fn trade_key(edge: &qip_arbitrage::graph::ConversionEdge) -> Option<(String, String, bool)> {
    match &edge.kind {
        EdgeKind::Trade { market, side } => Some((
            edge.from.venue.as_str().to_string(),
            market.as_str().to_string(),
            matches!(side, BookSide::Ask),
        )),
        _ => None,
    }
}

/// Re-quote every trade edge of `graph` whose book has moved, recording
/// what each was read from in `last_seen`. See [`ArbitrageDesk::refresh`].
fn requote(
    graph: &mut ArbitrageGraph,
    last_seen: &mut [Option<(Timestamp, u32)>],
    source: &dyn LiquiditySource,
) -> Result<EdgeRefresh> {
    let mut report = EdgeRefresh::default();
    for index in 0..graph.edge_count() {
        let Some(edge) = graph.edge(index) else {
            continue;
        };
        let EdgeKind::Trade { market, side } = &edge.kind else {
            continue;
        };
        let venue = &edge.from.venue;
        let observed_at = source.as_of(venue, market).unwrap_or(Timestamp::EPOCH);
        let observations = source.observations(venue, market);
        let seen = Some((observed_at, observations));
        if last_seen.get(index).copied().flatten() == seen {
            report.unchanged += 1;
            continue;
        }
        let rate = source
            .touch(venue, market, *side)
            .and_then(|(price, _)| match side {
                BookSide::Ask => Decimal::ONE.checked_div(price),
                BookSide::Bid => Some(price),
            })
            .unwrap_or(Decimal::ZERO);
        graph.refresh_trade(index, rate, observed_at, observations)?;
        // Recorded only once the graph holds the quote, so a refused
        // refresh leaves the edge marked unread and the next pass tries
        // it again rather than skipping an edge that never took its
        // price.
        if let Some(slot) = last_seen.get_mut(index) {
            *slot = seen;
        }
        report.repriced += 1;
    }
    Ok(report)
}

/// What one [`ArbitrageDesk::refresh`] did to the graph (§30.1, "recompute
/// weight for affected edges only").
///
/// Two counts rather than one, for the reason every idle reading in this
/// crate is charted: a pass that re-priced nothing because no book moved and
/// a pass that re-priced nothing because the desk holds no trade edge read
/// identically on `repriced` alone. `unchanged` is the denominator that
/// tells them apart, and the two sum to the graph's trade-edge count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgeRefresh {
    /// Trade edges whose book had moved since the desk last read it, and
    /// which were re-quoted from the touch.
    pub repriced: usize,
    /// Trade edges whose book had not moved, left holding the rate they had.
    pub unchanged: usize,
}

impl EdgeRefresh {
    /// Every trade edge the refresh looked at.
    pub const fn total(self) -> usize {
        self.repriced + self.unchanged
    }
}

/// The new costs each edge needs after a measured funding update, computed
/// before any edge is changed so an invalid rate leaves the graph whole
/// (R12-MESH-5055, decision 33.179). A conversion's legs are both its `from`
/// and `to` holdings, charged the highest measured rate among them.
fn measured_borrow_updates(
    graph: &ArbitrageGraph,
    stated_costs: &[EdgeCosts],
    funding: &crate::funding::FundingState,
) -> Result<Vec<(usize, EdgeCosts)>> {
    let mut updates = Vec::new();
    for index in 0..graph.edge_count() {
        let Some(edge) = graph.edge(index) else {
            continue;
        };
        let base = stated_costs
            .get(index)
            .cloned()
            .unwrap_or_else(|| edge.costs.clone());
        let mut costs = base;
        for instrument in [edge.from.object.as_str(), edge.to.object.as_str()] {
            costs = crate::funding::with_measured_borrow(costs, funding, instrument)?;
        }
        if costs != edge.costs {
            updates.push((index, costs));
        }
    }
    Ok(updates)
}

fn apply_cost_updates(graph: &mut ArbitrageGraph, updates: Vec<(usize, EdgeCosts)>) -> Result<()> {
    for (index, costs) in updates {
        graph.set_costs(index, costs)?;
    }
    Ok(())
}

impl ArbitrageDesk {
    /// Assemble a desk, refusing what could not run.
    ///
    /// * The envelope must name `strategy`: the desk's legs are admitted
    ///   against it and attributed to that strategy, and a grant for another
    ///   strategy spent here would be capital nobody approved for this use.
    /// * The graph must hold at least one trade edge and no synthetic edge.
    ///   The cell re-quotes trade edges from its books and has no book for a
    ///   synthetic; pricing one from the template's stale rate would put a
    ///   number nobody observed into every cycle through it.
    /// * The search must be able to propose something, and the cap must
    ///   admit something, or the desk is quiet by construction and reads as
    ///   quiet by market.
    /// * A leg validity of zero would build legs that expire at the instant
    ///   they are made, which `Opportunity::cycle_legs` refuses one at a time
    ///   and this refuses once.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        strategy: StrategyId,
        scanner: OpportunityScanner,
        graph: ArbitrageGraph,
        sizes: SizePolicy,
        envelope: VerifiedEnvelope,
        max_cycles_per_pass: usize,
        leg_validity: Duration,
    ) -> Result<Self> {
        if envelope.strategy() != &strategy {
            return Err(Error::denied(format!(
                "an envelope for strategy {} cannot fund the arbitrage desk {}",
                envelope.strategy().as_str(),
                strategy.as_str()
            )));
        }
        let trades = graph
            .edges()
            .iter()
            .filter(|edge| matches!(edge.kind, EdgeKind::Trade { .. }))
            .count();
        if trades == 0 {
            return Err(Error::invalid(
                "the arbitrage graph holds no trade edge; a desk with nothing to re-quote from a \
                 book would scan a template forever",
            ));
        }
        if let Some(synthetic) = graph
            .edges()
            .iter()
            .find(|edge| matches!(edge.kind, EdgeKind::Synthetic { .. }))
        {
            return Err(Error::invalid(format!(
                "conversion {} is synthetic and the cell holds no book to re-quote it from; a \
                 cycle through it would be priced on the template's rate rather than the market",
                synthetic.label()
            )));
        }
        let search = scanner.search_settings();
        if search.max_candidates == 0 || search.max_cycle_edges < MIN_CYCLE_EDGES {
            return Err(Error::invalid(format!(
                "the search proposes nothing: max_candidates must be positive and \
                 max_cycle_edges at least {MIN_CYCLE_EDGES}, the fewest legs a cycle can \
                 have, or the desk is quiet by construction"
            )));
        }
        if max_cycles_per_pass == 0 {
            return Err(Error::invalid(
                "a cap of zero cycles per pass commits nothing; refuse the cap rather than build \
                 a desk that refuses every opportunity it finds",
            ));
        }
        if max_cycles_per_pass > MAX_CYCLES_PER_PASS {
            return Err(Error::invalid(format!(
                "a cap of {max_cycles_per_pass} cycles per pass is above the ceiling of \
                 {MAX_CYCLES_PER_PASS}; each admitted cycle is journaled and sent inside one \
                 pass, so a cap past it is a pass that cannot finish on time rather than a limit"
            )));
        }
        if leg_validity.is_zero() || leg_validity.as_nanos() < 0 {
            return Err(Error::invalid(format!(
                "a leg validity of {} nanoseconds builds legs that expire as they are made",
                leg_validity.as_nanos()
            )));
        }
        let edge_count = graph.edge_count();
        let stated_costs = graph
            .edges()
            .iter()
            .map(|edge| edge.costs.clone())
            .collect();
        Ok(Self {
            strategy,
            scanner,
            graph,
            sizes,
            envelope,
            utilisation: Utilisation::default(),
            max_cycles_per_pass,
            leg_validity,
            last_seen: vec![None; edge_count],
            stated_costs,
            discovery: None,
        })
    }

    /// Give the desk a graph over the operator's market reference to
    /// search for cycles it may report and never send (ADR 0502).
    ///
    /// Refused on the same terms as the whitelist graph: no trade edge is a
    /// discovery that searches nothing, and a synthetic has no book to
    /// re-quote from.
    pub fn with_discovery(mut self, graph: ArbitrageGraph) -> Result<Self> {
        if !graph
            .edges()
            .iter()
            .any(|edge| matches!(edge.kind, EdgeKind::Trade { .. }))
        {
            return Err(Error::invalid(
                "the market reference yields no trade edge; a discovery graph with nothing to \
                 re-quote searches nothing",
            ));
        }
        if let Some(synthetic) = graph
            .edges()
            .iter()
            .find(|edge| matches!(edge.kind, EdgeKind::Synthetic { .. }))
        {
            return Err(Error::invalid(format!(
                "reference conversion {} is synthetic and the cell holds no book to re-quote it \
                 from",
                synthetic.label()
            )));
        }
        let edges = graph.edge_count();
        let stated_costs = graph
            .edges()
            .iter()
            .map(|edge| edge.costs.clone())
            .collect();
        self.discovery = Some(Discovery {
            graph,
            last_seen: vec![None; edges],
            stated_costs,
        });
        Ok(self)
    }

    /// The discovery graph, when the desk holds one.
    pub fn discovery_graph(&self) -> Option<&ArbitrageGraph> {
        self.discovery.as_ref().map(|discovery| &discovery.graph)
    }

    /// Search the market reference for cycles outside the whitelist, and
    /// report them (ADR 0502).
    ///
    /// Re-quotes the discovery graph from the same books the whitelist graph
    /// reads, scans it with the desk's own scanner and sizes, and keeps each
    /// opportunity with at least one trade edge whose book and side the
    /// whitelist does not carry. What returns is a [`DiscoveredCycle`],
    /// which holds nothing the order path can send. Bounded by the scanner's
    /// own `max_candidates`. A desk with no discovery graph reports nothing.
    pub fn discover(
        &mut self,
        source: &dyn LiquiditySource,
        now: Timestamp,
    ) -> Result<Vec<DiscoveredCycle>> {
        let Self {
            graph,
            scanner,
            sizes,
            discovery,
            ..
        } = self;
        let Some(discovery) = discovery.as_mut() else {
            return Ok(Vec::new());
        };
        let permitted: std::collections::BTreeSet<(String, String, bool)> =
            graph.edges().iter().filter_map(trade_key).collect();
        requote(&mut discovery.graph, &mut discovery.last_seen, source)?;
        let report = scanner.scan(&discovery.graph, source, sizes, now);
        let mut found = Vec::new();
        for opportunity in &report.opportunities {
            let mut path = Vec::with_capacity(opportunity.candidate.edges.len());
            let mut outside = Vec::new();
            for &index in &opportunity.candidate.edges {
                let Some(edge) = discovery.graph.edge(index) else {
                    continue;
                };
                let label = edge.label();
                if trade_key(edge).is_some_and(|key| !permitted.contains(&key)) {
                    outside.push(label.clone());
                }
                path.push(label);
            }
            if !outside.is_empty() {
                found.push(DiscoveredCycle {
                    path,
                    outside,
                    net: opportunity.net(),
                });
            }
        }
        Ok(found)
    }

    pub fn strategy(&self) -> &StrategyId {
        &self.strategy
    }

    pub fn graph(&self) -> &ArbitrageGraph {
        &self.graph
    }

    pub fn envelope(&self) -> &VerifiedEnvelope {
        &self.envelope
    }

    pub fn utilisation(&self) -> &Utilisation {
        &self.utilisation
    }

    pub(crate) fn utilisation_mut(&mut self) -> &mut Utilisation {
        &mut self.utilisation
    }

    pub(crate) fn replace_envelope(&mut self, envelope: VerifiedEnvelope) {
        self.envelope = envelope;
    }

    pub const fn max_cycles_per_pass(&self) -> usize {
        self.max_cycles_per_pass
    }

    pub const fn leg_validity(&self) -> Duration {
        self.leg_validity
    }

    /// Re-quote every trade edge whose book has moved since the desk last
    /// read it, from the touch the source serves now (§30.1's edge update).
    ///
    /// Consuming offers converts `from` into `to` at one over the ask;
    /// consuming bids converts at the bid. A side with no touch — the book is
    /// stale, unusable, or empty on that side — re-quotes at zero, which the
    /// search treats as no edge. The evidence behind the quote travels with
    /// it: `observed_at` is when the book last changed and `observations` how
    /// many messages built it, and both feed the net-edge calculator's
    /// uncertainty haircut, so a book the cell has barely seen is haircut as
    /// such rather than trusted as the template's `observations` claimed.
    ///
    /// # Which edges are affected, and why that pair is the test
    ///
    /// An edge is re-quoted only when the `(observed_at, observations)` pair
    /// the source reports for its book differs from the pair the desk last
    /// re-quoted it from. Both come through the source's own usability rule,
    /// so a book that goes stale or whose venue halts reports no pair at all
    /// — which differs from any pair a live book reported — and its edge is
    /// re-quoted to zero on the next pass rather than kept at the last
    /// price the book showed before it was known to be wrong. Every message
    /// a book applies moves at least one of the two, so a book that has
    /// moved is never mistaken for one that has not. The first refresh after
    /// assembly, and after [`Self::forget_books`], re-quotes every edge,
    /// because the template's rate is a placeholder and not a quote.
    ///
    /// What this does **not** do, said plainly: the scan that follows still
    /// walks the whole graph. The candidate index and the incremental
    /// rescan the blueprint pairs this with live in `qip-arbitrage`'s
    /// search, and until they exist the affected set bounds only the
    /// re-quoting, not the search. The count is returned rather than
    /// dropped so the cell can chart it, and so that the incremental rescan
    /// has the trigger it needs the day it is built.
    ///
    /// Only trade edges are touched. A transfer's rate is one by definition,
    /// and [`Self::new`] refused any synthetic.
    pub fn refresh(&mut self, source: &dyn LiquiditySource) -> Result<EdgeRefresh> {
        requote(&mut self.graph, &mut self.last_seen, source)
    }

    /// Lay the cell's measured funding rates over the stated borrow of every
    /// conversion (R12-MESH-5055, ADR 0681).
    ///
    /// Each conversion is charged the highest measured rate among its two
    /// legs' instruments, over the stated figure; a lower, negative or absent
    /// measurement leaves the stated floor in place. The operator's stated
    /// costs are kept apart from the graph's current costs, so a measurement
    /// that later falls returns the edge to its stated floor instead of
    /// ratcheting a past high rate forever. A measured rate at or above 1 is
    /// refused rather than charged; [`Cell::scan_cycles`] turns that refusal
    /// into a named gate and scans nothing that pass.
    ///
    /// Called from the cell's desk refresh on every pass (R12-MESH-5055).
    ///
    /// [`Cell::scan_cycles`]: crate::cell::Cell
    pub fn refresh_measured_borrow(
        &mut self,
        funding: &crate::funding::FundingState,
    ) -> Result<()> {
        let Self {
            graph,
            stated_costs,
            discovery,
            ..
        } = self;
        let graph_updates = measured_borrow_updates(graph, stated_costs, funding)?;
        let discovery_updates = match discovery.as_ref() {
            Some(discovery) => Some(measured_borrow_updates(
                &discovery.graph,
                &discovery.stated_costs,
                funding,
            )?),
            None => None,
        };
        apply_cost_updates(graph, graph_updates)?;
        if let (Some(discovery), Some(updates)) = (discovery.as_mut(), discovery_updates) {
            apply_cost_updates(&mut discovery.graph, updates)?;
        }
        Ok(())
    }

    /// Forget which books the desk has read, so the next [`Self::refresh`]
    /// re-quotes every trade edge.
    ///
    /// Called by the cell when a book is replaced wholesale rather than
    /// updated by a message — [`crate::cell::Cell::track`] — because a
    /// replacement state can carry the same `(observed_at, observations)`
    /// pair as the one it displaced while showing a different touch, and the
    /// affected-edge filter would then keep a rate no book holds.
    pub fn forget_books(&mut self) {
        self.last_seen = vec![None; self.graph.edge_count()];
        if let Some(discovery) = self.discovery.as_mut() {
            discovery.last_seen = vec![None; discovery.graph.edge_count()];
        }
    }

    /// Run the scanner over the graph as last refreshed, against the source.
    ///
    /// Exposed so a caller holding the same books can reproduce what the cell
    /// found — which is what makes the cell's cycle decisions checkable
    /// against the scanner rather than merely asserted by the cell.
    pub fn scan(&self, source: &dyn LiquiditySource, now: Timestamp) -> ScanReport {
        self.scanner.scan(&self.graph, source, &self.sizes, now)
    }
}
