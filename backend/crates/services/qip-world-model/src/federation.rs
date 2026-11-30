//! The World Model Federation: a population of declared, scored, expiring
//! world models, branches that keep their lineage, and an arbitration that
//! records disagreement instead of averaging it away (blueprint §9.3).
//!
//! # Why this exists
//!
//! One shared `WorldModel` that every consumer reads cannot say "the models
//! disagree", because there is no second model. An average of two views hides
//! that the platform does not know. So the federation keeps every member's
//! view, a measure of how far they diverge, and a recorded reason for what
//! arbitration did about it. An arbitrated probability exists only inside an
//! [`Arbitration`], which always carries the [`Disagreement`] it came from:
//! there is no function that returns the merged number alone.
//!
//! # What is held and what is not
//!
//! This is the in-process model: a registry, a lineage tree, calibration
//! scores and a journal of [`Event`]s from which the lineage tree can be
//! rebuilt. `qip-kernel`'s `federation_stage` is the composition root that
//! builds one, feeds it views every UNDERSTAND pass and appends what it
//! decided to the hash-chained event log; it takes the journal with
//! [`Federation::drain_journal`] once the log holds it, so the in-process
//! copy stays bounded and the log is the record. Positions a
//! [`ResearchTask`] cites are absolute — counted from the first event ever
//! journaled — so a draining reader does not renumber the record it cites.

use std::collections::{BTreeMap, BTreeSet};

use qip_contracts::control::{
    InformationRequest as ActiveSensingRequest, InformationRequestFields,
};
use qip_contracts::expansion::EffectAttribution;
use qip_contracts::forecast::{
    Calibration as ForecastCalibration, Forecast, ForecastFields, OutcomeDistribution, OutcomeMass,
    Stated, TailMass, TailSide, UncertaintyDecomposition,
};
use qip_contracts::validated::Contract;
use qip_core::Decimal;
use qip_core::error::{Error, Result};
use qip_core::time::{Duration, Timestamp};
use serde::{Deserialize, Serialize};

/// Spread (max minus min probability) at or under which views agree.
pub const AGREEMENT_SPREAD: f64 = 0.05;
/// Mean reported uncertainty at or over which arbitration abstains.
pub const ABSTAIN_UNCERTAINTY: f64 = 0.8;
/// Composite-score lead the best view needs over the runner-up for the
/// weighted resolution to be preferred to keeping both branches live.
pub const CLEAR_LEADER_MARGIN: f64 = 0.1;
/// Spread at or over which a disagreement is material: worth a research task
/// rather than only a journal line (WORLD-061). Four times
/// [`AGREEMENT_SPREAD`], so the band between the two is disagreement that is
/// recorded and not yet worth anyone's attention.
pub const MATERIAL_DISAGREEMENT_SPREAD: f64 = 0.2;

/// What a model is for, beyond what it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ModelKind {
    Observational,
    Scenario,
    Counterfactual,
}

/// How far from raw observations a model reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Abstraction {
    Micro,
    Meso,
    Macro,
}

/// The five axes along which the population is specialised.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    pub domain: String,
    /// A region, or the explicit word `global`; never blank.
    pub region: String,
    pub horizon: Duration,
    pub abstraction: Abstraction,
    pub hypothesis: String,
    pub kind: ModelKind,
}

/// The calibration a model claims for itself: the Brier score it says it will
/// stay at or under. Declared so that a score can later be read against it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationClaim {
    pub max_brier: f64,
}

/// An un-validated declaration. Every field is optional on purpose, so a
/// missing one is a refusal that names it rather than a type error nobody
/// reads.
#[derive(Debug, Clone, Default)]
pub struct Declaration {
    pub id: String,
    pub scope: Option<Scope>,
    pub evidence_lineage: Vec<String>,
    pub calibration: Option<CalibrationClaim>,
    pub update_cadence: Option<Duration>,
    pub expires_at: Option<Timestamp>,
}

/// A validated declaration. Only [`WorldModelSpec::declare`] makes one.
#[derive(Debug, Clone)]
pub struct WorldModelSpec {
    id: String,
    scope: Scope,
    evidence_lineage: Vec<String>,
    calibration: CalibrationClaim,
    update_cadence: Duration,
    expires_at: Timestamp,
}

fn missing(id: &str, field: &str) -> Error {
    Error::invalid(format!(
        "world model `{id}` declares no {field}; declare scope, evidence lineage, calibration, \
         update cadence and expiry, or do not register the model"
    ))
}

impl WorldModelSpec {
    pub fn declare(d: Declaration) -> Result<Self> {
        if d.id.trim().is_empty() {
            return Err(Error::invalid("a world model needs a non-blank id"));
        }
        let id = d.id.as_str();
        let scope = d.scope.clone().ok_or_else(|| missing(id, "scope"))?;
        if scope.domain.trim().is_empty()
            || scope.region.trim().is_empty()
            || scope.hypothesis.trim().is_empty()
            || scope.horizon <= Duration::default()
        {
            return Err(Error::invalid(format!(
                "world model `{id}` has a blank or non-positive scope axis; name the domain, \
                 region (or `global`), horizon and hypothesis"
            )));
        }
        if d.evidence_lineage.is_empty() || d.evidence_lineage.iter().any(|e| e.trim().is_empty()) {
            return Err(missing(id, "evidence lineage"));
        }
        let calibration = d.calibration.ok_or_else(|| missing(id, "calibration"))?;
        if !(calibration.max_brier.is_finite()
            && calibration.max_brier > 0.0
            && calibration.max_brier <= 1.0)
        {
            return Err(Error::invalid(format!(
                "world model `{id}` claims a calibration outside (0, 1]; a Brier ceiling is a \
                 probability-scale number"
            )));
        }
        let update_cadence = d
            .update_cadence
            .ok_or_else(|| missing(id, "update cadence"))?;
        if update_cadence <= Duration::default() {
            return Err(missing(id, "positive update cadence"));
        }
        let expires_at = d.expires_at.ok_or_else(|| missing(id, "expiry"))?;
        Ok(Self {
            id: d.id,
            scope,
            evidence_lineage: d.evidence_lineage,
            calibration,
            update_cadence,
            expires_at,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn scope(&self) -> &Scope {
        &self.scope
    }
    pub fn evidence_lineage(&self) -> &[String] {
        &self.evidence_lineage
    }
    pub fn update_cadence(&self) -> Duration {
        self.update_cadence
    }
    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }
}

/// Where a node came from. A root model has no parents and no trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lineage {
    pub parents: Vec<String>,
    pub trigger: Option<String>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Live,
    /// Refuted by an outcome. Kept, with the Brier score of the forecast that
    /// was wrong, so the record stays readable.
    Closed {
        at: Timestamp,
        proposition: String,
        score: f64,
    },
    Merged {
        into: String,
        at: Timestamp,
    },
}

/// One model's view on one proposition, with the three dimensions it can
/// self-report. The fourth, predictive performance, is computed, never
/// reported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assessment {
    pub proposition: String,
    pub probability: f64,
    pub evidence_fit: f64,
    pub causal_coherence: f64,
    pub uncertainty: f64,
    pub at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Calibration {
    /// No forecast has resolved. Not zero, not a default.
    Unscored,
    Brier {
        score: f64,
        resolved: usize,
        within_claim: bool,
    },
}

#[derive(Debug)]
struct Node {
    spec: WorldModelSpec,
    lineage: Lineage,
    status: Status,
    views: BTreeMap<String, Assessment>,
    last_state_at: Option<Timestamp>,
    briers: BrierTally,
    expiry_recorded: bool,
    /// The §9.14 [`Forecast`] each current view was admitted as, by
    /// proposition. Replaced with the view, so bounded by the propositions a
    /// member holds views on.
    forecasts: BTreeMap<String, Forecast>,
}

/// A member's resolved Brier scores, held as the three things every reader
/// takes from them: their sum, how many there are, and the latest.
///
/// The failure this prevents was measured on the committed fast brain. Until
/// 2026-11-30 each member kept every Brier score it had ever been given in a
/// `Vec<f64>`, and every reader summed the whole vector again: `arbitrate` for
/// each member on each proposition, and `view_forecast` for each view a
/// member states. A member gains a score for each instrument resolved each
/// cycle, so the work of every arbitration grew with the age of the process
/// and never stopped growing, and the history itself was memory no bound
/// covered.
///
/// The running sum adds the scores in the order they arrive, starting from
/// `-0.0`. That is exactly the fold `Iterator::sum::<f64>` performs over the
/// vector this replaces, so every mean is bit for bit the mean the vector
/// gave. `a_running_tally_gives_bit_for_bit_the_mean_the_whole_history_gave`
/// holds that.
#[derive(Debug, Clone, Copy)]
struct BrierTally {
    sum: f64,
    resolved: usize,
    last: Option<f64>,
}

impl BrierTally {
    const fn new() -> Self {
        Self {
            sum: -0.0,
            resolved: 0,
            last: None,
        }
    }

    fn record(&mut self, brier: f64) {
        self.sum += brier;
        self.resolved += 1;
        self.last = Some(brier);
    }

    /// The mean Brier score, or `None` before anything has resolved.
    fn mean(&self) -> Option<f64> {
        (self.resolved > 0).then(|| self.sum / self.resolved as f64)
    }
}

/// One live member's standing on all four dimensions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredView {
    pub model: String,
    pub probability: f64,
    pub evidence_fit: f64,
    /// `1 - Brier`, or `None` while the model is unscored.
    pub predictive_performance: Option<f64>,
    pub causal_coherence: f64,
    pub uncertainty: f64,
    /// Mean of the four, with uncertainty counted as `1 - uncertainty`.
    pub composite: Option<f64>,
    /// Where the member came from (WORLD-1130): the parents it branched or
    /// merged from and how many branches deep it sits below a root. Carried
    /// on the arbitration record itself, because a reader of a disagreement
    /// needs to know whether two far-apart views are siblings of one root
    /// (one hypothesis, forked) or independent models, and the journal that
    /// could answer that is not what the record hands them.
    pub lineage: ViewLineage,
}

/// A member's ancestry as arbitration carries it. A root has no parents and
/// depth zero; a branch or merge is one deeper than its deepest parent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewLineage {
    pub parents: Vec<String>,
    pub trigger: Option<String>,
    pub depth: usize,
}

/// Every live view, minority included, and how far apart they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Disagreement {
    pub views: Vec<ScoredView>,
    pub spread: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InformationRequest {
    pub proposition: String,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Decision {
    Branch,
    Merge,
    Abstain,
    RequestMoreInformation(InformationRequest),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Arbitration {
    pub proposition: String,
    pub at: Timestamp,
    pub decision: Decision,
    pub reason: String,
    pub disagreement: Disagreement,
    /// Present only for `Merge`. Never returned apart from `disagreement`.
    pub arbitrated_probability: Option<f64>,
    /// Models left out because their expiry had passed.
    pub expired: Vec<String>,
    /// The research task this arbitration raised, when the disagreement was
    /// material and no task on the proposition was already open.
    pub research: Option<ResearchTask>,
}

/// What resolving one proposition's disagreement is worth and may cost
/// (AMBIENT-10093, CONTRACT-6111): the account-currency exposure that
/// rides on the proposition, the share of its value of information a
/// request may spend, when an answer stops being useful, and any sources
/// beyond the disagreeing models' own evidence lineages the request may
/// draw on.
#[derive(Clone, Debug, PartialEq)]
pub struct InformationStake {
    pub exposure: Decimal,
    pub budget_share_bp: u32,
    pub deadline: Timestamp,
    pub extra_sources: Vec<String>,
}

/// A question the models' disagreement put to research (WORLD-061).
///
/// A recorded disagreement nobody is asked to resolve is a journal line. The
/// task is what turns "the models are far apart on this" into work, and it
/// cites the record it came from rather than restating it, so a reader of
/// the task reads the same views arbitration saw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResearchTask {
    /// Position in the journal of the [`Event::Decided`] record cited.
    pub cites: usize,
    pub proposition: String,
    pub spread: f64,
    /// Every model whose view is in the cited record.
    pub models: Vec<String>,
    pub raised_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Declared {
        id: String,
        at: Timestamp,
    },
    Branched {
        id: String,
        lineage: Lineage,
    },
    Merged {
        id: String,
        lineage: Lineage,
    },
    Expired {
        id: String,
        at: Timestamp,
        expired_at: Timestamp,
    },
    Renewed {
        id: String,
        expires_at: Timestamp,
        at: Timestamp,
    },
    Closed {
        id: String,
        at: Timestamp,
        score: f64,
    },
    /// One arbitration, with the disagreement it found: the disagreement
    /// record a [`ResearchTask`] cites.
    Decided {
        proposition: String,
        at: Timestamp,
        reason: String,
        disagreement: Disagreement,
    },
    ResearchRaised(ResearchTask),
    /// AGENCY-002: an effect attribution applied to update the federation.
    /// Records that an EffectAttribution updated a world model, causal edge
    /// and/or action policy, with the citation to the attribution's ID.
    AttributionApplied {
        /// ID of the EffectAttribution that caused this update.
        attribution_id: String,
        /// The model the attribution updated.
        model_id: String,
        /// A text summary of what was updated (e.g., "causal_edge", "action_policy").
        update_kind: String,
        at: Timestamp,
    },
    /// Every view on a proposition withdrawn unscored, because reality will
    /// never answer it — the subject stopped being observed. Journaled with
    /// the count, so a forecast that vanished is distinguishable from one
    /// that was resolved: without this the only way to bound the views a
    /// population holds was to score them against an outcome nobody saw.
    Abandoned {
        proposition: String,
        views: usize,
        at: Timestamp,
    },
}

/// The distinct values the live population takes on each axis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spanned {
    pub domains: BTreeSet<String>,
    pub regions: BTreeSet<String>,
    pub horizons: BTreeSet<Duration>,
    pub abstractions: BTreeSet<Abstraction>,
    pub hypotheses: BTreeSet<String>,
    pub kinds: BTreeSet<ModelKind>,
}

#[derive(Debug, Default)]
pub struct Federation {
    nodes: BTreeMap<String, Node>,
    journal: Vec<Event>,
    /// Events already taken by [`Federation::drain_journal`]. Added to every
    /// position so the record a [`ResearchTask`] cites keeps its number after
    /// the events before it have moved to the durable log.
    journal_base: usize,
    /// Propositions with a research task outstanding. One task per open
    /// question: a disagreement that persists is arbitrated every cycle, and
    /// raising it every cycle would bury the task under copies of itself.
    /// Cleared when reality answers the proposition.
    open_research: BTreeSet<String>,
}

fn unit(name: &str, v: f64) -> Result<()> {
    if v.is_finite() && (0.0..=1.0).contains(&v) {
        Ok(())
    } else {
        Err(Error::invalid(format!(
            "{name} must lie in [0, 1], got {v}; a value is refused rather than clamped"
        )))
    }
}

/// See [`Federation::held`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FederationHeld {
    pub views: usize,
    pub forecasts: usize,
    pub scored: usize,
}

impl Federation {
    pub fn new() -> Self {
        Self::default()
    }

    /// What every member holds, summed over members: current views, the
    /// forecasts they were admitted as, and the Brier scores of resolved
    /// views. Read by the memory bound's test: every held forecast belongs
    /// to a held view, so a forecast count that outruns the view count is a
    /// resolution that left its forecast behind.
    pub fn held(&self) -> FederationHeld {
        self.nodes
            .values()
            .fold(FederationHeld::default(), |held, node| FederationHeld {
                views: held.views + node.views.len(),
                forecasts: held.forecasts + node.forecasts.len(),
                scored: held.scored + node.briers.resolved,
            })
    }

    /// The events not yet drained, oldest first.
    pub fn journal(&self) -> &[Event] {
        &self.journal
    }

    /// The absolute position of [`Self::journal`]'s first event.
    pub fn journal_base(&self) -> usize {
        self.journal_base
    }

    /// Take every undrained event, oldest first, advancing the base.
    ///
    /// For a caller that has appended them to a durable log: the in-process
    /// journal otherwise grows by one `Decided` per proposition per cycle for
    /// as long as the process lives, which is an unbounded buffer in a
    /// long-running kernel. A caller that drains and then fails to append has
    /// lost the record, so append first, then drain.
    pub fn drain_journal(&mut self) -> Vec<Event> {
        let taken = std::mem::take(&mut self.journal);
        self.journal_base += taken.len();
        taken
    }

    /// Every live member whose expiry is after `now`, in id order.
    ///
    /// What a population check reads: a member past its expiry is excluded
    /// from arbitration, so counting it as covering its scope would report a
    /// coverage the arbitration does not have.
    pub fn live_specs(&self, now: Timestamp) -> Vec<&WorldModelSpec> {
        self.nodes
            .values()
            .filter(|n| n.status == Status::Live && now < n.spec.expires_at)
            .map(|n| &n.spec)
            .collect()
    }

    /// Withdraw every view on `proposition` without scoring it. Returns how
    /// many views were withdrawn; journals nothing when there were none.
    ///
    /// Scoring a forecast against an outcome nobody observed would move a
    /// model's calibration on a fact that does not exist, so a proposition
    /// reality will not answer is abandoned instead, on the record.
    pub fn abandon(&mut self, proposition: &str, at: Timestamp) -> usize {
        self.open_research.remove(proposition);
        let views = self
            .nodes
            .values_mut()
            .filter_map(|node| {
                // The forecast was the admission of the view; a view that is
                // gone leaves no current forecast behind (see `resolve`).
                node.forecasts.remove(proposition);
                node.views.remove(proposition)
            })
            .count();
        if views > 0 {
            self.journal.push(Event::Abandoned {
                proposition: proposition.to_string(),
                views,
                at,
            });
        }
        views
    }

    /// Every research task raised, oldest first, read from the journal.
    pub fn research_tasks(&self) -> Vec<&ResearchTask> {
        self.journal
            .iter()
            .filter_map(|e| match e {
                Event::ResearchRaised(task) => Some(task),
                _ => None,
            })
            .collect()
    }

    fn node(&self, id: &str) -> Result<&Node> {
        self.nodes
            .get(id)
            .ok_or_else(|| Error::not_found(format!("no world model or branch `{id}`")))
    }

    fn live_node_mut(&mut self, id: &str) -> Result<&mut Node> {
        let node = self
            .nodes
            .get_mut(id)
            .ok_or_else(|| Error::not_found(format!("no world model or branch `{id}`")))?;
        if node.status != Status::Live {
            return Err(Error::denied(format!(
                "`{id}` is closed or merged and is no longer updated; its record stays readable"
            )));
        }
        Ok(node)
    }

    fn insert(&mut self, spec: WorldModelSpec, lineage: Lineage) -> Result<()> {
        if self.nodes.contains_key(spec.id()) {
            return Err(Error::invalid(format!(
                "`{}` is already registered; ids are never reused",
                spec.id()
            )));
        }
        self.nodes.insert(
            spec.id().to_string(),
            Node {
                spec,
                lineage,
                status: Status::Live,
                views: BTreeMap::new(),
                last_state_at: None,
                briers: BrierTally::new(),
                expiry_recorded: false,
                forecasts: BTreeMap::new(),
            },
        );
        Ok(())
    }

    pub fn register(&mut self, spec: WorldModelSpec, at: Timestamp) -> Result<()> {
        let id = spec.id().to_string();
        self.insert(
            spec,
            Lineage {
                parents: Vec::new(),
                trigger: None,
                created_at: at,
            },
        )?;
        self.journal.push(Event::Declared { id, at });
        Ok(())
    }

    pub fn lineage(&self, id: &str) -> Result<&Lineage> {
        Ok(&self.node(id)?.lineage)
    }

    pub fn status(&self, id: &str) -> Result<&Status> {
        Ok(&self.node(id)?.status)
    }

    /// A model states its view. Refused for a closed or merged node.
    pub fn assess(&mut self, id: &str, a: Assessment) -> Result<()> {
        unit("probability", a.probability)?;
        unit("evidence_fit", a.evidence_fit)?;
        unit("causal_coherence", a.causal_coherence)?;
        unit("uncertainty", a.uncertainty)?;
        if a.proposition.trim().is_empty() {
            return Err(Error::invalid("an assessment names its proposition"));
        }
        let node = self.live_node_mut(id)?;
        // R2.5: every member view is a §9.14 forecast or it is not admitted.
        // A view the contract refuses — one whose expiry the member's own
        // cadence cannot place after it, say — is refused here rather than
        // admitted as a probability nobody could read as a forecast.
        let forecast = view_forecast(&node.spec, node.briers, &a)?;
        node.last_state_at = Some(a.at);
        node.forecasts.insert(a.proposition.clone(), forecast);
        node.views.insert(a.proposition.clone(), a);
        Ok(())
    }

    /// The §9.14 forecast a member's current view on `proposition` was
    /// admitted as.
    pub fn forecast(&self, id: &str, proposition: &str) -> Result<Option<&Forecast>> {
        Ok(self.node(id)?.forecasts.get(proposition))
    }

    /// Branch a live node into a competing hypothesis. The branch inherits
    /// the parent's declaration with its own id and hypothesis.
    pub fn branch(
        &mut self,
        parent: &str,
        id: &str,
        hypothesis: &str,
        trigger: &str,
        at: Timestamp,
    ) -> Result<()> {
        if trigger.trim().is_empty() || hypothesis.trim().is_empty() {
            return Err(Error::invalid(
                "a branch names the evidence or event that triggered it and its hypothesis",
            ));
        }
        let mut spec = self.live_node_mut(parent)?.spec.clone();
        spec.id = id.to_string();
        spec.scope.hypothesis = hypothesis.to_string();
        let lineage = Lineage {
            parents: vec![parent.to_string()],
            trigger: Some(trigger.to_string()),
            created_at: at,
        };
        self.insert(spec, lineage.clone())?;
        self.journal.push(Event::Branched {
            id: id.to_string(),
            lineage,
        });
        Ok(())
    }

    /// Merge two live nodes. Both stay readable, marked merged, and the
    /// result names both as parents.
    pub fn merge(&mut self, a: &str, b: &str, id: &str, reason: &str, at: Timestamp) -> Result<()> {
        if a == b {
            return Err(Error::invalid("a merge needs two distinct parents"));
        }
        if reason.trim().is_empty() {
            return Err(Error::invalid("a merge records why it happened"));
        }
        self.live_node_mut(b)?;
        let mut spec = self.live_node_mut(a)?.spec.clone();
        spec.id = id.to_string();
        spec.scope.hypothesis = format!("{a}+{b}");
        let lineage = Lineage {
            parents: vec![a.to_string(), b.to_string()],
            trigger: Some(reason.to_string()),
            created_at: at,
        };
        self.insert(spec, lineage.clone())?;
        for parent in [a, b] {
            self.live_node_mut(parent)?.status = Status::Merged {
                into: id.to_string(),
                at,
            };
        }
        self.journal.push(Event::Merged {
            id: id.to_string(),
            lineage,
        });
        Ok(())
    }

    /// Extend an expiry. Refused unless the new instant is after `at`, since
    /// a renewal into the past would leave the model expired and say it was
    /// not.
    pub fn renew(&mut self, id: &str, expires_at: Timestamp, at: Timestamp) -> Result<()> {
        if expires_at <= at {
            return Err(Error::invalid(
                "a renewal must expire after the instant it is made",
            ));
        }
        let node = self.live_node_mut(id)?;
        node.spec.expires_at = expires_at;
        node.expiry_recorded = false;
        self.journal.push(Event::Renewed {
            id: id.to_string(),
            expires_at,
            at,
        });
        Ok(())
    }

    /// Reality answers `proposition`. Every holder of a forecast on it is
    /// scored; a live branch whose forecast was on the wrong side is closed
    /// with that score recorded, never deleted. Returns the ids closed.
    pub fn resolve(&mut self, proposition: &str, outcome: bool, at: Timestamp) -> Vec<String> {
        // Answered, so the question research was asked is closed; a later
        // disagreement on a proposition of the same name is a new question.
        self.open_research.remove(proposition);
        let truth = if outcome { 1.0 } else { 0.0 };
        let mut closed = Vec::new();
        for (id, node) in &mut self.nodes {
            // The forecast a resolved view was admitted as goes with it. It
            // was the only thing removing nothing: propositions carry the
            // cycle they were asked in (`<subject>:next-close-up@<cycle>`),
            // so every cycle added a forecast per member that no resolution
            // ever took out, and the committed fast brain's federation grew
            // without bound.
            node.forecasts.remove(proposition);
            let Some(view) = node.views.remove(proposition) else {
                continue;
            };
            let brier = (view.probability - truth).powi(2);
            node.briers.record(brier);
            let wrong_side = (view.probability - 0.5) * (truth - 0.5) < 0.0;
            if wrong_side && node.status == Status::Live && !node.lineage.parents.is_empty() {
                node.status = Status::Closed {
                    at,
                    proposition: proposition.to_string(),
                    score: brier,
                };
                closed.push(id.clone());
            }
        }
        for id in &closed {
            let score = self.nodes.get(id).and_then(|n| n.briers.last);
            self.journal.push(Event::Closed {
                id: id.clone(),
                at,
                score: score.unwrap_or(1.0),
            });
        }
        closed
    }

    pub fn calibration(&self, id: &str) -> Result<Calibration> {
        let node = self.node(id)?;
        let Some(score) = node.briers.mean() else {
            return Ok(Calibration::Unscored);
        };
        Ok(Calibration::Brier {
            score,
            resolved: node.briers.resolved,
            within_claim: score <= node.spec.calibration.max_brier,
        })
    }

    /// The distinct values live models take on each axis.
    pub fn spanned(&self) -> Spanned {
        let mut s = Spanned::default();
        for node in self.nodes.values().filter(|n| n.status == Status::Live) {
            let sc = &node.spec.scope;
            s.domains.insert(sc.domain.clone());
            s.regions.insert(sc.region.clone());
            s.horizons.insert(sc.horizon);
            s.abstractions.insert(sc.abstraction);
            s.hypotheses.insert(sc.hypothesis.clone());
            s.kinds.insert(sc.kind);
        }
        s
    }

    /// Live models that produced no state at or after `since`.
    pub fn silent_since(&self, since: Timestamp) -> Vec<String> {
        self.nodes
            .iter()
            .filter(|(_, n)| n.status == Status::Live)
            .filter(|(_, n)| n.last_state_at.is_none_or(|t| t < since))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Branch depth of each of `ids` and of every ancestor walked to reach
    /// it: zero for a root, one more than the deepest parent otherwise. Resolved by walking each node's parents
    /// with a memo, because the register is keyed by id and not by
    /// insertion order, and two nodes created at one instant (two branches
    /// of one root in the same cycle) have no order a sort could trust. A
    /// parent the register does not hold is read as a root rather than
    /// refused, because lineage is a description and not a gate.
    fn branch_depths(&self, ids: &[String]) -> BTreeMap<String, usize> {
        fn depth_of(
            nodes: &BTreeMap<String, Node>,
            id: &str,
            memo: &mut BTreeMap<String, usize>,
            walking: &mut BTreeSet<String>,
        ) -> usize {
            if let Some(d) = memo.get(id) {
                return *d;
            }
            // A parent that is unknown, or already on the walk (a cycle
            // the register never admits, guarded anyway), counts as a root.
            let Some(node) = nodes.get(id) else {
                return 0;
            };
            if !walking.insert(id.to_string()) {
                return 0;
            }
            let depth = node
                .lineage
                .parents
                .iter()
                .map(|p| depth_of(nodes, p, memo, walking) + 1)
                .max()
                .unwrap_or(0);
            walking.remove(id);
            memo.insert(id.to_string(), depth);
            depth
        }
        let mut memo = BTreeMap::new();
        let mut walking = BTreeSet::new();
        for id in ids {
            depth_of(&self.nodes, id, &mut memo, &mut walking);
        }
        memo
    }

    /// Compare every live, unexpired view on `proposition`.
    ///
    /// A model whose expiry is at or before `now` is excluded and the
    /// exclusion is journaled once as an expiry; renewing it brings it back.
    pub fn arbitrate(&mut self, proposition: &str, now: Timestamp) -> Result<Arbitration> {
        // Depths only for the members this arbitration can compare: live,
        // with a view on the proposition. Their ancestors are still walked
        // whatever their status, so a merge below a closed branch keeps its
        // depth. Every node ever registered was once walked here on every
        // arbitration, and closed branches are kept readable for good, so
        // the walk grew with the life of the process while the members it
        // served stayed bounded by `FEDERATION_MAX_LIVE_BRANCHES` and the
        // roster.
        let compared: Vec<String> = self
            .nodes
            .iter()
            .filter(|(_, node)| node.status == Status::Live && node.views.contains_key(proposition))
            .map(|(id, _)| id.clone())
            .collect();
        let depths = self.branch_depths(&compared);
        let mut expired = Vec::new();
        let mut views = Vec::new();
        for (id, node) in &mut self.nodes {
            if node.status != Status::Live {
                continue;
            }
            if now >= node.spec.expires_at {
                expired.push(id.clone());
                if !node.expiry_recorded {
                    node.expiry_recorded = true;
                    self.journal.push(Event::Expired {
                        id: id.clone(),
                        at: now,
                        expired_at: node.spec.expires_at,
                    });
                }
                continue;
            }
            let Some(a) = node.views.get(proposition) else {
                continue;
            };
            let performance = node.briers.mean().map(|mean| 1.0 - mean);
            views.push(ScoredView {
                model: id.clone(),
                probability: a.probability,
                evidence_fit: a.evidence_fit,
                predictive_performance: performance,
                causal_coherence: a.causal_coherence,
                uncertainty: a.uncertainty,
                composite: performance.map(|p| {
                    (a.evidence_fit + p + a.causal_coherence + (1.0 - a.uncertainty)) / 4.0
                }),
                lineage: ViewLineage {
                    parents: node.lineage.parents.clone(),
                    trigger: node.lineage.trigger.clone(),
                    depth: depths.get(id).copied().unwrap_or(0),
                },
            });
        }
        let (lo, hi) = views
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v.probability), hi.max(v.probability))
            });
        let spread = if views.is_empty() { 0.0 } else { hi - lo };
        let (decision, reason, arbitrated) = decide(proposition, &views, spread);
        let disagreement = Disagreement { views, spread };
        let record = self.journal_base + self.journal.len();
        self.journal.push(Event::Decided {
            proposition: proposition.to_string(),
            at: now,
            reason: reason.clone(),
            disagreement: disagreement.clone(),
        });
        // A material disagreement becomes a research task citing the record
        // just written, once per open proposition (WORLD-061). Raised on the
        // spread alone, whatever arbitration decided to do about it: a merge
        // behind a clear leader still left two models far apart, and that
        // is the thing worth looking into.
        let research = (spread >= MATERIAL_DISAGREEMENT_SPREAD
            && self.open_research.insert(proposition.to_string()))
        .then(|| ResearchTask {
            cites: record,
            proposition: proposition.to_string(),
            spread,
            models: disagreement.views.iter().map(|v| v.model.clone()).collect(),
            raised_at: now,
        });
        if let Some(task) = &research {
            self.journal.push(Event::ResearchRaised(task.clone()));
        }
        Ok(Arbitration {
            proposition: proposition.to_string(),
            at: now,
            decision,
            reason,
            disagreement,
            arbitrated_probability: arbitrated,
            expired,
            research,
        })
    }

    /// The §24.9 active-sensing request an arbitration's disagreement is
    /// worth issuing, or `None` where it is not (AMBIENT-10093).
    ///
    /// The value of information is the spread between the views times the
    /// exposure riding on the proposition: a disagreement of a tenth on a
    /// position of a million is worth a hundred thousand to settle, and the
    /// same disagreement on nothing held is worth nothing. Issued only for a
    /// material spread ([`MATERIAL_DISAGREEMENT_SPREAD`]) and a positive
    /// value, so a small conflict or an unheld proposition asks nobody for
    /// anything; the contract itself refuses a request with no budget, no
    /// source or a deadline at issue, which is the point of emitting the
    /// contract rather than a looser local record (CONTRACT-6111). The
    /// allowed sources are the disagreeing models' declared evidence
    /// lineages plus the stake's own, so the request can only draw on what
    /// the models already cite.
    pub fn information_request(
        &self,
        arbitration: &Arbitration,
        stake: &InformationStake,
    ) -> Result<Option<ActiveSensingRequest>> {
        let spread = arbitration.disagreement.spread;
        if spread < MATERIAL_DISAGREEMENT_SPREAD || !stake.exposure.is_positive() {
            return Ok(None);
        }
        // Statistic to money: the spread (a probability difference) scales
        // the exposure (account currency) into a value of information.
        let spread_dec = Decimal::from_f64(spread).ok_or_else(|| {
            Error::numeric(format!(
                "the spread on `{}` ({spread}) has no decimal form",
                arbitration.proposition
            ))
        })?;
        let share = Decimal::from_f64(f64::from(stake.budget_share_bp) / 10_000.0)
            .ok_or_else(|| Error::numeric("the budget share has no decimal form"))?;
        let (Some(value), Some(budget)) = (
            stake.exposure.checked_mul(spread_dec),
            stake
                .exposure
                .checked_mul(spread_dec)
                .and_then(|v| v.checked_mul(share)),
        ) else {
            return Err(Error::numeric(format!(
                "the value of information on `{}` overflows the account currency",
                arbitration.proposition
            )));
        };
        if !(value.is_positive() && budget.is_positive()) {
            return Ok(None);
        }
        let models: Vec<&str> = arbitration
            .disagreement
            .views
            .iter()
            .map(|v| v.model.as_str())
            .collect();
        let mut allowed: BTreeSet<String> = stake.extra_sources.iter().cloned().collect();
        for model in &models {
            if let Ok(node) = self.node(model) {
                allowed.extend(node.spec.evidence_lineage().iter().cloned());
            }
        }
        let request = ActiveSensingRequest::new(InformationRequestFields {
            schema_version: InformationRequestFields::SCHEMA_VERSION,
            request_id: format!(
                "ir:{}@{}",
                arbitration.proposition,
                arbitration.at.as_nanos()
            ),
            question: format!(
                "does `{}` hold? {} disagree by {spread:.3}: {}",
                arbitration.proposition,
                models.join(", "),
                arbitration.reason
            ),
            expected_information_value: value,
            issued_at: arbitration.at,
            deadline: stake.deadline,
            allowed_sources: allowed.into_iter().collect(),
            budget,
        })?;
        Ok(Some(request))
    }

    /// AGENCY-002: Apply an effect attribution to the federation. Updates the
    /// named world model and journals the update with citation to the
    /// attribution ID. The effect's mean and standard deviation are recorded as
    /// evidence the model can use; the identifiability marker tells whether the
    /// effect is causal or merely correlational. A merely correlational
    /// attribution is refused (ADR 0145), because the journal record drops
    /// the marker.
    ///
    /// Returns the position in the journal of the update record.
    pub fn update_from_attribution(
        &mut self,
        attribution: &EffectAttribution,
        at: Timestamp,
    ) -> Result<usize> {
        // Refuse what the contract refuses (blank ids, no observations, a
        // non-finite effect, identifiability outside [0, 1], no resulting
        // updates) rather than journal it: a record the contract would not
        // admit cannot be replayed into anything the platform trusts.
        attribution.validate()?;
        // An effect no experiment or named strategy identified is a
        // correlation, and `AttributionApplied` carries the effect's mean and
        // deviation but not the identification marker, so once journaled it
        // reads as evidence about the model. The refusal lives here, not in a
        // caller, so a future caller cannot reach the journal by forgetting a
        // check it held (ADR 0145 decision 2).
        if !attribution.identification.is_identified() {
            return Err(Error::invalid(format!(
                "attribution for goal `{}` is not identified, and an unidentified effect updates                  no world model (ADR 0145); identify it with an experiment or a named strategy                  first",
                attribution.goal_id
            )));
        }
        // And refuse an update to a model the federation does not hold live.
        // `model_id` is the goal id, so without this lookup an attribution
        // citing a model that never existed, or one already closed or merged,
        // was journalled as an update to it.
        self.live_node_mut(&attribution.goal_id)?;
        let attribution_id = format!(
            "attr-{}-{}-{}",
            attribution.goal_id, attribution.intervention_id, attribution.action_id
        );
        let update_kind = format!(
            "effect_mean_{:.2}_std_{:.2}",
            attribution.effect.mean, attribution.effect.std_dev
        );
        let record_pos = self.journal.len();
        self.journal.push(Event::AttributionApplied {
            attribution_id,
            model_id: attribution.goal_id.clone(),
            update_kind,
            at,
        });
        Ok(record_pos)
    }
}

fn decide(proposition: &str, views: &[ScoredView], spread: f64) -> (Decision, String, Option<f64>) {
    let ask = |models: Vec<String>, why: String| {
        (
            Decision::RequestMoreInformation(InformationRequest {
                proposition: proposition.to_string(),
                models,
            }),
            why,
            None,
        )
    };
    if views.len() < 2 {
        return ask(
            views.iter().map(|v| v.model.clone()).collect(),
            format!("{} live view(s); two are needed to compare", views.len()),
        );
    }
    let unscored: Vec<String> = views
        .iter()
        .filter(|v| v.composite.is_none())
        .map(|v| v.model.clone())
        .collect();
    if !unscored.is_empty() {
        return ask(
            unscored,
            "views cannot be weighed while a model has no resolved forecast".to_string(),
        );
    }
    let mean_uncertainty = views.iter().map(|v| v.uncertainty).sum::<f64>() / views.len() as f64;
    if mean_uncertainty >= ABSTAIN_UNCERTAINTY {
        return (
            Decision::Abstain,
            format!("mean uncertainty {mean_uncertainty:.2} is too high to say anything"),
            None,
        );
    }
    let mut scores: Vec<f64> = views.iter().filter_map(|v| v.composite).collect();
    scores.sort_by(|a, b| b.total_cmp(a));
    let margin = scores[0] - scores[1];
    let agree = spread <= AGREEMENT_SPREAD;
    if agree || margin >= CLEAR_LEADER_MARGIN {
        let total: f64 = scores.iter().sum();
        if total <= 0.0 {
            return (
                Decision::Abstain,
                "every composite score is zero; there is nothing to weight by".to_string(),
                None,
            );
        }
        let weighted = views
            .iter()
            .map(|v| v.probability * v.composite.unwrap_or(0.0))
            .sum::<f64>()
            / total;
        let why = if agree {
            format!("views agree within {spread:.3}")
        } else {
            format!("views diverge by {spread:.3} but the leader is ahead by {margin:.3}")
        };
        return (Decision::Merge, why, Some(weighted));
    }
    (
        Decision::Branch,
        format!(
            "views diverge by {spread:.3} and the top two are within {margin:.3}; keep both live"
        ),
        None,
    )
}

/// The decision arbitration reaches on `disagreement`, recomputed from the
/// recorded views alone.
///
/// What makes a journaled [`Arbitration`] replayable rather than merely
/// readable: the decision, its reason and the merged probability are a pure
/// function of the scored views the record carries, so a reader of the log
/// can recompute them and refuse a record whose decision does not follow
/// from its own views.
pub fn decide_on(
    proposition: &str,
    disagreement: &Disagreement,
) -> (Decision, String, Option<f64>) {
    decide(proposition, &disagreement.views, disagreement.spread)
}

/// Rebuild the lineage tree from a journal alone.
pub fn lineage_from_journal(journal: &[Event]) -> BTreeMap<String, Lineage> {
    let mut tree = BTreeMap::new();
    for e in journal {
        match e {
            Event::Declared { id, at } => {
                tree.insert(
                    id.clone(),
                    Lineage {
                        parents: Vec::new(),
                        trigger: None,
                        created_at: *at,
                    },
                );
            }
            Event::Branched { id, lineage } | Event::Merged { id, lineage } => {
                tree.insert(id.clone(), lineage.clone());
            }
            _ => {}
        }
    }
    tree
}

/// A member's view as lane H's §9.14 [`Forecast`] (R2.5).
///
/// A view is a probability that its proposition holds, so the distribution is
/// categorical over `holds`/`fails`. Its variance is the Bernoulli `p(1-p)`,
/// split by the member's own stated uncertainty: that share is epistemic (the
/// member's ignorance, worth buying data to reduce) and the rest aleatoric.
/// The member's evidence fit is the confidence that the regime it assumes is
/// in force — the one self-reported dimension about its premises — and its
/// calibration is its measured Brier once anything has resolved. The
/// forecast speaks to the member's declared horizon and expires one update
/// cadence after the view, when the member is due to restate it. The
/// expected impact is zero because nothing acts on a member view: the
/// federation is advisory, and an impact figure here would be a claim about
/// a position this crate cannot see.
fn view_forecast(spec: &WorldModelSpec, briers: BrierTally, a: &Assessment) -> Result<Forecast> {
    let bp = |x: f64| -> u32 {
        // Statistic to integer: a unit-interval fraction to basis points.
        // `assess` has already refused anything outside [0, 1].
        (x * 10_000.0).round() as u32
    };
    let holds = bp(a.probability);
    let variance = a.probability * (1.0 - a.probability);
    let decimal = |x: f64| {
        Decimal::from_f64(x).ok_or_else(|| {
            Error::numeric(format!(
                "`{}` states a figure with no decimal form",
                spec.id
            ))
        })
    };
    let calibration = match briers.mean() {
        None => ForecastCalibration::Uncalibrated,
        Some(mean) => ForecastCalibration::Measured {
            method: "brier".to_string(),
            score: decimal(mean)?,
            resolved: briers.resolved as u64,
            evaluated_at: a.at,
        },
    };
    Forecast::new(ForecastFields {
        schema_version: ForecastFields::SCHEMA_VERSION,
        forecast_id: format!("{}/{}/{}", spec.id, a.proposition, a.at.as_nanos()),
        model: spec.id.clone(),
        target: a.proposition.clone(),
        issued_at: a.at,
        horizon: spec.scope.horizon,
        distribution: OutcomeDistribution::Categorical {
            outcomes: vec![
                OutcomeMass {
                    outcome: "holds".to_string(),
                    probability_bp: holds,
                },
                OutcomeMass {
                    outcome: "fails".to_string(),
                    probability_bp: 10_000 - holds,
                },
            ],
        },
        uncertainty: UncertaintyDecomposition {
            epistemic: decimal(variance * a.uncertainty)?,
            aleatoric: decimal(variance * (1.0 - a.uncertainty))?,
        },
        tail: TailMass {
            side: TailSide::Above,
            threshold: decimal(0.5)?,
            probability_bp: holds,
        },
        models_consulted: 1,
        model_disagreement: Decimal::ZERO,
        regime_confidence_bp: Stated::Value(bp(a.evidence_fit)),
        expected_impact: Stated::Value(Decimal::ZERO),
        calibration,
        evidence_lineage: spec.evidence_lineage.clone(),
        expires_at: a.at.saturating_add(spec.update_cadence),
    })
}

#[cfg(test)]
mod tests {
    use super::BrierTally;

    /// The tally replaced a vector every reader re-summed. A reader that now
    /// got a different mean would move a member's performance in
    /// `arbitrate`, its calibration, and the calibration stamped on every
    /// forecast it states — silently, in the last bits, where no test of the
    /// federation's behaviour would notice. So the property held here is
    /// bit-for-bit equality with the old arithmetic after every score, not
    /// closeness.
    #[test]
    fn a_running_tally_gives_bit_for_bit_the_mean_the_whole_history_gave() {
        // Scores spread over the whole unit interval, exact zeros and ones
        // included, from a fixed linear congruential sequence.
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut scores: Vec<f64> = vec![0.0, 1.0, 0.25];
        for _ in 0..5_000 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            scores.push((state >> 11) as f64 / (1u64 << 53) as f64);
        }
        scores.push(0.0);

        let mut tally = BrierTally::new();
        assert_eq!(
            tally.mean(),
            None,
            "a tally with nothing resolved has no mean"
        );
        assert_eq!(tally.last, None);
        let mut history: Vec<f64> = Vec::new();
        for score in scores {
            tally.record(score);
            history.push(score);
            let whole = history.iter().sum::<f64>() / history.len() as f64;
            let running = tally.mean().expect("a tally with a score has a mean");
            assert_eq!(
                running.to_bits(),
                whole.to_bits(),
                "after {} scores the running mean {running} differs from the whole history's {whole}",
                history.len()
            );
            assert_eq!(tally.resolved, history.len());
            assert_eq!(tally.last, history.last().copied());
        }
    }
}
