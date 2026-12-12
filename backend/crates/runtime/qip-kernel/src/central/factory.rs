//! Registering candidates and walking them up the ladder.
//!
//! The factory holds three things and owns none of the rules: the compiled
//! programs and evidence a researcher submitted, the
//! [`LifecycleLedger`] that records every move, and a [`DemotionMonitor`] that
//! runs on a review tick. Every decision it makes is delegated:
//!
//! * whether a promotion may happen at all —
//!   [`qip_lifecycle::AuthorisedPromotion`], via [`attempt_promotion`];
//! * whether the evidence is good enough — the gate for the rung being
//!   entered, in `qip_lifecycle::gates`;
//! * whether a live strategy should be pushed back down —
//!   [`DemotionMonitor::enforce`].
//!
//! The reason there is nothing to skip here is structural rather than
//! disciplinary. `AuthorisedPromotion::advance` computes the target rung from
//! [`qip_contracts::gate::GateStage::next`] and refuses a capital-holding rung
//! without a dual approval, so this module cannot offer a "promote straight to
//! pilot" call: there is no value it could construct to represent one.

use qip_ai::registry::ModelRegistry;
use qip_compliance::eligibility::EligibilityRegister;
use qip_contracts::gate::{GateStage, Promotion};
use qip_contracts::governance::Approval;
use qip_contracts::model_eligibility::ModelEligibility;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_lifecycle::corridor::CorridorSubject;
use qip_lifecycle::demotion::{
    DemotionMonitor, DemotionPolicy, DemotionTrigger, LiveObservation, PilotBaseline,
};
use qip_lifecycle::evidence::{KillCondition, StrategyEvidence};
use qip_lifecycle::horizon::HorizonAssurance;
use qip_lifecycle::ledger::{LifecycleLedger, MAX_LIVE_STRATEGIES, attempt_promotion};
use qip_lifecycle::trials::{StrategyFamily, TrialAccount, TrialBook};
use qip_observability::metrics::Metrics;
pub use qip_optimization_engine::universe::AlphaFamily;
use qip_strategy::compile::CompiledStrategy;
use qip_strategy::program::Program;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A strategy the centre is considering, with everything a gate will ask for.
///
/// The compiled program travels with the candidate rather than being fetched
/// later, because the thing a gate admits and the thing a cell runs must be
/// the same artefact. A promotion recorded against one program and a DNA
/// shipped from another is exactly the divergence the shadow gate exists to
/// catch, arriving through the back door.
#[derive(Clone, Debug, PartialEq)]
pub struct StrategyCandidate {
    compiled: CompiledStrategy,
    program: Program,
    /// The sweep this candidate came out of — the unit the lifetime trial
    /// count is kept against. Required at construction rather than attached
    /// later, because the holdout gate refuses a strategy no family has
    /// enrolled, and a candidate that could exist without one would be a
    /// candidate that can never be promoted and does not say so until then.
    family: StrategyFamily,
    /// Blueprint §26.1's `family`: the alpha source this strategy claims to
    /// harvest, as the sweep that produced it *declared* — never inferred
    /// from the sweep's name (ADR 0066). The third of the three things this
    /// workspace calls a family, and the one §19.2's evaluation tier is a
    /// property of: `adaptive_cadence::population_of` reads it, and a
    /// candidate that declares none tiers to the coldest tier rather than
    /// spending the hot tier's latency budget on a guess.
    alpha_family: Option<AlphaFamily>,
    cell: String,
    venue: VenueId,
    evidence: StrategyEvidence,
    model_reference: Option<String>,
    evidence_artifacts: Vec<String>,
    registered_at: Timestamp,
    /// The strategy this one revises, if it does. Read by reviewers and by
    /// nothing that decides: it inherits no evidence and shortens no rung
    /// (ADR 0149 decision 16).
    succeeds: Option<StrategyId>,
}

impl StrategyCandidate {
    /// Register a compiled strategy and the arena it points into.
    ///
    /// Refuses a program that does not validate, and a compiled strategy whose
    /// plan points outside it. Both would produce a DNA that a cell could
    /// verify and then fail to run, which is the worst of the two failure
    /// modes: the signature says the payload is intact and the payload is
    /// unusable.
    pub fn new(
        compiled: CompiledStrategy,
        program: Program,
        family: StrategyFamily,
        cell: impl Into<String>,
        venue: VenueId,
        registered_at: Timestamp,
    ) -> Result<Self> {
        program.validate()?;
        for node in compiled.plan() {
            if program.node(*node).is_none() {
                return Err(Error::invalid(format!(
                    "the compiled strategy {} plans a node the program does not contain; the \
                     compiled form and the arena it indexes came from different compilations",
                    compiled.id()
                )));
            }
        }
        let cell = cell.into();
        if cell.trim().is_empty() {
            return Err(Error::invalid(
                "a candidate must name the cell that would run it; capital is granted per cell \
                 and an unnamed cell cannot be recalled",
            ));
        }
        Ok(Self {
            compiled,
            program,
            family,
            alpha_family: None,
            cell,
            venue,
            evidence: StrategyEvidence::new(),
            model_reference: None,
            evidence_artifacts: Vec::new(),
            registered_at,
            succeeds: None,
        })
    }

    /// Record that this candidate revises `ancestor`.
    ///
    /// Lineage only. A revised strategy is a new candidate under a new
    /// identity and walks the whole ladder with its own evidence; naming an
    /// ancestor copies nothing from it and moves no rung, and no gate reads
    /// the field. [`StrategyFactory::register`] refuses an ancestor it does
    /// not hold, and one that is the candidate itself.
    pub fn with_succeeds(mut self, ancestor: StrategyId) -> Self {
        self.succeeds = Some(ancestor);
        self
    }

    /// The strategy this candidate revises, if it names one.
    pub fn succeeds(&self) -> Option<&StrategyId> {
        self.succeeds.as_ref()
    }

    /// Declare the alpha family this candidate harvests.
    ///
    /// A declaration, made by whoever configured the sweep, and the only way
    /// a candidate reaches an evaluation tier warmer than batch. There is no
    /// setter taking a string: the family is a type, and a caller holding
    /// only a name goes through [`AlphaFamily::parse`] and its refusal.
    pub const fn with_alpha_family(mut self, family: AlphaFamily) -> Self {
        self.alpha_family = Some(family);
        self
    }

    /// Attach the evidence the gates will read.
    pub fn with_evidence(mut self, evidence: StrategyEvidence) -> Self {
        self.evidence = evidence;
        self
    }

    /// Name the model driving the strategy, as `name@version`.
    ///
    /// Carried so the demotion monitor can ask
    /// [`qip_ai::registry::ModelRegistry`] whether that model may still drive a
    /// decision. A strategy whose model is overdue for review is demoted
    /// without anyone having to notice the connection.
    pub fn with_model(mut self, reference: impl Into<String>) -> Self {
        self.model_reference = Some(reference.into());
        self
    }

    /// References to the artifacts the evidence consists of — digests of the
    /// backtest, the feature definitions, the model card.
    ///
    /// These become the `inputs` of the [`qip_contracts::governance::Provenance`]
    /// over a shipped [`super::StrategyDna`], which is what makes the chain
    /// from a live order back to the data it was fitted on walkable.
    pub fn with_evidence_artifacts(mut self, references: Vec<String>) -> Self {
        self.evidence_artifacts = references;
        self
    }

    /// The sweep whose lifetime trial count this candidate is charged to.
    /// The alpha family the sweep declared, or `None` where it declared
    /// nothing — which every consumer reads as the most conservative answer
    /// it has, never as "unaffected".
    pub const fn alpha_family(&self) -> Option<AlphaFamily> {
        self.alpha_family
    }

    pub fn family(&self) -> &StrategyFamily {
        &self.family
    }

    pub fn strategy(&self) -> &StrategyId {
        self.compiled.id()
    }

    pub fn compiled(&self) -> &CompiledStrategy {
        &self.compiled
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn cell(&self) -> &str {
        &self.cell
    }

    pub fn venue(&self) -> &VenueId {
        &self.venue
    }

    pub fn evidence(&self) -> &StrategyEvidence {
        &self.evidence
    }

    pub fn model_reference(&self) -> Option<&str> {
        self.model_reference.as_deref()
    }

    pub fn evidence_artifacts(&self) -> &[String] {
        &self.evidence_artifacts
    }

    pub fn registered_at(&self) -> Timestamp {
        self.registered_at
    }

    /// The kill conditions stated at the pilot gate, if any were.
    pub fn kill_conditions(&self) -> &[KillCondition] {
        self.evidence
            .pilot
            .as_ref()
            .map_or(&[], |pilot| pilot.kill_conditions.as_slice())
    }
}

/// What one review tick concluded about one strategy.
#[derive(Clone, Debug, PartialEq)]
pub struct StrategyReview {
    pub strategy: StrategyId,
    pub stage_before: GateStage,
    pub stage_after: GateStage,
    /// Every trigger that fired, not only the first. An incident review needs
    /// to know the model was also overdue, not merely that the loss limit was
    /// hit first.
    pub triggers: Vec<DemotionTrigger>,
    /// The demotion the triggers caused, or `None` where the strategy was
    /// already at or below where they would have put it.
    pub demotion: Option<Promotion>,
}

impl StrategyReview {
    /// Whether this tick moved the strategy.
    pub fn moved(&self) -> bool {
        self.demotion.is_some()
    }
}

/// The operating permission a promotion is judged against (ADR 0155
/// section 21 to 24): the compliance register, the one place that answers
/// "may this operator trade here and deploy this", with the jurisdiction,
/// venues and products the plane operates in.
///
/// The user registry and the product catalogue answer to whom a product may
/// be offered; neither is consulted for this question, and the kernel keeps no
/// table of its own. The strategy subject is the strategy *family*, because
/// strategy ids are minted by the factory and a record per id could not be
/// written ahead of time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PromotionEligibility {
    pub register: EligibilityRegister,
    pub jurisdiction: String,
    pub venues: Vec<String>,
    pub products: Vec<String>,
}

/// Where a deployed image holds the committed paper eligibility seed: the
/// Dockerfile copies `data/datasets/paper-eligibility.json` here, so the
/// register a deployment arms is the one committed with its code, and no
/// second copy of the seed exists (R12-GOV-6116, 2026-11-29 decision 11).
pub const PAPER_ELIGIBILITY_IMAGE_PATH: &str = "/etc/qip/eligibility/paper-eligibility.json";

/// The repository's copy of the same seed, read only under
/// `QIP_DEPLOYMENT=local`, where no image exists to hold it.
pub const PAPER_ELIGIBILITY_REPO_PATH: &str = "data/datasets/paper-eligibility.json";

/// The one jurisdiction the paper seed grants (ADR 0155 section 24).
pub const PAPER_JURISDICTION: &str = "paper";

impl PromotionEligibility {
    /// The seed path a root reads: the image's, or the repository's only when
    /// the deployment names itself `local`. Any other value, absent included,
    /// is a deployment and reads the image's path.
    pub fn seed_path(deployment: Option<&str>) -> &'static str {
        match deployment.map(str::trim) {
            Some("local") => PAPER_ELIGIBILITY_REPO_PATH,
            _ => PAPER_ELIGIBILITY_IMAGE_PATH,
        }
    }

    /// Read the seed at `path` and arm it for `universe`. An unreadable file
    /// is refused naming the path, as an empty or malformed one is: a root
    /// that cannot arm the register stops (exit 78) rather than promoting
    /// unarmed. The path is the caller's, chosen by [`Self::seed_path`].
    pub fn load_seed(path: &str, universe: &qip_financial::Universe) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            Error::invalid(format!(
                "configuration: the eligibility seed at {path} cannot be read ({error}); the \
                 image carries it at {PAPER_ELIGIBILITY_IMAGE_PATH}, and only \
                 QIP_DEPLOYMENT=local reads {PAPER_ELIGIBILITY_REPO_PATH}"
            ))
        })?;
        Self::from_seed_for_universe(&text, path, universe)
    }

    /// [`Self::from_seed`] for the venues and product classes `universe` —
    /// the catalogue the plane sizes against — actually holds, so the register
    /// is asked about every venue and class a promoted strategy could trade
    /// and about nothing invented. Ordered and deduplicated.
    pub fn from_seed_for_universe(
        text: &str,
        source: &str,
        universe: &qip_financial::Universe,
    ) -> Result<Self> {
        let venues: BTreeSet<String> = universe.iter().map(|r| r.venue.clone()).collect();
        let products: BTreeSet<String> = universe
            .iter()
            .map(|r| r.asset_class.as_str().to_string())
            .collect();
        Self::from_seed(
            text,
            source,
            venues.into_iter().collect(),
            products.into_iter().collect(),
        )
    }

    /// Arm a plane from the seed's text: the paper jurisdiction, the venues
    /// and products the plane trades. Refuses an empty or unreadable seed, a
    /// seed with no records, and an empty venue or product list, because each
    /// would arm a register that admits nothing or checks nothing and the
    /// root could not tell the operator which.
    pub fn from_seed(
        text: &str,
        source: &str,
        venues: Vec<String>,
        products: Vec<String>,
    ) -> Result<Self> {
        if text.trim().is_empty() {
            return Err(Error::invalid(format!(
                "the eligibility seed at {source} is empty; a promotion register with no \
                 records refuses everything and says nothing about why"
            )));
        }
        let records: Vec<qip_compliance::eligibility::EligibilityRecord> =
            serde_json::from_str(text).map_err(|error| {
                Error::invalid(format!(
                    "the eligibility seed at {source} is not a list of eligibility records: \
                     {error}"
                ))
            })?;
        if records.is_empty() {
            return Err(Error::invalid(format!(
                "the eligibility seed at {source} holds no records"
            )));
        }
        let register = EligibilityRegister::from_records(records).map_err(|error| {
            Error::invalid(format!(
                "the eligibility seed at {source} is refused: {}",
                error.message()
            ))
        })?;
        if venues.is_empty() || products.is_empty() {
            return Err(Error::invalid(
                "a promotion register is armed for the venues and products the plane trades; \
                 an empty list would check nothing",
            ));
        }
        Ok(Self {
            register,
            jurisdiction: PAPER_JURISDICTION.to_string(),
            venues,
            products,
        })
    }
}

/// Candidates, their walk up the ladder, and the triggers that push them down.
#[derive(Debug)]
pub struct StrategyFactory {
    candidates: BTreeMap<StrategyId, StrategyCandidate>,
    ledger: LifecycleLedger,
    monitor: DemotionMonitor,
    baselines: BTreeMap<StrategyId, PilotBaseline>,
    /// `None` is a plane nobody armed (the library default, for the reason
    /// `CellConfig::exposure_bounds_required` is off in the library). `Some`
    /// is fail-closed: a family with no record, an expired record, a venue or
    /// product nobody recorded, or a jurisdiction the register does not hold
    /// refuses the promotion, naming each.
    eligibility: Option<PromotionEligibility>,
}

impl Default for StrategyFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl StrategyFactory {
    /// A factory whose ledger charges holdout evaluations to an in-process
    /// trial book.
    ///
    /// `qip-lifecycle` refuses a holdout promotion whose lifetime trial count
    /// is unknown, and a ledger built by `Default` has no book, so a factory
    /// built that way could register candidates it could never promote. The
    /// book here is [`TrialBook::in_memory`]: the kernel composes no
    /// key-value store — the one the API serves its mesh from lives in the
    /// composition root — so a durable book cannot be opened from inside this
    /// constructor. Its lifetime counts are therefore this process's, which
    /// the book's own documentation names as the per-run accounting the
    /// blueprint forbids the moment a second process runs. A root holding a
    /// store hands a durable book in through [`Self::with_trial_book`].
    pub fn new() -> Self {
        Self {
            candidates: BTreeMap::new(),
            ledger: LifecycleLedger::new().with_trial_book(TrialBook::in_memory()),
            monitor: DemotionMonitor::default(),
            baselines: BTreeMap::new(),
            eligibility: None,
        }
    }

    /// Judge every promotion against the compliance register (ADR 0155
    /// section 23). `None` leaves the factory unarmed.
    #[must_use]
    pub fn with_promotion_eligibility(mut self, eligibility: Option<PromotionEligibility>) -> Self {
        self.eligibility = eligibility;
        self
    }

    /// Charge holdout evaluations to `book` — the durable one a composition
    /// root opened on its store — instead of the in-process default.
    pub fn with_trial_book(mut self, book: TrialBook) -> Self {
        self.attach_trial_book(book);
        self
    }

    /// The same, on a factory that already exists — the shape a composition
    /// root needs, because the plane it hardens is built before the store's
    /// book is opened and swapped in whole.
    pub fn attach_trial_book(&mut self, book: TrialBook) {
        self.ledger.attach_trial_book(book);
    }

    /// Hold every promotion to a capital-holding rung to the §23.4 pools the
    /// assurance reconciles against.
    ///
    /// Swapped in whole on each arming rather than mutated in place: the
    /// assurance carries the pools, the claims and the budgets as one
    /// consistent set, and a half-refreshed one would reconcile this cycle's
    /// budgets against last cycle's pools.
    pub fn attach_horizons(&mut self, assurance: HorizonAssurance) {
        self.ledger.attach_horizons(assurance);
    }

    /// Use a non-default demotion policy.
    pub fn with_demotion_policy(mut self, policy: DemotionPolicy) -> Self {
        self.monitor = DemotionMonitor::new(policy);
        self
    }

    /// Count every rung the ledger records into `metrics`.
    pub fn attach_metrics(&mut self, metrics: Arc<Metrics>) {
        self.ledger.attach_metrics(metrics);
    }

    /// Register a candidate.
    ///
    /// Refuses a second registration under the same identity. A strategy id is
    /// what the ledger, the envelope and the exposure aggregate all key on, so
    /// two different programs sharing one is two different things wearing the
    /// same audit trail.
    pub fn register(&mut self, candidate: StrategyCandidate) -> Result<()> {
        let strategy = candidate.strategy().clone();
        if self.candidates.contains_key(&strategy) {
            return Err(Error::denied(format!(
                "{strategy} is already registered; a revised strategy is a new candidate under a \
                 new identity, so its evidence is re-earned rather than inherited"
            )));
        }
        if let Some(ancestor) = candidate.succeeds() {
            if *ancestor == strategy {
                return Err(Error::invalid(format!(
                    "{strategy} names itself as its ancestor; a revision is a new identity"
                )));
            }
            if !self.candidates.contains_key(ancestor) {
                return Err(Error::not_found(format!(
                    "{strategy} claims to succeed {ancestor}, which is not registered; a lineage \
                     that names nothing is a claim nobody can check"
                )));
            }
        }
        // The live set is bounded: retired strategies compact to tombstones in
        // the ledger and do not count, and nothing live is evicted to make
        // room, so a full desk is told to retire something rather than
        // silently losing the record of a strategy that may hold capital
        // (ADR 0149 decision 15).
        let live = self
            .candidates
            .keys()
            .filter(|id| self.ledger.stage_of(id) != GateStage::Retired)
            .count();
        if live >= MAX_LIVE_STRATEGIES {
            return Err(Error::denied(format!(
                "{strategy} cannot be registered: {live} strategies are live, the most the ledger \
                 holds in full ({MAX_LIVE_STRATEGIES}); retire one to make room — a retired \
                 strategy compacts to a tombstone and stops counting"
            )));
        }
        // Enrolled in its family's trial account at registration, so the
        // holdout gate finds a lifetime count to deflate by. The family is
        // opened once — a family reopened at zero is a sweep laundered by
        // renaming, and the book refuses it — and the enrolment is refused
        // rather than skipped if the ledger somehow has no book, because a
        // candidate registered without an account is one the gate will
        // refuse later with less context than this.
        let family = candidate.family().clone();
        let at = candidate.registered_at();
        let book = self.ledger.trial_book_mut().ok_or_else(|| {
            Error::denied(format!(
                "{strategy} cannot be registered: the lifecycle ledger has no trial book to \
                 enrol it in, so its lifetime trial count would be unknown"
            ))
        })?;
        if book.lifetime_trials(&family).is_none() {
            book.open_family(&family, at)?;
        }
        book.enrol(&strategy, &family, at)?;
        self.candidates.insert(strategy, candidate);
        Ok(())
    }

    /// Replace a candidate's evidence as later rungs produce it.
    pub fn submit_evidence(
        &mut self,
        strategy: &StrategyId,
        evidence: StrategyEvidence,
    ) -> Result<()> {
        let candidate = self.require_mut(strategy)?;
        candidate.evidence = evidence;
        Ok(())
    }

    pub fn candidate(&self, strategy: &StrategyId) -> Option<&StrategyCandidate> {
        self.candidates.get(strategy)
    }

    pub fn candidates(&self) -> impl Iterator<Item = &StrategyCandidate> {
        self.candidates.values()
    }

    /// The registered population grouped by the family each candidate was
    /// registered under.
    ///
    /// Read-only and derived on every call rather than held: a second copy of
    /// a fact `self.candidates` already carries would eventually disagree with
    /// it, and the disagreement would surface as a family the review scored
    /// and the ledger had never heard of.
    ///
    /// `BTreeMap` and not a hash map because the grouping reaches a journal
    /// record through `crate::family_review`, and a replay that reorders is
    /// not a replay.
    pub fn families(&self) -> BTreeMap<&StrategyFamily, Vec<&StrategyCandidate>> {
        let mut out: BTreeMap<&StrategyFamily, Vec<&StrategyCandidate>> = BTreeMap::new();
        for candidate in self.candidates.values() {
            out.entry(candidate.family()).or_default().push(candidate);
        }
        out
    }

    pub fn ledger(&self) -> &LifecycleLedger {
        &self.ledger
    }

    /// Charge one look at one counterfactual finding to the trial book's
    /// reserved counterfactual family, and hand back the account it must be
    /// judged against.
    ///
    /// Narrow for the same reason [`Self::ledger`] has no mutable twin: this
    /// is the only way a counterfactual finding may spend a trial, and it
    /// cannot reach anything else on the ledger. It shares the *book* with
    /// the promotion path — one store, one hash chain, one replay — and not
    /// the *budget*: `TrialBook` budgets per family per quarter, and
    /// `qip_lifecycle::trials::COUNTERFACTUAL_FAMILY` is a reserved name no
    /// strategy can be enrolled in, so a quarter of rule reviews cannot leave
    /// a sweep with no budget to promote on, nor a sweep leave a finding
    /// untestable.
    ///
    /// Refuses when no book is attached at all, rather than treating an
    /// absent count as zero: an uncounted look is the laundering the whole
    /// module exists to refuse, and a finding admitted on one would be
    /// admitted against the uncorrected bar.
    pub fn charge_counterfactual_trial(
        &mut self,
        subject: &str,
        at: Timestamp,
    ) -> Result<TrialAccount> {
        let book = self.ledger.trial_book_mut().ok_or_else(|| {
            Error::denied(format!(
                "no trial book is attached, so the look at {subject} cannot be counted and the \
                 finding cannot be corrected for how often the platform has looked; attach one \
                 with `StrategyFactory::with_trial_book`"
            ))
        })?;
        book.charge_counterfactual(subject, at)
    }

    /// Declare the corridors whose policy this factory's ledger sets, and
    /// emit that policy once against the rungs as they stand now.
    ///
    /// Narrower than handing out `&mut LifecycleLedger` on purpose. The
    /// ledger is where a strategy's rung moves, and every path that moves one
    /// runs through this factory's own gates — [`Self::promote`] and
    /// [`Self::review`] — so a mutable borrow reaching out of here would
    /// be a second way to promote, past the evidence the gates demand. What a
    /// composition root needs is the subjects, and this is that and nothing
    /// else.
    pub fn declare_corridors(
        &mut self,
        subjects: Vec<CorridorSubject>,
        now: Timestamp,
    ) -> Result<()> {
        self.ledger.declare_corridors(subjects, now).map(|_| ())
    }

    pub fn monitor(&self) -> DemotionMonitor {
        self.monitor
    }

    /// Where a strategy stands. An unregistered strategy is a candidate, which
    /// is what the ledger says too: nobody has promoted it, so it has the
    /// permissions of one that was just proposed.
    pub fn stage_of(&self, strategy: &StrategyId) -> GateStage {
        self.ledger.stage_of(strategy)
    }

    /// Whether a strategy may hold real capital right now.
    ///
    /// The question [`super::CentralPlane::issue`] asks before it sizes
    /// anything, and the reason a shadow-stage strategy cannot be given an
    /// envelope however good its evidence looks.
    pub fn holds_capital(&self, strategy: &StrategyId) -> bool {
        self.stage_of(strategy).holds_capital()
    }

    /// Every strategy currently at a capital-holding rung.
    pub fn holding_capital(&self) -> Vec<StrategyId> {
        self.ledger.holding_capital().into_iter().cloned().collect()
    }

    /// Attempt one step up the ladder.
    ///
    /// The approval is `Option` because most rungs do not need one, and the
    /// two that do cannot be reached without a dual one — that check lives in
    /// [`qip_lifecycle::AuthorisedPromotion::advance`] and is not repeated
    /// here, because a second copy of a rule is a second place for it to
    /// drift.
    pub fn promote(
        &mut self,
        strategy: &StrategyId,
        approval: Option<Approval>,
        rationale: impl Into<String>,
        now: Timestamp,
    ) -> Result<Promotion> {
        let candidate = self.candidates.get(strategy).ok_or_else(|| {
            Error::not_found(format!(
                "{strategy} is not registered, so there is no evidence to put in front of a gate"
            ))
        })?;
        if let Some(eligibility) = &self.eligibility {
            // Judged by the alpha family the sweep *declared* (ADR 0155
            // section 22 as amended; owner ruling 2026-10-31), never by the
            // sweep's minted name: a lineage `evo-{subject}` is minted per
            // sweep at run time, and a register entry per lineage would be
            // written to pass whatever ran. A candidate that declares none is
            // refused, not judged by a label.
            //
            // Both refusals here are a gate's verdict on this candidate, so
            // they are `Error::Guard`, the class a promotion loop counts as
            // a refusal and moves past. Returned as `Denied`, the deep
            // brain's evolution round read the register's answer as a fault
            // and aborted the round, so an armed plane stopped every sweep
            // at its first candidate (R12-GOV-6116, found 2026-12-11).
            let Some(family) = candidate.alpha_family() else {
                return Err(Error::guard(format!(
                    "{strategy} declares no alpha family, so the compliance register cannot \
                     judge whether its strategy may be deployed; declare the family its sweep \
                     harvests (StrategyCandidate::with_alpha_family) and promote again"
                )));
            };
            eligibility
                .register
                .admit_deployment(
                    family.as_str(),
                    &eligibility.products,
                    &eligibility.venues,
                    &eligibility.jurisdiction,
                    now,
                )
                .map_err(|refusal| Error::guard(refusal.message().to_string()))?;
        }
        let promotion = attempt_promotion(
            &mut self.ledger,
            strategy,
            &candidate.evidence,
            approval,
            rationale,
            now,
        )?;
        if let Some(baseline) = self.baseline_for(strategy, promotion.to, promotion.at) {
            self.baselines.insert(strategy.clone(), baseline);
        }
        Ok(promotion)
    }

    /// Push a strategy down. Takes no approver, deliberately — see
    /// [`LifecycleLedger::demote`].
    pub fn demote(
        &mut self,
        strategy: &StrategyId,
        to: GateStage,
        raised_by: impl Into<String>,
        reason: impl Into<String>,
        at: Timestamp,
    ) -> Result<Promotion> {
        self.ledger.demote(strategy, to, raised_by, reason, at)
    }

    /// Withdraw a strategy for good.
    pub fn retire(
        &mut self,
        strategy: &StrategyId,
        raised_by: impl Into<String>,
        reason: impl Into<String>,
        at: Timestamp,
    ) -> Result<Promotion> {
        self.ledger.retire(strategy, raised_by, reason, at)
    }

    /// The baseline live performance is judged against.
    pub fn baseline(&self, strategy: &StrategyId) -> Option<&PilotBaseline> {
        self.baselines.get(strategy)
    }

    /// Replace a baseline with one established from realised pilot returns.
    ///
    /// Exposed because the baseline seeded at promotion is the research
    /// expectation, and the pilot's own returns are the better comparison once
    /// they exist. Refreshing it from *live* data would make decay
    /// undetectable — a baseline that follows the strategy down is not a
    /// baseline — so this is a deliberate call, not something the review tick
    /// does on its own.
    pub fn set_baseline(&mut self, baseline: PilotBaseline) {
        self.baselines.insert(baseline.strategy.clone(), baseline);
    }

    /// Run the automatic demotion triggers over live observations.
    ///
    /// One entry per observation that has a baseline to be judged against.
    /// Observations for strategies with no baseline are skipped rather than
    /// erroring: a strategy that never reached pilot has no pilot to have
    /// decayed from, and treating that as a failure would make the tick fail
    /// whenever a cell reported on something it also runs in shadow.
    pub fn review(
        &mut self,
        observations: &[LiveObservation],
        models: Option<&ModelRegistry>,
        now: Timestamp,
    ) -> Result<Vec<StrategyReview>> {
        // Copied out so the ledger can be borrowed mutably below; the monitor
        // is a pair of thresholds, not state.
        let monitor = self.monitor;
        // The lifecycle does not hold the registry (ADR 0386): it is an
        // asset-brain crate and the registry lives with the models. So the
        // registry is asked here, once per model an observed strategy's
        // baseline names, and its verdicts travel as a record taken at
        // `now`. The refusal is recorded in the registry's own words, so the
        // trigger an operator reads is the one it always was.
        let eligibility = match models {
            None => None,
            Some(registry) => {
                let mut record = ModelEligibility::taken_at(now);
                let references: BTreeSet<&str> = observations
                    .iter()
                    .filter_map(|observation| self.baselines.get(&observation.strategy))
                    .filter_map(|baseline| baseline.model_reference.as_deref())
                    .collect();
                for reference in references {
                    match registry.require_for_decision(reference, now) {
                        Ok(_) => record.record_eligible(reference)?,
                        Err(error) => record.record_refused(reference, error.message())?,
                    }
                }
                Some(record)
            }
        };
        let models = eligibility.as_ref();
        let mut reviews = Vec::new();
        for observation in observations {
            let Some(baseline) = self.baselines.get(&observation.strategy) else {
                continue;
            };
            let stage_before = self.ledger.stage_of(&observation.strategy);
            let (triggers, demotion) =
                monitor.enforce(&mut self.ledger, baseline, observation, models, now)?;
            reviews.push(StrategyReview {
                strategy: observation.strategy.clone(),
                stage_before,
                stage_after: self.ledger.stage_of(&observation.strategy),
                triggers,
                demotion,
            });
        }
        Ok(reviews)
    }

    /// The rungs a strategy has stood on, starting at candidate.
    pub fn path(&self, strategy: &StrategyId) -> Vec<GateStage> {
        self.ledger.path(strategy)
    }

    /// The whole walk, as lines a reviewer can read.
    pub fn narrate(&self, strategy: &StrategyId) -> Vec<String> {
        self.ledger.narrate(strategy)
    }

    fn require_mut(&mut self, strategy: &StrategyId) -> Result<&mut StrategyCandidate> {
        self.candidates
            .get_mut(strategy)
            .ok_or_else(|| Error::not_found(format!("{strategy} is not registered")))
    }

    /// The baseline a strategy entering `stage` should be judged against.
    ///
    /// Entering pilot there is no live history yet, so the research
    /// expectation — the held-out returns the holdout gate read — stands in.
    /// That is precisely the expected-versus-actual comparison the learn edge
    /// needs: the first thing live data can falsify is the number the
    /// promotion was granted on. Entering scaled the pilot's own returns
    /// replace it, because by then there is something realised to compare to.
    fn baseline_for(
        &self,
        strategy: &StrategyId,
        stage: GateStage,
        at: Timestamp,
    ) -> Option<PilotBaseline> {
        if !stage.holds_capital() {
            return None;
        }
        let candidate = self.candidates.get(strategy)?;
        let returns = match stage {
            GateStage::Scaled => candidate
                .evidence
                .scaled
                .as_ref()
                .map(|scaled| scaled.pilot_returns.clone()),
            _ => candidate
                .evidence
                .holdout
                .as_ref()
                .map(|holdout| holdout.holdout_returns.clone()),
        }?;
        Some(PilotBaseline {
            strategy: strategy.clone(),
            established_at: at,
            returns,
            kill_conditions: candidate.kill_conditions().to_vec(),
            model_reference: candidate.model_reference.clone(),
        })
    }
}
