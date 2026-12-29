//! The producer of the shipping payload's slot 8 — blueprint §41.5's cycle
//! whitelist — as the central plane can honestly fill it today.
//!
//! # Where the whitelist comes from
//!
//! `CycleWhitelist` gained structured `conversions` and `start_sizes` so the
//! edge node could turn the slot into an arbitrage graph
//! (`qip-edge-node/src/arbitrage.rs`), and nothing in the centre produced
//! either: every payload shipped the slot unproduced, so the desk installed
//! in deployment never. This module is the producer, and it is worth saying
//! plainly what it derives from and what it does not.
//!
//! The centre has no pair list. `qip-optimization-engine` solves portfolio
//! problems and routes solvers; it holds no cycle, path or whitelist type.
//! The DISCOVER and REASON stages carry opportunities on single instruments,
//! not conversions between them. The venue fee schedule lives at the edge
//! (`qip-routing`), below nothing this crate may depend on. The only venue
//! fact the centre holds is the venue list on each grant it issued. So the
//! whitelist is built from an explicit, operator-supplied
//! [`ArbitragePolicy`] on [`super::CentralConfig`] — validated when the plane
//! assembles, refused rather than repaired — joined to the one fact the
//! centre does own: the live capital grant the desk's strategy holds at each
//! cell, whose per-order limit sizes what a cycle may commit from the
//! funding instrument. An unset policy emits an empty whitelist, which is the
//! fail-closed state: the cell's installer reads an empty whitelist as
//! `Installation::EmptyWhitelist` and installs no desk.
//!
//! # What this is not
//!
//! Policy, never an order. The whitelist names which books the desk may
//! price, on which side, at what proportional cost, and how much of each
//! start instrument it may commit. Whether any cycle is taken is the cell's
//! decision, made alone against its own books (ADR 0008). Nothing here
//! prices anything: the cell re-quotes every edge from its books before
//! every scan, and the centre's placeholder rate of one is a value no scan
//! reads.
//!
//! # What refuses, and where
//!
//! A market naming a venue the policy does not describe is refused when the
//! plane assembles, naming the market. A policy venue the desk's grant does
//! not permit is refused at emission, naming the venue, and nothing is
//! emitted for that cell — the cell would refuse the whole whitelist for the
//! same reason (`graph_from_whitelist` checks every edge against its own
//! venue list), and refusing at the producer names the entry before it
//! travels. A cost outside `[0, 1)`, a conversion of an instrument into
//! itself, an unsized start instrument and a non-positive size are refused
//! here for the same reason: each is a refusal the cell already makes, and a
//! refusal made at the centre is one an operator sees at the console instead
//! of in a cell's delta stream.
//!
//! # Why slot 8 is the only one *this module* produces
//!
//! The audit is recorded here because the next reader of this file is the
//! next person asked to fill another slot, and every one of the remaining
//! nine looks producible until its input is read. One of the nine has since
//! been produced elsewhere — [`super::episodic`] fills slot 4 — and the
//! paragraph that ruled it out is corrected below rather than deleted,
//! because the reason it stopped being true is the useful part.
//!
//! **Do not quote a count from this file; run the command.** The slots that
//! reach a shipped payload are the ones assigned at the shipping seam, and
//! the only way to enumerate them is to look:
//! `grep -n 'Slot::produced\|= episodic\|= belief' backend/crates/apps/qip-api/src/mesh.rs`
//! — and note that the pattern has had to grow twice, because a slot
//! assigned from a pre-built value rather than at a `Slot::produced` call is
//! invisible to the narrower form. It named `capital_grants`,
//! `risk_envelope`, `cycle_whitelist` and `episodic_digest` — four of twelve
//! on 2026-09-07. Three plan documents said three of twelve on that date; all
//! were written before `ece7602` added the episodic producer and none
//! re-counted afterwards, which is exactly the failure a command avoids and a
//! figure does not. Run it; no count is written here.
//!
//! The produced slots are also asserted rather than only counted:
//! `a_shipped_payload_produces_exactly_the_six_slots_the_register_names` in
//! `qip-api/tests/mesh.rs` reads a payload `pending_policy` really built and
//! refuses one more. **Do not cite that test by name without running it** —
//! the name carries a count and so rots exactly as a figure in prose does;
//! `grep -n 'fn a_shipped_payload_produces' backend/crates/apps/qip-api/tests/mesh.rs`
//! is the current name. It is meant to be edited by whoever produces the next
//! one, in the same change that amends that slot's paragraph below — the
//! failure it exists to catch is a slot quietly filled from a default while
//! this register still explains why it cannot be. It has done its job twice
//! already: it named four and failed the moment slot 11 gained a producer,
//! and named five and failed the moment slot 3 did, which is how both
//! amendments below came to be written rather than skipped.
//!
//! # The audit, re-run rather than inherited
//!
//! Every refusal below was re-verified against the tree on 2026-09-07, after
//! the platform gained six production facts it did not have when the audit
//! was first written: a `SourceManifest` on each ingested news item,
//! corporate actions applied at `stage_sense`, a `SolverRoutingJournal` and a
//! `HorizonArming` sealed into the cycle journal, investment requests
//! journalled under `kernel/investment`, and a durable `StreamJournal` per
//! source. **None of the six fills a slot**, and that is worth recording so
//! the next reader does not re-derive it: a content hash of a news document,
//! a corporate action, a solver's routing rationale, an arming decision, an
//! investor's subscription and a connector's resume point are facts about
//! this platform's own plumbing, and no slot of §41.5 names any of them. A
//! new fact is not a source for a slot merely by being new; it is a source
//! when it is *the* fact the slot's type names, keyed the way the slot is
//! keyed.
//!
//! One structural check reinforces every refusal below and is cheaper than
//! reading the producers: six of the eight — every one but the compiled plan
//! and the feasibility constraints — have no non-test reader anywhere under
//! `backend/crates/edge` or `backend/crates/apps/qip-edge-node`. Belief
//! priors are in that six and are now produced anyway, which is the one
//! exception this check predicted would not happen and the reason it is a
//! heuristic rather than a rule: what a cell reads of slot 3 is its
//! *freshness*, through `PolicyItem::capability`, and a slot can be read that
//! way by a cell that never touches its value. The
//! feasibility constraints were one of the two exceptions when this was
//! written and are now produced (see the amendment below), which is the
//! order this check predicts: a slot earns a producer after something at the
//! edge reads it, never before. Confirm with
//! `grep -rn '<slot>' backend/crates/edge backend/crates/apps/qip-edge-node
//! --include=*.rs | grep -v /tests/`. Producing one of those six would ship a
//! signed value no cell reads, except through
//! `PolicyItem::capability`, where being read *relaxes* the cell.
//!
//! Three of the nine — belief priors, the episodic digest and the causal
//! digest — are the three `PolicyItem::capability` maps to a §6.2
//! capability, which means producing one *relaxes* the cell rather than
//! informing it: `DegradationState::sizing_multiplier` stops narrowing when
//! the belief and causal slots read fresh, and `pauses` stops pausing
//! situational-recognition strategies when the episodic slot does. This
//! paragraph said "two of those three are still unproducible"; since
//! 2026-09-15 it is **one**, the causal digest, and the belief bullet below
//! is kept with its refutation appended rather than struck, because the way
//! it was wrong is the useful part:
//!
//! * **Belief priors.** `BeliefClock` holds when a belief was last formed
//!   and how many have been — deliberately not the hypotheses themselves,
//!   which travel to the event log — so there is no per-subject confidence
//!   to ship. A map assembled from the cycle's own precedents would be keyed
//!   by hypothesis id, which names nothing a cell can read, and it would
//!   double every cell's sizing multiplier. What would have to exist: a
//!   belief the centre holds *per subject a cell trades*, retained past the
//!   cycle that formed it. Re-verified 2026-09-07: `BeliefClock` still holds
//!   exactly `last_updated` and `hypotheses_formed`, and the investment
//!   records under `kernel/investment` are subscription and redemption
//!   requests against the fund, not convictions about a subject.
//!
//!   **Amended 2026-09-15: every clause above is still true and the
//!   conclusion is not.** The thing this bullet said would have to exist was
//!   already in `platform.rs` and neither the bullet nor its two re-checks
//!   looked for it under any name but `BeliefClock` (then `BeliefState`). `Platform::pending_episodes`
//!   holds one `Episode` per hypothesis REASON has formed and LEARN has not
//!   yet resolved, keyed by `instrument` — the subject, not the hypothesis id
//!   — carrying `claim.confidence`, the effective confidence after review,
//!   and retained across cycles until the claim resolves. That is a belief
//!   the centre holds per subject, retained past the cycle that formed it,
//!   word for word. The lesson worth keeping is that this bullet stated its
//!   own refutation as a requirement and then re-verified only the clause it
//!   had already written down; a re-check that searches for the sentence it
//!   expects to confirm is not a re-check. [`super::belief`] is the producer,
//!   and the doubling this bullet warns of is real and is what that module's
//!   four refusals exist to bound — chiefly that it ships nothing unless
//!   `BeliefClock::last_updated` says a belief was formed in this process,
//!   and that it stamps the slot with the *oldest* belief inside slot 3's own
//!   five-minute window rather than with the issue instant, so a centre that
//!   stops reasoning returns every cell to the halved multiplier inside five
//!   minutes.
//! * **The causal digest.** `WorldModel::claim_causal` is called only from
//!   `qip_world_model::world::seed_demo_world` and from this crate's own
//!   tests, so the graph a deployment holds is empty and its
//!   `last_updated()` is `None`. A producer would be honest and would never
//!   fire. What would have to exist: a production path absorbing causal
//!   claims — filings, research notes — into the graph.
//!
//!   Re-verified 2026-09-07 and the refusal is *stronger* than this said,
//!   which is worth stating because the old wording could be read as leaving
//!   a demo deployment with a populated graph. `seed_demo_world` itself has
//!   no production caller either: `grep -rn 'seed_demo_world'
//!   backend/crates --include=*.rs` finds its definition, this file, one
//!   `#[cfg(test)]` use in `platform.rs` and two in the world model's own
//!   `tests/`. So the graph is empty in *every* process, demo included, and
//!   a producer here would ship an empty `active_edges` stamped with an
//!   instant — which is not "no claims", it is "we assert there are none",
//!   and the cell reads the second as a fresh `CausalGraph` and stops
//!   narrowing.
//!
//!   **Re-verified 2026-09-12, and the opening clause is now false — not the
//!   conclusion.** ADR 0054 gave `claim_causal` a second, real caller:
//!   `Platform::discover_temporal_precedence`, run from `stage_understand`
//!   every cycle against `price_history`, tests instrument pairs for
//!   Granger-style temporal precedence and writes an edge — narrow,
//!   mechanism-free, confidence capped at 0.5 — when one clears a strict
//!   significance and effect-size bar. `grep -rn 'claim_causal'
//!   --include=*.rs backend/crates | grep -v '/tests/'` now finds that call
//!   site beside `seed_demo_world`'s. So the graph is no longer empty *by
//!   construction* in every process; it is empty in *most* cycles, because
//!   the bar is deliberately strict and most instrument pairs in any given
//!   universe will not clear it. Until 2026-09-20 that did not move this
//!   bullet's conclusion — nothing in this module or `qip-api/src/mesh.rs`
//!   produced the `causal_digest` slot, and what would have to exist was "a
//!   digest producer that states its own freshness rather than stamping a
//!   fresh instant on whatever the graph happens to hold". **That producer
//!   now exists and this bullet is closed**: [`super::causal`], reached from
//!   `Platform::issue_causal_digest` and called once per cycle from
//!   `qip-api/src/mesh.rs` beside the belief and episodic issues. It ships
//!   nothing for a graph that has absorbed no claim, leaves decayed edges out
//!   and ships nothing when only those remain, and stamps the slot with
//!   `CausalGraph::last_updated` — the fact the centre's own row 2 is judged
//!   on — so a graph that is honestly sparse ships a short list rather than
//!   an assertion, and a graph that is honestly empty ships nothing.
//!
//! The episodic third was true when it was written and is not now. The LEARN
//! stage moves each resolved thesis's episode into `Platform::episodes`
//! (`remember_resolved`, reached from `calibrate_resolved` and so from
//! `stage_learn`), so the store is real and is written by the production
//! cycle. [`super::episodic`] states what it holds, stamped with the newest
//! *knowable* episode's instant rather than the issue instant, so a memory
//! that stops absorbing goes stale at the cell inside ten minutes and the
//! pause returns. An empty memory still produces nothing at all.
//!
//! Of the other six, re-verified 2026-09-07 against the workspace rather than
//! against this paragraph's previous wording — **one clause of which was
//! false, and is corrected rather than deleted below, because the way it was
//! wrong is the useful part**:
//!
//! A model manifest names each model by content digest and `ModelCard`
//! carries no digest of any artifact, because weights are never materialised
//! here. The stronger fact, and the one to check first, is that the process
//! which ships payloads holds no model state at all: `grep -n
//! 'ModelRegistry\|TrainedTeacher' backend/crates/runtime/qip-kernel/src/platform.rs`
//! is empty, and `register_fit` — this crate's own registration seam — is
//! reached only from `qip-deepbrain` (`grep -rn 'register_fit'
//! backend/crates/apps`), a different binary with no path to `pending_policy`.
//!
//! The compiled plan's digest must match bytes an edge node reads from a file
//! the centre is never handed, and `StrategyCandidate` retains `compiled` and
//! `program` and not the `StrategySpec`, so the centre cannot reconstruct the
//! bytes it would be digesting.
//!
//! **The half of this that was missing has since arrived, at the other end.**
//! `584c96b` gave the node `qip-edge-node/src/strategies.rs`, which reads the
//! plan from a configured path and refuses it unless `StrategyPlan::digest_of`
//! over the file's exact bytes equals what the verified payload names
//! (`read_plan`). The slot therefore now has a real consumer and still has no
//! producer, and the gap has moved rather than closed: what the digest names
//! is a sha256 of one file's bytes on one machine's disk, and the centre holds
//! neither those bytes nor that path. Deriving a digest from the candidates
//! the factory holds would produce a hash of a different serialisation, which
//! no node's file will ever match, so every node would refuse every plan and
//! report the refusal as tampering. That is worse than the unproduced slot,
//! which merely deploys nothing and says so.
//!
//! **Inventory targets: the reason previously given here was wrong.** This
//! said the centre "holds realised books, not targets, and holds no marks to
//! price them with", and it holds both — `ProposalLeg` carries
//! `reference_price` (the mark the sizing was computed at) and `target_weight`
//! beside `current_weight`, on every leg of every proposal the DECIDE stage
//! constructs. The refusal survives on a different and narrower argument. The
//! target is the *centre's own book*, sized per cycle against the centre's
//! equity, and slot 10 names a cell's per-instrument inventory target on a
//! fast clock; shipping one as the other would tell seven cells each to hold
//! the whole central book, which is precisely the reading ADR 0008 exists to
//! prevent. The exact per-instrument quantity the type wants is also not what
//! a leg holds: `quantity` is units *to trade*, a delta, and deriving a target
//! inventory from it would go through the `f64` weight to produce a number the
//! platform never computes and never acts on. And `InventoryTargets` has no
//! band field at all despite its own doc naming mirror bands, so a producer
//! would be filling two thirds of a type whose third is undefined.
//!
//! **The feasibility constraints are half produced since ADR 0062's follow-on
//! lane, and the paragraph below is kept rather than struck because the half
//! it refuses is still refused.** Slot 11 now ships from
//! `Platform::feasibility_constraints`, carrying the venues the platform has
//! withdrawn on feasibility evidence and three *empty* grid maps. The grids
//! stay empty for exactly the reason that follows, unchanged: re-keying an
//! instrument's grid under a venue is the fabrication. What changed is that
//! the slot gained a field that is not a grid at all — a set of names a cell
//! may only refuse against — so producing it asserts no number nobody
//! computed. It asserts a decision this platform made and journaled under
//! `venue.withdrawn`, which is the one kind of fact a slot may carry without
//! inventing anything. Read the rest as the standing refusal of the grids.
//!
//! Since ADR 0062's Amendment C that field is additive on the wire —
//! `#[serde(default, skip_serializing_if = "BTreeSet::is_empty")]`, the shape
//! `CycleWhitelist::conversions` chose first — so a slot carrying nothing
//! withdrawn serialises to the bytes, and therefore the digest and the
//! signature, a payload from before the field carried. The empty grids
//! below are unaffected either way; they are stated and not skipped, because
//! refusing to state a grid is a different claim from having none.
//!
//! The feasibility constraints are per venue while the only grid this platform
//! states is per instrument — and note which installer the centre actually
//! calls: `with_instrument_feasibility`, keyed on `object_id`, never
//! `with_venue_feasibility`, which no composition root calls (`grep -rn
//! 'with_venue_feasibility' backend/crates` finds only the execution engine's
//! own tests). `qip_edge::feasibility::effective` looks the slot's fields up
//! by `venue` and takes them in *preference* to the cell's own per-instrument
//! grid, so a per-instrument tick filed under a venue key does not sit beside
//! the right number, it replaces it. A catalogue that omits a tick is also
//! indistinguishable from one that states `qip_financial`'s builder default,
//! so signing it would be signing a default as a venue's grid.
//!
//! Re-verified 2026-09-14 — the date moved because the surrounding claims
//! did, and the three checks below were re-run rather than carried forward:
//! `grep -rn 'with_venue_feasibility' backend/crates` still finds no caller
//! outside the execution engine's own `tests/execution.rs` and its own
//! doc comments; `platform.rs` still builds `instrument_grids` from
//! `instrument_grid_of` and folds them in through
//! `with_instrument_feasibility`, keyed on `object_id`; and
//! `qip_edge::feasibility::effective` still resolves
//! `policy_tick.or_else(|| model…granularity_for(object_id).tick_size())`,
//! which is the preference this paragraph turns on. Note what the centre
//! *does* hold, because it
//! is the thing that most looks like a source and is not: `Platform::assemble`
//! builds `instrument_grids` from `instrument_grid_of(object)` over the
//! universe and installs each through `with_instrument_feasibility`, keyed on
//! `object_id`. Those are real grids, derived from real records, and they are
//! per instrument. `qip_edge::feasibility::effective` reads
//! `constraints.tick.get(venue)` and takes it *in preference* to
//! `model.granularity_for(object_id).tick_size()`, refusing only a
//! non-positive value; a tick that is right for one instrument, filed under a
//! venue, would silently become the tick for every instrument at that venue.
//! The slot needs a fact keyed by venue and the centre has facts keyed by
//! instrument, and re-keying them is the fabrication, not the arithmetic.
//!
//! There is no adversary monitor at all: `grep -rni 'adversar' backend/crates
//! --include=*.rs` in the non-test tree finds `qip-agents`' agent role, which
//! is a governance independence rule, `qip-cost-router`'s adversarial panel
//! tier, which is a reasoning shape, `qip-events`' topic name and one
//! sentence of `qip-confidential`'s threat model — four uses of the word and
//! not one measurement of a venue. The regime is the closest —
//! the tape statistics are real and drive routing every cycle — but
//! `Platform::market_regime` is per subject and answers `Crisis` from this
//! process's own drawdown, so shipping it per cell would sign a house state
//! as a market state, and `RegimeState::confidence` has no source that is a
//! confidence rather than a classifier's input.
//!
//! An unproduced slot narrows the cell and says why. A produced one asserts
//! a fact, and a slot asserting a number nobody computed is worse than the
//! gap it closes.

use qip_contracts::CapitalEnvelope;
use qip_contracts::message::BookSide;
use qip_contracts::policy::{
    CycleWhitelist, HoldingTerms, ReferencedMarket, WhitelistedConversion, WhitelistedCosts,
};
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::{VenueClass, VenueId};
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::time::Timestamp;
use qip_events::{EventBody, Topic};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The most markets one policy may name.
///
/// Every market becomes two conversions, and the cell walks at most 256
/// conversions per pass (`qip-edge-node`'s `MAX_CONVERSIONS`). The cell's
/// bound governs; this one only surfaces the refusal where the policy is
/// written rather than where it is applied.
pub const MAX_MARKETS: usize = 128;

/// One venue the desk may trade at, as the policy describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhitelistedVenue {
    /// What the venue is, for the planner's settlement assumptions.
    pub class: VenueClass,
    /// Proportional cost of taking a conversion here, as a fraction in
    /// `[0, 1)`. Exact, because it is charged against money.
    pub taker_cost: Decimal,
    /// Whether the venue is the platform's own simulator (ADR 0154 decision
    /// 3). Stated, never inferred, and `false` when absent: a market at a
    /// venue not stated simulated must state its costs, because "no costs"
    /// is priced by the cell as certain, free fill, which is the failure the
    /// cost model exists to prevent. Absent means the restrictive reading.
    #[serde(default)]
    pub simulated: bool,
}

/// One book the desk may price, named by its own instrument id at its venue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhitelistedMarket {
    /// A key of [`ArbitragePolicy::venues`].
    pub venue: String,
    /// The book's own instrument id — not either instrument on it, since a
    /// venue quoting one against several has several books.
    pub market: String,
    /// The instrument the book is priced in units of.
    pub base: String,
    /// The instrument the book is priced against.
    pub quote: String,
    /// What a conversion at this book costs beyond the venue's taker fee:
    /// duty, logistics, settlement risk, fill probability and a stated
    /// borrow rate (R12-MESH-5055, R12-MESH-5056). Shipped on both of the
    /// book's conversions. `None` is "none stated", which the cell prices as
    /// free — what every conversion was before this field existed — so an
    /// operator who knows a duty on a leg states it here rather than leaving
    /// the net edge flattered by its absence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costs: Option<WhitelistedCosts>,
    /// The representation and settlement stage of the book's base holding
    /// (R12-MESH-5053), shipped on the conversion that takes it and the one
    /// that gives it. `None` is "none stated": native and settled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_terms: Option<HoldingTerms>,
    /// The same for the book's quote holding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_terms: Option<HoldingTerms>,
}

/// The operator's statement of what the arbitrage desk may price.
///
/// Set on [`super::CentralConfig::arbitrage`]; `None` there emits an empty
/// whitelist. Held as data rather than derived so that what the desk was
/// permitted is reproducible from the configuration and the journal alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArbitragePolicy {
    /// The desk's strategy, whose grant funds it. The same name the edge
    /// node's installer is configured with; a grant for any other strategy
    /// funds no desk there.
    pub strategy: StrategyId,
    /// The instrument the grant is denominated in. Its start size is the
    /// grant's per-order limit, never a policy value: the grant is the one
    /// authority on how much may be committed, and a second number here would
    /// be a second claim about the same fact.
    pub funding_instrument: String,
    /// Every venue a market may name, keyed by venue id.
    pub venues: BTreeMap<String, WhitelistedVenue>,
    /// The books, in the order the desk's conversions will be listed.
    pub markets: Vec<WhitelistedMarket>,
    /// How much of each non-funding instrument a cycle may commit, in that
    /// instrument's own units. The centre holds no price to convert a grant
    /// into these, so they are stated.
    pub start_sizes: BTreeMap<String, Decimal>,
}

impl ArbitragePolicy {
    /// The cell refuses a conversion whose costs leave their ranges
    /// (`EdgeCosts::validate`), and a whole whitelist with it; refuse where
    /// the policy is written instead, naming the market.
    fn validate_costs(
        position: usize,
        market: &WhitelistedMarket,
        costs: &WhitelistedCosts,
    ) -> Result<()> {
        for (fraction, what) in [
            (costs.tax_duty_fraction, "tax and duty"),
            (costs.logistics_fraction, "logistics"),
            (costs.settlement_risk_fraction, "settlement risk"),
        ] {
            if fraction.is_negative() || fraction >= Decimal::ONE {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage market {position} ({} at {}) states a {what} \
                     fraction of {fraction}, outside [0, 1); a cost is a share of notional",
                    market.market, market.venue
                )));
            }
        }
        if !costs.fill_probability.is_positive() || costs.fill_probability > Decimal::ONE {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage market {position} ({} at {}) states a fill \
                 probability of {}, outside (0, 1]; a book that can never fill is left out of \
                 the policy",
                market.market, market.venue, costs.fill_probability
            )));
        }
        if costs.borrow_rate_annual.is_negative() {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage market {position} ({} at {}) states a borrow rate of \
                 {}; a rate earned is gross edge, not a negative cost",
                market.market, market.venue, costs.borrow_rate_annual
            )));
        }
        Ok(())
    }

    /// Refuse a policy the cell would refuse, or one that says less than it
    /// appears to.
    pub fn validate(&self) -> Result<()> {
        if self.strategy.as_str().is_empty() {
            return Err(Error::invalid(
                "CentralConfig::arbitrage names no strategy; the desk's grant is looked up by \
                 it, so name the strategy the edge node installs the desk under",
            ));
        }
        if self.funding_instrument.is_empty() {
            return Err(Error::invalid(
                "CentralConfig::arbitrage names no funding instrument; the grant's order limit \
                 sizes it, so name the instrument the grant is denominated in",
            ));
        }
        if self.markets.is_empty() {
            return Err(Error::invalid(
                "CentralConfig::arbitrage names no market; a policy that permits nothing should \
                 be left unset, which emits an empty whitelist and installs no desk",
            ));
        }
        if self.markets.len() > MAX_MARKETS {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage names {} markets and a cell walks at most {} \
                 conversions per pass, two per market",
                self.markets.len(),
                MAX_MARKETS * 2
            )));
        }
        for (venue, terms) in &self.venues {
            if venue.is_empty() {
                return Err(Error::invalid(
                    "CentralConfig::arbitrage describes a venue with an empty id",
                ));
            }
            if terms.taker_cost.is_negative() || terms.taker_cost >= Decimal::ONE {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage gives venue {venue} a taker cost of {}, outside \
                     [0, 1); a cost is a fraction of notional",
                    terms.taker_cost
                )));
            }
        }

        let mut books = BTreeSet::new();
        let mut instruments = BTreeSet::new();
        let mut venues_used = BTreeSet::new();
        for (position, market) in self.markets.iter().enumerate() {
            if market.market.is_empty() || market.base.is_empty() || market.quote.is_empty() {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage market {position} leaves its market, base or \
                     quote empty"
                )));
            }
            if !self.venues.contains_key(&market.venue) {
                return Err(Error::denied(format!(
                    "CentralConfig::arbitrage market {position} ({} at {}) names a venue the \
                     policy does not describe; describe it under `venues` with its class and \
                     taker cost, or drop the market",
                    market.market, market.venue
                )));
            }
            if market.base == market.quote {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage market {position} ({} at {}) converts {} into \
                     itself",
                    market.market, market.venue, market.base
                )));
            }
            if !books.insert((market.venue.clone(), market.market.clone())) {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage lists {} at {} twice; a book is one edge pair, \
                     and a second listing would be a second claim about the same book",
                    market.market, market.venue
                )));
            }
            match &market.costs {
                Some(costs) => Self::validate_costs(position, market, costs)?,
                // Looked up above; a market at an undescribed venue was
                // already refused, so `None` here is the stated simulator.
                None if !self
                    .venues
                    .get(&market.venue)
                    .is_some_and(|terms| terms.simulated) =>
                {
                    return Err(Error::invalid(format!(
                        "CentralConfig::arbitrage market {position} ({} at {}) states no costs \
                         at a venue not stated simulated; the cell prices no costs as a \
                         certain, free fill, so state its duty, logistics, settlement risk, \
                         fill probability and borrow rate (ADR 0154 decision 3)",
                        market.market, market.venue
                    )));
                }
                None => {}
            }
            venues_used.insert(market.venue.clone());
            instruments.insert(market.base.clone());
            instruments.insert(market.quote.clone());
        }
        if let Some(unused) = self
            .venues
            .keys()
            .find(|venue| !venues_used.contains(*venue))
        {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage describes venue {unused} and no market names it; a \
                 venue nothing trades at is a permission nobody checks, so drop it"
            )));
        }
        if !instruments.contains(&self.funding_instrument) {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage funds the desk in {} and no market trades it; a \
                 cycle cannot start from an instrument no edge leaves",
                self.funding_instrument
            )));
        }
        if self.start_sizes.contains_key(&self.funding_instrument) {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage sizes {} itself; the funding instrument is sized by \
                 the grant's order limit, and a second size here would disagree with it",
                self.funding_instrument
            )));
        }
        for (instrument, size) in &self.start_sizes {
            if !size.is_positive() {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage sizes {instrument} at {size}; a start size must \
                     be positive, or the cell refuses every cycle from it"
                )));
            }
            if !instruments.contains(instrument) {
                return Err(Error::invalid(format!(
                    "CentralConfig::arbitrage sizes {instrument} and no market trades it; a \
                     size nothing can commit is a number nobody computed"
                )));
            }
        }
        if let Some(missing) = instruments.iter().find(|instrument| {
            **instrument != self.funding_instrument && !self.start_sizes.contains_key(*instrument)
        }) {
            return Err(Error::invalid(format!(
                "CentralConfig::arbitrage trades {missing} and gives it no start size; every \
                 conversion leaves an instrument, so every instrument is a start, and the cell \
                 refuses a whitelist that leaves one unsized"
            )));
        }
        Ok(())
    }

    /// Every venue the policy trades at, in id order.
    pub fn venue_ids(&self) -> impl Iterator<Item = VenueId> + '_ {
        self.venues.keys().map(|venue| VenueId::new(venue.as_str()))
    }

    /// The whitelist this policy describes, sized against the desk's grant.
    ///
    /// Refuses a grant for another strategy, a grant that does not permit a
    /// policy venue, and a grant whose order limit is not positive, because
    /// each would produce a whitelist the cell refuses whole and the refusal
    /// belongs where the entry is made.
    pub fn whitelist_for(&self, envelope: &CapitalEnvelope) -> Result<CycleWhitelist> {
        if envelope.strategy() != &self.strategy {
            return Err(Error::guard(format!(
                "the arbitrage desk {} cannot be sized against a grant for {}",
                self.strategy,
                envelope.strategy()
            )));
        }
        if !envelope.order_limit().is_positive() {
            return Err(Error::invalid(format!(
                "the grant for {} at {} permits no order, so the desk has no start size in {} \
                 and no whitelist is emitted",
                self.strategy,
                envelope.cell(),
                self.funding_instrument
            )));
        }
        let mut conversions = Vec::with_capacity(self.markets.len() * 2);
        // ADR 0502: the operator's markets, each stated once with what it
        // converts between, so the cell can search its books over them and
        // report a cycle the whitelist does not carry. Today the whitelist
        // is every one of these markets, so a cell finds nothing outside
        // it; the reference and the whitelist part the day the centre
        // narrows the whitelist to the cycles it discovers (R12-MESH-5059),
        // and the reference is what keeps the cell able to see the rest.
        let mut market_reference = Vec::with_capacity(self.markets.len());
        for market in &self.markets {
            let venue = VenueId::new(market.venue.as_str());
            if !envelope.permits_venue(&venue) {
                return Err(Error::denied(format!(
                    "CentralConfig::arbitrage trades {} at {} and the grant for {} at {} does \
                     not permit that venue; the cell would refuse the whole whitelist, so none \
                     is emitted",
                    market.market,
                    market.venue,
                    self.strategy,
                    envelope.cell()
                )));
            }
            let terms = self.venues.get(&market.venue).ok_or_else(|| {
                Error::guard(format!(
                    "CentralConfig::arbitrage market {} names venue {} the validated policy \
                     does not describe",
                    market.market, market.venue
                ))
            })?;
            // A book yields two edges: buying the base consumes the asks and
            // is a conversion out of the quote; selling it consumes the bids
            // and is a conversion out of the base. `WhitelistedConversion`
            // documents the same convention: `Ask` buys `to`, `Bid` sells
            // `from`.
            market_reference.push(ReferencedMarket {
                venue: market.venue.clone(),
                venue_class: terms.class,
                market: market.market.clone(),
                base: market.base.clone(),
                quote: market.quote.clone(),
                cost_fraction: terms.taker_cost,
            });
            conversions.push(WhitelistedConversion {
                venue: market.venue.clone(),
                venue_class: terms.class,
                market: market.market.clone(),
                from: market.quote.clone(),
                to: market.base.clone(),
                side: BookSide::Ask,
                cost_fraction: terms.taker_cost,
                costs: market.costs.clone(),
                from_terms: market.quote_terms,
                to_terms: market.base_terms,
            });
            conversions.push(WhitelistedConversion {
                venue: market.venue.clone(),
                venue_class: terms.class,
                market: market.market.clone(),
                from: market.base.clone(),
                to: market.quote.clone(),
                side: BookSide::Bid,
                cost_fraction: terms.taker_cost,
                costs: market.costs.clone(),
                from_terms: market.base_terms,
                to_terms: market.quote_terms,
            });
        }
        let conversions = cyclic_conversions(conversions);
        let mut start_sizes = self.start_sizes.clone();
        start_sizes.insert(self.funding_instrument.clone(), envelope.order_limit());
        Ok(CycleWhitelist {
            // No cycle ids and no path assignment: the centre enumerates no
            // cycles — the cell's candidate index does, from these edges —
            // and nothing at the cell reads this map. A name invented here
            // would be a value computed and ignored.
            cycles: BTreeMap::new(),
            conversions,
            start_sizes,
            market_reference,
        })
    }
}

/// Narrow `conversions` to those that lie on at least one directed cycle of
/// instruments: the centre's discovery over what the operator signed.
///
/// Why: a whitelisted edge no cycle passes through can never be part of a
/// round trip, so shipping it widens what the desk may price for no cycle's
/// sake. Discovery only ever omits; nothing here constructs a conversion, so
/// the result is always a subset of the operator's input, in input order.
/// An edge `from -> to` is on a cycle exactly when `to` reaches `from`.
pub fn cyclic_conversions(conversions: Vec<WhitelistedConversion>) -> Vec<WhitelistedConversion> {
    let mut adjacent: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for conversion in &conversions {
        adjacent
            .entry(conversion.from.as_str())
            .or_default()
            .insert(conversion.to.as_str());
    }
    let reaches = |start: &str, goal: &str| -> bool {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            if node == goal {
                return true;
            }
            if !seen.insert(node) {
                continue;
            }
            if let Some(next) = adjacent.get(node) {
                stack.extend(next.iter().copied());
            }
        }
        false
    };
    let keep: Vec<bool> = conversions
        .iter()
        .map(|conversion| reaches(conversion.to.as_str(), conversion.from.as_str()))
        .collect();
    conversions
        .into_iter()
        .zip(keep)
        .filter_map(|(conversion, on_cycle)| on_cycle.then_some(conversion))
        .collect()
}

/// Why a cell's whitelist carries what it carries.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhitelistOutcome {
    /// `CentralConfig::arbitrage` is unset, so the whitelist is empty.
    NoPolicy,
    /// The desk's strategy holds no live grant at this cell, so nothing
    /// sizes the funding instrument and the whitelist is empty. The cell's
    /// installer would decline with no envelope regardless.
    NoLiveGrant { strategy: StrategyId },
    /// Emitted, with this many trade edges, sized against the grant whose
    /// signature this is. `withdrawn` names the policy venues whose
    /// conversions were omitted because the venue stands withdrawn on
    /// feasibility evidence (ADR 0062) — on the journaled issue, so the
    /// omission is on the record and not inferred from an edge count.
    /// Defaulted so an issue journaled before the field replays as having
    /// withdrawn nothing, which is what it did.
    Emitted {
        edges: usize,
        sized_against: String,
        #[serde(default)]
        withdrawn: Vec<String>,
    },
    /// Every policy venue stands withdrawn, so the whitelist carries no
    /// conversion and the cell's installer installs nothing — the
    /// fail-closed outcome, said in words rather than as an empty list a
    /// reader would take for an unset policy.
    AllWithdrawn { venues: Vec<String> },
}

/// One cell's slot 8, and why — the record the journal keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhitelistIssue {
    pub cell: String,
    pub issued_at: Timestamp,
    pub whitelist: CycleWhitelist,
    pub outcome: WhitelistOutcome,
}

impl WhitelistIssue {
    /// Whether the cell will install nothing from this.
    pub fn is_empty(&self) -> bool {
        self.whitelist.conversions.is_empty()
    }

    /// The line an operator reads.
    pub fn describe(&self) -> String {
        match &self.outcome {
            WhitelistOutcome::NoPolicy => format!(
                "cycle whitelist for {}: empty, CentralConfig::arbitrage is unset",
                self.cell
            ),
            WhitelistOutcome::NoLiveGrant { strategy } => format!(
                "cycle whitelist for {}: empty, {strategy} holds no live grant there",
                self.cell
            ),
            WhitelistOutcome::Emitted {
                edges,
                sized_against,
                withdrawn,
            } => {
                let mut line = format!(
                    "cycle whitelist for {}: {edges} trade edge(s) across {} venue(s), sized \
                     against grant {sized_against}",
                    self.cell,
                    self.whitelist
                        .conversions
                        .iter()
                        .map(|conversion| conversion.venue.as_str())
                        .collect::<BTreeSet<_>>()
                        .len()
                );
                if !withdrawn.is_empty() {
                    line.push_str(&format!(
                        "; {} venue(s) omitted as withdrawn ({})",
                        withdrawn.len(),
                        withdrawn.join(", ")
                    ));
                }
                line
            }
            WhitelistOutcome::AllWithdrawn { venues } => format!(
                "cycle whitelist for {}: empty, every policy venue is withdrawn on feasibility \
                 evidence ({})",
                self.cell,
                venues.join(", ")
            ),
        }
    }
}

impl EventBody for WhitelistIssue {
    // What the centre distributed as policy, recorded whether or not it was
    // anything: an empty whitelist shipped every few minutes is a fact an
    // operator asking "why does the desk never install" needs to find.
    const TOPIC: Topic = Topic::PolicyDistributed;
    const SCHEMA_VERSION: u32 = 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::dec;
    use qip_core::time::Duration;

    fn policy() -> ArbitragePolicy {
        ArbitragePolicy {
            strategy: StrategyId::new("arb-desk"),
            funding_instrument: "USD".to_string(),
            venues: BTreeMap::from([
                (
                    "XNYS".to_string(),
                    WhitelistedVenue {
                        class: VenueClass::Exchange,
                        taker_cost: dec!("0.0005"),
                        simulated: true,
                    },
                ),
                (
                    "XLON".to_string(),
                    WhitelistedVenue {
                        class: VenueClass::Exchange,
                        taker_cost: dec!("0.001"),
                        simulated: true,
                    },
                ),
            ]),
            markets: vec![
                WhitelistedMarket {
                    venue: "XNYS".to_string(),
                    market: "AAA-USD@XNYS".to_string(),
                    base: "AAA".to_string(),
                    quote: "USD".to_string(),
                    costs: None,
                    base_terms: None,
                    quote_terms: None,
                },
                WhitelistedMarket {
                    venue: "XLON".to_string(),
                    market: "AAA-USD@XLON".to_string(),
                    base: "AAA".to_string(),
                    quote: "USD".to_string(),
                    costs: None,
                    base_terms: None,
                    quote_terms: None,
                },
            ],
            start_sizes: BTreeMap::from([("AAA".to_string(), dec!("100"))]),
        }
    }

    fn edge(from: &str, to: &str) -> WhitelistedConversion {
        WhitelistedConversion {
            venue: "XNYS".to_string(),
            venue_class: VenueClass::Exchange,
            market: format!("{from}-{to}"),
            from: from.to_string(),
            to: to.to_string(),
            side: BookSide::Ask,
            cost_fraction: dec!("0.0005"),
            costs: None,
            from_terms: None,
            to_terms: None,
        }
    }

    #[test]
    fn discovery_keeps_only_conversions_that_lie_on_a_cycle() {
        let input = vec![edge("USD", "AAA"), edge("AAA", "USD"), edge("AAA", "BBB")];
        assert_eq!(input.len(), 3, "premise: three conversions offered");
        let kept = cyclic_conversions(input);
        let markets: Vec<&str> = kept.iter().map(|c| c.market.as_str()).collect();
        assert_eq!(markets, vec!["USD-AAA", "AAA-USD"]);
    }

    #[test]
    fn discovery_over_conversions_with_no_cycle_yields_an_empty_whitelist() {
        let input = vec![edge("USD", "AAA"), edge("AAA", "BBB")];
        assert_eq!(input.len(), 2, "premise: conversions were offered");
        assert!(cyclic_conversions(input).is_empty());
    }

    #[test]
    fn discovery_keeps_a_three_instrument_cycle_whole() {
        let input = vec![edge("USD", "AAA"), edge("AAA", "BBB"), edge("BBB", "USD")];
        assert_eq!(cyclic_conversions(input.clone()), input);
    }

    fn grant(venues: &[&str], order_limit: Decimal) -> CapitalEnvelope {
        let at = Timestamp::from_secs(1_760_000_000);
        CapitalEnvelope::new(
            StrategyId::new("arb-desk"),
            "cell-lon-1",
            dec!("500000"),
            order_limit,
            dec!("50000"),
            venues.iter().map(|venue| VenueId::new(*venue)).collect(),
            at,
            at.saturating_add(Duration::from_hours(8)),
            "alice.chen",
            "sig-arb",
        )
        .expect("a well-formed grant")
    }

    /// R12-MESH-5055 / R12-MESH-5056: a duty, a toll and a stated borrow rate
    /// on a book reach both of its shipped conversions and no other, and a
    /// figure the cell would refuse is refused where the policy is written.
    /// Mutation: ship `costs: None` from `whitelist_for` — the carried-costs
    /// assertion fails.
    #[test]
    fn a_markets_stated_costs_ship_on_both_of_its_conversions_and_an_impossible_one_is_refused() {
        let costs = WhitelistedCosts {
            tax_duty_fraction: dec!("0.002"),
            logistics_fraction: dec!("0.0015"),
            settlement_risk_fraction: dec!("0.0001"),
            fill_probability: dec!("0.95"),
            borrow_rate_annual: dec!("0.04"),
        };
        let mut stated = policy();
        stated.markets[0].costs = Some(costs.clone());
        stated.validate().expect("in-range costs are admitted");
        let whitelist = stated
            .whitelist_for(&grant(&["XNYS", "XLON"], dec!("25000")))
            .expect("two permitted venues emit");
        // Premise: four conversions, two per book, so the split below is real.
        assert_eq!(whitelist.conversions.len(), 4);
        for conversion in &whitelist.conversions {
            let expected = (conversion.market == stated.markets[0].market).then(|| costs.clone());
            assert_eq!(conversion.costs, expected, "{}", conversion.market);
        }
        assert_eq!(
            whitelist
                .conversions
                .iter()
                .filter(|c| c.costs.is_some())
                .count(),
            2
        );
        // The policy that states none ships none: absence is "none stated".
        let bare = policy()
            .whitelist_for(&grant(&["XNYS", "XLON"], dec!("25000")))
            .expect("emits");
        assert!(bare.conversions.iter().all(|c| c.costs.is_none()));

        for (name, break_it) in [
            (
                "duty",
                (|c: &mut WhitelistedCosts| c.tax_duty_fraction = dec!("1")) as fn(&mut _),
            ),
            ("fill", |c: &mut WhitelistedCosts| {
                c.fill_probability = Decimal::ZERO
            }),
            ("borrow", |c: &mut WhitelistedCosts| {
                c.borrow_rate_annual = dec!("-0.01")
            }),
        ] {
            let mut broken = policy();
            let mut c = costs.clone();
            break_it(&mut c);
            broken.markets[0].costs = Some(c);
            let refusal = broken.validate().expect_err(name);
            assert!(
                refusal.message().contains("AAA-USD@XNYS"),
                "{name}: {refusal}"
            );
        }
    }

    /// R12-MESH-5053: a book's base holding stated as wrapped and pending
    /// ships as the *to* end of the conversion that buys it and the *from*
    /// end of the one that sells it, the quote end stays unstated, and the
    /// other book carries nothing. Mutation: swap `market.base_terms` and
    /// `market.quote_terms` on the `Ask` conversion and this fails.
    #[test]
    fn a_markets_stated_holding_terms_ship_on_the_ends_that_hold_that_instrument() {
        use qip_contracts::policy::{HoldingRepresentation, HoldingSettlement};
        let terms = HoldingTerms {
            representation: HoldingRepresentation::Wrapped,
            settlement: HoldingSettlement::Pending,
        };
        let mut stated = policy();
        stated.markets[0].base_terms = Some(terms);
        let whitelist = stated
            .whitelist_for(&grant(&["XNYS", "XLON"], dec!("25000")))
            .expect("two permitted venues emit");
        assert_eq!(whitelist.conversions.len(), 4, "premise: two per book");
        for conversion in &whitelist.conversions {
            let on_stated_book = conversion.market == stated.markets[0].market;
            let at = |instrument: &str| (on_stated_book && instrument == "AAA").then_some(terms);
            assert_eq!(
                conversion.from_terms,
                at(&conversion.from),
                "{conversion:?}"
            );
            assert_eq!(conversion.to_terms, at(&conversion.to), "{conversion:?}");
        }
        assert_eq!(
            whitelist
                .conversions
                .iter()
                .filter(|c| c.from_terms.is_some() || c.to_terms.is_some())
                .count(),
            2
        );
    }

    #[test]
    fn a_market_yields_one_conversion_out_of_each_of_its_instruments() {
        let policy = policy();
        policy.validate().expect("the fixture policy is valid");
        let whitelist = policy
            .whitelist_for(&grant(&["XNYS", "XLON"], dec!("25000")))
            .expect("two permitted venues emit");
        assert_eq!(whitelist.conversions.len(), 4);
        let first = &whitelist.conversions[0];
        assert_eq!((first.from.as_str(), first.to.as_str()), ("USD", "AAA"));
        assert_eq!(first.side, BookSide::Ask);
        let second = &whitelist.conversions[1];
        assert_eq!((second.from.as_str(), second.to.as_str()), ("AAA", "USD"));
        assert_eq!(second.side, BookSide::Bid);
        assert_eq!(whitelist.conversions[2].cost_fraction, dec!("0.001"));
        // The funding size is the grant's, not the policy's.
        assert_eq!(whitelist.start_sizes.get("USD"), Some(&dec!("25000")));
        assert_eq!(whitelist.start_sizes.get("AAA"), Some(&dec!("100")));
        assert!(whitelist.cycles.is_empty());
    }

    #[test]
    fn a_policy_that_sizes_its_own_funding_instrument_is_refused() {
        let mut policy = policy();
        policy.start_sizes.insert("USD".to_string(), dec!("1"));
        let error = policy.validate().expect_err("two claims about one size");
        assert!(error.to_string().contains("order limit"), "{error}");
    }

    #[test]
    fn an_unsized_instrument_is_refused_before_the_cell_sees_it() {
        let mut policy = policy();
        policy.start_sizes.clear();
        let error = policy.validate().expect_err("AAA has no size");
        assert!(error.to_string().contains("AAA"), "{error}");
    }

    #[test]
    fn a_cost_of_one_or_more_is_refused() {
        let mut policy = policy();
        if let Some(venue) = policy.venues.get_mut("XNYS") {
            venue.taker_cost = Decimal::ONE;
        }
        let error = policy.validate().expect_err("a whole-notional cost");
        assert!(error.to_string().contains("[0, 1)"), "{error}");
    }

    #[test]
    fn a_venue_nothing_trades_at_is_refused() {
        let mut policy = policy();
        policy.venues.insert(
            "XPAR".to_string(),
            WhitelistedVenue {
                class: VenueClass::Exchange,
                taker_cost: Decimal::ZERO,
                simulated: true,
            },
        );
        let error = policy.validate().expect_err("XPAR has no market");
        assert!(error.to_string().contains("XPAR"), "{error}");
    }

    /// R12-MESH-5055 (owner decision 33.175): the committed dev policy is a
    /// three-market triangle over committed-universe instruments on the
    /// simulated-only XSIM venue in the paper seed, one minimum lot per
    /// non-funding instrument, and the delegated cost figures: borrow 0.10,
    /// fill 0.50, tax/logistics/settlement at the highest Decimal below 1
    /// (0.999999999), and taker cost at least the simulator's declared 2 bp.
    ///
    /// Mutations: set `simulated: false` on XSIM, change one market's borrow
    /// from 0.10, lower any of the three near-1 fractions, change a start size
    /// above its universe minimum lot, or remove one market from the policy:
    /// the matching assertion below fails.
    #[test]
    // An assertion is this test's failure report; `?` keeps its fixture readable.
    #[allow(clippy::panic_in_result_fn)]
    fn the_committed_dev_policy_states_the_delegated_costs_on_a_simulated_triangle() -> Result<()> {
        use std::collections::BTreeSet;
        use std::fs;
        use std::path::Path;

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../");
        let read = |relative: &str| {
            let path = root.join(relative);
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        };
        let policy: ArbitragePolicy =
            serde_json::from_str(&read("data/datasets/arbitrage-policy.json"))
                .expect("the committed arbitrage policy parses");
        policy.validate()?;

        let seed: serde_json::Value =
            serde_json::from_str(&read("data/datasets/paper-eligibility.json"))
                .expect("the paper seed parses");
        let paper_venues: BTreeSet<String> = seed
            .as_array()
            .expect("the paper seed is a list")
            .iter()
            .filter(|record| record["subject"]["kind"] == "venue")
            .filter_map(|record| record["subject"]["id"].as_str().map(str::to_string))
            .collect();
        for (venue, terms) in &policy.venues {
            assert!(
                terms.simulated,
                "policy venue {venue} is not stated simulated"
            );
            assert!(
                paper_venues.contains(venue),
                "policy venue {venue} is not in the paper seed: {paper_venues:?}"
            );
        }

        let universe: serde_json::Value =
            serde_json::from_str(&read("data/datasets/universe.json"))
                .expect("the committed universe parses");
        let lots: BTreeMap<String, Decimal> = universe["instruments"]
            .as_array()
            .expect("the universe instruments are a list")
            .iter()
            .map(|instrument| {
                let symbol = instrument["symbol"]
                    .as_str()
                    .expect("a universe instrument has a symbol")
                    .to_string();
                let lot = Decimal::parse(
                    instrument["lot_size"]
                        .as_str()
                        .expect("a universe instrument has a lot size"),
                )
                .expect("the lot size is a decimal");
                (symbol, lot)
            })
            .collect();
        for market in &policy.markets {
            for instrument in [&market.base, &market.quote] {
                assert!(
                    instrument == &policy.funding_instrument || lots.contains_key(instrument),
                    "market {} names {instrument}, which is neither the funding instrument nor in \
                     the committed universe",
                    market.market
                );
            }
        }

        assert_eq!(policy.strategy.as_str(), "arb-desk");
        assert_eq!(policy.funding_instrument, "USD");
        assert_eq!(policy.markets.len(), 3, "one triangle is three markets");
        assert_eq!(
            policy.start_sizes.len(),
            lots.keys()
                .filter(|symbol| policy
                    .markets
                    .iter()
                    .any(|m| { m.base == **symbol || m.quote == **symbol }))
                .count(),
            "every traded non-funding instrument is sized once"
        );
        for (instrument, size) in &policy.start_sizes {
            assert_eq!(
                Some(size),
                lots.get(instrument),
                "the start size for {instrument} is not its universe minimum lot"
            );
        }

        let highest = dec!("0.999999999");
        for market in &policy.markets {
            let costs = market
                .costs
                .as_ref()
                .expect("every market states its delegated costs");
            assert_eq!(costs.borrow_rate_annual, dec!("0.10"), "{}", market.market);
            assert_eq!(costs.fill_probability, dec!("0.50"), "{}", market.market);
            assert_eq!(costs.tax_duty_fraction, highest, "{}", market.market);
            assert_eq!(costs.logistics_fraction, highest, "{}", market.market);
            assert_eq!(costs.settlement_risk_fraction, highest, "{}", market.market);
        }
        // The simulator's ExchangeSettings default is flat 2 bp
        // (qip-brokers exchange.rs). The policy taker cost is not below it.
        let declared_fee = dec!("0.0002");
        for (venue, terms) in &policy.venues {
            assert!(
                terms.taker_cost >= declared_fee,
                "venue {venue} taker cost {} is below the simulator's declared 2 bp",
                terms.taker_cost
            );
        }

        let whitelist = policy.whitelist_for(&grant(&["XSIM"], dec!("25000")))?;
        assert_eq!(
            whitelist.conversions.len(),
            policy.markets.len() * 2,
            "each market ships both conversions"
        );
        let conversions: Vec<(&str, &str)> = whitelist
            .conversions
            .iter()
            .map(|conversion| (conversion.from.as_str(), conversion.to.as_str()))
            .collect();
        let triangle = conversions.iter().any(|(a, b)| {
            a != b
                && conversions.iter().any(|(b2, c)| {
                    b2 == b
                        && c != a
                        && c != b
                        && conversions.iter().any(|(c2, d)| c2 == c && d == a)
                })
        });
        assert!(
            triangle,
            "the committed policy's conversions carry no three-instrument cycle: {conversions:?}"
        );
        Ok(())
    }

    #[test]
    fn a_grant_for_another_strategy_cannot_size_the_desk() {
        let policy = policy();
        let at = Timestamp::from_secs(1_760_000_000);
        let other = CapitalEnvelope::new(
            StrategyId::new("momentum"),
            "cell-lon-1",
            dec!("500000"),
            dec!("25000"),
            dec!("50000"),
            vec![VenueId::new("XNYS"), VenueId::new("XLON")],
            at,
            at.saturating_add(Duration::from_hours(8)),
            "alice.chen",
            "sig-other",
        )
        .expect("a well-formed grant");
        let error = policy
            .whitelist_for(&other)
            .expect_err("a momentum grant funds no desk");
        assert!(error.to_string().contains("momentum"), "{error}");
    }
}
