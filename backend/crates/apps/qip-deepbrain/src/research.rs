//! The deep brain's research loop: the expansion engine, the ambient mesh and
//! value-of-information sensing, run between cycles over what the platform
//! recorded (EXPAND-011/025/046..051/063..069, REASON-3061/3062,
//! WORLD-3075, AMBIENT-3104/7200).
//!
//! # Why this exists
//!
//! Each piece was built and tested as a library and none had a caller. The
//! curriculum ranked candidates nobody produced; `anomaly_to_observation`
//! mapped anomalies nobody detected here; the `AttentionRouter` routed
//! signals nothing emitted; `InfoRequest` priced acquisitions nothing
//! launched. A control with no caller reads as a capability and is not one,
//! which is the failure this file closes for all four at once, because they
//! are one loop: a detection is an ambient signal, the router decides what
//! wakes, what wakes becomes research, and research that needs evidence asks
//! what the cheapest discriminating observation is worth.
//!
//! # What it may not do
//!
//! Nothing here acts on a book. It reads `&Platform` — never `&mut` — so it
//! cannot place, size, or cancel anything, and every output the mesh
//! produces is an [`Advisory`]: there is no `PromotionCase` constructed in
//! this file, so nothing here can reach [`qip_contracts::ambient::promote`].
//! A queued research item is a record; a "launched" information request is a
//! record that the next sweep re-reads, or a record that an acquisition is
//! owed.
//!
//! # What runs here since 2026-10-11 (lane R2-DEEP)
//!
//! * **Evidence.** The world fabric the connectors now feed
//!   (`Platform::absorb_evidence`) is scanned for poisoning every sweep; a
//!   finding is raised as a data gap naming the sources, so a poisoned feed
//!   becomes research into replacing it (R12-EVID-2039).
//! * **Curiosity.** Information requests are no longer launched one by one
//!   as their gaps wake: every candidate a sweep produces is ordered by
//!   `rank_acquisitions` — §9.10's product — and launched in that order
//!   within the sweep's acquisition budget; the rest are halted as
//!   outranked (R12-AMBIENT-3106).
//! * **The compute market.** Every open research item bids for the next
//!   unit of CPU, GPU, TPU or QPU; the Meta-Intelligence market grants by
//!   marginal value, the desk starts only what was granted, what each
//!   granted unit realised is measured the next sweep, and work that stops
//!   yielding is retired (R12-AMBIENT-7202, 3110..3114).
//! * **Research carried out.** A granted, started item's acquisition is
//!   carried out research-only, and a fill-bias campaign is run across the
//!   four environments, evaluated on nine criteria and concluded through
//!   the desk — promoted or its null recorded (R12-EXPAND-6025, 6049..6051).
//! * **The Cognitive Compiler.** A promoted fill-bias capability is
//!   formalised as a `SymbolicDerivation` and distilled into a bounded
//!   `ReflexPackage` (R12-REASON-7203, 3115). It is signed and published
//!   only through an installed `PackageSigner` (ADR 0110); without one it is
//!   held unsigned and, where a package store is configured, written as an
//!   unsigned [`ReflexPackageDraft`] in [`REFLEX_PACKAGE_DRAFTS_NAMESPACE`] for the
//!   two-person `model-pack` publish to sign (ADR 0131, ADR 0535). The
//!   deployed deep brain installs no signer: it never holds that key.

use qip_agents::finding::AgentFinding;
use qip_agents::registries::{CapabilityRegistry, OntologyRegistry};
use qip_contracts::ambient::{
    AcquisitionCriteria, AcquisitionKind, Advisory, AmbientSignal, AttentionEvent, AttentionRouter,
    AuthorityBoundary, ComputeResourceType, Detection, Disposition, InfoRequest, ModelReputation,
    Pathway, ProducerQuarantine, RoutingPolicy, SignalClass, Trigger, rank_acquisitions,
};
use qip_contracts::control::ComputePlan;
use qip_contracts::expansion::{
    CapabilityEntry, GapClass, OntologyPatch, OntologyTypeFamily, OntologyTypeSpec,
    SyntheticEpisode, SyntheticGenerator,
};
use qip_contracts::reflex_package::ReflexPackageDraft;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, Timestamp};
use qip_expansion::campaigns::{self, TickCampaign, TickCampaignDetector, TickCampaignTrigger};
use qip_expansion::curriculum::{Budget, State, TaskKind};
use qip_expansion::desk::{
    Admission, DeskConfig, ExpansionDesk, SweepReport, declared_cost, task_kind,
};
use qip_expansion::detectors::{
    ContestedKey, Decline, PersistenceTracker, Reading, Refusal, Residual, anomaly_clusters,
    causal_driver_universe, contested_evidence, contradictions, coverage, cross_domain_links,
    failed_sagas, incompetent_specialists, low_confidence, missing_causal_links, model_drift,
    model_error_rate, reconciliation_breaks, refusal_clusters, repeated_vetoes_priced,
    split_by_wanting, theory_contradictions, unexplained_anomalies, unexplained_residuals_priced,
    world_state_expired,
};
use qip_expansion::executor::{
    AcquisitionOutcome, AcquisitionRecord, CampaignPolicy, CampaignResult, FillResidual, acquire,
    fill_venue, run_fill_bias_campaign,
};
use qip_expansion::gap::{GapTrigger, Observation, RaisedGap, Wanting, raise};
use qip_expansion::meta::{
    DomainResidual, MarginalValue, MetaIntelligence, MetaPolicy, ReputationKey, WorkBid, WorkKind,
    resource_str,
};
use qip_expansion::plan::AcquisitionAction;
use qip_investment_agents::coverage::{AmbientScope, ambient_covered_by};
use qip_kernel::Platform;
use qip_kernel::evidence_intake::{PoisoningClass, PoisoningFinding, PoisoningThresholds};
use qip_kernel::exploration::{MAXIMUM_OPEN_UNKNOWNS, ProbeKind};
use qip_kernel::federation_stage::{self, Resolution};
use qip_observability::metrics::{Metrics, labels, names};
use qip_opportunity_engine::detector::{DetectionContext, DetectorRegistry};
use qip_opportunity_engine::precursor::{self, Precursor, PrecursorConfig, PrecursorScanner};
use qip_reasoning_engine::compiler::{
    CognitiveCompiler, Compiled, CompilerBounds, Condition, Discovery, Finding as Established,
    PackageSigner, ReflexRule, SignedReflexPackage, Verification,
};
use qip_risk::limits::LimitCheck;
use qip_simulation_engine::scenario::{FactorShock, Scenario};
use qip_storage::BlobStore;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use crate::now::NowEstimator;

/// Prices per subject the anomaly sweep reads. The detectors look at recent
/// windows; handing them a whole session's history costs a copy per cycle
/// and buys nothing.
pub const SWEEP_PRICES: usize = 256;
/// The kernel's feature-store prefix for a numeric reference-data field
/// (`Platform::observe`, `SensedRecord::ReferenceData`).
const REFERENCE_FEATURE_PREFIX: &str = "reference/";
/// Resolved predictions before a hit rate is read as a finding.
pub const MIN_EVALUATED: usize = 20;
/// The hit rate below which a class or agent is a gap: worse than a coin.
pub const HIT_RATE_FLOOR: f64 = 0.5;
/// Regretted declines at one gate before it is a learning objective.
pub const MIN_REGRETS: usize = 3;
/// Refusals of one constraint at one venue before it is an execution gap.
pub const MIN_REFUSALS: usize = 3;
/// Mean fill miss, in basis points, past which a venue's twin is a gap and
/// past which one fill opens a tick-replay campaign.
pub const RESIDUAL_BPS: f64 = 25.0;
/// Subjects sharing a symptom before it is surfaced as an unknown-unknown.
pub const CLUSTER_SUBJECTS: usize = 3;
/// Consecutive sweeps a subject's discrepancy must persist.
pub const PERSIST_SWEEPS: u32 = 3;
/// Resolved propositions a belief-discrepancy run keeps to cite: the newest,
/// because a run that lasts is one question and its evidence is bounded.
const BELIEF_RUN_CITATIONS: usize = 16;

/// The subject a federation proposition is about: the proposition without
/// its trailing `@<cycle>`, so the question asked afresh each cycle is one
/// subject and not one per cycle (ADR 0346).
pub fn proposition_subject(proposition: &str) -> &str {
    match proposition.rsplit_once('@') {
        Some((head, cycle)) if !cycle.is_empty() && cycle.bytes().all(|b| b.is_ascii_digit()) => {
            head
        }
        _ => proposition,
    }
}

/// The federation's side on one resolution (ADR 0346): `Some(true)` when the
/// resolution went against the arbitrated probability — above one half and
/// it resolved false, or below and it resolved true — `Some(false)` when it
/// went the federation's way, and `None` when no number was merged or the
/// number was exactly one half, because a forecast that took no side says
/// nothing about whether the federation is wrong.
pub fn resolved_against(resolution: &Resolution) -> Option<bool> {
    let p = resolution
        .ensemble
        .filter(|p| p.is_finite() && p.total_cmp(&0.5).is_ne())?;
    Some((p > 0.5) != resolution.outcome)
}

/// The cycle a federation proposition was asked in, from its `@<cycle>`.
fn proposition_cycle(proposition: &str) -> Option<u64> {
    proposition
        .rsplit_once('@')
        .and_then(|(_, cycle)| cycle.parse::<u64>().ok())
}

/// Live belief-discrepancy runs the watch holds at most. A run is one
/// federation subject whose latest sided resolution went against it; the
/// subjects are the NOW brain's own propositions, so this is the same guard
/// as [`MAX_WORLD_STATE_PARTITIONS`] against a log naming more than the
/// brain could hold, and the run read longest ago is the one let go.
pub const MAX_BELIEF_RUNS: usize = MAX_WORLD_STATE_PARTITIONS;

/// One subject's standing run of resolutions against the federation.
#[derive(Debug, Clone)]
struct BeliefRun {
    /// Counts the run's resolutions, not sweeps: it is shown the subject
    /// once per resolution against the federation, so it raises once, on
    /// the [`PERSIST_SWEEPS`]-th consecutive one, and never again in the run.
    tracker: PersistenceTracker,
    /// The run's propositions, newest [`BELIEF_RUN_CITATIONS`] kept.
    cited: Vec<String>,
    /// Log position of the review that last extended the run.
    last_review: usize,
}

/// The price/belief discrepancy detector (ADR 0346, R12-EXPAND-6067): a
/// second [`PersistenceTracker`] per subject, fed from the federation's
/// resolutions rather than from the price detectors.
///
/// Persistence is counted in **resolutions**, as the owner's ruling names
/// it: the federation's arbitrated probability landing on the wrong side of
/// what the market then did, for the same subject, on [`PERSIST_SWEEPS`]
/// consecutive resolutions. It was counted in sweeps until 2026-11-23, so
/// three resolutions read in one sweep counted once and a subject the
/// federation resolves less often than the deep brain sweeps never persisted
/// at all — a sweep with no resolution of the subject reset it. Now a sweep
/// that resolves nothing about a subject leaves its run where it stands, and
/// only a resolution on the federation's side ends it.
///
/// Resolutions are read in log order and, inside one review, by the
/// proposition's `@<cycle>`: a review lists its resolutions in proposition
/// order, so `x@10` comes before `x@9`, and reading that order would let the
/// older question decide. Log order and not the cycle across reviews,
/// because a restarted platform numbers its cycles from one again over the
/// same journal. The raised item moves nothing: it asks a specialist whether
/// the federation is wrong about that subject.
#[derive(Debug, Clone)]
pub struct BeliefWatch {
    /// How many reviews, in log order, have already been read. A count and
    /// not a cycle number, for the same restart.
    seen: usize,
    runs: BTreeMap<String, BeliefRun>,
}

impl BeliefWatch {
    pub fn new() -> Result<Self> {
        // Refused here, not on the first resolution: a persistence of one
        // resolution is a detection.
        PersistenceTracker::new(PERSIST_SWEEPS)?;
        Ok(Self {
            seen: 0,
            runs: BTreeMap::new(),
        })
    }

    /// One sweep over every review the log holds, oldest first, as each
    /// review's resolutions: those past the count already read are new. A
    /// review the replay refused is passed as no resolutions, in its own
    /// position, so the count still moves past it.
    pub fn feed(&mut self, reviews: &[&[Resolution]]) -> Vec<Observation> {
        let base = self.seen;
        let mut fresh: Vec<(usize, Option<u64>, &Resolution)> = reviews
            .get(base..)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .flat_map(|(offset, resolved)| {
                resolved.iter().map(move |resolution| {
                    (
                        base + offset,
                        proposition_cycle(&resolution.proposition),
                        resolution,
                    )
                })
            })
            .collect();
        // Stable, so resolutions of one cycle keep the order they were given.
        fresh.sort_by_key(|(review, cycle, _)| (*review, *cycle));
        self.seen = self.seen.max(reviews.len());
        let mut raised = Vec::new();
        for (review, _, resolution) in fresh {
            let Some(against) = resolved_against(resolution) else {
                continue;
            };
            let subject = proposition_subject(&resolution.proposition).to_string();
            if !against {
                self.runs.remove(&subject);
                continue;
            }
            if !self.runs.contains_key(&subject) {
                let Ok(tracker) = PersistenceTracker::new(PERSIST_SWEEPS) else {
                    continue;
                };
                self.runs.insert(
                    subject.clone(),
                    BeliefRun {
                        tracker,
                        cited: Vec::new(),
                        last_review: review,
                    },
                );
            }
            let Some(run) = self.runs.get_mut(&subject) else {
                continue;
            };
            run.last_review = review;
            run.cited.push(resolution.proposition.clone());
            let excess = run.cited.len().saturating_sub(BELIEF_RUN_CITATIONS);
            run.cited.drain(..excess);
            let shown = BTreeSet::from([subject.clone()]);
            for mut observation in run.tracker.observe(&shown) {
                observation.observation = format!(
                    "the federation's forecast on `{subject}` was resolved against on \
                     {PERSIST_SWEEPS} consecutive resolutions"
                );
                observation.evidence = ["belief-discrepancy".to_string()]
                    .into_iter()
                    .chain(observation.evidence)
                    .chain(
                        run.cited
                            .iter()
                            .map(|proposition| format!("resolved:{proposition}")),
                    )
                    .collect();
                raised.push(observation);
            }
            while self.runs.len() > MAX_BELIEF_RUNS {
                let Some(oldest) = self
                    .runs
                    .iter()
                    .min_by_key(|(_, run)| run.last_review)
                    .map(|(subject, _)| subject.clone())
                else {
                    break;
                };
                self.runs.remove(&oldest);
            }
        }
        raised
    }

    /// Subjects in a run against the federation; at most [`MAX_BELIEF_RUNS`].
    pub fn tracked(&self) -> usize {
        self.runs.len()
    }

    /// Reviews read so far, in log order, refused ones included.
    pub fn read(&self) -> usize {
        self.seen
    }
}
/// Hosted-model replies counted before their error rate is judged, and the
/// share refused or malformed past which one surprise is raised. One in five
/// is far above a provider's ordinary failure rate and below the point where
/// the templates are doing most of the narrating unnoticed.
pub const MODEL_REPLIES_MIN: u64 = 20;
pub const MODEL_ERROR_RATE: f64 = 0.2;
/// Share of an asset class's instruments that must have history.
pub const COVERAGE_FLOOR: f64 = 0.5;
/// Lowest net value, in basis points, an information request may launch at.
pub const MIN_VIABLE_BP: u32 = 1_000;
/// The urgency a request with its whole window still ahead is ranked at,
/// in basis points: half scale (R12-AMBIENT-3106).
///
/// Urgency is derived from the gap's deadline by [`urgency_bp`] — the share
/// of the signal's window already consumed when the request is admitted,
/// rising to the full scale at the deadline — so two gaps equal in every
/// other factor rank the nearer deadline first. The rank is §9.10's product
/// (`net_value_bp`), so the fresh end of that scale cannot be zero: this
/// loop once stated urgency as `0` under an additive rank, and when the rank
/// became the product that same `0` scored every request at nothing, so no
/// gap — however significant — could launch one. Half scale is the honest
/// floor rather than the full scale this constant replaced: a request whose
/// window has only begun is not without urgency, because the window is the
/// signal's time to live and evidence that arrives after it answers a
/// question nobody is still asking; but it is less urgent than the same
/// request a sweep before its deadline, and the full-scale constant made the
/// two read alike.
pub const URGENCY_FLOOR_BP: u32 = qip_contracts::ambient::MAX_SEVERITY_BP / 2;

/// The urgency of acquiring evidence for a decision due at `deadline`, read
/// at `now` over a window of `horizon`: [`URGENCY_FLOOR_BP`] with the whole
/// window ahead, the full scale at (or past) the deadline, linear between.
/// A zero or absent horizon is a decision already due.
pub fn urgency_bp(now: Timestamp, deadline: Timestamp, horizon: Duration) -> u32 {
    let scale = qip_contracts::ambient::MAX_SEVERITY_BP;
    let window = horizon.as_millis();
    if window <= 0 || deadline <= now {
        return scale;
    }
    let remaining = deadline.since(now).as_millis().clamp(0, window);
    // Statistic to integer basis points: the consumed share of the window,
    // mapped onto [floor, scale]; both ends are reached exactly.
    let consumed = (window - remaining) as f64 / window as f64;
    let span = f64::from(scale - URGENCY_FLOOR_BP);
    URGENCY_FLOOR_BP + (consumed * span).round() as u32
}
/// World-model partitions whose latest state the research loop keeps for
/// expiry (ADR 0227). The partitions are the NOW brain's own, so the bound is
/// a guard against a log that names more than the brain could hold.
pub const MAX_WORLD_STATE_PARTITIONS: usize = 4_096;
/// The cost of the cheapest discriminating observation the loop has: reading
/// the next sweep's prices again. Basis points of the decision's value.
pub const RESWEEP_COST_BP: u32 = 500;
/// Advisories and information requests kept for the cycle line.
pub const RETAINED: usize = 64;
/// What one sweep may spend on information acquisitions, in basis points of
/// decision value, unless `QIP_DEEPBRAIN_RESEARCH_ACQUISITION_BP` says
/// otherwise: two acquisitions at the full decision's value.
pub const ACQUISITION_BUDGET_BP: u32 = 20_000;
/// The blob namespace signed reflex packages are published under.
pub const REFLEX_PACKAGES_NAMESPACE: &str = qip_storage::classes::REFLEX_PACKAGES_NAMESPACE;
/// The blob namespace unsigned drafts are written to (ADR 0535). Its own
/// store, not a prefix inside [`REFLEX_PACKAGES_NAMESPACE`]: anything that
/// lists the published packages — a loader, an exit gate — never sees a
/// draft, which a prefix inside the same store could not promise.
pub const REFLEX_PACKAGE_DRAFTS_NAMESPACE: &str =
    qip_storage::classes::REFLEX_PACKAGE_DRAFTS_NAMESPACE;

/// Research acquisitions carried out, by `action` (the nine
/// `AcquisitionAction` names) and `outcome` (`gathered`, `not_executable`).
pub const RESEARCH_ACQUISITIONS: &str = "qip_research_acquisitions_total";
/// Research campaigns judged, by `outcome` (`promoted`, `null_recorded`,
/// `refused`, `waiting`, and ADR 0142 d5's `installed` and `withdrawn`).
pub const EXPANSION_CAMPAIGNS: &str = "qip_expansion_campaigns_total";
/// Compute units the market granted, by `resource`.
pub const META_UNITS_GRANTED: &str = "qip_meta_units_granted_total";
/// Bids the market declined, by `reason` (`Decline::as_str`).
pub const META_BIDS_DECLINED: &str = "qip_meta_bids_declined_total";
/// Work the market retired as persistently unproductive.
pub const META_WORK_RETIRED: &str = "qip_meta_work_retired_total";
/// The latest realised marginal value per unit, in basis points, by `kind`.
pub const META_MARGINAL_VALUE: &str = "qip_meta_marginal_value_bp";
/// Specialist populations proposed for an economically meaningful residual.
pub const META_SPECIALISTS_PROPOSED: &str = "qip_meta_specialists_proposed_total";
/// Reflex packages, by `outcome` (`held_unsigned`, `signed`, `published`,
/// `refused`).
pub const REFLEX_PACKAGES: &str = "qip_reflex_packages_total";

/// The severity a poisoning finding is raised at, by class: stated, since
/// the detector reports a pattern and not a magnitude. Spoofing — a source
/// whose own signals contradict its identity — is the least ambiguous.
pub const fn poisoning_severity(class: PoisoningClass) -> f64 {
    match class {
        PoisoningClass::Spoofing => 1.0,
        PoisoningClass::SourcePoisoning => 0.9,
        PoisoningClass::CoordinatedManipulation => 0.8,
        PoisoningClass::SyntheticContent => 0.7,
        PoisoningClass::Spam => 0.5,
    }
}

/// One fill the twin scored, as the research loop reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct FillObservation {
    pub venue: String,
    pub object_id: String,
    pub filled_at: qip_core::Timestamp,
    pub trade_error_bps: Option<f64>,
}

/// One paper fill's slippage against its arrival price.
#[derive(Clone, Debug, PartialEq)]
pub struct SlippageObservation {
    pub venue: String,
    pub object_id: String,
    pub slippage_bps: f64,
}

/// The lane a promoted research result was given (ADR 0149 decision 6,
/// R12-EXPAND-6052), read from its compiled form and from nothing else: no
/// latency-budget field decides it. Until this the round counted a refused
/// compile as `packages["refused"]` and kept no record of which promoted
/// question had gone where, so "this result is reflex-eligible" was a fact
/// nobody could read back for a question.
///
/// Only [`PromotionLane::Reflex`] names a package. A research-lane record
/// has nowhere to carry one, so a result the compiler refused cannot be
/// recorded as having produced a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromotionLane {
    /// The discovery compiled inside `MAX_RULES`, `MAX_CONDITIONS` and
    /// `MAX_ADJUSTMENT_BPS`. The package stays unsigned until the
    /// two-person publish signs it (R12-REASON-7203).
    Reflex { package_id: String },
    /// The compiler refused it; it stays research, with the refusal.
    Research { refusal: String },
}

/// A compiled reflex package and, if a signer was installed, its signed form.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledReflex {
    pub question: String,
    pub compiled: Compiled,
    pub signed: Option<SignedReflexPackage>,
}

/// What the market granted a work item last sweep, awaiting its outcome.
#[derive(Clone, Debug, PartialEq)]
struct Granted {
    kind: WorkKind,
    units: u32,
    expected_bp: f64,
    domain: String,
    /// The reputation cell the grant was bid under (R12-AMBIENT-3111): the
    /// question's horizon bucket and the regime the platform classified at
    /// the grant, so the window's outcome is recorded against the cell it
    /// was promised in and not a pooled one.
    horizon: String,
    regime: String,
    /// The uncertainty the granted question carried at the grant, so the
    /// next sweep measures what the window reduced rather than what it
    /// counted (R12-AMBIENT-10189).
    uncertainty: Uncertainty,
}

/// The uncertainty a research question carries, as the market reads it at
/// a grant and again at the window's end. `None` inside either arm is a
/// figure the platform could not form — too few residuals, no calibration
/// for the class — and is kept as such, never read as zero.
#[derive(Clone, Debug, PartialEq)]
enum Uncertainty {
    /// A fill-bias item: the standard error of the twin's bias estimate at
    /// the venue, over every scored residual there.
    FillBias { standard_error: Option<f64> },
    /// Any other item: the calibration hit rate of the belief class the
    /// question is filed under.
    Calibration { hit_rate: Option<f64> },
}

impl Uncertainty {
    /// The share of `before`'s uncertainty this reading removed, in
    /// `[0, 1]`. A figure that could not be formed on one side is no
    /// reduction, except the one honest case of a fill estimate that went
    /// from unmeasurable to measured, which is the whole of the uncertainty
    /// it started with.
    #[cfg(test)]
    fn reduction_from(&self, before: &Self) -> f64 {
        self.measured_reduction(before).unwrap_or(0.0)
    }

    /// [`Self::reduction_from`] where both readings could be formed, and
    /// `None` where one could not: a purchase that measurably bought nothing
    /// is `Some(0.0)` and one that could not be measured is `None`, which
    /// the information request tells apart (ADR 0158 decision 11).
    fn measured_reduction(&self, before: &Self) -> Option<f64> {
        match (before, self) {
            (
                Self::FillBias {
                    standard_error: Some(b),
                },
                Self::FillBias {
                    standard_error: Some(a),
                },
            ) if *b > 0.0 && b.is_finite() && a.is_finite() => Some(((b - a) / b).clamp(0.0, 1.0)),
            (
                Self::FillBias {
                    standard_error: None,
                },
                Self::FillBias {
                    standard_error: Some(a),
                },
            ) if a.is_finite() => Some(1.0),
            (Self::Calibration { hit_rate: Some(b) }, Self::Calibration { hit_rate: Some(a) })
                if *b < 1.0 && b.is_finite() && a.is_finite() =>
            {
                Some(((a - b) / (1.0 - b)).clamp(0.0, 1.0))
            }
            _ => None,
        }
    }
}

/// The standard error of the mean of `values`: the uncertainty of a bias
/// estimate made from them. `None` below two values, where no spread exists
/// to estimate from.
fn standard_error(values: impl Iterator<Item = f64>) -> Option<f64> {
    let values: Vec<f64> = values.filter(|v| v.is_finite()).collect();
    let n = values.len();
    if n < 2 {
        return None;
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);
    Some((variance / n as f64).sqrt())
}

/// The horizon bucket a question is filed under in the reputation book
/// (R12-AMBIENT-3111): the window left to its deadline when it was
/// admitted, in the coarse bands a research desk plans in.
pub fn horizon_bucket(remaining: Duration) -> &'static str {
    if remaining <= Duration::from_hours(1) {
        "hour"
    } else if remaining <= Duration::from_days(1) {
        "day"
    } else if remaining <= Duration::from_days(7) {
        "week"
    } else {
        "beyond_week"
    }
}

/// How the loop is configured. Read in `main.rs`; nothing here reads the
/// environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchConfig {
    /// Sweep every this many cycles. Zero disables the loop.
    pub every_cycles: u64,
    /// The jurisdiction research is filed under; admission refuses it unless
    /// the discovery desk's eligible set contains it.
    pub jurisdiction: String,
    /// Compute units one sweep may start research within.
    pub compute_per_sweep: Decimal,
    /// How long an ambient signal and an information request stay live.
    pub signal_ttl: Duration,
    /// What one sweep may spend on information acquisitions, in basis points.
    pub acquisition_budget_bp: u32,
    /// QPU units one sweep's market may grant. Zero by default: quantum
    /// research is off until somebody budgets it, and every grant it does
    /// make charges its classical baseline to the CPU budget (ADR 0006).
    pub qpu_per_sweep: Decimal,
    /// The most compute units each research agent — the reputation cell
    /// its bids are weighted by — may be charged in one market round,
    /// across every resource (R12-AMBIENT-9034). Empty by default: an agent
    /// the map does not name is bounded by the resource budgets alone.
    pub agent_budgets: BTreeMap<ReputationKey, Decimal>,
    /// Whether the sweep reads the DECIDE stage's pre-positioning plan and
    /// raises a capital-preparation signal per recommended movement
    /// (R12-AMBIENT-3072). On by default; a sweep with it off raises none.
    pub capital_sentinel: bool,
    /// Whether the sweep reads the platform's own measure of what it does
    /// not know ([`Platform::unknowns`]) and raises a research-task signal
    /// for the subjects an answer is worth most on (R12-AMBIENT-3073). On
    /// by default; [`CURIOSITY_SENTINEL_VARIABLE`] set to `off` turns it
    /// off, and a sweep with it off reads nothing and raises none.
    pub curiosity_sentinel: bool,
    /// Whether the sweep reads the forecast lattice's misses — resolutions
    /// whose outcome fell outside the interval the lattice held at that
    /// horizon — and raises one assumption signal per material miss
    /// (R12-AMBIENT-3066). On by default; [`FORECAST_SENTINEL_VARIABLE`]
    /// set to `off` turns it off, and a sweep with it off raises none.
    pub forecast_sentinel: bool,
    /// Whether the sweep runs the opportunity sentinels (R12-AMBIENT-3069,
    /// ADR 0434): sub-threshold detector statistics rising toward a
    /// dislocation become research-task signals before the anomaly fires.
    /// On by default; with it off the sweep scores nothing and raises no
    /// precursor. Set by [`OPPORTUNITY_SENTINEL_VARIABLE`].
    pub opportunity_sentinel: bool,
    /// How far ahead the sentinel asks the planner to look. A day by
    /// default, the horizon DECIDE plans over, so the two read one plan: a
    /// horizon shorter than a venue's settlement refuses every lane as
    /// settling too late, and the sentinel then reports nothing to move.
    pub capital_horizon: Duration,
    /// Specialist activations the attention router admits per hour; past
    /// it a material signal is held and drained by severity × economic
    /// value when the window rolls (R12-AMBIENT-7202). Default 256, far
    /// above what a sweep raises today, so the budget binds only in a
    /// storm, which is when it is meant to.
    pub attention_budget_per_hour: u32,
    /// Held signals the router keeps; the least valuable is dropped past
    /// it. Default 256.
    pub attention_held_capacity: usize,
    /// Whether the sweep runs the always-on ambient models — the one-step
    /// forecast, the path simulation and the weak-signal scan
    /// (`ambient_models.rs`, R12-AMBIENT-1180, ADR 0478) — each raising its
    /// signals under a scheduled trigger that names it. On by default; set by
    /// [`AMBIENT_MODELS_VARIABLE`]. With it off the sweep runs none and
    /// [`ResearchRound::ambient_models`] is `None`, not an empty report.
    pub ambient_models: bool,
    /// How many signals a producer must have raised before the attention
    /// router judges it by its record (R12-RES-7107). Default 100: more than
    /// the sweeps one signal's life spans at the shortest cadence a
    /// deployment states, so a detector re-asserting one standing
    /// deviation is judged on more than that deviation's own repeats.
    /// Provisional, stated under the owner's 2026-11-23 instruction.
    pub producer_quarantine_min_signals: u32,
    /// The reputation, in basis points of signals that were neither repeats
    /// of a live signal nor shed, below which the router quarantines a
    /// producer (R12-RES-7107). Default 100 (1%): below the share a standing
    /// deviation re-raised every sweep keeps at a five-minute cadence and a
    /// one-hour signal life, so only a producer whose attention is almost
    /// all repeats or shed is stopped. Advisory routing, not a risk limit;
    /// provisional, stated under the owner's 2026-11-23 instruction.
    pub producer_quarantine_floor_bp: u32,
}

/// The variable switching the always-on ambient models: `on` or `off`, on
/// when unset. Anything else is refused at start-up.
pub const AMBIENT_MODELS_VARIABLE: &str = "QIP_DEEPBRAIN_AMBIENT_MODELS";

/// The variable switching the forecast sentinel (R12-AMBIENT-3066): `on` or
/// `off`, on when unset. Anything else is refused at start-up, because a
/// typo that silently left the sentinel on (or off) is a switch nobody holds.
pub const FORECAST_SENTINEL_VARIABLE: &str = "QIP_DEEPBRAIN_FORECAST_SENTINEL";
/// The variable switching the curiosity sentinel (R12-AMBIENT-3073): `on`
/// or `off`, on when unset. Until it existed the switch was a struct field
/// only a test could write, so no deployed binary could show that turning
/// the sentinel off removes its signals.
pub const CURIOSITY_SENTINEL_VARIABLE: &str = "QIP_DEEPBRAIN_CURIOSITY_SENTINEL";
/// The variable switching the opportunity sentinels: `on` or `off`.
pub const OPPORTUNITY_SENTINEL_VARIABLE: &str = "QIP_DEEPBRAIN_OPPORTUNITY_SENTINEL";

/// The variable naming the attention router's hourly activation budget.
pub const ATTENTION_BUDGET_VARIABLE: &str = "QIP_DEEPBRAIN_ATTENTION_BUDGET_PER_HOUR";

/// The variable naming per-agent compute budgets:
/// `domain/horizon/regime=units`, comma-separated.
pub const AGENT_BUDGETS_VARIABLE: &str = "QIP_DEEPBRAIN_RESEARCH_AGENT_BUDGETS";

/// Parse [`AGENT_BUDGETS_VARIABLE`]. Every entry needs all three key parts
/// and a non-negative number of units; a malformed entry or a key named
/// twice is refused rather than skipped, because an agent whose bound was
/// silently dropped is an agent bounded by nothing.
pub fn parse_agent_budgets(raw: &str) -> Result<BTreeMap<ReputationKey, Decimal>> {
    let mut out = BTreeMap::new();
    for entry in raw.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let refuse = || {
            Error::invalid(format!(
                "{AGENT_BUDGETS_VARIABLE} entry {entry:?} is not domain/horizon/regime=units with \
                 non-negative units"
            ))
        };
        let (key, units) = entry.split_once('=').ok_or_else(refuse)?;
        // The regime is the last part and may itself hold a `/` — the
        // platform's regime key is `market/volatility`.
        let parts: Vec<&str> = key.splitn(3, '/').collect();
        let [domain, horizon, regime] = parts.as_slice() else {
            return Err(refuse());
        };
        let units = Decimal::parse(units.trim())
            .filter(|d| !d.is_negative())
            .ok_or_else(refuse)?;
        let key = ReputationKey::new(domain, horizon, regime)?;
        if out.insert(key, units).is_some() {
            return Err(Error::invalid(format!(
                "{AGENT_BUDGETS_VARIABLE} names {domain}/{horizon}/{regime} twice; state one budget"
            )));
        }
    }
    Ok(out)
}

impl Default for ResearchConfig {
    fn default() -> Self {
        Self {
            every_cycles: 1,
            jurisdiction: "US".to_string(),
            compute_per_sweep: Decimal::from_int(10),
            signal_ttl: Duration::from_hours(1),
            acquisition_budget_bp: ACQUISITION_BUDGET_BP,
            qpu_per_sweep: Decimal::ZERO,
            agent_budgets: BTreeMap::new(),
            capital_sentinel: true,
            curiosity_sentinel: true,
            forecast_sentinel: true,
            opportunity_sentinel: true,
            capital_horizon: CAPITAL_HORIZON,
            attention_budget_per_hour: 256,
            attention_held_capacity: 256,
            ambient_models: true,
            producer_quarantine_min_signals: 100,
            producer_quarantine_floor_bp: 100,
        }
    }
}

impl ResearchConfig {
    pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let mut config = Self::default();
        if let Some(raw) = lookup("QIP_DEEPBRAIN_RESEARCH_EVERY") {
            config.every_cycles = raw.trim().parse().map_err(|_| {
                Error::invalid(format!(
                    "QIP_DEEPBRAIN_RESEARCH_EVERY is {raw:?}, not a cycle count; 0 disables the research loop"
                ))
            })?;
        }
        if let Some(raw) = lookup(ATTENTION_BUDGET_VARIABLE) {
            config.attention_budget_per_hour = raw
                .trim()
                .parse()
                .ok()
                .filter(|budget| *budget > 0)
                .ok_or_else(|| {
                    Error::invalid(format!(
                        "{ATTENTION_BUDGET_VARIABLE} is {raw:?}, not a positive count of \
                         activations per hour; a zero budget would hold every signal forever"
                    ))
                })?;
        }
        if let Some(raw) = lookup(FORECAST_SENTINEL_VARIABLE) {
            config.forecast_sentinel = match raw.trim() {
                "on" => true,
                "off" => false,
                _ => {
                    return Err(Error::invalid(format!(
                        "{FORECAST_SENTINEL_VARIABLE} is {raw:?}; say on or off, or unset it for on"
                    )));
                }
            };
        }
        if let Some(raw) = lookup(CURIOSITY_SENTINEL_VARIABLE) {
            // Refused rather than read as on: a typo for `off` that left the
            // sentinel running is a switch the operator believes they hold.
            config.curiosity_sentinel = match raw.trim() {
                "on" => true,
                "off" => false,
                _ => {
                    return Err(Error::invalid(format!(
                        "{CURIOSITY_SENTINEL_VARIABLE} is {raw:?}; say on or off, or unset it for on"
                    )));
                }
            };
        }
        if let Some(raw) = lookup("QIP_DEEPBRAIN_RESEARCH_JURISDICTION") {
            if raw.trim().is_empty() {
                return Err(Error::invalid(
                    "QIP_DEEPBRAIN_RESEARCH_JURISDICTION is set but blank; unset it for the default or name one",
                ));
            }
            config.jurisdiction = raw.trim().to_string();
        }
        if let Some(raw) = lookup("QIP_DEEPBRAIN_RESEARCH_COMPUTE") {
            let units = Decimal::parse(raw.trim()).filter(|d| !d.is_negative()).ok_or_else(|| {
                Error::invalid(format!(
                    "QIP_DEEPBRAIN_RESEARCH_COMPUTE is {raw:?}, not a non-negative number of compute units"
                ))
            })?;
            config.compute_per_sweep = units;
        }
        if let Some(raw) = lookup("QIP_DEEPBRAIN_RESEARCH_ACQUISITION_BP") {
            config.acquisition_budget_bp = raw.trim().parse().map_err(|_| {
                Error::invalid(format!(
                    "QIP_DEEPBRAIN_RESEARCH_ACQUISITION_BP is {raw:?}, not a whole number of basis \
                     points; 0 launches no acquisition"
                ))
            })?;
        }
        if let Some(raw) = lookup("QIP_DEEPBRAIN_RESEARCH_QPU") {
            config.qpu_per_sweep = Decimal::parse(raw.trim())
                .filter(|d| !d.is_negative())
                .ok_or_else(|| {
                    Error::invalid(format!(
                        "QIP_DEEPBRAIN_RESEARCH_QPU is {raw:?}, not a non-negative number of QPU \
                         units; 0 grants no quantum research"
                    ))
                })?;
        }
        if let Some(raw) = lookup(AGENT_BUDGETS_VARIABLE) {
            config.agent_budgets = parse_agent_budgets(&raw)?;
        }
        if let Some(raw) = lookup(AMBIENT_MODELS_VARIABLE) {
            // Refused rather than read as off, like the sentinels: a typo
            // that silently stopped the models is a mesh that waits to be
            // asked while appearing not to.
            config.ambient_models = match raw.trim() {
                "on" => true,
                "off" => false,
                _ => {
                    return Err(Error::invalid(format!(
                        "{AMBIENT_MODELS_VARIABLE} is {raw:?}; state `on` or `off`"
                    )));
                }
            };
        }
        if let Some(raw) = lookup(OPPORTUNITY_SENTINEL_VARIABLE) {
            // Refused rather than read as off: a typo that silently
            // disabled the sentinel would be noticed only after the
            // dislocation it should have seen coming.
            config.opportunity_sentinel = match raw.trim() {
                "on" => true,
                "off" => false,
                _ => {
                    return Err(Error::invalid(format!(
                        "{OPPORTUNITY_SENTINEL_VARIABLE} is {raw:?}; state `on` or `off`"
                    )));
                }
            };
        }
        Ok(config)
    }
}

/// Instruments per asset class, for the coverage detector. Built in `main`
/// from the universe before it moves into the platform, which does not
/// expose it afterwards.
pub fn coverage_map(
    universe: &qip_financial::universe::Universe,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for object in universe.iter() {
        map.entry(format!("{:?}", object.asset_class))
            .or_default()
            .insert(object.object_id.to_string());
    }
    map
}

/// The ambient class a gap's trigger is.
pub const fn signal_class(trigger: GapTrigger) -> SignalClass {
    match trigger {
        GapTrigger::Surprise => SignalClass::Surprise,
        GapTrigger::MissedOpportunity => SignalClass::Opportunity,
        GapTrigger::UnexplainedPnl | GapTrigger::Contradiction => SignalClass::Risk,
        GapTrigger::LowConfidence | GapTrigger::ModelDrift | GapTrigger::UnsupportedRequest => {
            SignalClass::Assumption
        }
    }
}

const fn pathway_str(pathway: Pathway) -> &'static str {
    match pathway {
        Pathway::ResearchTask => "research_task",
        Pathway::SpecialistActivation => "specialist_activation",
        Pathway::RiskReview => "risk_review",
        Pathway::CapitalPreparation => "capital_preparation",
        Pathway::ReflexModelUpdate => "reflex_model_update",
    }
}

const fn disposition_str(disposition: Disposition) -> &'static str {
    match disposition {
        Disposition::Activated => "activated",
        Disposition::Deferred => "deferred",
        Disposition::Shed => "shed",
        Disposition::Expired => "expired",
        Disposition::Clustered => "clustered",
        Disposition::Quarantined => "quarantined",
    }
}

const fn trigger_str(trigger: GapTrigger) -> &'static str {
    match trigger {
        GapTrigger::Surprise => "surprise",
        GapTrigger::LowConfidence => "low_confidence",
        GapTrigger::Contradiction => "contradiction",
        GapTrigger::MissedOpportunity => "missed_opportunity",
        GapTrigger::UnexplainedPnl => "unexplained_pnl",
        GapTrigger::ModelDrift => "model_drift",
        GapTrigger::UnsupportedRequest => "unsupported_request",
    }
}

const fn campaign_str(trigger: TickCampaignTrigger) -> &'static str {
    match trigger {
        TickCampaignTrigger::UnexplainedSlippage => "unexplained_slippage",
        TickCampaignTrigger::FillPredictionError => "fill_prediction_error",
        TickCampaignTrigger::QueuePredictionError => "queue_prediction_error",
        TickCampaignTrigger::AbnormalLeadLag => "abnormal_lead_lag",
        TickCampaignTrigger::WorldEventReaction => "world_event_reaction",
        TickCampaignTrigger::PaperReplayDivergence => "paper_replay_divergence",
        TickCampaignTrigger::NewVenue => "new_venue",
    }
}

/// A fraction in `[0, 1]` as basis points. The input is validated upstream
/// (`GapSignal::validate` refuses a severity outside it); a value outside is
/// refused here too rather than clamped.
/// The cheapest observation worth launching for a gap, and the criteria it
/// is ranked on: re-reading the next sweep when an anomaly raised the gap,
/// then the class's declared acquisition, each kept only if its §9.10 rank
/// clears [`MIN_VIABLE_BP`]. `None` is a gap no observation is worth paying
/// for — including every gap whose economic significance is a stated zero.
fn cheapest_viable(
    economic_bp: u32,
    uncertainty_bp: u32,
    urgency_bp: u32,
    anomaly_origin: bool,
    acquisition_bp: u32,
) -> Option<(&'static str, AcquisitionCriteria)> {
    let mut options = vec![("acquisition", acquisition_bp)];
    if anomaly_origin {
        options.insert(0, ("resweep", RESWEEP_COST_BP));
    }
    options.into_iter().find_map(|(source, cost)| {
        AcquisitionCriteria::new(economic_bp, uncertainty_bp, urgency_bp, cost)
            .ok()
            .filter(|c| c.net_value_bp() >= MIN_VIABLE_BP)
            .map(|c| (source, c))
    })
}

fn basis_points(fraction: f64) -> Result<u32> {
    if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
        return Err(Error::invalid(format!(
            "{fraction} is not a fraction in [0, 1]; a severity outside it is a detector bug"
        )));
    }
    // Statistic to integer: rounding a fraction to the nearest basis point.
    Ok((fraction * 10_000.0).round() as u32)
}

/// A gap's economic value on the basis-point scale a request is ranked on
/// (a hundredth of a unit per basis point, so the scale ends at 100 units).
///
/// A priced gap states a currency figure that the scale cannot bound: the
/// summed earnings a gate forwent, or a venue's notional-weighted miss, is
/// routinely thousands of units. Reading that as an error failed the whole
/// sweep, and with it every other gap the sweep had raised, on exactly the
/// gaps that matter most. A figure past the end of the scale is read as the
/// scale's end, the same full scale [`ResearchLoop::emit`] gives the signal
/// for it; a negative or non-finite figure is still refused. This is not a
/// clamp of a malformed input: the value is real, it is merely larger than
/// the ranking range can distinguish.
fn economic_scale_bp(value: f64) -> Result<u32> {
    let scaled = value / 100.0;
    if scaled.is_finite() && scaled > 1.0 {
        return Ok(qip_contracts::ambient::MAX_SEVERITY_BP);
    }
    basis_points(scaled)
}

/// One agent cell's stated compute budget, as the market allocated within it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentBudgetLine {
    pub domain: String,
    pub horizon: String,
    pub regime: String,
    /// Compute units the agent may take in one round.
    pub units: Decimal,
}

/// One grant the market made, with the weight the bid was priced on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrantLine {
    pub work_id: String,
    pub kind: String,
    pub resource: String,
    pub units: u32,
    /// The agent cell whose record weighted the bid.
    pub domain: String,
    pub horizon: String,
    pub regime: String,
    /// The cell's reputation weight in basis points at the time of the grant
    /// (`ReputationBook::standing(..).weight_bp()`): the ModelWeight the
    /// price rode on.
    pub weight_bp: u32,
    /// Value in basis points the units were granted on.
    pub expected_bp: f64,
    /// What the market cleared at for this work, per compute unit of cost.
    pub clearing_bp_per_unit_cost: f64,
    /// Compute units charged, by resource name.
    pub charged: BTreeMap<String, Decimal>,
    /// The validated compute plan issued for the grant (R12-CONTRACT-6113):
    /// its classical baseline candidate and selected backend candidate, on
    /// the same record as the charge it describes.
    pub plan: Option<ComputePlan>,
}

/// The compute market of one sweep, as the ambient journal records it
/// (R12-AMBIENT-9034). Written so that the bound every agent ran under and
/// the weight every grant was priced on can be read back from the log;
/// until this the sweep line carried counts (`units_granted`, `declined`)
/// and the budgets lived only in the process's configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketRecord {
    pub agent_budgets: Vec<AgentBudgetLine>,
    pub grants: Vec<GrantLine>,
    /// Declined bids, each with the market's reason.
    pub declined: Vec<(String, String)>,
    /// Compute spent, by resource name.
    pub spent: BTreeMap<String, Decimal>,
}

/// What one sweep did, for the cycle line.
#[derive(Debug, Clone, Default)]
pub struct ResearchRound {
    pub anomalies: usize,
    pub raised: usize,
    pub unclassified: usize,
    pub admissions: BTreeMap<&'static str, usize>,
    pub attention: BTreeMap<(&'static str, &'static str), usize>,
    pub info_launched: usize,
    pub info_halted: usize,
    pub campaigns_opened: usize,
    pub desk: SweepReport,
    pub now: BTreeMap<&'static str, (f64, f64)>,
    /// NOW Brain surprises read this sweep, and how many the kernel's queue
    /// had already dropped because this loop fell behind.
    pub now_surprises: usize,
    pub now_surprises_lost: u64,
    /// Unknowns the curiosity sentinel raised this sweep, by subject, with
    /// the uncertainty each was raised at (R12-AMBIENT-3073), and those
    /// refused as unsizeable, each with why.
    pub unknowns_raised: BTreeMap<String, f64>,
    pub unknowns_refused: Vec<String>,
    /// What each unknown the router activated this sweep set in motion, by
    /// subject: the research question now queued on the desk under the
    /// plan, tools and budget its class asks for. A raised unknown absent
    /// from here was deferred, shed, or refused admission — the sweep's
    /// admissions say which — and one present with no scout job in
    /// [`ResearchRound::scouted`] was not worth its acquisition's cost.
    pub unknown_tasks: BTreeMap<String, String>,
    /// Forecast-lattice misses read this sweep (R12-AMBIENT-3066), how many
    /// the kernel's queue had already dropped because this loop fell
    /// behind, and the misses refused as unsizeable (a degenerate interval
    /// or a non-finite figure), each with why.
    pub forecast_misses: usize,
    pub forecast_misses_lost: u64,
    pub forecast_misses_refused: Vec<String>,
    /// Specialists a NOW surprise woke, by specialist (AMBIENT-3079).
    pub now_wakes: BTreeMap<&'static str, usize>,
    /// Claims the world fabric held when the sweep scanned it.
    pub evidence_held: usize,
    /// Poisoning findings over the world fabric, by class.
    pub poisoning: BTreeMap<&'static str, usize>,
    /// Knowledge deltas the kernel journaled on `world_model.updated` that
    /// this sweep decoded (R12-EXPAND-6039), and how many of them named a
    /// conflict: the cross-brain record read, not merely written.
    pub knowledge_deltas: usize,
    pub knowledge_conflicts: usize,
    /// Why the deltas could not be read, where they could not: the sweep
    /// then ran over none of them, and says so rather than failing.
    pub knowledge_deltas_refused: Option<String>,
    /// Reconciliation-break records read this sweep (R12-EXPAND-6066), and
    /// why the log could not be read, where it could not.
    pub reconciliation_breaks: usize,
    pub reconciliation_breaks_refused: Option<String>,
    pub failed_sagas: usize,
    pub failed_sagas_refused: Option<String>,
    /// Claim keys the world fabric held an unresolved contest on when the
    /// sweep read it (R12-EXPAND-6011), and of their subjects, how many the
    /// causal graph holds no live claim into.
    pub contested_claims: usize,
    pub unexplained_subjects: usize,
    /// Subjects the sweep's anomaly detectors flagged that no live causal
    /// claim explains, each raised as a causal-link gap (R12-EXPAND-6011).
    pub unexplained_anomalies: usize,
    /// Theory deltas the kernel journaled on a thesis the rule pack refused
    /// and the grader credited (R12-EXPAND-6044), read off the log this
    /// sweep; each is raised as a contradiction gap, which is the revision
    /// task. `theory_deltas_refused` says why they could not be read, where
    /// they could not.
    pub theory_deltas: usize,
    pub theory_deltas_refused: Option<String>,
    /// Chains across three or more domains the world model synthesised from
    /// the knowledge graph this sweep (R12-EXPAND-6031), and how many of
    /// them the causal graph does not claim end to end and so were raised.
    pub cross_domain_hypotheses: usize,
    pub cross_domain_raised: usize,
    /// Information requests a better-ranked request left no budget for.
    pub info_outranked: usize,
    /// DECIDE's uncertain decisions priced into an information request this
    /// sweep (R12-AMBIENT-3104).
    pub decisions_asked: usize,
    /// Units granted and bids declined by the compute market, by reason.
    pub units_granted: u32,
    pub declined: BTreeMap<&'static str, usize>,
    /// Windows measured, and work retired as unproductive.
    pub measured: usize,
    pub retired: usize,
    pub specialists_proposed: usize,
    /// Acquisitions carried out, by outcome.
    pub acquisitions: BTreeMap<&'static str, usize>,
    /// Campaigns judged, by outcome.
    pub campaigns: BTreeMap<&'static str, usize>,
    /// One experiment pack per campaign that ran to a verdict this sweep
    /// (R12-EXPAND-6035): hypothesis, feature, backtest, findings, proposal,
    /// validated; and why any could not be packed.
    pub experiment_packs: Vec<qip_contracts::expansion::ExperimentPack>,
    pub experiment_packs_refused: Vec<String>,
    /// Promotions the Capability Registry refused to record, with why
    /// (R12-EXPAND-6062): the campaign concluded and the verb did not move.
    pub capabilities_refused: Vec<String>,
    /// One validated ontology patch per ontology gap this sweep raised
    /// (R12-EXPAND-6029), each registered as a candidate type citing the gap
    /// (R12-EXPAND-1021), in signal order.
    pub ontology_patches: Vec<OntologyPatch>,
    /// Patches the ontology registry refused, with why: a candidate the
    /// registry already holds at that version, or one the contract refused.
    pub ontology_patches_refused: Vec<String>,
    /// Simulations constructed for started items asking for one
    /// (R12-EXPAND-6049): the scenario and the episode saying it was
    /// generated, by question.
    pub constructed: Vec<ConstructedSimulation>,
    /// Reflex packages, by outcome.
    pub packages: BTreeMap<&'static str, usize>,
    /// The lane each question promoted this sweep was given, by question
    /// (ADR 0149 d6, R12-EXPAND-6052). Every promoted question has one: a
    /// promotion that reaches the end of its arm without one fails the
    /// sweep.
    pub lanes: BTreeMap<String, PromotionLane>,
    /// Belief discrepancies raised this sweep (ADR 0346), and why the
    /// federation's reviews could not be read, where they could not.
    pub belief_discrepancies: usize,
    pub belief_reviews_refused: Option<String>,
    /// Reviews in the log the replay did not trust, read as no resolutions
    /// rather than stopping the watch (R12-EXPAND-6067).
    pub belief_reviews_untrusted: usize,
    /// Every ambient signal this sweep routed, in routing order, for the
    /// ambient journal (`ambient_journal.rs`): a count on a cycle line is
    /// not a record anybody can replay.
    pub signals: Vec<AmbientSignal>,
    /// Every attention event the router returned this sweep, in order.
    pub attention_events: Vec<AttentionEvent>,
    /// The one finding composed from [`Self::attention_events`]
    /// (R12-AMBIENT-3027, ADR 0725), `None` where the router returned no
    /// event. It is what the attention router's scope is covered by: the
    /// Brain Registry records that the router exists, and a record is not a
    /// report.
    pub attention_finding: Option<AgentFinding>,
    /// The ambient scopes this sweep's findings cover, read from
    /// [`Self::attention_finding`] by whole fact label and published as
    /// `qip_ambient_scope_covered`.
    pub ambient_scopes: BTreeSet<AmbientScope>,
    /// The specialist each activated NOW-surprise signal woke, by signal id.
    pub woken: BTreeMap<String, &'static str>,
    /// The research question each woken specialist was given, by specialist
    /// (R12-AMBIENT-3079): a wake is a queued item the specialist's brain
    /// owns, not a counter.
    pub wake_items: BTreeMap<&'static str, String>,
    /// Risk limits the book is approaching — inside the limit, past its
    /// warning threshold — each raised this sweep as a risk-review signal
    /// before the limit fires (R12-AMBIENT-3070), by limit name.
    pub limit_warnings: BTreeMap<String, f64>,
    /// The precursors the opportunity sentinels raised this sweep, each
    /// routed as one research-task signal (R12-AMBIENT-3069).
    pub precursors: Vec<Precursor>,
    /// What the always-on ambient models found this sweep (R12-AMBIENT-1180):
    /// their signals (also in [`Self::signals`], routed like every other),
    /// the next step each forecast expects, each subject's simulated
    /// drawdown share, and what they could not measure. `None` when
    /// [`ResearchConfig::ambient_models`] is off.
    pub ambient_models: Option<crate::ambient_models::AmbientModelReport>,
    /// Pre-positioning movements the sweep recommended and the router
    /// activated for capital preparation (R12-AMBIENT-3065/3072): advice for
    /// the treasury, never a transfer.
    pub capital_advice: Vec<CapitalAdvice>,
    /// The evolution round that ran in this cycle's gap before the sweep,
    /// where one ran (R12-EXPAND-1117), so the sweep record shows the model
    /// evolution its research followed.
    pub evolution: Option<EvolutionTrace>,
    /// One conditional scenario per risk or assumption signal this sweep
    /// routed whose subject the platform holds a tape for
    /// (R12-AMBIENT-1005/3064): the measured move that raised the signal,
    /// stated as a shock to stress against, generated with nobody asking.
    pub scenarios: Vec<ConditionalScenario>,
    /// What changed in the held scenario branches this sweep
    /// (R12-AMBIENT-1142): each added, re-shocked or retired branch, in
    /// branch order.
    pub branch_updates: Vec<ScenarioBranchUpdate>,
    /// Every assumption the loop holds and how it stands after this sweep
    /// (R12-AMBIENT-1143), in key order: written every sweep, so an
    /// assumption last challenged three sweeps ago reads as holding for
    /// three sweeps rather than as nothing.
    pub assumptions: Vec<AssumptionState>,
    /// The compute market this sweep ran (R12-AMBIENT-9034): the agent
    /// budgets it allocated within, every grant with the reputation weight
    /// it was priced on, every decline with its reason, and what was spent.
    /// `None` when no item bid. Journaled by the ambient journal so the
    /// bound and the weights are replayable from the log, not only from the
    /// cycle line's counts.
    pub market: Option<MarketRecord>,
    /// Every information request this sweep launched, in the Curiosity
    /// Engine's rank order, as the scout job the node hands the discovery
    /// desk (R12-AMBIENT-9033): a launch that only recorded its cost reached
    /// no scout, so the platform paid for evidence nothing went to find.
    pub scouted: Vec<ScoutRequest>,
    /// Where each launched request was routed by its kind (R12-DATA-3105).
    /// Filled by the node when it hands the scout jobs on.
    pub dispatched: Vec<crate::acquisition_dispatch::Dispatched>,
    /// The registries the sweep consulted and what each held
    /// (R12-EXPAND-1115): a sweep record that cannot say which sources,
    /// types, tools and brains it ran against cannot be replayed against the
    /// same ones.
    pub registries: RegistryCounts,
    /// The sweep's started items compiled into a proven `qip_agency` plan
    /// (R12-REASON-3061): what the sweep chose, inside which goal, at what
    /// cost, citing which evidence. `None` where nothing started.
    pub plan: Option<crate::research_plan::SweepPlanRecord>,
    /// Why the plan could not be proven, where it could not: a sweep whose
    /// started items cost more than its budget is recorded, not trimmed.
    pub plan_refused: Option<String>,
    /// Every tick campaign concluded this sweep on its re-measured venue
    /// (R12-EXPAND-6042): the microstructure delta a learner reads, the
    /// delta's id being the campaign's.
    pub deltas: Vec<qip_contracts::microstructure_delta::MicrostructureDelta>,
    /// The fill-bias corrections this sweep decided to install into, or
    /// withdraw from, the platform's paper fill model (R12-EXPAND-6050). The
    /// sweep holds `&Platform`, so like `deltas` the act waits for the node's
    /// `&mut Platform` and is applied through [`ResearchRound::admit_fill_bias`]
    /// after the sweep.
    pub fill_bias_actions: Vec<FillBiasAction>,
}

/// One fill-bias correction a sweep decided to apply to the paper fill model
/// (R12-EXPAND-6050): a campaign whose shadow window cleared installs its
/// fitted bias, and one whose paper window refused the correction withdraws
/// whatever stood at the venue.
#[derive(Clone, Debug, PartialEq)]
pub struct FillBiasAction {
    pub venue: String,
    pub bias_bps: f64,
    pub campaign: String,
    /// `true` installs the correction, `false` withdraws it.
    pub install: bool,
}

impl ResearchRound {
    /// Admit every delta this round concluded to `platform`, so its next
    /// LEARN folds them into the microstructure model (R12-MODEL-1198).
    /// Returns one line per refusal — a venue no registered strategy trades
    /// at, or a delta no newer than the one held — so the caller says it
    /// rather than swallowing it.
    pub fn admit_deltas(&self, platform: &mut Platform) -> Vec<String> {
        self.deltas
            .iter()
            .filter_map(|delta| {
                platform
                    .admit_microstructure_delta((**delta).clone())
                    .err()
                    .map(|error| {
                        format!(
                            "microstructure delta {} was not admitted: {}",
                            delta.delta_id,
                            error.message()
                        )
                    })
            })
            .collect()
    }

    /// Apply the fill-bias corrections this sweep decided to the platform's
    /// paper fill model (R12-EXPAND-6050), in decision order, journaling each
    /// through the kernel seam so a replay reproduces it. A refusal — a venue
    /// no registered strategy trades, or a non-finite bias — is said, not
    /// swallowed; the sweep's own counts already stand.
    pub fn admit_fill_bias(&self, platform: &mut Platform, now: Timestamp) -> Vec<String> {
        self.fill_bias_actions
            .iter()
            .filter_map(|action| {
                let result = if action.install {
                    platform.install_fill_bias(
                        &action.venue,
                        action.bias_bps,
                        &action.campaign,
                        now,
                    )
                } else {
                    platform.withdraw_fill_bias(&action.venue, now)
                };
                result.err().map(|error| {
                    format!(
                        "fill-bias correction at {} was not applied to the paper model: {}",
                        action.venue,
                        error.message()
                    )
                })
            })
            .collect()
    }
}

/// Fills a campaign's venue must have scored since the campaign opened
/// before it is concluded on them. Fewer is a re-measurement too thin to
/// tell a residual from noise; the campaign stays open until it has them.
pub const MIN_REMEASURED: usize = 5;

/// One recommended pre-positioning movement, as the capital-preparation
/// pathway receives it (R12-AMBIENT-3065). An advisory and nothing more: the
/// pathway's authority is `AdvisoryOnly`, so this names where capital should
/// be and when, and moves none.
#[derive(Debug, Clone, PartialEq)]
pub struct CapitalAdvice {
    pub signal_id: String,
    pub from: String,
    pub to: String,
    /// The kind of demand the movement is for, as `DemandKind` renders.
    pub kind: String,
    /// The movement in the base currency, the figure that faces the limits.
    pub amount_base: Decimal,
    pub instruct_at: Timestamp,
    pub needed_by: Timestamp,
}

/// The default look-ahead of the capital sentinel: a day, the horizon the
/// kernel's DECIDE stage plans over, so the two read one plan.
pub const CAPITAL_HORIZON: Duration = Duration::from_days(1);

/// What each registry a sweep consulted held when it ran.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistryCounts {
    /// Licensed sources the discovery desk handed this sweep.
    pub sources: usize,
    /// Ontology types registered — every type the sweep's detectors read.
    pub ontology_types: usize,
    pub tools: usize,
    /// Brain Registry entries of the specialists a surprise can wake.
    pub brains: usize,
}

/// The ontology types the research sweep's detectors read, by family and
/// name, with what each is (R12-EXPAND-1115). Checked present at
/// construction: a detector reading a type nobody registered is reading a
/// shape nobody agreed.
pub const SWEEP_ONTOLOGY: [(OntologyTypeFamily, &str, &str); 5] = [
    (
        OntologyTypeFamily::Market,
        "price_series",
        "the closes per subject the anomaly detectors and the NOW estimator read",
    ),
    (
        OntologyTypeFamily::Asset,
        "asset_class",
        "the asset-class coverage map the coverage detector reads",
    ),
    (
        OntologyTypeFamily::Event,
        "anomaly",
        "a detector's anomaly, as the signal mapper turns it into a gap",
    ),
    (
        OntologyTypeFamily::Entity,
        "evidence_claim",
        "a claim in the world fabric the poisoning scan reads",
    ),
    (
        OntologyTypeFamily::Lifecycle,
        "research_item",
        "a curriculum item's lifecycle on the expansion desk",
    ),
];

/// The ontology registry the research loop runs against: every type in
/// [`SWEEP_ONTOLOGY`], at version 1.
pub fn sweep_ontology() -> Result<OntologyRegistry> {
    let mut registry = OntologyRegistry::new();
    for (family, name, description) in SWEEP_ONTOLOGY {
        registry.register(OntologyTypeSpec {
            family,
            name: name.to_string(),
            version: 1,
            schema: format!("qip-deepbrain/research:{name}"),
            description: description.to_string(),
        })?;
    }
    Ok(registry)
}

/// The asset class a coverage key names, if it names one: a key with no
/// colon is an asset class (the shape the detector's map had before it had
/// dimensions) and `asset_class:<value>` is one; `venue:` and `geography:`
/// keys are other dimensions.
fn coverage_asset_class(key: &str) -> Option<&str> {
    match key.split_once(':') {
        None => Some(key),
        Some(("asset_class", value)) => Some(value),
        Some(_) => None,
    }
}

/// The ontology family and type name a non-class coverage key seeds
/// (R12-EXPAND-6056): a venue is a `Market` type and a geography an `Entity`
/// type, because that is what the detector's two other dimensions are
/// dimensions *of*. `None` for an asset-class key, which
/// [`coverage_asset_class`] owns, and for a dimension nothing here names.
fn coverage_dimension_type(key: &str) -> Option<(OntologyTypeFamily, &str)> {
    match key.split_once(':') {
        Some(("venue", value)) => Some((OntologyTypeFamily::Market, value)),
        Some(("geography", value)) => Some((OntologyTypeFamily::Entity, value)),
        _ => None,
    }
}

/// The event type the coverage detector's observations are filed under: a
/// universe class with too little history to trade.
pub const COVERAGE_GAP_EVENT: &str = "coverage_gap";

/// [`sweep_ontology`] plus what the coverage detector reads of `coverage`:
/// one `Asset` type per asset class the universe holds, one `Market` type per
/// venue and one `Entity` type per geography it covers (R12-EXPAND-6056;
/// until 2026-10-31 the two other dimensions' values were swept and never
/// named, so the registry could not say what a venue coverage gap was a gap
/// in), and the `Event` type its observations are. The composition root
/// builds this from the universe it is about to hand the platform, so a
/// class, venue or geography cannot be swept for coverage that the ontology
/// never named.
pub fn sweep_ontology_over(
    coverage: &BTreeMap<String, BTreeSet<String>>,
) -> Result<OntologyRegistry> {
    let mut registry = sweep_ontology()?;
    registry.register(OntologyTypeSpec {
        family: OntologyTypeFamily::Event,
        name: COVERAGE_GAP_EVENT.to_string(),
        version: 1,
        schema: format!("qip-deepbrain/research:{COVERAGE_GAP_EVENT}"),
        description: "an asset class whose covered share fell below the coverage floor".to_string(),
    })?;
    for class in coverage.keys().filter_map(|key| coverage_asset_class(key)) {
        if registry
            .get_latest(OntologyTypeFamily::Asset, class)
            .is_some()
        {
            continue;
        }
        registry.register(OntologyTypeSpec {
            family: OntologyTypeFamily::Asset,
            name: class.to_string(),
            version: 1,
            schema: format!("qip-deepbrain/research:asset_class:{class}"),
            description: format!("the {class} asset class the coverage detector measures"),
        })?;
    }
    for (family, value) in coverage
        .keys()
        .filter_map(|key| coverage_dimension_type(key))
    {
        if registry.get_latest(family, value).is_some() {
            continue;
        }
        let dimension = match family {
            OntologyTypeFamily::Market => "venue",
            _ => "geography",
        };
        registry.register(OntologyTypeSpec {
            family,
            name: value.to_string(),
            version: 1,
            schema: format!("qip-deepbrain/research:{dimension}:{value}"),
            description: format!("the {value} {dimension} the coverage detector measures"),
        })?;
    }
    Ok(registry)
}

/// What [`ResearchLoop::admit_mismatch_candidates`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MismatchCandidates {
    /// Offered to the sweep's ranking; charged only when launched.
    pub queued: usize,
    /// Already held as a candidate or a request.
    pub held: usize,
    /// Not worth the acquisition cost at its derived value.
    pub unviable: usize,
    /// A figure outside `[0, 1]` or a request the contract refused.
    pub refused: usize,
    /// Over [`MAX_MISMATCH_CANDIDATES`] pending; counted, not queued.
    pub dropped: usize,
}

/// Mismatch candidates that may wait for the next sweep's ranked launch.
/// **Provisional**: no figure was given; chosen small, in the restrictive
/// direction, so a noisy tick feed cannot crowd the queue. Drops are counted
/// ([`ResearchLoop::mismatch_candidates_dropped`]).
pub const MAX_MISMATCH_CANDIDATES: usize = 16;

/// A launched information request as a scout job: what to find evidence
/// about, and the rank it was launched at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoutRequest {
    pub request_id: String,
    pub question: String,
    /// `AcquisitionCriteria::net_value_bp` at launch.
    pub rank_bp: u32,
    /// The entities the gap named — what a discovery query is built for.
    pub entities: Vec<String>,
    /// What the request asks for (R12-DATA-3105); a record written without
    /// one is a new source query.
    #[serde(default)]
    pub kind: qip_contracts::ambient::AcquisitionKind,
}

/// A simulation constructed for a started research item whose acquisition
/// is `ConstructSimulation` (R12-EXPAND-6049): the scenario, built from the
/// latest measured move of every subject the item's evidence names, and the
/// episode saying it was generated from that tape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstructedSimulation {
    pub question: String,
    pub scenario: Scenario,
    pub episode: SyntheticEpisode,
}

/// Construct the simulation a started item asks for, over the subjects its
/// derivation's evidence names (`subject:<id>` from the anomaly mapper,
/// `contested:<id>/<attribute>` from the contested-evidence detectors), each
/// shocked by the latest measured move on its tape. Gathered with the digest
/// of those inputs as their bits; not executable, and said so, when the
/// evidence names no subject the platform holds a tape for — a simulation
/// over a subject nobody priced would test the missing link against nothing.
fn construct_simulation(
    platform: &Platform,
    question: &str,
    lineage: &qip_expansion::desk::Lineage,
    now: Timestamp,
) -> Result<(AcquisitionRecord, Option<ConstructedSimulation>)> {
    let history = platform.price_history();
    let mut subjects: BTreeSet<String> = BTreeSet::new();
    for item in &lineage.derivation.evidence {
        if let Some(subject) = item.strip_prefix("subject:") {
            subjects.insert(subject.to_string());
        } else if let Some(rest) = item.strip_prefix("contested:")
            && let Some((subject, _)) = rest.split_once('/')
        {
            subjects.insert(subject.to_string());
        }
    }
    let mut inputs = question.to_string();
    let mut shocks: Vec<FactorShock> = Vec::new();
    for subject in &subjects {
        let Some(prices) = history.get(subject) else {
            continue;
        };
        let [.., previous, last] = prices.as_slice() else {
            continue;
        };
        let moved = last / previous - 1.0;
        if !moved.is_finite() || moved == 0.0 {
            continue;
        }
        inputs.push_str(&format!(
            "|{subject}|{}|{}",
            previous.to_bits(),
            last.to_bits()
        ));
        shocks.push(FactorShock::new(format!("price:{subject}"), moved, 1.0));
    }
    let record = |outcome| AcquisitionRecord {
        question: question.to_string(),
        action: lineage.action,
        effect: qip_expansion::executor::AcquisitionEffect::ResearchOnly,
        outcome,
        at: now,
    };
    if shocks.is_empty() {
        return Ok((
            record(AcquisitionOutcome::NotExecutable {
                reason: format!(
                    "`{question}` names {} subject(s) ({:?}) and the platform holds a moving \
                     tape for none of them; a simulation needs a measured move to shock",
                    subjects.len(),
                    subjects
                ),
            }),
            None,
        ));
    }
    let scenario = Scenario {
        name: format!("constructed:{question}"),
        description: format!(
            "hypothetical, constructed for the research item `{question}` ({:?}): the latest \
             measured move of each subject its evidence names, repeated over one day",
            lineage.class
        ),
        shocks,
        stressed_correlation: None,
        liquidity_multiplier: 1.0,
        historical: false,
    };
    scenario.validate()?;
    let digest = qip_core::hash::sha256_hex(inputs.as_bytes());
    let episode = SyntheticEpisode::new(
        scenario.name.clone(),
        SyntheticGenerator::Conditional,
        digest.clone(),
        None,
    )?;
    let records = scenario.shocks.len();
    Ok((
        record(AcquisitionOutcome::Gathered {
            dataset_digest: digest,
            records,
        }),
        Some(ConstructedSimulation {
            question: question.to_string(),
            scenario,
            episode,
        }),
    ))
}

/// The most conditional scenario branches one loop holds (R12-AMBIENT-1142).
/// A working-set bound, not a judgement about how many hypotheses matter: a
/// signal arriving with the table full gets no branch, and says so by
/// recording no `Added` update.
pub const MAX_SCENARIO_BRANCHES: usize = 256;

/// The branch id a signal's conditional scenario is held under.
pub fn scenario_branch_id(signal_id: &str) -> String {
    format!("branch:{signal_id}")
}

/// A conditional scenario held across sweeps (R12-AMBIENT-1142).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioBranch {
    pub signal_id: String,
    /// The subjects the signal named, re-read on every sweep's tape.
    pub subjects: Vec<String>,
    pub description: String,
    /// The signal's expiry: the branch is retired at the first sweep at or
    /// after it.
    pub expires_at: Timestamp,
    /// The digest of the inputs the branch was last shocked from.
    pub input_digest: String,
}

/// What happened to a held scenario branch in one sweep.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchChange {
    Added,
    Reshocked,
    Retired,
}

/// One change to a held scenario branch, as the journal records it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioBranchUpdate {
    pub branch_id: String,
    pub signal_id: String,
    pub change: BranchChange,
    /// The inputs the branch stands on after the change; for a retired
    /// branch, the inputs it was last shocked from.
    pub input_digest: String,
}

/// A conditional shock built from a signal's subjects on the latest tape.
struct BuiltShock {
    shocks: Vec<FactorShock>,
    inputs: String,
    digest: String,
}

impl BuiltShock {
    fn scenario(&self, signal_id: &str, description: String) -> Result<ConditionalScenario> {
        let scenario = Scenario {
            name: format!("conditional:{signal_id}"),
            description,
            shocks: self.shocks.clone(),
            stressed_correlation: None,
            liquidity_multiplier: 1.0,
            historical: false,
        };
        scenario.validate()?;
        let episode = SyntheticEpisode::new(
            scenario.name.clone(),
            SyntheticGenerator::Conditional,
            qip_core::hash::sha256_hex(self.inputs.as_bytes()),
            None,
        )?;
        Ok(ConditionalScenario {
            signal_id: signal_id.to_string(),
            scenario,
            episode,
        })
    }
}

/// The latest measured move of each subject the platform holds a tape for,
/// as a one-day shock, and the digest of the inputs: the signal id and the
/// last two prices' bits, because a rounded price would let two tapes share
/// a digest. `None` where no subject moved.
fn conditional_shock(
    signal_id: &str,
    subjects: &[String],
    history: &BTreeMap<String, Vec<f64>>,
) -> Option<BuiltShock> {
    let mut inputs = signal_id.to_string();
    let shocks: Vec<FactorShock> = subjects
        .iter()
        .filter_map(|subject| {
            let prices = history.get(subject)?;
            let [.., previous, last] = prices.as_slice() else {
                return None;
            };
            let moved = last / previous - 1.0;
            (moved.is_finite() && moved != 0.0).then(|| {
                inputs.push_str(&format!(
                    "|{subject}|{}|{}",
                    previous.to_bits(),
                    last.to_bits()
                ));
                FactorShock::new(format!("price:{subject}"), moved, 1.0)
            })
        })
        .collect();
    if shocks.is_empty() {
        return None;
    }
    let digest = qip_core::hash::sha256_hex(inputs.as_bytes());
    Some(BuiltShock {
        shocks,
        inputs,
        digest,
    })
}

/// A stress scenario conditioned on one signal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionalScenario {
    pub signal_id: String,
    pub scenario: Scenario,
    /// That the scenario was generated, and from what: the digest of the
    /// signal id and the last two prices of each subject it shocks, and no
    /// seed, because the generator draws nothing (ADR 0149 decision 18).
    pub episode: SyntheticEpisode,
}

/// One assumption's health: when it was last challenged, how often, and how
/// many sweeps it has held since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssumptionState {
    /// The research question the challenge raised — the assumption named by
    /// what it would take to repair it.
    pub assumption: String,
    /// The trigger of the latest challenge (`low_confidence`,
    /// `model_drift`, `unsupported_request`).
    pub trigger: String,
    pub first_challenged: Timestamp,
    pub last_challenged: Timestamp,
    pub challenges: u32,
    /// Sweeps since the last challenge; zero on the sweep that raised it.
    pub sweeps_since: u32,
}

impl AssumptionState {
    /// `challenged` on the sweep a challenge arrived, `holding` after.
    pub const fn state(&self) -> &'static str {
        if self.sweeps_since == 0 {
            "challenged"
        } else {
            "holding"
        }
    }
}

/// Assumption health by state (`challenged`, `holding`), per sweep.
pub const AMBIENT_ASSUMPTIONS: &str = "qip_ambient_assumptions";
/// Conditional scenarios generated, per sweep.
pub const AMBIENT_SCENARIOS: &str = "qip_ambient_scenarios_total";

/// What the evolution desk did in the cycle before a sweep, as the sweep
/// record carries it: enough to see a challenger minted or a champion
/// crowned without opening the desk's own log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EvolutionTrace {
    pub subject: String,
    pub proposed: usize,
    pub registered: usize,
    pub challengers_minted: usize,
    pub crowned: Option<String>,
}

impl ResearchRound {
    pub fn describe(&self) -> String {
        format!(
            "research: {} anomaly(ies), {} gap(s) raised ({} unclassifiable), admissions {:?}; \
             {} started, {} closed, {} withdrawn, {} in queue; {} info request(s) launched, {} \
             halted, {} outranked; {} tick campaign(s) opened; {} NOW surprise(s) woke {:?}; \
             evidence: {} claim(s) held, poisoning {:?}; market: {} unit(s) granted, declined \
             {:?}, {} window(s) measured, {} retired, {} specialist population(s) proposed; \
             acquisitions {:?}; campaigns {:?} ({} pack(s), {} refused); capability register \
             refused {:?}; reflex \
             packages {:?}; promotion lanes {:?}; contested claims {} ({} unexplained), knowledge deltas {} ({} \
             conflicts), theory deltas {}, cross-domain chains {} ({} raised); belief \
             discrepancies {} ({} untrusted review(s)); outputs \
             advisory, none promoted; capabilities are paper and shadow only",
            self.anomalies,
            self.raised,
            self.unclassified,
            self.admissions,
            self.desk.started.len(),
            self.desk.closed.len(),
            self.desk.withdrawn.len(),
            self.desk.queued,
            self.info_launched,
            self.info_halted,
            self.info_outranked,
            self.campaigns_opened,
            self.now_surprises,
            self.now_wakes,
            self.evidence_held,
            self.poisoning,
            self.units_granted,
            self.declined,
            self.measured,
            self.retired,
            self.specialists_proposed,
            self.acquisitions,
            self.campaigns,
            self.experiment_packs.len(),
            self.experiment_packs_refused.len(),
            self.capabilities_refused,
            self.packages,
            self.lanes,
            self.contested_claims,
            self.unexplained_subjects,
            self.knowledge_deltas,
            self.knowledge_conflicts,
            self.theory_deltas,
            self.cross_domain_hypotheses,
            self.cross_domain_raised,
            self.belief_discrepancies,
            self.belief_reviews_untrusted,
        )
    }
}

/// The loop's state across sweeps.
pub struct ResearchLoop {
    config: ResearchConfig,
    desk: ExpansionDesk,
    /// `None` only after [`Self::without_attention_router`]: every
    /// constructor builds one.
    router: Option<AttentionRouter>,
    detectors: DetectorRegistry,
    /// The opportunity sentinels' memory and what they watch (ADR 0434).
    precursors: PrecursorScanner,
    precursor_config: PrecursorConfig,
    /// The thresholds the always-on ambient models judge by (ADR 0478).
    ambient_model_config: crate::ambient_models::AmbientModelConfig,
    persistence: PersistenceTracker,
    /// The second persistence detector, over the federation's resolutions
    /// (ADR 0346).
    beliefs: BeliefWatch,
    ticks: TickCampaignDetector,
    now_estimate: NowEstimator,
    coverage: BTreeMap<String, BTreeSet<String>>,
    /// Signals routed but not yet activated, by signal id, with each
    /// signal's expiry — the deadline its information request is urgent
    /// against — and the urgency the signal stated at emission, the floor
    /// `admit` ranks it at. Bounded by the router's hold queue: an entry leaves when its
    /// signal is activated, shed, expired or found below materiality.
    pending: BTreeMap<String, (RaisedGap, Timestamp, u32)>,
    /// NOW surprise signals routed but not yet activated, by signal id, with
    /// the specialist each would wake. Bounded like `pending`.
    pending_wakes: BTreeMap<String, qip_kernel::now_stage::Specialist>,
    /// Capital-preparation signals routed but not yet activated, by signal
    /// id, with the movement each recommends. Bounded like `pending`.
    pending_capital: BTreeMap<String, CapitalAdvice>,
    /// The kernel NOW queue's sequence number this loop has read through.
    surprises_seen: u64,
    /// The forecast lattice's miss sequence number this loop has read
    /// through (R12-AMBIENT-3066).
    misses_seen: u64,
    /// Unknowns the curiosity sentinel has raised whose signal has not yet
    /// expired, by subject, with the expiry (R12-AMBIENT-3073). A subject
    /// here is not raised again: ignorance is a standing condition, and
    /// without this every sweep would re-raise the same unknown until the
    /// router's budget was spent on repeats. Bounded: entries leave at
    /// expiry, and at most `MAXIMUM_OPEN_UNKNOWNS` enter per sweep.
    unknowns_live: BTreeMap<String, Timestamp>,
    /// The subject and research question behind each curiosity signal that
    /// has not yet been answered, by signal id — what lets an activation a
    /// later sweep delivers still be recorded against its subject. Entries
    /// leave with the signal's `pending` entry, so it is bounded by it.
    unknown_questions: BTreeMap<String, (String, String)>,
    /// Reconciliation-break records already read off the log, in log order
    /// (R12-EXPAND-6066), so each halt is raised once.
    breaks_seen: usize,
    sagas_seen: usize,
    issued: u64,
    fills_read: usize,
    slippage_read: usize,
    advisories: VecDeque<Advisory<String>>,
    info_requests: VecDeque<InfoRequest>,
    /// This sweep's information-request candidates and the observation
    /// each would launch with, ranked together before any launches.
    candidates: Vec<(InfoRequest, &'static str)>,
    /// The entities each candidate's gap named, by request id, for the
    /// scout job a launch becomes. Emptied by every launch pass.
    candidate_entities: BTreeMap<String, Vec<String>>,
    meta: MetaIntelligence,
    compiler: CognitiveCompiler,
    signer: Option<Box<dyn PackageSigner + Send>>,
    package_store: Option<Arc<dyn BlobStore>>,
    /// Where unsigned drafts go (ADR 0535); never the package store.
    draft_store: Option<Arc<dyn BlobStore>>,
    campaign_policy: CampaignPolicy,
    /// When each started item started, by question. Bounded by the queue.
    started_at: BTreeMap<String, Timestamp>,
    /// Post-start residuals each started fill campaign had at its last
    /// window, for the market's realised-value measure.
    evaluated: BTreeMap<String, usize>,
    /// Compute the market charged each started item across its windows.
    charged: BTreeMap<String, Decimal>,
    /// Last sweep's grants, awaiting this sweep's measurement.
    granted: BTreeMap<String, Granted>,
    /// What this sweep's acquisition budget had left after the ranked launch
    /// (`launch_ranked`), which a re-acquisition is charged to (ADR 0158
    /// decision 11).
    acquisition_left_bp: u32,
    /// Mismatch candidates refused over [`MAX_MISMATCH_CANDIDATES`] (ADR 0609).
    mismatch_candidates_dropped: u64,
    /// The entities each launched request's gap named, kept so a
    /// re-acquisition scouts the same subjects. Bounded by [`RETAINED`].
    launched_entities: BTreeMap<String, Vec<String>>,
    /// Realised and expected basis points per reputation cell — domain,
    /// horizon bucket and regime — the record the reputation book is filled
    /// from (R12-AMBIENT-3111).
    domain_record: BTreeMap<ReputationKey, (f64, f64)>,
    /// The horizon bucket each admitted question was filed under, from its
    /// signal's deadline at admission. Bounded by the queue.
    horizons: BTreeMap<String, &'static str>,
    /// The last measured window per question — units granted and what they
    /// realised — so the next window's marginal value is the gain over
    /// that level and not an average (R12-AMBIENT-3112). Bounded by the
    /// queue.
    last_window: BTreeMap<String, (u32, f64)>,
    acquisitions: VecDeque<AcquisitionRecord>,
    capabilities: VecDeque<CapabilityEntry>,
    /// Every promoted capability by verb (R12-EXPAND-6062, ADR 0158 d15):
    /// the deque above is the recent history, this is the register a
    /// consumer looks a verb up in, and it refuses the same implementation
    /// twice where the deque would hold it twice.
    capability_registry: CapabilityRegistry,
    packages: VecDeque<CompiledReflex>,
    /// The Brain Registry entry of every specialist a NOW surprise can wake,
    /// by specialist (R12-CONTRACT-7086). Checked complete at construction.
    brains: BTreeMap<&'static str, qip_contracts::BrainSpec>,
    /// Model references the learning round found past their drift threshold
    /// since the last sweep, consumed by it (R12-EXPAND-6046).
    drifted_models: Vec<String>,
    /// The latest `WorldModelState` per partition scope the platform's NOW
    /// stage journaled, re-admitted through its contract, and whether its
    /// expiry has already raised a gap (ADR 0227). Bounded by
    /// [`MAX_WORLD_STATE_PARTITIONS`].
    world_states: BTreeMap<String, (qip_contracts::world_model::WorldModelState, bool)>,
    /// The log sequence of the last NOW review read, so a sweep reads each
    /// review once. A sequence, not a cycle: a restarted platform numbers
    /// its cycles from zero again over the log it inherited.
    world_state_cursor: Option<u64>,
    /// The conditional scenario branches held across sweeps, by branch id
    /// (R12-AMBIENT-1142): added from a risk or assumption signal, re-shocked
    /// on each later tape, retired at the signal's expiry. Bounded by
    /// [`MAX_SCENARIO_BRANCHES`].
    scenario_branches: BTreeMap<String, ScenarioBranch>,
    /// The hosted model's reply tally, where one is installed (6040).
    replies: Option<(String, crate::language::ReplyTally)>,
    /// Assumption health by assumption, bounded by [`RETAINED`]: the entry
    /// longest unchallenged leaves first when a new one arrives at the cap.
    assumptions: BTreeMap<String, AssumptionState>,
    /// The ontology the sweep's detectors read (R12-EXPAND-1115).
    ontology: OntologyRegistry,
    /// How many tools the node registered, read once at construction.
    tool_count: usize,
    /// Fill-prediction campaigns opened and not yet concluded, with the
    /// instant each opened, bounded by [`RETAINED`] (R12-EXPAND-6042): a
    /// campaign counted and dropped could never learn what its venue did
    /// next.
    open_campaigns: VecDeque<(TickCampaign, Timestamp)>,
}

impl std::fmt::Debug for ResearchLoop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResearchLoop")
            .field("every_cycles", &self.config.every_cycles)
            .field("queued", &self.desk.queue().len())
            .field("pending", &self.pending.len())
            .field(
                "signer",
                &self.signer.as_ref().map(|s| s.key_id().to_string()),
            )
            .finish_non_exhaustive()
    }
}

/// Tools this node actually has, by the names `plan::AcquisitionAction`
/// resolves them by. Each is a desk in this binary: the discovery desk, the
/// learning desk's fit, the platform's stress tester. Anything else a gap
/// asks for is a tool to build, and is queued as one.
/// How many tools a registry holds, across every kind.
pub fn tool_count(tools: &qip_agents::tools::ToolRegistry) -> usize {
    qip_agents::tools::ToolKind::ALL
        .iter()
        .map(|kind| tools.by_kind(*kind).len())
        .sum()
}

pub fn registered_tools() -> Result<qip_agents::tools::ToolRegistry> {
    registered_tools_holding(&[])
}

/// The tool `plan::AcquisitionAction::FormulateSolver` resolves a quantum
/// backend by, and the classical solver it needs beside it (ADR 0006: a
/// quantum result is scored against the classical baseline, so a node with
/// one and not the other cannot evaluate a formulation).
pub const QUANTUM_BACKEND_TOOL: &str = "quantum-backend";
pub const CLASSICAL_SOLVER_TOOL: &str = "classical-solver";

/// What this process runs beyond the three desks every node has: the
/// classical router's solver always, the in-tree quantum simulator only where
/// the compute settings attached it, and one connector per catalogued source
/// the node polls (R12-EXPAND-6059).
///
/// Derived from the settings the composition root read, never listed. A tool
/// registered here that the process does not run would let a gap that needs
/// it be admitted unblocked and then do nothing; a tool the process runs and
/// leaves out is built again by the desk's queue. `tick-replay` and
/// `venue-adapter` are deliberately absent: the node holds neither
/// (R12-EXPAND-6037), and the desk proposes them as one pack.
pub fn node_tools(
    compute: &qip_kernel::compute_routing::ComputeSettings,
    connector_sources: &[String],
) -> Vec<(String, qip_agents::tools::ToolKind)> {
    use qip_agents::tools::ToolKind;
    let mut held = vec![(CLASSICAL_SOLVER_TOOL.to_string(), ToolKind::Solver)];
    if compute.provider != qip_kernel::compute_routing::QuantumProviderChoice::Off {
        held.push((QUANTUM_BACKEND_TOOL.to_string(), ToolKind::QuantumBackend));
    }
    held.extend(
        connector_sources
            .iter()
            .map(|id| (format!("connector/{id}"), ToolKind::Connector)),
    );
    held
}

/// [`registered_tools`] plus what [`node_tools`] says this process runs.
pub fn registered_tools_holding(
    extra: &[(String, qip_agents::tools::ToolKind)],
) -> Result<qip_agents::tools::ToolRegistry> {
    use qip_agents::tools::{ToolKind, ToolName};
    let mut tools = qip_agents::tools::ToolRegistry::new();
    tools.register(ToolName::parse("source-discovery")?, ToolKind::Connector)?;
    tools.register(ToolName::parse("model-fit")?, ToolKind::ModelEndpoint)?;
    tools.register(ToolName::parse("stress-simulator")?, ToolKind::Simulator)?;
    for (name, kind) in extra {
        tools.register(ToolName::parse(name)?, *kind)?;
    }
    Ok(tools)
}

impl ResearchLoop {
    pub fn new(
        config: ResearchConfig,
        coverage: BTreeMap<String, BTreeSet<String>>,
    ) -> Result<Self> {
        Self::new_holding(config, coverage, &[])
    }

    /// The loop a composition root builds: [`Self::new_holding`] over what
    /// [`node_tools`] reads from the settings the root parsed.
    pub fn new_for_node(
        config: ResearchConfig,
        coverage: BTreeMap<String, BTreeSet<String>>,
        compute: &qip_kernel::compute_routing::ComputeSettings,
        connector_sources: &[String],
    ) -> Result<Self> {
        Self::new_holding(config, coverage, &node_tools(compute, connector_sources))
    }

    /// [`Self::new`] with the tools [`node_tools`] derived from the running
    /// process added to the registry the desk and the brain specs are
    /// checked against.
    pub fn new_holding(
        config: ResearchConfig,
        coverage: BTreeMap<String, BTreeSet<String>>,
        extra_tools: &[(String, qip_agents::tools::ToolKind)],
    ) -> Result<Self> {
        let desk = ExpansionDesk::new(
            DeskConfig {
                quiet_sweeps: 3,
                max_started_sweeps: DESK_MAX_STARTED_SWEEPS as u64,
                jurisdiction: config.jurisdiction.clone(),
                owner: "qip-deepbrain/research".to_string(),
            },
            registered_tools_holding(extra_tools)?,
        )?;
        // Materiality 10%: a detection weaker than that is below the bar and
        // wakes nothing. The activation budget and the held capacity come
        // from the configuration (R12-AMBIENT-7202), defaulting far above
        // what a sweep raises today, so the budget binds only in a storm,
        // which is when it is meant to.
        //
        // A storm is also repeats and noise, not only volume (R12-RES-7107):
        // a repeat of a live deviation is clustered and spends no budget,
        // and a producer whose record is almost all repeats or shed is
        // quarantined, so one detector cannot spend the hour saying one
        // thing. Until 2026-11-23 both were contract code no deployed router
        // turned on.
        let policy = RoutingPolicy::standard(
            1_000,
            config.attention_budget_per_hour,
            Duration::from_hours(1),
            config.attention_held_capacity,
        )?
        .clustering_duplicates()
        .quarantining_producers(ProducerQuarantine::new(
            config.producer_quarantine_min_signals,
            config.producer_quarantine_floor_bp,
        )?);
        // Every specialist a surprise can wake is a registered brain whose
        // tools this node actually has. Refused at start-up rather than at
        // the first wake: a spec naming a tool nobody registered is a brain
        // that would be woken to do work it cannot do.
        let brains = crate::now::specialist_registry()?;
        let tools = registered_tools_holding(extra_tools)?;
        let ontology = sweep_ontology_over(&coverage)?;
        Self::check_ontology(&ontology)?;
        let tool_count = tool_count(&tools);
        for specialist in qip_kernel::now_stage::Specialist::ALL {
            let spec = brains.get(specialist.as_str()).ok_or_else(|| {
                Error::invalid(format!(
                    "the {} specialist has no BrainSpec; register it before it can be woken",
                    specialist.as_str()
                ))
            })?;
            if let Some(missing) = spec.tools.iter().find(|t| {
                !qip_agents::tools::ToolName::parse(t).is_ok_and(|name| tools.get(&name).is_some())
            }) {
                return Err(Error::invalid(format!(
                    "BrainSpec {} names tool `{missing}`, which this node does not register; \
                     register the tool or correct the spec",
                    spec.id
                )));
            }
        }
        Ok(Self {
            desk,
            router: Some(AttentionRouter::new(policy)),
            detectors: DetectorRegistry::standard(),
            precursors: PrecursorScanner::new(),
            precursor_config: PrecursorConfig::default(),
            ambient_model_config: crate::ambient_models::AmbientModelConfig::default(),
            persistence: PersistenceTracker::new(PERSIST_SWEEPS)?,
            beliefs: BeliefWatch::new()?,
            ticks: TickCampaignDetector::new()?,
            now_estimate: NowEstimator::new(0.001, 0.01)?,
            coverage,
            pending: BTreeMap::new(),
            pending_wakes: BTreeMap::new(),
            pending_capital: BTreeMap::new(),
            surprises_seen: 0,
            misses_seen: 0,
            unknowns_live: BTreeMap::new(),
            unknown_questions: BTreeMap::new(),
            breaks_seen: 0,
            sagas_seen: 0,
            issued: 0,
            fills_read: 0,
            slippage_read: 0,
            advisories: VecDeque::new(),
            info_requests: VecDeque::new(),
            candidates: Vec::new(),
            candidate_entities: BTreeMap::new(),
            acquisition_left_bp: 0,
            mismatch_candidates_dropped: 0,
            launched_entities: BTreeMap::new(),
            meta: MetaIntelligence::new(MetaPolicy::default())?,
            compiler: CognitiveCompiler::new(CompilerBounds::default())?,
            signer: None,
            package_store: None,
            draft_store: None,
            campaign_policy: CampaignPolicy::default(),
            started_at: BTreeMap::new(),
            evaluated: BTreeMap::new(),
            charged: BTreeMap::new(),
            granted: BTreeMap::new(),
            domain_record: BTreeMap::new(),
            horizons: BTreeMap::new(),
            last_window: BTreeMap::new(),
            acquisitions: VecDeque::new(),
            capabilities: VecDeque::new(),
            capability_registry: CapabilityRegistry::new(),
            packages: VecDeque::new(),
            brains,
            drifted_models: Vec::new(),
            world_states: BTreeMap::new(),
            world_state_cursor: None,
            scenario_branches: BTreeMap::new(),
            replies: None,
            assumptions: BTreeMap::new(),
            ontology,
            tool_count,
            open_campaigns: VecDeque::new(),
            config,
        })
    }

    /// Refuse an ontology missing a type the sweep's detectors read.
    fn check_ontology(ontology: &OntologyRegistry) -> Result<()> {
        for (family, name, _) in SWEEP_ONTOLOGY {
            if ontology.get_latest(family, name).is_none() {
                return Err(Error::invalid(format!(
                    "the research sweep reads {family:?}.{name}, which the ontology registry \
                     does not hold; register the type before the sweep runs"
                )));
            }
        }
        Ok(())
    }

    /// Run against `ontology` instead of the one [`sweep_ontology_over`]
    /// seeded at construction. The composition root builds the registry and
    /// hands it in, so what the sweep consults is what the process holds;
    /// refused when it lacks a type the sweep's detectors read. Whether it
    /// names every asset class in the coverage map is checked at each sweep,
    /// by [`Self::check_coverage_registered`].
    /// The attention router's record of `producer` (a trigger name): its
    /// reputation in basis points, `None` before it raised a signal or
    /// with no router.
    pub fn producer_reputation_bp(&self, producer: &str) -> Option<u32> {
        self.router
            .as_ref()
            .and_then(|r| r.producer_reputation_bp(producer))
    }

    /// Whether the attention router has quarantined `producer`.
    pub fn is_producer_quarantined(&self, producer: &str) -> bool {
        self.router
            .as_ref()
            .is_some_and(|r| r.is_quarantined(producer))
    }

    /// This loop with its attention router removed (R12-AMBIENT-3027).
    ///
    /// No binary calls it: every deployed loop keeps the router its
    /// constructor built. It exists so the claim "the router's scope is
    /// covered because the router ran" can be tested by taking the router
    /// away from the same loop on the same platform, the way the
    /// organisation suite removes an agent from the roster, rather than by
    /// comparing against a hand-made list of events.
    pub fn without_attention_router(mut self) -> Self {
        self.router = None;
        self
    }

    pub fn with_ontology(mut self, ontology: OntologyRegistry) -> Result<Self> {
        Self::check_ontology(&ontology)?;
        self.ontology = ontology;
        Ok(self)
    }

    /// Refuse a coverage map naming an asset class the ontology does not
    /// hold: the detector would raise a gap about a class nobody registered.
    fn check_coverage_registered(&self) -> Result<()> {
        for class in self
            .coverage
            .keys()
            .filter_map(|key| coverage_asset_class(key))
        {
            if self
                .ontology
                .get_latest(OntologyTypeFamily::Asset, class)
                .is_none()
            {
                return Err(Error::invalid(format!(
                    "the coverage detector reads the asset class `{class}`, which the ontology \
                     registry does not hold; register an Asset type of that name before the \
                     sweep runs"
                )));
            }
        }
        Ok(())
    }

    /// Propose the type an ontology gap wants and register it as a candidate
    /// (R12-EXPAND-6029, R12-EXPAND-1021). The name is the gap's first
    /// affected domain, the family is Event — the type-wanting observations
    /// the mapper raises are fundamental and macro surprises, which are
    /// events the schema has no type for — and the version is one above the
    /// latest the registry holds under that name, so a second sweep raising
    /// the same gap proposes the next version rather than colliding. The
    /// schema is the object shell a candidate starts from; a reviewed
    /// extension (`extend_ontology`) replaces it on a passing evaluation.
    fn propose_type(&mut self, raised: &RaisedGap, signal_id: &str) -> Result<OntologyPatch> {
        let family = OntologyTypeFamily::Event;
        // Named for the subject the observation was about where the mapper
        // recorded one, else for the domain: one candidate per thing the
        // schema could not explain, not one per sweep.
        let subject = raised
            .signal
            .evidence
            .iter()
            .find_map(|e| e.strip_prefix("subject:"))
            .map(str::to_string)
            .or_else(|| raised.signal.affected_domains.first().cloned())
            .unwrap_or_else(|| "market".to_string());
        let name = format!(
            "candidate-{}",
            subject.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
        );
        let latest = self.ontology.get_latest(family, &name);
        let version = latest
            .as_ref()
            .map_or(1, |spec| spec.version.saturating_add(1));
        let mut cited = vec![signal_id.to_string()];
        cited.extend(raised.signal.evidence.iter().cloned());
        let patch = OntologyPatch {
            family,
            name,
            version,
            // Derived from the observation, not a bare shell: the subject
            // and the observation text the schema could not explain travel
            // in the schema itself, so a reader of the registry alone sees
            // what the type was proposed for.
            schema: serde_json::json!({
                "type": "object",
                "candidate": true,
                "derived_from": {
                    "subject": subject,
                    "observation": raised.signal.observation,
                    "gap_class": format!("{:?}", raised.signal.gap_class),
                },
            })
            .to_string(),
            cited_observations: cited,
            rationale: format!(
                "{} ({:?} gap raised by {:?}); no registered type explains it",
                raised.signal.observation, raised.signal.gap_class, raised.trigger
            ),
        };
        patch.validate()?;
        // ADR 0198: a gap registers a type once, at version one, as a
        // candidate. A gap raised again against a name the registry holds
        // proposes the next version and registers nothing: that version
        // enters only through `extend_ontology`, on a passing evaluation,
        // which a repeated gap is not.
        if latest.is_none() {
            self.ontology.register(patch.as_type_spec())?;
        }
        Ok(patch)
    }

    /// The ontology registry the sweep runs against.
    /// Extend a type of the sweep's ontology on a passing evaluation
    /// (R12-EXPAND-6056): the new version cites the evaluation, and an
    /// evaluation that failed, or none, leaves the registry at the version
    /// it held.
    pub fn extend_ontology(
        &mut self,
        family: OntologyTypeFamily,
        name: &str,
        schema: &str,
        description: &str,
        evaluation: &qip_expansion::promotion::EvaluationRecord,
    ) -> Result<u32> {
        self.ontology.extend(
            family,
            name,
            schema,
            description,
            &qip_agents::registries::CitedEvaluation {
                id: format!("evaluation:{}", evaluation.question()),
                passed: evaluation.passed(),
            },
        )
    }

    pub const fn ontology(&self) -> &OntologyRegistry {
        &self.ontology
    }

    /// Sign every reflex package the compiler emits with `signer`, and only
    /// then may one be published. ADR 0110's KMS signer is installed here
    /// when it exists; until then packages are held unsigned.
    pub fn with_package_signer(mut self, signer: Box<dyn PackageSigner + Send>) -> Self {
        self.signer = Some(signer);
        self
    }

    /// Read every NOW review the platform journaled since the last sweep (by
    /// log sequence),
    /// re-admit each `WorldModelState` it carries, keep the newest per
    /// partition, and return the partitions whose state has expired with no
    /// newer one and has not yet raised a gap (ADR 0227, R12-CONTRACT-7075).
    ///
    /// A state that does not re-admit is skipped, not believed: it arrived
    /// through the log, and a projection the contract refuses is not a fact
    /// about the partition. Each expiry is reported once; a newer state for
    /// the partition clears it. Read-only on the platform: nothing here
    /// moves a size or chooses an action.
    fn expired_world_states(
        &mut self,
        platform: &Platform,
        now: Timestamp,
    ) -> Vec<(String, String)> {
        let mut newest = self.world_state_cursor;
        for (sequence, review) in qip_kernel::now_stage::reviews(platform.event_log()) {
            if self.world_state_cursor.is_some_and(|read| sequence <= read) {
                continue;
            }
            newest = newest.max(Some(sequence));
            for fields in review.world_states {
                let Ok(state) = qip_contracts::world_model::WorldModelState::new(fields) else {
                    continue;
                };
                let scope = state.scope.clone();
                match self.world_states.get(&scope) {
                    Some((held, _)) if held.updated_at >= state.updated_at => continue,
                    None if self.world_states.len() >= MAX_WORLD_STATE_PARTITIONS => continue,
                    _ => {
                        self.world_states.insert(scope, (state, false));
                    }
                }
            }
        }
        self.world_state_cursor = newest;
        self.world_states
            .iter_mut()
            .filter(|(_, (state, reported))| !*reported && state.expires_at <= now)
            .map(|(scope, (state, reported))| {
                *reported = true;
                (scope.clone(), state.model.clone())
            })
            .collect()
    }

    /// Hand the next sweep the models the learning round found drifted, so
    /// each raises a `GapTrigger::ModelDrift` gap. Taken by the sweep, so a
    /// drift is reported once per learning round that measured it, not on
    /// every sweep after.
    pub fn note_drifted_models(&mut self, references: impl IntoIterator<Item = String>) {
        self.drifted_models.extend(references);
    }

    /// Judge `model`'s refused and malformed replies each sweep, once
    /// `MODEL_REPLIES_MIN` have accumulated.
    pub fn with_reply_tally(mut self, model: String, tally: crate::language::ReplyTally) -> Self {
        self.replies = Some((model, tally));
        self
    }

    /// Publish signed packages to `store`. Without a signer nothing is
    /// written whatever the store: an unsigned package cannot be loaded.
    /// Replace what the opportunity sentinels watch — the regional pairs,
    /// physical readings and leg sets a deployment names. Refused when the
    /// configuration could not tell a rise from a reading.
    pub fn with_precursors(mut self, config: PrecursorConfig) -> Result<Self> {
        config.validate()?;
        self.precursor_config = config;
        self.precursors = PrecursorScanner::new();
        Ok(self)
    }

    /// The thresholds the always-on ambient models judge by. Refused when
    /// [`crate::ambient_models::AmbientModelConfig::validate`] refuses them,
    /// rather than run on thresholds nobody could have meant.
    pub fn with_ambient_models(
        mut self,
        config: crate::ambient_models::AmbientModelConfig,
    ) -> Result<Self> {
        config.validate()?;
        self.ambient_model_config = config;
        Ok(self)
    }

    pub fn with_package_store(mut self, store: Arc<dyn BlobStore>) -> Self {
        self.package_store = Some(store);
        self
    }

    /// The store an unsigned draft is written to (ADR 0535). Kept apart
    /// from [`Self::with_package_store`] so a draft never sits where
    /// published packages are read.
    pub fn with_draft_store(mut self, store: Arc<dyn BlobStore>) -> Self {
        self.draft_store = Some(store);
        self
    }

    pub const fn meta(&self) -> &MetaIntelligence {
        &self.meta
    }

    pub fn acquisitions(&self) -> impl Iterator<Item = &AcquisitionRecord> {
        self.acquisitions.iter()
    }

    pub fn capabilities(&self) -> impl Iterator<Item = &CapabilityEntry> {
        self.capabilities.iter()
    }

    /// The Capability Registry every promotion is recorded in, by verb.
    pub fn capability_registry(&self) -> &CapabilityRegistry {
        &self.capability_registry
    }

    pub fn packages(&self) -> impl Iterator<Item = &CompiledReflex> {
        self.packages.iter()
    }

    /// The Brain Registry entries of the specialists this loop can wake.
    pub const fn brains(&self) -> &BTreeMap<&'static str, qip_contracts::BrainSpec> {
        &self.brains
    }

    /// The price/belief discrepancy watch (ADR 0346), as the sweeps left it.
    pub const fn belief_watch(&self) -> &BeliefWatch {
        &self.beliefs
    }

    pub const fn desk(&self) -> &ExpansionDesk {
        &self.desk
    }

    pub fn advisories(&self) -> impl Iterator<Item = &Advisory<String>> {
        self.advisories.iter()
    }

    pub fn info_requests(&self) -> impl Iterator<Item = &InfoRequest> {
        self.info_requests.iter()
    }

    pub fn now(&self) -> &NowEstimator {
        &self.now_estimate
    }

    /// Whether a sweep is due on `cycle`. The one statement of the cadence,
    /// read by [`Self::maybe_sweep`] and by the run loop when it holds a due
    /// sweep in the research backlog instead (ADR 0214).
    pub fn due(&self, cycle: u64) -> bool {
        self.config.every_cycles != 0 && cycle.is_multiple_of(self.config.every_cycles)
    }

    /// Run a sweep if this cycle is on the cadence.
    pub fn maybe_sweep(
        &mut self,
        platform: &Platform,
        cycle: u64,
        now: Timestamp,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
    ) -> Result<Option<ResearchRound>> {
        if !self.due(cycle) {
            return Ok(None);
        }
        self.sweep(platform, now, licensed_sources, eligible_jurisdictions)
            .map(Some)
    }

    /// One sweep over the platform's recorded state.
    pub fn sweep(
        &mut self,
        platform: &Platform,
        now: Timestamp,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
    ) -> Result<ResearchRound> {
        let fills: Vec<FillObservation> = platform
            .fill_scores()
            .iter()
            .map(|f| FillObservation {
                venue: f.venue.clone(),
                object_id: f.object_id.to_string(),
                filled_at: f.filled_at,
                trade_error_bps: f.trade_error_bps,
            })
            .collect();
        let slippage = slippage_of(platform);
        self.sweep_over(
            platform,
            &fills,
            &slippage,
            now,
            licensed_sources,
            eligible_jurisdictions,
        )
    }

    /// The sweep's belief-discrepancy step (ADR 0346), taking what the
    /// replay returned so the wiring is testable without a journal. A review
    /// the replay refused is counted on the round and read as no
    /// resolutions in its own position, so one untrusted record neither
    /// blinds the watch nor shifts its count of reviews read. A journal that
    /// could not be read at all is reported on the round and the watch is
    /// not fed, so a refused read does not reset a run in progress.
    fn read_beliefs(
        &mut self,
        replayed: Result<Vec<Result<Vec<Resolution>>>>,
        round: &mut ResearchRound,
    ) -> Vec<Observation> {
        match replayed {
            Ok(reviews) => {
                round.belief_reviews_untrusted = reviews.iter().filter(|r| r.is_err()).count();
                let read: Vec<&[Resolution]> = reviews
                    .iter()
                    .map(|review| review.as_ref().map_or(&[][..], Vec::as_slice))
                    .collect();
                let raised = self.beliefs.feed(&read);
                round.belief_discrepancies = raised.len();
                raised
            }
            Err(error) => {
                round.belief_reviews_refused = Some(error.message().to_string());
                Vec::new()
            }
        }
    }

    /// The sweep, over fills and slippage the caller read. `sweep` reads them
    /// from the platform; a test hands a campaign the fills a paper venue
    /// would have produced without running a book to produce them, through
    /// the identical path.
    pub fn sweep_over(
        &mut self,
        platform: &Platform,
        fills: &[FillObservation],
        slippage: &[SlippageObservation],
        now: Timestamp,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
    ) -> Result<ResearchRound> {
        // The federation's resolutions, off the log, each review checked on
        // its own (ADR 0346, R12-EXPAND-6067).
        let beliefs = federation_stage::replay_each(platform).map(|reviews| {
            reviews
                .into_iter()
                .map(|review| review.map(|review| review.resolved))
                .collect::<Vec<_>>()
        });
        self.sweep_with_beliefs(
            platform,
            fills,
            slippage,
            now,
            licensed_sources,
            eligible_jurisdictions,
            beliefs,
        )
    }

    /// [`Self::sweep_over`] with the federation's resolutions already read,
    /// so a test can hand the sweep reviews no cycle it could run would
    /// produce on demand, through the identical path to the desk.
    #[allow(clippy::too_many_arguments)]
    fn sweep_with_beliefs(
        &mut self,
        platform: &Platform,
        fills: &[FillObservation],
        slippage: &[SlippageObservation],
        now: Timestamp,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
        beliefs: Result<Vec<Result<Vec<Resolution>>>>,
    ) -> Result<ResearchRound> {
        let metrics = platform.telemetry().metrics.clone();
        let mut round = ResearchRound::default();
        // The registries this sweep runs against, consulted before any
        // detector reads: an ontology that lost a type stops the sweep by
        // name rather than letting a detector read an unregistered shape.
        Self::check_ontology(&self.ontology)?;
        self.check_coverage_registered()?;
        round.registries = RegistryCounts {
            sources: licensed_sources.len(),
            ontology_types: self.ontology.type_count(),
            tools: self.tool_count,
            brains: self.brains.len(),
        };
        let mut observations: Vec<Observation> = Vec::new();

        // --- the anomaly path: the deep brain's own sweep over prices -----
        let mut context = DetectionContext::new(now);
        for (subject, prices) in platform.price_history() {
            let from = prices.len().saturating_sub(SWEEP_PRICES);
            context = context.with_prices(subject.clone(), prices[from..].to_vec());
        }
        // Reference-data fields the world model holds as numeric features
        // (`reference/<field>`, recorded by the kernel from every reference
        // update it observes), as the named observations the fundamental
        // surprise detector reads (R12-EXPAND-6029). Until 2026-10-25 the
        // context carried prices alone, so that detector ran over nothing
        // and no observation ever wanted a type.
        {
            let world = platform.world();
            let features = world.features();
            let reference: Vec<String> = features
                .definitions()
                .filter(|f| f.name.starts_with(REFERENCE_FEATURE_PREFIX))
                .map(|f| f.name.clone())
                .collect();
            for feature in reference {
                let field = &feature[REFERENCE_FEATURE_PREFIX.len()..];
                for subject in features.subjects_with(&feature, now, now) {
                    let values: Vec<f64> = features
                        .history(&feature, &subject, now)
                        .iter()
                        .map(|v| v.value)
                        .collect();
                    let from = values.len().saturating_sub(SWEEP_PRICES);
                    context = context
                        .with_observations(format!("{subject}/{field}"), values[from..].to_vec());
                }
            }
        }
        let anomalies = self.detectors.detect_all(&context);
        round.anomalies = anomalies.len();
        // The opportunity sentinels (R12-AMBIENT-3069, ADR 0434): the same
        // statistics below their thresholds, remembered across sweeps, and
        // a run rising toward one raised before the detector fires. A
        // subject any detector flagged this sweep is the anomaly path's.
        let precursors_now: Vec<Precursor> = if self.config.opportunity_sentinel {
            let flagged: BTreeSet<String> = anomalies.iter().map(|a| a.subject.clone()).collect();
            let scores = precursor::score(&context, &self.precursor_config);
            self.precursors
                .observe(&scores, &flagged, &self.precursor_config, now)
        } else {
            Vec::new()
        };
        let mut members: Vec<(String, Observation)> = Vec::new();
        let mut readings: Vec<Reading> = Vec::new();
        let mut flagged: BTreeSet<String> = BTreeSet::new();
        let mut by_detector: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for anomaly in &anomalies {
            flagged.insert(anomaly.subject.clone());
            by_detector
                .entry(anomaly.detector.as_str())
                .or_default()
                .insert(anomaly.subject.as_str());
            readings.push(Reading {
                subject: anomaly.subject.clone(),
                source: anomaly.detector.clone(),
                up: anomaly.observed > anomaly.expected,
            });
            for observation in
                split_by_wanting(crate::signal_mapper::anomaly_to_observation(anomaly))
            {
                members.push((anomaly.subject.clone(), observation));
            }
        }
        observations.extend(anomaly_clusters(&members, CLUSTER_SUBJECTS)?);
        observations.extend(members.into_iter().map(|(_, o)| o));
        observations.extend(contradictions(&readings));
        observations.extend(self.persistence.observe(&flagged));
        // The price/belief discrepancy (ADR 0346): the federation's
        // resolutions, off the log, each review checked on its own. An
        // untrusted review is counted and skipped in place; a journal that
        // cannot be read is reported and the watch is not fed.
        observations.extend(self.read_beliefs(beliefs, &mut round));

        // --- calibration, declines, refusals, fills, coverage -------------
        if let Some(calibration) = platform.calibration() {
            observations.extend(low_confidence(
                &calibration.hit_rate_by_class,
                calibration.evaluated,
                MIN_EVALUATED,
                HIT_RATE_FLOOR,
            )?);
            observations.extend(incompetent_specialists(
                &calibration.hit_rate_by_agent,
                calibration.evaluated,
                MIN_EVALUATED,
                HIT_RATE_FLOOR,
            )?);
        }
        let declines: Vec<(&str, bool, qip_twin::value::Simulated<Decimal>)> = platform
            .declined_scores()
            .iter()
            .map(|d| (d.gate.as_str(), d.regret, d.would_have_earned))
            .collect();
        observations.extend(veto_observations(&declines)?);
        let refusals: Vec<Refusal> = platform
            .feasibility_refusals()
            .iter()
            .map(|r| Refusal {
                venue: r.venue.clone(),
                constraint: r.constraint.clone(),
            })
            .collect();
        observations.extend(refusal_clusters(&refusals, MIN_REFUSALS)?);
        let residuals: Vec<Residual> = fills
            .iter()
            .filter_map(|f| {
                f.trade_error_bps.map(|bps| Residual {
                    subject: f.venue.clone(),
                    error_bps: bps,
                })
            })
            .collect();
        observations.extend(unexplained_residuals_priced(
            &residuals,
            &fill_notionals(platform)?,
            RESIDUAL_BPS,
        )?);
        observations.extend(model_drift(&std::mem::take(&mut self.drifted_models)));
        observations.extend(world_state_expired(
            &self.expired_world_states(platform, now),
        ));
        if let Some((model, tally)) = &self.replies
            && let Some(counts) = tally.take_at_least(MODEL_REPLIES_MIN)
        {
            observations.extend(model_error_rate(
                model,
                counts.total(),
                counts.failed(),
                MODEL_REPLIES_MIN,
                MODEL_ERROR_RATE,
            )?);
        }
        // A shrunken list means the platform retained fewer scores than were
        // read; read them all again rather than index past the end.
        if fills.len() < self.fills_read {
            self.fills_read = 0;
        }
        let threshold = Decimal::from_f64(RESIDUAL_BPS)
            .ok_or_else(|| Error::numeric("the residual threshold has no decimal form"))?;
        // Every campaign this sweep opens, kept rather than only counted
        // (RM-P9-08): each becomes the observation the curriculum queues a
        // tick replay from, below. Counted alone, a venue whose twin kept
        // missing raised a counter and no research, and the residual that
        // opened the campaign stayed the loss nobody could explain.
        let mut opened_campaigns: Vec<TickCampaign> = Vec::new();
        for fill in &fills[self.fills_read..] {
            let instruments = BTreeSet::from([fill.object_id.clone()]);
            let mut opened: Vec<TickCampaign> = Vec::new();
            if let Some(c) = self.ticks.observe_venue(&fill.venue, instruments.clone()) {
                opened.push(c);
            }
            if let Some(bps) = fill.trade_error_bps
                && let Some(residual) = Decimal::from_f64(bps)
                && let Some(c) = self.ticks.observe_residual(
                    TickCampaignTrigger::FillPredictionError,
                    residual,
                    threshold,
                    Some(&fill.venue),
                    instruments,
                )?
            {
                opened.push(c);
            }
            for campaign in opened {
                round.campaigns_opened += 1;
                metrics.count(
                    names::TICK_CAMPAIGNS_OPENED,
                    labels([("trigger", campaign_str(campaign.trigger))]),
                );
                opened_campaigns.push(campaign);
            }
        }
        self.fills_read = fills.len();
        // Slippage against arrival, a trigger production never fed until
        // 2026-10-11 (R12-EXPAND-6069): each paper fill once, by venue.
        if slippage.len() < self.slippage_read {
            self.slippage_read = 0;
        }
        for fill in &slippage[self.slippage_read..] {
            // Basis points to the detector's fraction of price.
            let Some(fraction) = Decimal::from_f64(fill.slippage_bps / 10_000.0) else {
                continue;
            };
            if let Some(c) = self.ticks.observe_slippage(
                fraction,
                Some(&fill.venue),
                BTreeSet::from([fill.object_id.clone()]),
            ) {
                round.campaigns_opened += 1;
                metrics.count(
                    names::TICK_CAMPAIGNS_OPENED,
                    labels([("trigger", campaign_str(c.trigger))]),
                );
                opened_campaigns.push(c);
            }
        }
        self.slippage_read = slippage.len();
        // Conclude the campaigns earlier sweeps opened whose venue has been
        // re-measured since, then keep this sweep's for a later one.
        self.conclude_campaigns(platform, fills, now, &mut round)?;
        for campaign in &opened_campaigns {
            if campaign.trigger == TickCampaignTrigger::FillPredictionError
                && campaign.venue.is_some()
            {
                if self.open_campaigns.len() == RETAINED {
                    self.open_campaigns.pop_front();
                }
                self.open_campaigns.push_back((campaign.clone(), now));
            }
        }
        // One observation per trigger and venue, not one per campaign: a
        // venue whose twin misses a dozen fills is one question that stays
        // raised, not a dozen duplicates the desk would refuse.
        observations.extend(campaigns::observations(&opened_campaigns)?);
        let covered: BTreeSet<String> = platform.price_history().keys().cloned().collect();
        // The causal drivers the graph holds now, beside the catalogue's
        // static dimensions (ADR 0345): read each sweep because the graph
        // grows between sweeps and the catalogue does not.
        let instruments: BTreeSet<String> = self.coverage.values().flatten().cloned().collect();
        let mut measured = self.coverage.clone();
        {
            let world = platform.world();
            measured.extend(causal_driver_universe(
                world
                    .causal()
                    .edges()
                    .iter()
                    .filter(|edge| edge.recorded_at <= now && !edge.retired_by(now))
                    .map(|edge| (edge.cause.as_str(), edge.effect.as_str())),
                &instruments,
            ));
        }
        observations.extend(coverage(&measured, &covered, COVERAGE_FLOOR)?);

        // --- evidence: the world fabric the connectors feed ---------------
        round.evidence_held = platform.evidence_held();
        for finding in platform.evidence_poisoning(now, &PoisoningThresholds::default()) {
            *round.poisoning.entry(finding.class.as_str()).or_default() += 1;
            observations.push(poisoning_observation(&finding));
        }
        // --- contested evidence, and the links that would settle it -------
        // The kernel's knowledge deltas are decoded from the log rather than
        // handed over in memory (R12-EXPAND-6039): the deep brain reads the
        // same record a second brain would, so the hop is the one it tests.
        // A contest the fabric still holds is a data gap — a source that
        // would settle it is wanting — and a contested subject the causal
        // graph holds no live claim into is a causal gap beside it
        // (R12-EXPAND-6011): two detectors, because until 2026-10-25 both
        // were read off one direction-of-price split and a disagreement
        // between sources about a fact raised nothing at all.
        // A delta that does not decode is counted on the round and the
        // sweep goes on without the deltas: the kernel refuses to rebuild a
        // fabric over such a frame, but a sweep that stopped on it would
        // disable every other detector for as long as the log retained one
        // bad frame, which is a louder failure than the one it reports.
        // R12-EXPAND-6066: the breaks that halted a cell, read off the log
        // past the ones already raised; one execution gap per cell.
        match platform.reconciliation_break_records() {
            Ok(records) => {
                let fresh: Vec<(String, String)> = records
                    .iter()
                    .skip(self.breaks_seen)
                    .map(|r| (r.cell.clone(), r.record_id.clone()))
                    .collect();
                self.breaks_seen = records.len();
                round.reconciliation_breaks = fresh.len();
                observations.extend(reconciliation_breaks(&fresh));
            }
            Err(error) => round.reconciliation_breaks_refused = Some(error.message().to_string()),
        }
        // R12-EXPAND-6066: sagas that ended without completing, read the same
        // way; one execution gap per venue.
        match platform.saga_outcome_records() {
            Ok(records) => {
                let fresh: Vec<(String, String)> = records
                    .iter()
                    .skip(self.sagas_seen)
                    .map(|r| (r.venue.clone(), r.record_id.clone()))
                    .collect();
                self.sagas_seen = records.len();
                round.failed_sagas = fresh.len();
                observations.extend(failed_sagas(&fresh));
            }
            Err(error) => round.failed_sagas_refused = Some(error.message().to_string()),
        }
        let deltas = match platform.knowledge_deltas() {
            Ok(deltas) => deltas,
            Err(error) => {
                round.knowledge_deltas_refused = Some(error.message().to_string());
                Vec::new()
            }
        };
        round.knowledge_deltas = deltas.len();
        round.knowledge_conflicts = deltas.iter().filter(|d| !d.conflicts.is_empty()).count();
        let contested: Vec<ContestedKey> = platform
            .contested_claims(&deltas)
            .into_iter()
            .map(|claim| ContestedKey {
                subject: claim.key.subject,
                attribute: claim.key.attribute,
                hypotheses: claim.hypotheses,
                deltas: claim.deltas,
            })
            .collect();
        round.contested_claims = contested.len();
        observations.extend(contested_evidence(&contested));
        let explained =
            platform.causally_explained(contested.iter().map(|c| c.subject.as_str()), now);
        let missing = missing_causal_links(&contested, &explained);
        round.unexplained_subjects = missing.len();
        observations.extend(missing);
        // R12-EXPAND-6011: the same question over the platform's own anomaly
        // detectors, which run on the default path; the contested form above
        // waits on a fabric a connector feeds.
        let anomalous_explained =
            platform.causally_explained(flagged.iter().map(String::as_str), now);
        let unexplained = unexplained_anomalies(&flagged, &anomalous_explained);
        round.unexplained_anomalies = unexplained.len();
        observations.extend(unexplained);
        // R12-EXPAND-6044: a thesis the symbolic rule pack refused that LEARN
        // then credited is a contradiction between the platform's theory and
        // its evidence. The kernel journals it as a theory delta and this is
        // the reader: each delta becomes a contradiction gap naming the rule,
        // which is the revision task the requirement asks for. A delta that
        // does not decode is counted and the sweep goes on, as with the
        // knowledge deltas above.
        let theory = match platform.theory_deltas() {
            Ok(deltas) => deltas,
            Err(error) => {
                round.theory_deltas_refused = Some(error.message().to_string());
                Vec::new()
            }
        };
        round.theory_deltas = theory.len();
        observations.extend(theory_contradictions(&theory));
        // R12-EXPAND-6031: the knowledge graph holds typed relationships
        // across domains and until this call nothing walked them. A chain
        // crossing three or more domains that the causal graph does not
        // claim end to end is a hypothesis the platform has recorded the
        // facts for and never stated, so it is raised as a causal gap
        // carrying the chain's lineage; a chain the graph already claims is
        // not. Synthesis reads the graph as of `now` and proposes; no
        // causal edge is claimed from it.
        let synthesised = {
            let world = platform.world();
            qip_world_model::synthesis::cross_domain_hypotheses(&world, now)
        };
        round.cross_domain_hypotheses = synthesised.len();
        let links = cross_domain_links(&synthesised);
        round.cross_domain_raised = links.len();
        observations.extend(links);

        // --- the market's specialist proposals -----------------------------
        if let Some(calibration) = platform.calibration()
            && calibration.evaluated >= MIN_EVALUATED
        {
            // Each class's own exposure (ADR 0158 decisions 7-8), not the
            // whole book's equity for every class: the weight must rank the
            // money a class's error is applied to. A class with no
            // instrument of its own carries zero and proposes nothing.
            let exposure = platform.class_exposure();
            let residuals: Vec<DomainResidual> = calibration
                .hit_rate_by_class
                .iter()
                .filter(|(_, rate)| rate.is_finite() && **rate < HIT_RATE_FLOOR)
                .map(|(class, rate)| DomainResidual {
                    domain: class.clone(),
                    residual: (HIT_RATE_FLOOR - rate) / HIT_RATE_FLOOR,
                    exposure: exposure
                        .by_class
                        .get(class)
                        .copied()
                        .unwrap_or(Decimal::ZERO),
                })
                .collect();
            for proposal in self.meta.propose_specialists(&residuals)? {
                round.specialists_proposed += 1;
                metrics.count(META_SPECIALISTS_PROPOSED, labels([]));
                observations.push(Observation {
                    trigger: GapTrigger::LowConfidence,
                    wanting: vec![Wanting::Specialist],
                    observation: format!(
                        "belief class `{}` needs a specialist population: its residual error is \
                         economically meaningful",
                        proposal.domain
                    ),
                    affected_domains: vec![proposal.domain.clone()],
                    evidence: vec![
                        "meta:specialist_proposal".to_string(),
                        format!("economic_weight:{}", proposal.economic_weight),
                    ],
                    severity: proposal.residual,
                    // The residual as a share of the book it is applied to,
                    // on the anomaly mapper's [0, 100] scale.
                    economic_value: Decimal::from_f64(proposal.residual * 100.0)
                        .unwrap_or(Decimal::ZERO),
                    // The same residual is also what the book carries while
                    // the class goes unmodelled: an error the desk sizes
                    // against. Equal to the economic figure here because one
                    // measurement states both; the anomaly mapper is where
                    // the two part.
                    risk_value: Decimal::from_f64(proposal.residual * 100.0)
                        .unwrap_or(Decimal::ZERO),
                });
            }
        }

        // --- NOW: three domains from the readings already taken -----------
        let subjects = platform.price_history().len().max(1) as f64;
        let market: Vec<f64> = by_detector
            .values()
            .map(|s| s.len() as f64 / subjects)
            .collect();
        let mut execution: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
        for r in &residuals {
            let slot = execution.entry(r.subject.as_str()).or_default();
            slot.0 += r.error_bps.abs();
            slot.1 += 1;
        }
        let execution: Vec<f64> = execution.values().map(|(s, n)| s / *n as f64).collect();
        let beliefs: Vec<f64> = platform
            .calibration()
            .map(|c| c.hit_rate_by_class.values().copied().collect())
            .unwrap_or_default();
        for (domain, values) in crate::now::DOMAINS
            .into_iter()
            .zip([market, execution, beliefs])
        {
            if values.is_empty() && self.now_estimate.estimate(domain).is_none() {
                continue;
            }
            let estimate = self.now_estimate.observe(domain, &values)?;
            metrics.gauge(
                names::NOW_STATE,
                labels([("domain", domain)]),
                estimate.mean,
            );
            metrics.gauge(
                names::NOW_UNCERTAINTY,
                labels([("domain", domain)]),
                estimate.std_dev(),
            );
            round
                .now
                .insert(domain, (estimate.mean, estimate.std_dev()));
        }

        // --- raise, emit, route, admit ------------------------------------
        let mut raised_now: Vec<RaisedGap> = Vec::new();
        for observation in observations {
            let trigger = observation.trigger;
            match raise(observation) {
                Ok(raised) => raised_now.push(raised),
                Err(_) => {
                    round.unclassified += 1;
                    metrics.count(
                        names::RESEARCH_UNCLASSIFIED,
                        labels([("trigger", trigger_str(trigger))]),
                    );
                }
            }
        }
        round.raised = raised_now.len();
        // The NOW Brain's surprises since the last sweep (AMBIENT-3079): each
        // becomes one signal per specialist it should wake, routed through
        // the same router and the same budget as every gap, so a storm of
        // surprises is deferred or shed on the record rather than waking
        // everything at once.
        let (surprises, newest, lost) = platform.now_brain().surprises_since(self.surprises_seen);
        round.now_surprises = surprises.len();
        round.now_surprises_lost = lost;
        let mut routable: Vec<(Option<RaisedGap>, AmbientSignal)> = Vec::new();
        for surprise in surprises {
            for (specialist, signal) in
                crate::now::surprise_signals(surprise, now, self.config.signal_ttl)?
            {
                self.pending_wakes
                    .insert(signal.id().to_string(), specialist);
                routable.push((None, signal));
            }
        }
        self.surprises_seen = newest;
        // The forecast sentinel (R12-AMBIENT-3066): every forecast the
        // lattice resolved outside the interval it held is reality departing
        // from an expected future state at that horizon, raised as an
        // assumption signal — the model that expected otherwise is the
        // assumption — and routed like everything else. Off, the queue is
        // read through and nothing is raised, so turning it back on does not
        // replay a backlog as if it were fresh.
        let (misses, newest, lost) = platform.lattice().misses_since(self.misses_seen);
        if self.config.forecast_sentinel {
            round.forecast_misses = misses.len();
            round.forecast_misses_lost = lost;
            for miss in misses {
                match forecast_miss_signal(miss, now, self.config.signal_ttl, &mut self.issued) {
                    Ok(signal) => routable.push((None, signal)),
                    Err(error) => round.forecast_misses_refused.push(format!(
                        "{}: {}",
                        miss.forecast_id,
                        error.message()
                    )),
                }
            }
        }
        self.misses_seen = newest;
        // The curiosity sentinel (R12-AMBIENT-3073): what the platform can
        // measure it does not know — a component with too thin a record to
        // estimate, a model no better than a coin, an instrument whose
        // capacity at size is unscored, an unsettled regime boundary — is a
        // research task raised now, the one an answer is worth most on
        // first. The exploration desk ranks probes from the same measure
        // but only under a capital budget, which is zero by default, so on
        // a default deployment this is the only reader the measure has. At
        // most as many per sweep as the desk has probe slots, and none for
        // a subject whose earlier signal is still live.
        //
        // Each is routed *with its gap*. Routed bare, as it was until
        // 2026-11-22, the router's activation found nothing pending and the
        // sweep moved on: the unknown was announced and nothing was asked
        // to resolve it. With the gap, an activation admits a research
        // question to the desk under the plan and tools its class asks for,
        // and prices an information request that `launch_ranked` hands the
        // discovery desk as a scout job.
        self.unknowns_live.retain(|_, expiry| *expiry > now);
        if self.config.curiosity_sentinel {
            let ranked = rank_unknowns(platform.unknowns(now), &self.unknowns_live, &|u| {
                platform.resolution_value(u)
            });
            for unknown in ranked {
                let subject = unknown.subject.clone();
                let raised = unknown_gap(&unknown).and_then(|gap| {
                    unknown_signal(
                        &subject,
                        unknown.kind,
                        unknown.uncertainty,
                        now,
                        self.config.signal_ttl,
                        &mut self.issued,
                    )
                    .map(|signal| (gap, signal))
                });
                match raised {
                    Ok((gap, signal)) => {
                        self.unknowns_live.insert(subject.clone(), signal.expiry());
                        self.unknown_questions.insert(
                            signal.id().to_string(),
                            (subject.clone(), qip_expansion::desk::question_for(&gap)),
                        );
                        round.unknowns_raised.insert(subject, unknown.uncertainty);
                        routable.push((Some(gap), signal));
                    }
                    Err(error) => round
                        .unknowns_refused
                        .push(format!("{subject}: {}", error.message())),
                }
            }
        }
        // The pre-limit sentinel (R12-AMBIENT-3070): a limit the book is
        // approaching — inside it, past its warning threshold — is a risk
        // review raised now, while a smaller order still fixes it, rather
        // than a breach the pre-trade veto reports once nothing can be
        // sent. Routed like every other signal, so a book sitting at 90% of
        // every limit at once is deferred on the record rather than waking
        // a review per sweep per limit.
        let state = platform.risk_state_from(platform.risk_figures());
        let check = platform.limits().check(&state);
        for (signal, utilisation) in
            limit_approach_signals(&check, now, self.config.signal_ttl, &mut self.issued)?
        {
            round
                .limit_warnings
                .insert(signal.subject().to_string(), utilisation);
            routable.push((None, signal));
        }
        for found in precursors_now {
            routable.push((
                None,
                precursor_signal(&found, now, self.config.signal_ttl, &mut self.issued)?,
            ));
            round.precursors.push(found);
        }
        // The always-on ambient models (R12-AMBIENT-1180, ADR 0478): a
        // forecast, a path simulation and a weak-signal scan over the same
        // windows the anomaly path read, every sweep, each signal under a
        // scheduled trigger naming its model — nothing had to happen first.
        if self.config.ambient_models {
            let windows: BTreeMap<String, Vec<f64>> = platform
                .price_history()
                .iter()
                .map(|(subject, prices)| {
                    let from = prices.len().saturating_sub(SWEEP_PRICES);
                    (subject.clone(), prices[from..].to_vec())
                })
                .collect();
            let report = crate::ambient_models::run(
                &self.ambient_model_config,
                &windows,
                now,
                self.config.signal_ttl,
                &mut self.issued,
            )?;
            for signal in &report.signals {
                routable.push((None, signal.clone()));
            }
            round.ambient_models = Some(report);
        }
        // The capital sentinel (R12-AMBIENT-3072): the DECIDE stage's
        // pre-positioning plan, one capital-preparation signal per
        // recommended movement. A plan that cannot be built is counted, not
        // raised past: the sweep's other work does not wait on the treasury.
        if self.config.capital_sentinel {
            match platform.pre_position(now, self.config.capital_horizon) {
                Ok(plan) => {
                    for planned in &plan.moves {
                        let movement = CapitalMovement {
                            from: planned.from.to_string(),
                            to: planned.to.to_string(),
                            kind: format!("{:?}", planned.kind),
                            amount_base: planned.amount_base,
                            net_value: planned.net_value,
                            benefit_lower_bound: planned.benefit_lower_bound,
                            instruct_at: planned.instruct_at,
                            needed_by: planned.needed_by,
                        };
                        let (signal, advice) = capital_signal(
                            &movement,
                            plan.base_currency().to_string(),
                            now,
                            self.config.signal_ttl,
                            &mut self.issued,
                        )?;
                        self.pending_capital.insert(signal.id().to_string(), advice);
                        routable.push((None, signal));
                    }
                }
                Err(_) => metrics.count(
                    names::RESEARCH_UNCLASSIFIED,
                    labels([("trigger", "capital_plan")]),
                ),
            }
        }
        // What each question's gap measured this sweep: the market's
        // information value for a bid, read before the gaps move into the
        // desk.
        let mut severity_now: BTreeMap<String, u32> = BTreeMap::new();
        for raised in &raised_now {
            severity_now.insert(
                qip_expansion::desk::question_for(raised),
                basis_points(raised.signal.severity)?,
            );
        }
        let challenged: Vec<(String, &'static str)> = raised_now
            .iter()
            .filter(|r| signal_class(r.trigger) == SignalClass::Assumption)
            .map(|r| (qip_expansion::desk::question_for(r), trigger_str(r.trigger)))
            .collect();
        self.hold_assumptions(&challenged, now, &metrics, &mut round);
        for raised in raised_now {
            let signal = self.emit(&raised, now)?;
            // An ontology gap is a type the schema lacks (R12-EXPAND-6029):
            // the sweep proposes it as a validated patch citing the signal
            // and registers the candidate, versioned above what the registry
            // holds (R12-EXPAND-1021), so the registry grows from a gap on
            // the record rather than staying the catalogue it started with.
            // A refusal is counted, not fatal: the gap is still routed.
            if raised.signal.gap_class == GapClass::Ontology {
                match self.propose_type(&raised, signal.id()) {
                    Ok(patch) => round.ontology_patches.push(patch),
                    Err(error) => round.ontology_patches_refused.push(format!(
                        "{}: {}",
                        signal.id(),
                        error.message()
                    )),
                }
            }
            routable.push((Some(raised), signal));
        }
        for (raised, signal) in routable {
            if let Some(raised) = raised {
                self.pending.insert(
                    signal.id().to_string(),
                    (raised, signal.expiry(), signal.urgency_bp()),
                );
            }
            // With no router nothing is decided: no event, so no activation
            // and, below, no attention finding to cover the scope by.
            let events = match self.router.as_mut() {
                Some(router) => router.route(&signal, now)?,
                None => Vec::new(),
            };
            round.signals.push(signal.clone());
            round.attention_events.extend(events.iter().cloned());
            if !events.iter().any(|e| e.signal_id == signal.id()) {
                // Below materiality: not an activation and not a loss.
                self.pending.remove(signal.id());
                self.unknown_questions.remove(signal.id());
                self.pending_wakes.remove(signal.id());
                self.pending_capital.remove(signal.id());
            }
            for event in events {
                let pathway = pathway_str(event.pathway);
                let disposition = disposition_str(event.disposition);
                *round.attention.entry((pathway, disposition)).or_default() += 1;
                metrics.count(
                    names::AMBIENT_ATTENTION,
                    labels([("pathway", pathway), ("disposition", disposition)]),
                );
                match event.disposition {
                    Disposition::Deferred => {}
                    // A clustered gap is a re-raise of one the router already
                    // routed. It spends no attention, but the desk still
                    // hears it: the desk is what declines a retired question
                    // raised again and refreshes a queued one's deadline,
                    // and a re-raise it never heard would leave both to the
                    // router, which knows neither. Nothing else a clustered
                    // signal carries — a specialist wake, a capital move —
                    // is acted on twice.
                    Disposition::Clustered => {
                        self.pending_wakes.remove(&event.signal_id);
                        self.pending_capital.remove(&event.signal_id);
                        self.unknown_questions.remove(&event.signal_id);
                        if let Some((gap, deadline, stated_urgency)) =
                            self.pending.remove(&event.signal_id)
                        {
                            let AuthorityBoundary::AdvisoryOnly = event.authority;
                            self.admit(
                                gap,
                                deadline,
                                stated_urgency,
                                event.pathway,
                                &event.feedback_link,
                                now,
                                &metrics,
                                &mut round,
                                licensed_sources,
                                eligible_jurisdictions,
                            )?;
                        }
                    }
                    Disposition::Shed | Disposition::Expired | Disposition::Quarantined => {
                        self.pending.remove(&event.signal_id);
                        self.unknown_questions.remove(&event.signal_id);
                        self.pending_wakes.remove(&event.signal_id);
                        self.pending_capital.remove(&event.signal_id);
                    }
                    Disposition::Activated => {
                        if let Some(specialist) = self.pending_wakes.remove(&event.signal_id) {
                            // Only a registered brain is woken. Construction
                            // proved every specialist has a spec, so this
                            // refusal is the record of a registry that lost
                            // one, not a path that runs.
                            if !self.brains.contains_key(specialist.as_str()) {
                                return Err(Error::invalid(format!(
                                    "the {} specialist was woken with no BrainSpec registered",
                                    specialist.as_str()
                                )));
                            }
                            round
                                .woken
                                .insert(event.signal_id.clone(), specialist.as_str());
                            *round.now_wakes.entry(specialist.as_str()).or_default() += 1;
                            metrics.count(
                                crate::now::NOW_WAKES,
                                labels([("specialist", specialist.as_str())]),
                            );
                            // A wake is work, not a count (R12-AMBIENT-3079):
                            // the woken brain is handed the surprise as a
                            // research question of its own, offered to the
                            // desk under its registered spec, so what the
                            // specialist is to do is a queued item with a
                            // plan and a budget rather than a tick on a
                            // counter that nothing reads.
                            let AuthorityBoundary::AdvisoryOnly = event.authority;
                            if let Some(question) = self.wake_specialist(
                                specialist,
                                &signal,
                                &event.feedback_link,
                                now,
                                &metrics,
                                &mut round,
                                licensed_sources,
                                eligible_jurisdictions,
                            )? {
                                round.wake_items.insert(specialist.as_str(), question);
                            }
                            continue;
                        }
                        // Dispatch by pathway (R12-AMBIENT-3065): a capital
                        // signal is advice for the treasury, not a research
                        // gap, so it is filed as an advisory and recorded on
                        // the round rather than offered to the desk.
                        if event.pathway == Pathway::CapitalPreparation {
                            if let Some(advice) = self.pending_capital.remove(&event.signal_id) {
                                self.file_advisory(
                                    format!(
                                        "{:?}: move {} {} to {} by {}",
                                        event.pathway,
                                        advice.amount_base,
                                        advice.kind,
                                        advice.to,
                                        advice.instruct_at.to_date_string(),
                                    ),
                                    &event.feedback_link,
                                );
                                round.capital_advice.push(advice);
                            }
                            continue;
                        }
                        let Some((gap, deadline, stated_urgency)) =
                            self.pending.remove(&event.signal_id)
                        else {
                            continue;
                        };
                        // Irrefutable while attention has one authority: a
                        // second variant would be the first activation that
                        // could act, and it stops compiling here first.
                        let AuthorityBoundary::AdvisoryOnly = event.authority;
                        // The advisory is filed under the event's feedback
                        // link, so its outcome joins back to the decision
                        // that woke it (R12-CONTRACT-7079).
                        self.admit(
                            gap,
                            deadline,
                            stated_urgency,
                            event.pathway,
                            &event.feedback_link,
                            now,
                            &metrics,
                            &mut round,
                            licensed_sources,
                            eligible_jurisdictions,
                        )?;
                        // What the activation set in motion, read back from
                        // the desk rather than assumed: an unknown whose
                        // question the desk refused is not recorded as work.
                        if let Some((subject, question)) =
                            self.unknown_questions.remove(&event.signal_id)
                            && self.desk.queue().entry(&question).is_some()
                        {
                            round.unknown_tasks.insert(subject, question);
                        }
                    }
                }
            }
        }

        // --- conditional scenarios: what the signal's move would do again --
        self.conditional_scenarios(platform, &metrics, &mut round, now)?;

        // --- curiosity: rank every candidate, then launch ------------------
        // The federation's own questions join the gaps' before the ranking, so
        // a disagreement over capital at stake competes for the same budget.
        self.admit_federation_requests(
            platform.federation_information_requests(),
            now,
            &metrics,
            &mut round,
            licensed_sources,
        )?;
        // And DECIDE's own uncertain decisions (R12-AMBIENT-3104): a leg the
        // platform sized while no surer of it than a coin competes for the
        // same budget, at the cheapest observation that could discriminate.
        self.admit_decision_uncertainties(platform.decision_uncertainties(), now, &mut round)?;
        self.launch_ranked(&metrics, &mut round)?;

        // --- the compute market ---------------------------------------------
        let residuals = fill_residuals(fills);
        self.measure_last_round(platform, &residuals, now, &metrics, &mut round)?;
        let granted = self.run_market(
            platform,
            &residuals,
            &severity_now,
            now,
            &metrics,
            &mut round,
        )?;

        // --- end the sweep -------------------------------------------------
        let starting: Decimal = granted
            .iter()
            .filter(|(q, _)| {
                self.desk
                    .queue()
                    .entry(q)
                    .is_some_and(|e| *e.state() != State::Started)
            })
            .try_fold(Decimal::ZERO, |sum, (_, cost)| sum.checked_add(*cost))
            .ok_or_else(|| Error::numeric("the round's granted compute overflowed"))?;
        let allowed: BTreeSet<String> = granted.keys().cloned().collect();
        let report = self.desk.finish_sweep_within(
            Budget {
                compute: starting,
                capital: self.config.compute_per_sweep,
            },
            Some(&allowed),
        )?;
        for question in &report.started {
            self.started_at.insert(question.clone(), now);
            self.evaluated.insert(question.clone(), 0);
        }
        self.plan_sweep(&report.started, &mut round);
        // A grant is charged to an item only once the item runs on it: a
        // grant the desk could not start (capital, or a close this sweep)
        // bought nothing, and charging it would fail a campaign's cost
        // criterion on compute it never spent.
        for (question, cost) in &granted {
            if self
                .desk
                .queue()
                .entry(question)
                .is_some_and(|e| *e.state() == State::Started)
            {
                let charged = self
                    .charged
                    .entry(question.clone())
                    .or_insert(Decimal::ZERO);
                *charged = charged
                    .checked_add(*cost)
                    .ok_or_else(|| Error::numeric("an item's charge overflowed"))?;
            }
        }
        for question in report
            .withdrawn
            .iter()
            .chain(report.closed.iter().map(|c| &c.question))
        {
            self.forget(question);
            self.meta.forget(question);
        }

        // --- research carried out: acquisitions, campaigns, compilation ----
        self.carry_out(
            platform,
            &allowed,
            &residuals,
            now,
            eligible_jurisdictions,
            &metrics,
            &mut round,
        )?;
        metrics.gauge(
            names::RESEARCH_QUEUE_ITEMS,
            labels([]),
            report.queued as f64,
        );
        // The depth read against the queue objective's ceiling
        // (R12-OBS-9164): a gauge alone carries no good/total split.
        metrics.count(
            names::RESEARCH_QUEUE_CHECKS,
            labels([(
                "outcome",
                if report.queued as f64 <= qip_observability::slo::RESEARCH_QUEUE_CEILING {
                    "within"
                } else {
                    "over"
                },
            )]),
        );
        metrics.increment(
            names::RESEARCH_ITEMS_STARTED,
            labels([]),
            report.started.len() as u64,
        );
        metrics.increment(
            names::RESEARCH_ITEMS_WITHDRAWN,
            labels([]),
            report.withdrawn.len() as u64,
        );
        for closed in &report.closed {
            let reason = match closed.reason {
                qip_expansion::desk::CloseReason::GapQuiet => "gap_quiet",
                qip_expansion::desk::CloseReason::OutOfTime => "out_of_time",
                qip_expansion::desk::CloseReason::Promoted => "promoted",
                qip_expansion::desk::CloseReason::NullRecorded => "null_recorded",
                qip_expansion::desk::CloseReason::Unproductive => "unproductive",
            };
            metrics.count(names::RESEARCH_ITEMS_CLOSED, labels([("reason", reason)]));
        }
        // A request launched as a re-sweep was answered by this sweep's
        // reading; one past its deadline halts.
        // A request launched or re-acquired in this very sweep waits for the
        // next sweep's reading to say what it bought (ADR 0158 decision 11);
        // one with no measurement then completes, as before.
        let fresh: BTreeSet<String> = round
            .scouted
            .iter()
            .map(|scout| scout.request_id.clone())
            .collect();
        for request in &mut self.info_requests {
            if fresh.contains(request.id()) {
                continue;
            }
            if request.status() == qip_contracts::ambient::AcquisitionStatus::InProgress {
                request.complete()?;
            } else if request.should_halt(now, MIN_VIABLE_BP) && request.halt() {
                round.info_halted += 1;
            }
        }
        // The attention router's scope is covered by what it returned this
        // sweep and by nothing else (R12-AMBIENT-3027, ADR 0725): one finding
        // composed from the events, read back by whole fact label. Every
        // ambient scope is written, 1 or 0, so a sweep with no router or no
        // decision is a 0 on the series and not the last sweep's 1.
        round.attention_finding =
            crate::ambient_coverage::attention_finding(&round.attention_events, now)?;
        round.ambient_scopes = ambient_covered_by(round.attention_finding.iter());
        for scope in AmbientScope::ALL {
            metrics.gauge(
                names::AMBIENT_SCOPE_COVERED,
                labels([("scope", scope.as_str())]),
                if round.ambient_scopes.contains(&scope) {
                    1.0
                } else {
                    0.0
                },
            );
        }
        round.desk = report;
        Ok(round)
    }

    /// The ambient signal a raised gap is.
    fn emit(&mut self, raised: &RaisedGap, now: Timestamp) -> Result<AmbientSignal> {
        self.issued += 1;
        let class = signal_class(raised.trigger);
        let severity = basis_points(raised.signal.severity)?;
        let pathway = match class {
            SignalClass::Surprise => Pathway::SpecialistActivation,
            SignalClass::Opportunity => Pathway::ResearchTask,
            SignalClass::Risk => Pathway::RiskReview,
            SignalClass::Assumption => Pathway::ReflexModelUpdate,
            SignalClass::Capital => Pathway::CapitalPreparation,
        };
        let signal = AmbientSignal::new(
            format!("ambient-{}", self.issued),
            class,
            qip_expansion::desk::question_for(raised),
            severity,
            Trigger::Event(trigger_str(raised.trigger).to_string()),
            now,
            Detection {
                observed_deviation: Decimal::from_f64(raised.signal.severity)
                    .ok_or_else(|| Error::numeric("a severity has no decimal form"))?,
                expected_baseline: Decimal::ZERO,
                horizon: Duration::ZERO,
                novelty_bp: severity,
                affected_entities: raised.signal.affected_domains.clone(),
                // The deadline is the signal's own expiry, and the urgency is
                // how much of that window has gone (R12-AMBIENT-10175): the
                // floor at emission, the full scale once the window is
                // spent. A literal zero here scored every value-of-information
                // request at zero once the rank became §9.10's product.
                urgency_bp: urgency_bp(
                    now,
                    now.saturating_add(self.config.signal_ttl),
                    self.config.signal_ttl,
                ),
                wake_targets: vec![pathway],
                evidence_ids: raised.signal.evidence.clone(),
                expiry: now.saturating_add(self.config.signal_ttl),
            },
        )?;
        // What closing the gap is worth, on the scale the market bids it on
        // (a hundredth of a unit of economic value per basis point of
        // scale). A value outside the scale is left unstated rather than
        // refused: the market counts such a bid as `invalid_value`, and a
        // malformed figure on one gap must not fail the sweep that raised
        // the others. An unstated value ranks the held signal on severity.
        Ok(
            match basis_points(raised.signal.economic_value.to_f64() / 100.0) {
                Ok(bp) => signal.with_economic_value_bp(bp)?,
                Err(_) => signal,
            },
        )
    }

    /// An activated signal becomes research, an advisory, and — where the
    /// gap asks for evidence — a priced information request.
    #[allow(clippy::too_many_arguments)]
    fn admit(
        &mut self,
        gap: RaisedGap,
        deadline: Timestamp,
        stated_urgency: u32,
        pathway: Pathway,
        feedback_link: &str,
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
    ) -> Result<()> {
        let class = gap.signal.gap_class;
        let question = qip_expansion::desk::question_for(&gap);
        let anomaly_origin = !gap
            .signal
            .evidence
            .first()
            .is_some_and(|e| e.starts_with("detector:"));
        let severity = basis_points(gap.signal.severity)?;
        let economic = gap.signal.economic_value;
        let entities = gap.signal.affected_domains.clone();
        // Urgency is the gap's own deadline (R12-AMBIENT-3106): the signal's
        // expiry, read against its window, so a gap the router deferred for
        // a sweep ranks ahead of the same gap raised this instant. The same
        // figure ranks the desk's queue (R12-EXPAND-6048) and the request
        // below; the desk reads it as a fraction of the scale.
        //
        // The signal's own stated urgency is a floor under that figure, not
        // ignored (R12-AMBIENT-10175): a NOW surprise states its urgency as
        // its severity (`now::surprise_signals`), and until 2026-11-13 this
        // line recomputed urgency from the expiry alone, so a ten-sigma
        // surprise woke its specialist at the same half-scale urgency as a
        // one-sigma one and `AmbientSignal::urgency_bp` had no reader. The
        // deadline can only raise it: a signal the router deferred ages
        // toward the full scale whatever its producer stated.
        let urgency = urgency_bp(now, deadline, self.config.signal_ttl).max(stated_urgency);
        let admission = self.desk.offer_by_deadline(
            gap,
            f64::from(urgency) / f64::from(qip_contracts::ambient::MAX_SEVERITY_BP),
            licensed_sources,
            eligible_jurisdictions,
        );
        let outcome = admission.as_str();
        *round.admissions.entry(outcome).or_default() += 1;
        metrics.count(
            names::RESEARCH_GAPS,
            labels([("class", class_str(class)), ("outcome", outcome)]),
        );
        if !matches!(admission, Admission::Queued | Admission::Blocked { .. }) {
            return Ok(());
        }
        // The horizon the question is filed under in the reputation book:
        // what was left of its signal's window when it was admitted.
        let remaining = if deadline > now {
            deadline.since(now)
        } else {
            Duration::ZERO
        };
        self.horizons
            .insert(question.clone(), horizon_bucket(remaining));
        self.file_advisory(format!("{pathway:?}: {question}"), feedback_link);

        // Value of information (AMBIENT-3104): what reducing this gap's
        // uncertainty is worth, against the cheapest observation that could
        // discriminate. Economic significance is the gap's economic value in
        // basis points — the anomaly mapper states it on [0, 100], so ×100
        // is its basis-point form, and a detector's stated zero stays zero.
        let economic_bp = economic_scale_bp(economic.to_f64())?;
        // Options in cost order: re-reading the next sweep is possible only
        // for a gap the price sweep raised; the acquisition the class asks
        // for is always an option, at its declared cost in thousands of
        // basis points.
        let acquisition_bp =
            u32::try_from(declared_cost(task_kind(class)).raw() / Decimal::ONE.raw())
                .unwrap_or(u32::MAX)
                .saturating_mul(1_000)
                .min(qip_contracts::ambient::MAX_SEVERITY_BP);
        let chosen = cheapest_viable(
            economic_bp,
            severity,
            urgency,
            anomaly_origin,
            acquisition_bp,
        );
        let Some((source, criteria)) = chosen else {
            return Ok(());
        };
        let mut request = InfoRequest::new(
            format!("info-{feedback_link}"),
            question,
            criteria,
            deadline.max(now),
            now,
        )?;
        if request.should_halt(now, MIN_VIABLE_BP) {
            request.halt();
            round.info_halted += 1;
            metrics.count(names::INFO_REQUESTS, labels([("outcome", "halted")]));
            self.retain_request(request);
        } else {
            // Not launched here: every candidate this sweep raises is ranked
            // against the others first (`launch_ranked`).
            self.candidate_entities
                .insert(request.id().to_string(), entities);
            self.candidates.push((request, source));
        }
        Ok(())
    }

    /// The federation's active-sensing requests as ranked information
    /// requests (AMBIENT-10093, ADR 0158 decisions 9-10).
    ///
    /// The contract request is canonical for what is asked; this loop's
    /// [`InfoRequest`] is derived from it: significance is the value of the
    /// information on the loop's money scale, cost is the budget as a share of
    /// that value in basis points, urgency is read from the request's deadline
    /// like a gap's, and the uncertainty it would remove is the arbitration's
    /// spread, forwarded beside the request. A request none of whose allowed
    /// sources is licensed is refused outright — dropping the unlicensed ones
    /// and keeping the rest is the whole of the narrowing, never a widening —
    /// and a request already held (launched or halted on an earlier sweep) is
    /// not admitted twice. Admitted requests join this sweep's candidates and
    /// are ranked against every gap's by [`ResearchLoop::launch_ranked`].
    fn admit_federation_requests(
        &mut self,
        requests: &[(qip_contracts::control::InformationRequest, u32)],
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
        licensed_sources: &BTreeSet<String>,
    ) -> Result<()> {
        for (contract, spread_bp) in requests {
            let id = format!("fed-{}", contract.request_id);
            let held = self.info_requests.iter().any(|r| r.id() == id)
                || self.candidates.iter().any(|(r, _)| r.id() == id);
            if held {
                continue;
            }
            if !contract
                .allowed_sources
                .iter()
                .any(|source| licensed_sources.contains(source))
            {
                metrics.count(names::INFO_REQUESTS, labels([("outcome", "unlicensed")]));
                continue;
            }
            // Money to the ranking scale: statistics from here on.
            let significance = economic_scale_bp(contract.expected_information_value.to_f64())?;
            let share = contract.budget.to_f64() / contract.expected_information_value.to_f64();
            let cost_bp = basis_points(share.min(1.0))?;
            let criteria = qip_contracts::ambient::AcquisitionCriteria::new(
                significance,
                *spread_bp,
                urgency_bp(now, contract.deadline, self.config.signal_ttl),
                cost_bp,
            )?;
            let mut request = InfoRequest::new(
                id,
                contract.question.clone(),
                criteria,
                contract.deadline.max(now),
                now,
            )?;
            if request.should_halt(now, MIN_VIABLE_BP) {
                request.halt();
                round.info_halted += 1;
                metrics.count(names::INFO_REQUESTS, labels([("outcome", "halted")]));
                self.retain_request(request);
            } else {
                self.candidates.push((request, "federation"));
            }
        }
        Ok(())
    }

    /// DECIDE's uncertain decisions as ranked information requests
    /// (R12-AMBIENT-3104, blueprint §9.10): significance is the notional at
    /// stake on the loop's money scale, the uncertainty the observation
    /// would reduce is the decision's own (`1 - |conviction|`), urgency is
    /// read from the claim's resolution instant, and the observation is the
    /// cheapest viable one — a re-sweep of the subject's next price, which
    /// is exactly what the claim will be resolved against, before the
    /// declared acquisition of a data gap. A decision whose request is
    /// already held is not asked twice, and one no observation is worth
    /// paying for is left out: `cheapest_viable` refuses it.
    fn admit_decision_uncertainties(
        &mut self,
        decisions: &[qip_kernel::platform::DecisionUncertainty],
        now: Timestamp,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let acquisition_bp =
            u32::try_from(declared_cost(task_kind(GapClass::Data)).raw() / Decimal::ONE.raw())
                .unwrap_or(u32::MAX)
                .saturating_mul(1_000)
                .min(qip_contracts::ambient::MAX_SEVERITY_BP);
        for decision in decisions {
            let id = format!("dec-{}", decision.hypothesis_id);
            let held = self.info_requests.iter().any(|r| r.id() == id)
                || self.candidates.iter().any(|(r, _)| r.id() == id);
            if held {
                continue;
            }
            // Money to the ranking scale: statistics from here on.
            let significance = economic_scale_bp(decision.value_at_stake.to_f64())?;
            let uncertainty = basis_points(decision.uncertainty)?;
            let urgency = urgency_bp(now, decision.deadline, self.config.signal_ttl);
            let Some((source, criteria)) =
                cheapest_viable(significance, uncertainty, urgency, true, acquisition_bp)
            else {
                continue;
            };
            let request = InfoRequest::new(
                id.clone(),
                decision.question.clone(),
                criteria,
                decision.deadline.max(now),
                now,
            )?;
            round.decisions_asked += 1;
            self.candidate_entities
                .insert(id, vec![decision.subject.clone()]);
            self.candidates.push((request, source));
        }
        Ok(())
    }

    /// Mismatch candidates refused because the queue was at its bound.
    pub const fn mismatch_candidates_dropped(&self) -> u64 {
        self.mismatch_candidates_dropped
    }

    /// Offer the investigations and evidence challenges a tick round's
    /// mismatches raised as acquisition candidates (R12-TICK-2084, ADR 0609).
    ///
    /// They are candidates, not launches: they join the sweep's ranking and
    /// are charged to the **same** acquisition budget as every other scout job
    /// ([`Self::launch_ranked`], ADR 0158 A.1(iv)), so a noisy mismatch feed
    /// cannot buy discovery effort the budget never covered. Significance and
    /// uncertainty are derived from the evidence: an investigation's from the
    /// prior the market contradicted, a challenge's from the quality the
    /// evidence lacks. A figure outside `[0, 1]` is refused and counted, not
    /// clamped; one not worth the acquisition cost at its derived value is
    /// left out by `cheapest_viable`, as for a decision uncertainty.
    pub fn admit_mismatch_candidates(
        &mut self,
        questions: &[qip_kernel::mismatch::ResearchQuestion],
        challenges: &[qip_kernel::mismatch::EvidenceChallenge],
        now: Timestamp,
    ) -> MismatchCandidates {
        let acquisition_bp =
            u32::try_from(declared_cost(task_kind(GapClass::Data)).raw() / Decimal::ONE.raw())
                .unwrap_or(u32::MAX)
                .saturating_mul(1_000)
                .min(qip_contracts::ambient::MAX_SEVERITY_BP);
        let deadline = now.saturating_add(self.config.signal_ttl);
        let mut out = MismatchCandidates::default();
        let offers: Vec<(String, String, f64, Vec<String>)> = questions
            .iter()
            .map(|q| {
                (
                    format!("mismatch-investigation:{}:{}", q.event, q.instrument),
                    q.reason.clone(),
                    q.prior,
                    vec![q.instrument.clone()],
                )
            })
            .chain(challenges.iter().map(|c| {
                (
                    format!("mismatch-challenge:{}", c.event),
                    format!("a better source for {}: {}", c.event, c.reason),
                    1.0 - c.evidence_quality,
                    c.instruments.clone(),
                )
            }))
            .collect();
        for (id, question, figure, entities) in offers {
            let held = self.info_requests.iter().any(|r| r.id() == id)
                || self.candidates.iter().any(|(r, _)| r.id() == id);
            if held {
                out.held += 1;
                continue;
            }
            // Bounded: candidates are cleared only when a sweep launches, so
            // a tick feed that mismatches every round would otherwise grow the
            // queue between sweeps without limit. A candidate over the bound
            // is counted, not silently lost.
            let pending = self
                .candidates
                .iter()
                .filter(|(r, _)| r.id().starts_with("mismatch-"))
                .count();
            if pending >= MAX_MISMATCH_CANDIDATES {
                out.dropped += 1;
                self.mismatch_candidates_dropped += 1;
                continue;
            }
            let Ok(bp) = basis_points(figure) else {
                out.refused += 1;
                continue;
            };
            let urgency = urgency_bp(now, deadline, self.config.signal_ttl);
            let Some((source, criteria)) = cheapest_viable(bp, bp, urgency, false, acquisition_bp)
            else {
                out.unviable += 1;
                continue;
            };
            let Ok(request) = InfoRequest::new(id.clone(), question, criteria, deadline, now)
            else {
                out.refused += 1;
                continue;
            };
            self.candidate_entities.insert(id, entities);
            self.candidates.push((request, source));
            out.queued += 1;
        }
        out
    }

    /// Compile the started items into the sweep's plan (R12-REASON-3061). A
    /// refusal is kept on the round: the desk already bounds compute, so a
    /// plan that exceeds the goal's budget is the two disagreeing, which a
    /// reader of the round should see rather than a sweep that fails.
    fn plan_sweep(&self, started: &[String], round: &mut ResearchRound) {
        let items: Vec<crate::research_plan::StartedItem> = started
            .iter()
            .filter_map(|question| {
                let entry = self.desk.queue().entry(question)?;
                Some(crate::research_plan::StartedItem {
                    question: question.clone(),
                    tool: tool_for(entry.kind()),
                    cost: qip_expansion::desk::declared_cost(entry.kind()),
                    cites: entry
                        .origin()
                        .map(|origin| origin.signal.evidence.clone())
                        .unwrap_or_default(),
                })
            })
            .collect();
        match crate::research_plan::compile(
            &items,
            self.config.compute_per_sweep,
            &self.config.jurisdiction,
            u64::try_from(self.config.signal_ttl.as_nanos() / 1_000_000_000)
                .unwrap_or(1)
                .max(1),
        ) {
            Ok(plan) => round.plan = plan,
            Err(error) => round.plan_refused = Some(error.message().to_string()),
        }
    }

    /// Keep an advisory, the oldest leaving first at the cap.
    fn file_advisory(&mut self, text: String, feedback_link: &str) {
        if self.advisories.len() == RETAINED {
            self.advisories.pop_front();
        }
        self.advisories
            .push_back(Advisory::new(text, feedback_link));
    }

    /// The work a woken specialist is given (R12-AMBIENT-3079): the surprise
    /// that woke it, as a research question filed under the brain's
    /// registered competency domains and offered to the desk through the
    /// same admission as every gap. Returns the question where the desk now
    /// holds it — queued by this wake or already open from an earlier one —
    /// and `None` where admission refused it, which the round's admissions
    /// record by outcome.
    #[allow(clippy::too_many_arguments)]
    fn wake_specialist(
        &mut self,
        specialist: qip_kernel::now_stage::Specialist,
        signal: &AmbientSignal,
        feedback_link: &str,
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
        licensed_sources: &BTreeSet<String>,
        eligible_jurisdictions: &BTreeSet<String>,
    ) -> Result<Option<String>> {
        let Some(spec) = self.brains.get(specialist.as_str()) else {
            return Ok(None);
        };
        let mut evidence = vec![format!("brain:{}", spec.id)];
        evidence.extend(signal.evidence_ids().iter().cloned());
        let observation = Observation {
            trigger: GapTrigger::Surprise,
            wanting: vec![Wanting::Specialist],
            observation: format!(
                "{} is woken to explain the surprise on {}",
                spec.id,
                signal.subject()
            ),
            affected_domains: spec.competency_domains.clone(),
            evidence,
            // The surprise's own size, back on the detector scale.
            severity: f64::from(signal.severity_bp())
                / f64::from(qip_contracts::ambient::MAX_SEVERITY_BP),
            // A surprise states a deviation, not money; a stated zero launches
            // no acquisition, and the specialist's tools are what answer it.
            economic_value: Decimal::ZERO,
            // A deviation is, however, exposure: the surprise's own size on
            // the anomaly mapper's [0, 100] scale, so a large unexplained
            // surprise ranks as dangerous to leave open even though nothing
            // prices what closing it would earn. f64 to Decimal here, from
            // the basis-point severity the signal carries.
            risk_value: Decimal::from_f64(
                f64::from(signal.severity_bp())
                    / f64::from(qip_contracts::ambient::MAX_SEVERITY_BP)
                    * 100.0,
            )
            .unwrap_or(Decimal::ZERO),
        };
        let raised = raise(observation)?;
        let question = qip_expansion::desk::question_for(&raised);
        let (_, pathway) = crate::now::route_of(specialist);
        self.admit(
            raised,
            signal.expiry(),
            signal.urgency_bp(),
            pathway,
            feedback_link,
            now,
            metrics,
            round,
            licensed_sources,
            eligible_jurisdictions,
        )?;
        Ok(self
            .desk
            .queue()
            .entry(&question)
            .is_some()
            .then_some(question))
    }

    /// Fold this sweep's assumption challenges into the held table and put
    /// the whole table on the round (R12-AMBIENT-1143).
    fn hold_assumptions(
        &mut self,
        challenged: &[(String, &'static str)],
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) {
        for state in self.assumptions.values_mut() {
            state.sweeps_since = state.sweeps_since.saturating_add(1);
        }
        for (assumption, trigger) in challenged {
            if !self.assumptions.contains_key(assumption) && self.assumptions.len() >= RETAINED {
                // The longest-held entry leaves; ties by key, so a replay
                // evicts the same one.
                if let Some(oldest) = self
                    .assumptions
                    .iter()
                    .max_by(|a, b| a.1.sweeps_since.cmp(&b.1.sweeps_since).then(b.0.cmp(a.0)))
                    .map(|(k, _)| k.clone())
                {
                    self.assumptions.remove(&oldest);
                }
            }
            let state = self
                .assumptions
                .entry(assumption.clone())
                .or_insert_with(|| AssumptionState {
                    assumption: assumption.clone(),
                    trigger: (*trigger).to_string(),
                    first_challenged: now,
                    last_challenged: now,
                    challenges: 0,
                    sweeps_since: 0,
                });
            state.trigger = (*trigger).to_string();
            state.last_challenged = now;
            state.challenges = state.challenges.saturating_add(1);
            state.sweeps_since = 0;
        }
        round.assumptions = self.assumptions.values().cloned().collect();
        for state in ["challenged", "holding"] {
            let count = round
                .assumptions
                .iter()
                .filter(|a| a.state() == state)
                .count();
            metrics.gauge(
                AMBIENT_ASSUMPTIONS,
                labels([("state", state)]),
                count as f64,
            );
        }
    }

    /// One conditional scenario per risk or assumption signal routed this
    /// sweep (R12-AMBIENT-1005): for each affected subject the platform
    /// holds a tape for, the latest measured move, stated as a one-day
    /// shock — "if the move that raised this signal happens again". The
    /// number is measured, not chosen; a signal on nothing priced gets no
    /// scenario rather than an invented one.
    fn conditional_scenarios(
        &mut self,
        platform: &Platform,
        metrics: &Metrics,
        round: &mut ResearchRound,
        now: Timestamp,
    ) -> Result<()> {
        let history = platform.price_history();
        let mut generated = Vec::new();
        let mut updates = Vec::new();

        // Retire first: a branch past its signal's expiry is no longer a
        // hypothesis anything holds, and re-shocking it would keep stressing
        // the book against a signal nobody is still raising.
        let expired: Vec<String> = self
            .scenario_branches
            .iter()
            .filter(|(_, branch)| branch.expires_at <= now)
            .map(|(id, _)| id.clone())
            .collect();
        for id in expired {
            if let Some(branch) = self.scenario_branches.remove(&id) {
                updates.push(ScenarioBranchUpdate {
                    branch_id: id,
                    signal_id: branch.signal_id,
                    change: BranchChange::Retired,
                    input_digest: branch.input_digest,
                });
            }
        }

        // Add a branch for each new risk or assumption signal with a tape.
        let mut added = BTreeSet::new();
        for signal in &round.signals {
            if !matches!(signal.class(), SignalClass::Risk | SignalClass::Assumption) {
                continue;
            }
            let branch_id = scenario_branch_id(signal.id());
            if self.scenario_branches.contains_key(&branch_id) || signal.expiry() <= now {
                continue;
            }
            if self.scenario_branches.len() >= MAX_SCENARIO_BRANCHES {
                // Refused rather than evicting a held branch: the bound is
                // a working-set cap, and dropping an older hypothesis to make
                // room would retire it without its signal expiring.
                continue;
            }
            let subjects = signal.affected_entities().to_vec();
            let Some(built) = conditional_shock(signal.id(), &subjects, history) else {
                continue;
            };
            let description = format!(
                "hypothetical, conditioned on ambient signal {} ({:?}, {} bp): the latest \
                 measured move of each affected subject, repeated over one day",
                signal.id(),
                signal.class(),
                signal.severity_bp()
            );
            generated.push(built.scenario(signal.id(), description.clone())?);
            updates.push(ScenarioBranchUpdate {
                branch_id: branch_id.clone(),
                signal_id: signal.id().to_string(),
                change: BranchChange::Added,
                input_digest: built.digest.clone(),
            });
            self.scenario_branches.insert(
                branch_id.clone(),
                ScenarioBranch {
                    signal_id: signal.id().to_string(),
                    subjects,
                    description,
                    expires_at: signal.expiry(),
                    input_digest: built.digest,
                },
            );
            added.insert(branch_id);
        }

        // Re-shock every other held branch on its subjects' latest tape. A
        // branch whose tape has not moved since it was last shocked keeps
        // its scenario and records nothing: the same inputs are the same
        // hypothesis.
        for (id, branch) in &mut self.scenario_branches {
            if added.contains(id) {
                continue;
            }
            let Some(built) = conditional_shock(&branch.signal_id, &branch.subjects, history)
            else {
                continue;
            };
            if built.digest == branch.input_digest {
                continue;
            }
            generated.push(built.scenario(&branch.signal_id, branch.description.clone())?);
            branch.input_digest = built.digest.clone();
            updates.push(ScenarioBranchUpdate {
                branch_id: id.clone(),
                signal_id: branch.signal_id.clone(),
                change: BranchChange::Reshocked,
                input_digest: built.digest,
            });
        }
        updates.sort_by(|a, b| a.branch_id.cmp(&b.branch_id));
        metrics.increment(AMBIENT_SCENARIOS, labels([]), generated.len() as u64);
        round.scenarios = generated;
        round.branch_updates = updates;
        Ok(())
    }

    /// The scenario branches this loop holds, by branch id (R12-AMBIENT-1142).
    pub fn scenario_branches(&self) -> &BTreeMap<String, ScenarioBranch> {
        &self.scenario_branches
    }

    /// Conclude each retained fill-prediction campaign whose venue has
    /// scored at least [`MIN_REMEASURED`] fills on its instruments since it
    /// opened (R12-EXPAND-6042). Per instrument, the modelled figure is the
    /// twin's calibrated fill bias at the venue — what the model now expects
    /// its error to be — and the observed figure the mean trade error of
    /// those fills; the model version names the calibration state it was
    /// read from. A campaign whose venue has not been re-measured enough
    /// stays open; a refused conclusion drops the campaign, because a
    /// refusal of this shape will not change on more fills.
    fn conclude_campaigns(
        &mut self,
        platform: &Platform,
        fills: &[FillObservation],
        now: Timestamp,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let mut still_open = VecDeque::new();
        for (campaign, opened_at) in std::mem::take(&mut self.open_campaigns) {
            let Some(venue) = campaign.venue.clone() else {
                continue;
            };
            let mut remeasured = Vec::new();
            for instrument in &campaign.affected_instruments {
                let errors: Vec<f64> = fills
                    .iter()
                    .filter(|f| {
                        f.venue == venue && &f.object_id == instrument && f.filled_at > opened_at
                    })
                    .filter_map(|f| f.trade_error_bps)
                    .filter(|e| e.is_finite())
                    .collect();
                if errors.len() < MIN_REMEASURED {
                    continue;
                }
                let calibration = platform.fill_calibration().venue(&venue);
                // Statistic to Decimal for the contract: both figures are
                // basis points of price, not money.
                let modelled = calibration.map_or(0.0, |c| c.bias_bps);
                let observed = errors.iter().sum::<f64>() / errors.len() as f64;
                let (Some(modelled), Some(observed)) =
                    (Decimal::from_f64(modelled), Decimal::from_f64(observed))
                else {
                    continue;
                };
                remeasured.push(qip_expansion::campaigns::Remeasured {
                    instrument: instrument.clone(),
                    modelled,
                    observed,
                    samples: errors.len() as u64,
                });
            }
            if remeasured.is_empty() {
                still_open.push_back((campaign, opened_at));
                continue;
            }
            let observations = platform
                .fill_calibration()
                .venue(&venue)
                .map_or(0, |c| c.observations);
            let model_version = format!("twin-fill-calibration/{venue}@{observations}");
            if let Ok(delta) = TickCampaignDetector::conclude(
                &campaign,
                "qip-deepbrain",
                &model_version,
                (opened_at, now),
                remeasured,
            ) {
                round.deltas.push(delta);
            }
        }
        self.open_campaigns = still_open;
        Ok(())
    }

    fn retain_request(&mut self, request: InfoRequest) {
        if self.info_requests.len() == RETAINED {
            self.info_requests.pop_front();
        }
        self.info_requests.push_back(request);
    }

    /// The Curiosity Engine's production caller (R12-AMBIENT-3106): this
    /// sweep's candidates ordered by `rank_acquisitions` — §9.10's product,
    /// highest first, ties by id — and launched in that order while the
    /// sweep's acquisition budget covers each one's cost. A candidate the
    /// budget no longer covers is halted as `outranked`: a better-ranked
    /// request took what it would have spent. Until this call each gap's
    /// request launched the moment its gap woke, so the order gaps happened
    /// to be raised in decided what the budget bought.
    fn launch_ranked(&mut self, metrics: &Metrics, round: &mut ResearchRound) -> Result<()> {
        let candidates = std::mem::take(&mut self.candidates);
        let mut entities = std::mem::take(&mut self.candidate_entities);
        let sources: BTreeMap<String, &'static str> = candidates
            .iter()
            .map(|(r, source)| (r.id().to_string(), *source))
            .collect();
        let requests: Vec<InfoRequest> = candidates.into_iter().map(|(r, _)| r).collect();
        let order: Vec<String> = rank_acquisitions(&requests)
            .into_iter()
            .map(|r| r.id().to_string())
            .collect();
        let mut by_id: BTreeMap<String, InfoRequest> = requests
            .into_iter()
            .map(|r| (r.id().to_string(), r))
            .collect();
        let mut remaining = self.config.acquisition_budget_bp;
        for id in &order {
            let Some(mut request) = by_id.remove(id) else {
                continue;
            };
            // The kind follows from how the candidate was priced: a re-sweep
            // of the own stream is a further measurement, everything else a
            // new source query.
            if sources.get(id).copied() == Some("resweep") {
                request = request.with_kind(AcquisitionKind::AdditionalMeasurement);
            }
            let cost = request.criteria().acquisition_cost_bp;
            if cost <= remaining {
                remaining -= cost;
                // The rank it was launched at, read before the purchase
                // shrinks the value still on offer.
                let rank_bp = request.criteria().net_value_bp();
                request.record_acquisition(cost)?;
                round.info_launched += 1;
                let named = entities.remove(id).unwrap_or_default();
                if self.launched_entities.len() >= RETAINED {
                    self.launched_entities.pop_first();
                }
                self.launched_entities.insert(id.clone(), named.clone());
                round.scouted.push(ScoutRequest {
                    request_id: id.clone(),
                    question: request.decision_id().to_string(),
                    rank_bp,
                    entities: named,
                    kind: request.kind(),
                });
                let source = sources.get(id).copied().unwrap_or("acquisition");
                metrics.count(
                    names::INFO_REQUESTS,
                    labels([("outcome", "launched"), ("source", source)]),
                );
            } else {
                request.halt();
                round.info_outranked += 1;
                metrics.count(names::INFO_REQUESTS, labels([("outcome", "outranked")]));
            }
            self.retain_request(request);
        }
        self.acquisition_left_bp = remaining;
        // Anything the ranker left out has a zero rank, which the viability
        // floor already refused; halted rather than dropped if one appears.
        for (_, mut request) in by_id {
            request.halt();
            round.info_halted += 1;
            metrics.count(names::INFO_REQUESTS, labels([("outcome", "halted")]));
            self.retain_request(request);
        }
        Ok(())
    }

    /// Feed back what a window measurably bought to the information request
    /// raised on the question (R12-AMBIENT-3107, ADR 0158 decision 11).
    ///
    /// `measured` is the fall in the question's uncertainty reading over the
    /// window, or `None` where the reading could not be formed on one side —
    /// then nothing is fed back and the request completes at the end of the
    /// sweep, as it did before. A purchase that measurably bought nothing
    /// halts the request as `no_gain` and is not bought again; one that did
    /// shrinks what is left and, while the request is still viable, is
    /// re-acquired once, charged to what the sweep's acquisition budget had
    /// left after the ranked launch. A request launched in this sweep is
    /// skipped: this window's reading predates it.
    fn feed_back_realised_gain(
        &mut self,
        question: &str,
        measured: Option<f64>,
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let Some(fall) = measured else {
            return Ok(());
        };
        let fresh: BTreeSet<&str> = round
            .scouted
            .iter()
            .map(|s| s.request_id.as_str())
            .collect();
        let Some(request) = self.info_requests.iter_mut().find(|r| {
            r.decision_id() == question
                && r.status() == qip_contracts::ambient::AcquisitionStatus::InProgress
                && !fresh.contains(r.id())
        }) else {
            return Ok(());
        };
        // Statistic to integer basis points: a fall already in [0, 1].
        request.record_realised_gain((fall * 10_000.0).round() as u32)?;
        if request.halted_for_no_gain() {
            round.info_halted += 1;
            metrics.count(names::INFO_REQUESTS, labels([("outcome", "no_gain")]));
            return Ok(());
        }
        if request.should_halt(now, MIN_VIABLE_BP) {
            if request.halt() {
                round.info_halted += 1;
                metrics.count(names::INFO_REQUESTS, labels([("outcome", "halted")]));
            }
            return Ok(());
        }
        let cost = request.criteria().acquisition_cost_bp;
        if cost == 0 || cost > self.acquisition_left_bp {
            return Ok(());
        }
        self.acquisition_left_bp -= cost;
        request.record_acquisition(cost)?;
        let id = request.id().to_string();
        round.scouted.push(ScoutRequest {
            request_id: id.clone(),
            question: question.to_string(),
            rank_bp: request.criteria().net_value_bp(),
            entities: self.launched_entities.get(&id).cloned().unwrap_or_default(),
            kind: request.kind(),
        });
        metrics.count(names::INFO_REQUESTS, labels([("outcome", "reacquired")]));
        Ok(())
    }

    fn forget(&mut self, question: &str) {
        self.started_at.remove(question);
        self.evaluated.remove(question);
        self.charged.remove(question);
        self.granted.remove(question);
        self.horizons.remove(question);
        self.last_window.remove(question);
    }

    /// The uncertainty a question carries now, as the market reads it: a
    /// fill-bias item's bias estimate at its venue, any other item's
    /// calibration on its belief class.
    fn uncertainty_of(
        platform: &Platform,
        lineage: &qip_expansion::desk::Lineage,
        domain: &str,
        residuals: &[FillResidual],
    ) -> Uncertainty {
        match fill_venue(lineage) {
            Some(venue) => Uncertainty::FillBias {
                standard_error: standard_error(
                    residuals
                        .iter()
                        .filter(|r| r.venue == venue)
                        .map(|r| r.error_bps),
                ),
            },
            None => Uncertainty::Calibration {
                hit_rate: platform
                    .calibration()
                    .and_then(|c| c.hit_rate_by_class.get(domain).copied())
                    .filter(|rate| rate.is_finite()),
            },
        }
    }

    /// The regime a question is bid and recorded under: the platform's own
    /// classification for the question's subject, where the subject is an
    /// instrument the platform holds a tape for, else for the domain itself
    /// — which the platform classifies from the book alone (a drawdown is
    /// a crisis whatever the subject), so a belief-class question is keyed
    /// by the book's regime rather than a literal `all`.
    fn regime_of(platform: &Platform, subject: &str, domain: &str) -> String {
        if platform.price_history().contains_key(subject) {
            platform.regime_context(subject)
        } else {
            platform.regime_context(domain)
        }
    }

    /// Measure what each of last sweep's grants realised (R12-AMBIENT-3112)
    /// and retire what the market says has stopped yielding (3114).
    ///
    /// Realised value is the uncertainty the window was observed to remove,
    /// times what the grant expected (R12-AMBIENT-10189): for a fill-bias
    /// item the shrinkage of the bias estimate's standard error at its venue
    /// between the grant and now, for any other item the rise in the
    /// calibration hit rate of its belief class. Until 2026-10-18 the figure
    /// was a count — new residuals over the stages' need — which paid a
    /// window that gathered twenty residuals saying nothing new as if it had
    /// settled the question. An item whose acquisition has no executor
    /// reduces nothing and realises zero — honestly — and is retired after
    /// the policy's window rather than holding a slot until it times out.
    ///
    /// The marginal value put on the gauge is the gain over the question's
    /// previous grant level (R12-AMBIENT-3112): what the units added since
    /// the last measured window realised per added unit, or this window's
    /// per-unit figure where the level did not grow. An average over every
    /// unit ever granted would read a question that stopped yielding as
    /// still yielding what its first window did.
    fn measure_last_round(
        &mut self,
        platform: &Platform,
        residuals: &[FillResidual],
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let last = std::mem::take(&mut self.granted);
        for (question, grant) in last {
            let Some(lineage) = self.desk.lineage(&question).cloned() else {
                continue;
            };
            let started = self
                .desk
                .queue()
                .entry(&question)
                .is_some_and(|e| *e.state() == State::Started);
            if !started {
                continue;
            }
            if let (Some(venue), Some(started_at)) =
                (fill_venue(&lineage), self.started_at.get(&question))
            {
                let post = residuals
                    .iter()
                    .filter(|r| r.venue == venue && r.at >= *started_at)
                    .count();
                self.evaluated.insert(question.clone(), post);
            }
            let uncertainty_now =
                Self::uncertainty_of(platform, &lineage, &grant.domain, residuals);
            let measured_reduction = uncertainty_now.measured_reduction(&grant.uncertainty);
            let reduction = measured_reduction.unwrap_or(0.0);
            self.feed_back_realised_gain(&question, measured_reduction, now, metrics, round)?;
            let realised = grant.expected_bp * reduction;
            let measured = self.meta.record_outcome(
                &question,
                grant.kind,
                grant.units,
                grant.expected_bp,
                realised,
                now,
            )?;
            round.measured += 1;
            let marginal_bp = match self.last_window.get(&question) {
                Some((units_before, realised_before)) if grant.units > *units_before => {
                    (realised - realised_before) / f64::from(grant.units - units_before)
                }
                _ => measured.per_unit_bp,
            };
            self.last_window
                .insert(question.clone(), (grant.units, realised));
            metrics.gauge(
                META_MARGINAL_VALUE,
                labels([("kind", grant.kind.as_str())]),
                marginal_bp,
            );
            if let Ok(key) = ReputationKey::new(&grant.domain, &grant.horizon, &grant.regime) {
                self.record_cell(key, &measured);
            }
            if self.meta.is_retired(&question) {
                self.desk.retire(&question)?;
                self.forget(&question);
                round.retired += 1;
                metrics.count(META_WORK_RETIRED, labels([]));
            }
        }
        Ok(())
    }

    /// Fold one window into its cell's record and the reputation book: a
    /// research domain whose work delivers what it promised earns a
    /// reputation in the horizon and regime it delivered it in, and one that
    /// never has is uninformed rather than averaged in (R12-AMBIENT-3111).
    /// Keyed by the cell and not the domain alone, so a window measured in
    /// one regime leaves another regime's cell uninformed. A full book is
    /// left as it is; the cell is not recorded rather than an old one
    /// silently replaced.
    fn record_cell(&mut self, key: ReputationKey, measured: &MarginalValue) {
        let slot = self.domain_record.entry(key.clone()).or_default();
        slot.0 += measured.realised_bp;
        slot.1 += measured.expected_bp;
        let (realised, expected) = *slot;
        // The market's own prior on both sides, so one empty window lowers a
        // domain's standing without zeroing it — a zero here would decline
        // every bid in the domain before the retirement rule could measure
        // the work that earned it (`meta::REALISATION_PRIOR_BP`).
        let prior = qip_expansion::meta::REALISATION_PRIOR_BP;
        let ratio = ((realised + prior) / (expected + prior)).clamp(0.0, 1.0);
        // Statistic to integer basis points, inside [0, 10000] by the line
        // above: a delivery ratio above one is full delivery, not more.
        let bp = (ratio * f64::from(qip_contracts::ambient::MAX_SEVERITY_BP)).round() as u32;
        // A blank cell or a full book refuses the record; the cell then
        // stays uninformed, which is the honest reading of a record that
        // could not be kept.
        if let Ok(reputation) =
            ModelReputation::new(&key.domain, &key.horizon, &key.regime, bp, bp, bp)
            && self.meta.reputation_mut().record(reputation).is_err()
        {
            self.domain_record.remove(&key);
        }
    }

    /// One market round over every open research item, and what it granted:
    /// question to compute charged. Bids are the desk's queued, deferred and
    /// started items; a blocked item has nothing to spend compute on.
    #[allow(clippy::too_many_arguments)]
    fn run_market(
        &mut self,
        platform: &Platform,
        residuals: &[FillResidual],
        severity_now: &BTreeMap<String, u32>,
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) -> Result<BTreeMap<String, Decimal>> {
        let mut bids: Vec<WorkBid> = Vec::new();
        // Each bid's cell and the uncertainty it bids against, kept for the
        // grant so the next sweep measures against the same reading.
        let mut cells: BTreeMap<String, (ReputationKey, Uncertainty)> = BTreeMap::new();
        let default_horizon = horizon_bucket(self.config.signal_ttl);
        for entry in self.desk.queue().ranked() {
            if matches!(entry.state(), State::Blocked { .. }) || entry.kind() == TaskKind::ToolBuild
            {
                continue;
            }
            let question = entry.item().research_question.clone();
            let Some(lineage) = self.desk.lineage(&question) else {
                continue;
            };
            let resource = match lineage.class {
                GapClass::ComputeQuantumResearch => ComputeResourceType::Qpu,
                GapClass::Model => ComputeResourceType::Gpu,
                _ => ComputeResourceType::Cpu,
            };
            let unit_cost = entry.score().compute_data_cost;
            // A value outside its scale is refused for this bid alone and
            // counted: every open item bids every sweep, so one item with a
            // malformed figure would otherwise fail every sweep after it.
            let information_value_bp = match severity_now.get(&question) {
                Some(bp) => Ok(*bp),
                None => basis_points(entry.item().expected_information_value),
            };
            // Saturating like `emit` and `admit`: a gap worth more than the
            // 100-unit scale is the most valuable kind, and declining it as
            // invalid left it with no compute grant.
            let economic_value_bp =
                economic_scale_bp(entry.item().expected_economic_value.to_f64());
            let (Ok(information_value_bp), Ok(economic_value_bp)) =
                (information_value_bp, economic_value_bp)
            else {
                *round.declined.entry("invalid_value").or_default() += 1;
                metrics.count(META_BIDS_DECLINED, labels([("reason", "invalid_value")]));
                continue;
            };
            let domain = entry
                .origin()
                .and_then(|o| o.signal.affected_domains.first().cloned())
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| class_str(lineage.class).to_string());
            // The cell the bid is judged in (R12-AMBIENT-3111): the
            // question's horizon bucket from its admission and the regime
            // the platform classifies now, so a domain that delivered in a
            // quiet tape is not presumed to deliver in a crisis.
            let horizon = self
                .horizons
                .get(&question)
                .copied()
                .unwrap_or(default_horizon);
            let regime = Self::regime_of(platform, &domain, &domain);
            let reputation = ReputationKey::new(&domain, horizon, &regime)?;
            let uncertainty = Self::uncertainty_of(platform, lineage, &domain, residuals);
            cells.insert(question.clone(), (reputation.clone(), uncertainty));
            bids.push(WorkBid {
                work_id: question.clone(),
                kind: work_kind(entry.kind()),
                subject: question,
                resource,
                information_value_bp,
                economic_value_bp,
                unit_cost,
                max_units: 1,
                reputation,
                classical_baseline_cost: (resource == ComputeResourceType::Qpu)
                    .then_some(unit_cost),
            });
        }
        let budget = BTreeMap::from([
            (ComputeResourceType::Cpu, self.config.compute_per_sweep),
            (ComputeResourceType::Gpu, self.config.compute_per_sweep),
            (ComputeResourceType::Tpu, Decimal::ZERO),
            (ComputeResourceType::Qpu, self.config.qpu_per_sweep),
        ]);
        // Each research agent is bounded by its stated budget as well as the
        // resources (R12-AMBIENT-9034): without it one well-reputed agent
        // could take every unit of the round.
        let allocation =
            self.meta
                .allocate_within(&bids, &budget, &self.config.agent_budgets, now)?;
        let mut granted: BTreeMap<String, Decimal> = BTreeMap::new();
        // The market as the journal will carry it (R12-AMBIENT-9034), built
        // from the same allocation the grants below are carried out from, so
        // the record and the action cannot disagree.
        let mut market = MarketRecord {
            agent_budgets: self
                .config
                .agent_budgets
                .iter()
                .map(|(key, units)| AgentBudgetLine {
                    domain: key.domain.clone(),
                    horizon: key.horizon.clone(),
                    regime: key.regime.clone(),
                    units: *units,
                })
                .collect(),
            grants: Vec::new(),
            declined: allocation
                .declined
                .iter()
                .map(|(work_id, decline)| (work_id.clone(), decline.as_str().to_string()))
                .collect(),
            spent: allocation
                .spent
                .iter()
                .map(|(resource, units)| (resource_str(*resource).to_string(), *units))
                .collect(),
        };
        for grant in &allocation.grants {
            let question = grant.allocation.work_id().to_string();
            if let Some((key, _)) = cells.get(&question) {
                market.grants.push(GrantLine {
                    work_id: question.clone(),
                    kind: grant.kind.as_str().to_string(),
                    resource: resource_str(grant.allocation.resource_type()).to_string(),
                    units: grant.allocation.units(),
                    domain: key.domain.clone(),
                    horizon: key.horizon.clone(),
                    regime: key.regime.clone(),
                    weight_bp: self.meta.reputation().standing(key).weight_bp(),
                    expected_bp: grant.expected_bp,
                    clearing_bp_per_unit_cost: grant.clearing_bp_per_unit_cost,
                    charged: grant
                        .charged
                        .iter()
                        .map(|(resource, units)| (resource_str(*resource).to_string(), *units))
                        .collect(),
                    plan: grant.plan.clone(),
                });
            }
            let total = grant
                .charged
                .values()
                .try_fold(Decimal::ZERO, |sum, v| sum.checked_add(*v))
                .ok_or_else(|| Error::numeric("a grant's charge overflowed"))?;
            round.units_granted += grant.allocation.units();
            metrics.increment(
                META_UNITS_GRANTED,
                labels([("resource", resource_str(grant.allocation.resource_type()))]),
                u64::from(grant.allocation.units()),
            );
            let (key, uncertainty) = cells.remove(&question).unwrap_or_else(|| {
                (
                    ReputationKey {
                        domain: String::new(),
                        horizon: default_horizon.to_string(),
                        regime: String::new(),
                    },
                    Uncertainty::Calibration { hit_rate: None },
                )
            });
            self.granted.insert(
                question.clone(),
                Granted {
                    kind: grant.kind,
                    units: grant.allocation.units(),
                    expected_bp: grant.expected_bp,
                    domain: key.domain,
                    horizon: key.horizon,
                    regime: key.regime,
                    uncertainty,
                },
            );
            granted.insert(question, total);
        }
        for (_, decline) in &allocation.declined {
            *round.declined.entry(decline.as_str()).or_default() += 1;
            metrics.count(META_BIDS_DECLINED, labels([("reason", decline.as_str())]));
        }
        if !bids.is_empty() {
            round.market = Some(market);
        }
        Ok(granted)
    }

    /// Carry out what the market granted to items that have started: the
    /// acquisition, research only, and for a fill-bias item the campaign,
    /// its evaluation and the desk's conclusion. A promoted capability is
    /// handed to the Cognitive Compiler.
    fn carry_out(
        &mut self,
        platform: &Platform,
        granted: &BTreeSet<String>,
        residuals: &[FillResidual],
        now: Timestamp,
        eligible_jurisdictions: &BTreeSet<String>,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let started: Vec<(String, qip_expansion::desk::Lineage)> = self
            .desk
            .started()
            .into_iter()
            .filter(|(q, _)| granted.contains(q))
            .map(|(q, l)| (q, l.clone()))
            .collect();
        let jurisdiction_eligible = eligible_jurisdictions.contains(&self.config.jurisdiction);
        for (question, lineage) in started {
            // The app-level executor for a simulation the item asks for
            // (R12-EXPAND-6049): the service layer may not reach the
            // platform's tape, so the deep brain constructs the scenario
            // here and hands the record down. Every other action still goes
            // through `acquire`, which gathers fills or says not executable.
            let record = if lineage.action == AcquisitionAction::ConstructSimulation {
                let (record, constructed) =
                    construct_simulation(platform, &question, &lineage, now)?;
                if let Some(constructed) = constructed {
                    round.constructed.push(constructed);
                }
                record
            } else {
                acquire(&question, &lineage, residuals, now)?
            };
            let action = record.action.as_str();
            let outcome = record.outcome.as_str();
            *round.acquisitions.entry(outcome).or_default() += 1;
            metrics.count(
                RESEARCH_ACQUISITIONS,
                labels([("action", action), ("outcome", outcome)]),
            );
            let gathered = matches!(record.outcome, AcquisitionOutcome::Gathered { .. });
            if self.acquisitions.len() == RETAINED {
                self.acquisitions.pop_front();
            }
            self.acquisitions.push_back(record);
            if !gathered || fill_venue(&lineage).is_none() {
                continue;
            }
            let Some(started_at) = self.started_at.get(&question).copied() else {
                continue;
            };
            let charged = self
                .charged
                .get(&question)
                .copied()
                .unwrap_or(Decimal::ZERO);
            // The most the curriculum ever authorised this item: its budget
            // for every sweep it may run.
            let item_budget = self
                .desk
                .queue()
                .entry(&question)
                .map_or(Decimal::ZERO, |e| e.item().budget);
            let authorised = item_budget
                .checked_mul(Decimal::from_int(DESK_MAX_STARTED_SWEEPS))
                .ok_or_else(|| Error::numeric("an item's authorised budget overflowed"))?;
            let Some(result) = run_fill_bias_campaign(
                &question,
                &lineage,
                residuals,
                started_at,
                &self.campaign_policy,
                jurisdiction_eligible,
                charged,
                authorised,
            )?
            else {
                *round.campaigns.entry("waiting").or_default() += 1;
                metrics.count(EXPANSION_CAMPAIGNS, labels([("outcome", "waiting")]));
                continue;
            };
            // R12-EXPAND-6035: the campaign's pack, written whatever the
            // verdict — a failed campaign's backtest and findings are the
            // record a reviewer needs most. A pack the contract refuses is
            // counted rather than failing the sweep: the campaign did run.
            match result.experiment_pack(now) {
                Ok(pack) => round.experiment_packs.push(pack),
                Err(error) => round
                    .experiment_packs_refused
                    .push(format!("{question}: {}", error.message())),
            }
            // ADR 0142 d5's two phases, on the round beside the verdict: an
            // installation is the moment the correction started acting in
            // the paper window, a withdrawal the moment paper refused it.
            // R12-EXPAND-6050: the installation is now an act on the paper
            // fill model, not only a record. A correction whose shadow window
            // cleared and whose paper window held is handed to the platform
            // to install; one whose paper window refused it is handed a
            // withdrawal, which removes any correction an earlier sweep
            // installed at the venue and is a no-op otherwise. The act itself
            // waits for the node's `&mut Platform` (`admit_fill_bias`).
            if result.installation.is_some() {
                *round.campaigns.entry("installed").or_default() += 1;
                metrics.count(EXPANSION_CAMPAIGNS, labels([("outcome", "installed")]));
            }
            if result.withdrawal.is_some() {
                *round.campaigns.entry("withdrawn").or_default() += 1;
                metrics.count(EXPANSION_CAMPAIGNS, labels([("outcome", "withdrawn")]));
                round.fill_bias_actions.push(FillBiasAction {
                    venue: result.correction.venue.clone(),
                    bias_bps: result.correction.bias_bps,
                    campaign: question.clone(),
                    install: false,
                });
            } else if result.installation.is_some() {
                round.fill_bias_actions.push(FillBiasAction {
                    venue: result.correction.venue.clone(),
                    bias_bps: result.correction.bias_bps,
                    campaign: question.clone(),
                    install: true,
                });
            }
            let outcome = match self.desk.conclude(&result.campaign, &result.evaluation) {
                Ok(capability) => {
                    if self.capabilities.len() == RETAINED {
                        self.capabilities.pop_front();
                    }
                    // The register, keyed by verb, beside the recent history:
                    // a refusal here (the same implementation promoted
                    // twice, or an eligibility the verb does not carry) is
                    // counted on the round rather than failing the sweep,
                    // because the campaign did conclude and its null or
                    // package is already recorded.
                    if let Err(error) = self.capability_registry.promote(capability.clone()) {
                        round
                            .capabilities_refused
                            .push(format!("{question}: {}", error.message()));
                    }
                    self.capabilities.push_back(capability);
                    self.distil(&question, &result, now, metrics, round)?;
                    if !round.lanes.contains_key(&question) {
                        return Err(Error::invalid(format!(
                            "{question} was promoted and given no lane; every promoted \
                             result is recorded reflex or research (ADR 0149 d6)"
                        )));
                    }
                    "promoted"
                }
                // `conclude` closes a complete campaign that failed a
                // criterion and records its null; anything else it refuses
                // leaves the item running.
                Err(_) if self.desk.queue().entry(&question).is_none() => "null_recorded",
                Err(_) => "refused",
            };
            *round.campaigns.entry(outcome).or_default() += 1;
            metrics.count(EXPANSION_CAMPAIGNS, labels([("outcome", outcome)]));
            if self.desk.queue().entry(&question).is_none() {
                self.forget(&question);
                self.meta.forget(&question);
            }
        }
        Ok(())
    }

    /// The Cognitive Compiler's production caller: a promoted fill-bias
    /// correction formalised and distilled into a bounded reflex package,
    /// signed and published only through an installed signer.
    fn distil(
        &mut self,
        question: &str,
        result: &CampaignResult,
        now: Timestamp,
        metrics: &Metrics,
        round: &mut ResearchRound,
    ) -> Result<()> {
        let correction = &result.correction;
        let (low, high) = result.bias_band_bps;
        // Residual uncertainty: the bootstrap band's half-width against the
        // estimate. An interval as wide as the estimate is total uncertainty,
        // and the basis-point form saturates there rather than overflowing.
        let fraction = if correction.bias_bps.abs() > 0.0 {
            ((high - low) / 2.0 / correction.bias_bps.abs()).min(1.0)
        } else {
            1.0
        };
        let uncertainty_bp = (fraction.max(0.0) * 10_000.0).round() as u32;
        // Statistic to an integer adjustment: the twin's entry is moved by
        // minus the bias, rounded to a whole basis point.
        let add_bps = -(correction.bias_bps.round() as i32);
        let digests: Vec<String> = result
            .campaign
            .stages()
            .iter()
            .map(|(_, provenance)| provenance.dataset_digest.clone())
            .collect();
        let established = result
            .campaign
            .stages()
            .iter()
            .zip(digests.iter())
            .map(|((environment, _), digest)| Established {
                statement: format!("the {environment:?} stage ran on dataset {digest}"),
                evidence: vec![digest.clone()],
            })
            .collect();
        let venue_id: String = correction
            .venue
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let discovery = Discovery {
            discovery_id: format!("fill-bias-{venue_id}"),
            question: question.to_string(),
            conclusion: format!(
                "the twin's entry at `{}` is corrected by {add_bps} bp",
                correction.venue
            ),
            findings: established,
            verification: Verification {
                evaluation: format!("evaluation:{question}"),
                criteria_passed: result
                    .evaluation
                    .findings()
                    .values()
                    .filter(|f| f.passed)
                    .count() as u32,
            },
            uncertainty_bp,
            rules: vec![ReflexRule {
                id: format!("fill-bias@{venue_id}"),
                when: vec![Condition::Equals {
                    input: "venue".to_string(),
                    value: correction.venue.clone(),
                }],
                output: "twin_entry_bps".to_string(),
                add_bps,
            }],
        };
        let compiled = match self.compiler.compile(&discovery, now) {
            Ok(compiled) => {
                round.lanes.insert(
                    question.to_string(),
                    PromotionLane::Reflex {
                        package_id: compiled.package.package_id.clone(),
                    },
                );
                compiled
            }
            Err(error) => {
                round.lanes.insert(
                    question.to_string(),
                    PromotionLane::Research {
                        refusal: error.message().to_string(),
                    },
                );
                *round.packages.entry("refused").or_default() += 1;
                metrics.count(REFLEX_PACKAGES, labels([("outcome", "refused")]));
                return Ok(());
            }
        };
        let signed = match &self.signer {
            Some(signer) => Some(
                self.compiler
                    .sign(compiled.package.clone(), signer.as_ref())?,
            ),
            None => None,
        };
        let outcome = match (&signed, &self.package_store, &self.draft_store) {
            (Some(signed), Some(store), _) => {
                store.put(
                    &format!("{}.json", signed.package.package_id),
                    signed.encode()?,
                )?;
                "published"
            }
            (Some(_), None, _) => "signed",
            (None, _, Some(drafts)) => {
                // ADR 0535: the draft the two-person publish signs. Still
                // `held_unsigned`: nothing a cell can load was written.
                let draft = ReflexPackageDraft::new(compiled.package.clone())?;
                drafts.put(
                    &format!("{}.json", draft.package.package_id),
                    draft.encode()?,
                )?;
                "held_unsigned"
            }
            (None, _, None) => "held_unsigned",
        };
        *round.packages.entry(outcome).or_default() += 1;
        metrics.count(REFLEX_PACKAGES, labels([("outcome", outcome)]));
        if self.packages.len() == RETAINED {
            self.packages.pop_front();
        }
        self.packages.push_back(CompiledReflex {
            question: question.to_string(),
            compiled,
            signed,
        });
        Ok(())
    }
}

/// The desk's `max_started_sweeps`, as `ResearchLoop::new` configures it.
const DESK_MAX_STARTED_SWEEPS: i64 = 24;

/// The registered tool a task of this kind runs on, by the names
/// [`registered_tools`] registers them under.
const fn tool_for(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::DataAcquisition => "source-discovery",
        TaskKind::Simulation | TaskKind::Campaign => "stress-simulator",
        TaskKind::Experiment | TaskKind::Label | TaskKind::ToolBuild => "model-fit",
    }
}

/// What a research item's compute is spent on.
const fn work_kind(kind: TaskKind) -> WorkKind {
    match kind {
        TaskKind::Simulation | TaskKind::Campaign => WorkKind::Simulation,
        TaskKind::DataAcquisition => WorkKind::DataSource,
        TaskKind::Experiment => WorkKind::Model,
        TaskKind::Label | TaskKind::ToolBuild => WorkKind::Question,
    }
}

/// Fill scores with a residual, as the executor reads them.
fn fill_residuals(fills: &[FillObservation]) -> Vec<FillResidual> {
    fills
        .iter()
        .filter_map(|f| {
            f.trade_error_bps.map(|error_bps| FillResidual {
                venue: f.venue.clone(),
                at: f.filled_at,
                error_bps,
            })
        })
        .collect()
}

/// The notional each venue's paper fills traded, from the outcome record:
/// every `Action::Filled`'s quantity times its price, summed by venue
/// (R12-EXPAND-6048). It is what prices a residual gap: the mean miss in basis
/// points means little until it is applied to the size it was paid on. Money,
/// so `Decimal`, and an overflow is refused rather than saturated.
///
/// Keyed by venue because a [`FillObservation`] names its venue and not its
/// order. The mean miss is read over the fills the twin scored and the
/// notional over every fill the venue holds, so the figure is the miss applied
/// to everything traded there, which is what a venue's slippage costs.
pub fn fill_notionals(platform: &Platform) -> Result<BTreeMap<String, Decimal>> {
    let mut by_venue: BTreeMap<String, Decimal> = BTreeMap::new();
    for entry in platform.outcomes().entries() {
        if let qip_twin::capture::Action::Filled {
            venue,
            quantity,
            price,
            ..
        } = &entry.decision.action
        {
            let notional = quantity.checked_mul(*price).ok_or_else(|| {
                Error::numeric(format!(
                    "a fill at `{venue}` has a notional that overflows a decimal"
                ))
            })?;
            let slot = by_venue.entry(venue.to_string()).or_insert(Decimal::ZERO);
            *slot = slot.checked_add(notional.abs()).ok_or_else(|| {
                Error::numeric(format!(
                    "the notional traded at `{venue}` overflows a decimal"
                ))
            })?;
        }
    }
    Ok(by_venue)
}

/// Every paper fill's slippage against its arrival, from the outcome record.
pub fn slippage_of(platform: &Platform) -> Vec<SlippageObservation> {
    platform
        .outcomes()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision.action {
            qip_twin::capture::Action::Filled { venue, .. }
                if entry.outcome.slippage_bps_f64().is_finite() =>
            {
                Some(SlippageObservation {
                    venue: venue.to_string(),
                    object_id: entry.decision.object_id.to_string(),
                    slippage_bps: entry.outcome.slippage_bps_f64(),
                })
            }
            _ => None,
        })
        .collect()
}

/// The repeated-veto gaps of a sweep's declined scores — `(gate, regret,
/// would have earned)` — each priced at what its gate forwent
/// (R12-EXPAND-6048): the summed positive counterfactual earnings of the
/// gate's regretted declines, so a gate that vetoed a hundred profitable
/// orders outranks one that vetoed a hundred worthless ones. Until
/// 2026-10-18 the sweep called the unpriced detector and every veto gap
/// stated an economic value of zero.
///
/// The earnings are the twin's counterfactual, crossed from `Decimal` to
/// `f64` through `as_f64_for_statistics` and back for ranking only; a
/// figure with no decimal form is refused rather than read as zero.
pub fn veto_observations(
    declines: &[(&str, bool, qip_twin::value::Simulated<Decimal>)],
) -> Result<Vec<Observation>> {
    let priced: Vec<(Decline, Decimal)> = declines
        .iter()
        .map(|(gate, regret, earned)| {
            let value = earned.as_f64_for_statistics();
            let value = Decimal::from_f64(value).ok_or_else(|| {
                Error::numeric(format!(
                    "the decline at gate `{gate}` states earnings {value} with no decimal form; \
                     correct the counterfactual before it is ranked"
                ))
            })?;
            Ok((
                Decline {
                    gate: (*gate).to_string(),
                    regret: *regret,
                },
                value,
            ))
        })
        .collect::<Result<_>>()?;
    repeated_vetoes_priced(&priced, MIN_REGRETS)
}

/// The risk-review signals a limit check raises before any limit fires
/// (R12-AMBIENT-3070): one per limit inside its bound but past its warning
/// threshold, severity the share of the limit in use. A breach is not
/// among them — the pre-trade veto owns a breach, and raising it here too
/// would be two claims about one fact. Returned with each limit's
/// utilisation for the round's record. `issued` is the loop's signal
/// counter, advanced here so the ids stay unique across every signal the
/// sweep emits.
pub fn limit_approach_signals(
    check: &LimitCheck,
    now: Timestamp,
    ttl: Duration,
    issued: &mut u64,
) -> Result<Vec<(AmbientSignal, f64)>> {
    let mut out = Vec::new();
    for warning in check.warnings() {
        // Share of the limit in use, on [0, 1]: observed over bound for a
        // ceiling, bound over observed for a floor the book is sinking
        // towards. A utilisation that is not a finite positive number is a
        // figure nobody computed, and no signal is raised on it.
        let utilisation = warning.utilisation;
        if !utilisation.is_finite() || utilisation <= 0.0 {
            continue;
        }
        let used = if utilisation <= 1.0 {
            utilisation
        } else {
            1.0 / utilisation
        };
        let severity = basis_points(used)?;
        *issued += 1;
        let decimal = |value: f64| {
            Decimal::from_f64(value)
                .ok_or_else(|| Error::numeric("a limit figure has no decimal form"))
        };
        let mut affected: Vec<String> = warning.subject.iter().cloned().collect();
        affected.push(warning.limit_kind.clone());
        let signal = AmbientSignal::new(
            format!("ambient-{issued}"),
            SignalClass::Risk,
            format!("limit:{}", warning.limit_name),
            severity,
            Trigger::Event("limit_approach".to_string()),
            now,
            Detection {
                observed_deviation: decimal(warning.observed)?,
                expected_baseline: decimal(warning.bound)?,
                horizon: Duration::ZERO,
                novelty_bp: severity,
                affected_entities: affected,
                urgency_bp: severity,
                wake_targets: vec![Pathway::RiskReview],
                evidence_ids: vec![
                    format!("limit:{}", warning.limit_name),
                    format!("utilisation:{utilisation:.4}"),
                ],
                expiry: now.saturating_add(ttl),
            },
        )?;
        out.push((signal, utilisation));
    }
    Ok(out)
}

/// The assumption signal one forecast-lattice miss is (R12-AMBIENT-3066).
///
/// Sized by how far outside its own 80% interval the outcome landed, in
/// widths of that interval: an outcome a whole interval past the bound is the
/// top of the scale, one a tenth past is the router's materiality line. A
/// calibrated lattice misses its interval one time in five by construction,
/// and most of those misses are near the bound, so the size rather than the
/// miss is what makes a signal worth a review. An interval that is not a
/// positive finite width, or an outcome that is not finite, is refused rather
/// than sized: a miss against nothing measurable is not a finding.
pub fn forecast_miss_signal(
    miss: &qip_kernel::lattice_stage::ForecastMiss,
    now: Timestamp,
    ttl: Duration,
    issued: &mut u64,
) -> Result<AmbientSignal> {
    let [lower, median, upper] = miss.quantiles;
    let width = upper - lower;
    if !(width.is_finite() && width > 0.0 && median.is_finite() && miss.outcome.is_finite()) {
        return Err(Error::numeric(format!(
            "forecast {} has an interval of width {width} or an outcome {}; nothing to size a \
             miss against",
            miss.forecast_id, miss.outcome
        )));
    }
    let outside = if miss.outcome > upper {
        miss.outcome - upper
    } else if miss.outcome < lower {
        lower - miss.outcome
    } else {
        return Err(Error::invalid(format!(
            "forecast {} resolved inside its interval; that is not a miss",
            miss.forecast_id
        )));
    };
    // Statistic to integer: interval widths to basis points, the scale's top
    // at one whole width past the bound.
    let severity = ((outside / width) * 10_000.0).round().min(10_000.0) as u32;
    let decimal = |value: f64| {
        Decimal::from_f64(value)
            .ok_or_else(|| Error::numeric("a forecast figure has no decimal form"))
    };
    let horizon = miss.horizon.as_str();
    *issued += 1;
    AmbientSignal::new(
        format!("ambient-{issued}"),
        SignalClass::Assumption,
        format!("forecast:{}:{horizon}", miss.subject),
        severity,
        Trigger::Event("forecast_miss".to_string()),
        now,
        Detection {
            observed_deviation: decimal(miss.outcome)?,
            expected_baseline: decimal(median)?,
            horizon: miss.horizon.representative(),
            novelty_bp: severity,
            affected_entities: vec![miss.subject.clone()],
            urgency_bp: severity,
            wake_targets: vec![Pathway::ReflexModelUpdate],
            evidence_ids: vec![miss.forecast_id.clone(), format!("horizon:{horizon}")],
            expiry: now.saturating_add(ttl),
        },
    )
}

/// The trigger name every curiosity signal carries, and so the model the
/// attention router names as its origin.
pub const UNKNOWN_TRIGGER: &str = "curiosity_unknown";

/// One measured unknown the sweep has decided to raise: what is not known,
/// the probe that would resolve it, how uncertain it is, and what an answer
/// is worth to the book.
#[derive(Debug, Clone, PartialEq)]
pub struct Unknown {
    pub subject: String,
    pub kind: ProbeKind,
    /// In `[0, 1]`, as the kernel measured it.
    pub uncertainty: f64,
    /// Base currency: [`Platform::resolution_value`] of the uncertainty.
    pub value: Decimal,
}

/// Which of the measured unknowns one sweep raises: those an answer is
/// worth something on whose earlier signal is not still live, highest value
/// first — ties by uncertainty, then by subject — and at most
/// [`MAXIMUM_OPEN_UNKNOWNS`] of them. `value` prices an uncertainty; an
/// unknown it cannot price, or prices at nothing, is not raised.
///
/// The map's own order is alphabetical, which would spend the slots on
/// whatever sorts first rather than on what is worth knowing; without the
/// value a book with nothing at stake would spend the router's budget on
/// questions nobody would pay to answer; and without the cap a platform
/// that has learned nothing yet would raise every component it has at once.
pub fn rank_unknowns(
    unknowns: BTreeMap<String, (ProbeKind, f64)>,
    live: &BTreeMap<String, Timestamp>,
    value: &dyn Fn(f64) -> Option<Decimal>,
) -> Vec<Unknown> {
    let mut ranked: Vec<Unknown> = unknowns
        .into_iter()
        .filter(|(subject, (_, uncertainty))| *uncertainty > 0.0 && !live.contains_key(subject))
        .filter_map(|(subject, (kind, uncertainty))| {
            value(uncertainty)
                .filter(|value| value.is_positive())
                .map(|value| Unknown {
                    subject,
                    kind,
                    uncertainty,
                    value,
                })
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.value
            .cmp(&a.value)
            .then_with(|| b.uncertainty.total_cmp(&a.uncertainty))
            .then_with(|| a.subject.cmp(&b.subject))
    });
    ranked.truncate(MAXIMUM_OPEN_UNKNOWNS);
    ranked
}

/// What the platform lacks when an unknown of this kind is open, and so the
/// class of research the desk plans for it: a record too thin to estimate
/// from wants episodes (a data acquisition), a model no better than a coin
/// wants a model (an experiment), an unscored capacity or an unfamiliar
/// venue wants execution evidence (a tick campaign), and an unsettled regime
/// boundary wants the causal link across it (a simulation).
pub const fn wanting_for(kind: ProbeKind) -> Wanting {
    match kind {
        ProbeKind::StaleEstimate => Wanting::Episodes,
        ProbeKind::UncertainModel => Wanting::Model,
        ProbeKind::CapacityAtSize | ProbeKind::UnfamiliarVenue => Wanting::Execution,
        ProbeKind::RegimeBoundary => Wanting::CausalLink,
    }
}

/// The gap one unknown is, as the expansion desk reads it
/// (R12-AMBIENT-3073): the lack its probe kind names, at the uncertainty the
/// kernel measured and the value an answer has to the book. This is what
/// makes an activated curiosity signal work rather than an announcement —
/// the desk queues the gap's question with a plan, tools and a budget, and
/// its economic value is what prices the information request a scout is
/// launched on.
///
/// The first evidence entry names the detector, so the gap is not read as an
/// anomaly a re-read of the next sweep could settle: the kernel has already
/// measured it, and reading it again buys nothing.
pub fn unknown_gap(unknown: &Unknown) -> Result<RaisedGap> {
    let kind = unknown.kind.as_str();
    raise(Observation {
        trigger: GapTrigger::LowConfidence,
        wanting: vec![wanting_for(unknown.kind)],
        observation: format!("{} is not known ({kind})", unknown.subject),
        affected_domains: vec![unknown.subject.clone()],
        evidence: vec![
            format!("detector:{UNKNOWN_TRIGGER}"),
            format!("unknown:{kind}"),
            format!("subject:{}", unknown.subject),
        ],
        severity: unknown.uncertainty,
        economic_value: unknown.value,
        // An unknown states what an answer is worth, not an exposure: the
        // book is not at risk from a question it has not asked.
        risk_value: Decimal::ZERO,
    })
}

/// The research-task signal one measured unknown is (R12-AMBIENT-3073).
///
/// Severity is the uncertainty itself on the basis-point scale, so the
/// router's own materiality line decides which unknowns are worth a wake
/// and no second threshold is stated here. The subject carries the kind of
/// probe that would resolve it, so a thin record and a coin-flip model on
/// one component are two signals rather than a cluster of one. An
/// uncertainty outside `[0, 1]` is refused rather than clamped: it would be
/// a measurement bug upstream, and a clamped one would outrank real ones.
pub fn unknown_signal(
    subject: &str,
    kind: ProbeKind,
    uncertainty: f64,
    now: Timestamp,
    ttl: Duration,
    issued: &mut u64,
) -> Result<AmbientSignal> {
    let severity = basis_points(uncertainty)?;
    let observed = Decimal::from_f64(uncertainty)
        .ok_or_else(|| Error::numeric("an uncertainty has no decimal form"))?;
    let kind = kind.as_str();
    *issued += 1;
    AmbientSignal::new(
        format!("ambient-{issued}"),
        SignalClass::Opportunity,
        format!("unknown:{kind}:{subject}"),
        severity,
        Trigger::Event(UNKNOWN_TRIGGER.to_string()),
        now,
        Detection {
            observed_deviation: observed,
            // Certainty: the uncertainty a resolved subject would measure.
            expected_baseline: Decimal::ZERO,
            horizon: Duration::ZERO,
            novelty_bp: severity,
            affected_entities: vec![subject.to_string()],
            urgency_bp: severity,
            wake_targets: vec![Pathway::ResearchTask],
            evidence_ids: vec![format!("unknown:{kind}"), format!("subject:{subject}")],
            expiry: now.saturating_add(ttl),
        },
    )
}

/// The research-task signal one precursor is (R12-AMBIENT-3069, ADR 0434).
///
/// Severity is how far the newest score has come toward the detector's
/// threshold, so a run at 90% of a breakdown outranks one at 55%; the
/// subject names the family, so two families approaching one instrument
/// are two signals and not a cluster of one.
pub fn precursor_signal(
    found: &Precursor,
    now: Timestamp,
    ttl: Duration,
    issued: &mut u64,
) -> Result<AmbientSignal> {
    let approach = found.approach();
    let severity = basis_points(approach)?;
    let decimal = |value: f64| {
        Decimal::from_f64(value)
            .ok_or_else(|| Error::numeric("a precursor score has no decimal form"))
    };
    let newest = found
        .scores
        .last()
        .copied()
        .ok_or_else(|| Error::invalid("a precursor with no scores is no run"))?;
    *issued += 1;
    let family = found.family.as_str();
    AmbientSignal::new(
        format!("ambient-{issued}"),
        SignalClass::Opportunity,
        format!("precursor:{family}:{}", found.subject),
        severity,
        Trigger::Event(format!("precursor_{family}")),
        now,
        Detection {
            observed_deviation: decimal(newest)?,
            expected_baseline: decimal(found.threshold)?,
            horizon: Duration::ZERO,
            novelty_bp: severity,
            affected_entities: found.subject.split('|').map(str::to_string).collect(),
            urgency_bp: severity,
            wake_targets: vec![Pathway::ResearchTask],
            evidence_ids: vec![
                format!("precursor:{family}"),
                format!(
                    "scores:{}",
                    found
                        .scores
                        .iter()
                        .map(|s| format!("{s:.3}"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            ],
            expiry: now.saturating_add(ttl),
        },
    )
}

/// The figures of one planned movement the sweep reads, copied out of the
/// capital fabric's plan so this file names none of that crate's types.
#[derive(Debug, Clone)]
struct CapitalMovement {
    from: String,
    to: String,
    kind: String,
    amount_base: Decimal,
    net_value: Decimal,
    benefit_lower_bound: Decimal,
    instruct_at: Timestamp,
    needed_by: Timestamp,
}

/// The capital-preparation signal one recommended movement is, and the
/// advice it carries to the pathway (R12-AMBIENT-3072).
///
/// Severity is the share of the movement's gross benefit that survives its
/// costs — net value over the benefit at its lower bound, both in the
/// destination currency — so a movement that nets almost nothing is a faint
/// signal and one that keeps most of its benefit is a loud one. A movement
/// whose benefit is not positive carries no such share and is refused as a
/// detector bug, not scored at zero.
fn capital_signal(
    movement: &CapitalMovement,
    base: String,
    now: Timestamp,
    ttl: Duration,
    issued: &mut u64,
) -> Result<(AmbientSignal, CapitalAdvice)> {
    let share = movement
        .net_value
        .checked_div(movement.benefit_lower_bound)
        .filter(|_| movement.benefit_lower_bound.is_positive())
        .map(Decimal::to_f64)
        .ok_or_else(|| {
            Error::numeric("a pre-positioning movement has no positive benefit to take a share of")
        })?;
    // Statistic to integer: a share is a fraction of a benefit, and a net
    // value above the benefit would be the planner's bug, refused by
    // `basis_points` rather than clamped.
    let severity = basis_points(share)?;
    *issued += 1;
    let id = format!("ambient-{issued}");
    let (from, to, kind) = (
        movement.from.clone(),
        movement.to.clone(),
        movement.kind.clone(),
    );
    let signal = AmbientSignal::new(
        id.clone(),
        SignalClass::Capital,
        format!("capital:{to}:{kind}"),
        severity,
        Trigger::Event("pre_positioning".to_string()),
        now,
        Detection {
            observed_deviation: movement.amount_base,
            expected_baseline: Decimal::ZERO,
            horizon: movement.needed_by.since(now),
            novelty_bp: severity,
            affected_entities: vec![to.clone(), from.clone()],
            urgency_bp: severity,
            wake_targets: vec![Pathway::CapitalPreparation],
            evidence_ids: vec![
                format!("plan:{}", movement.instruct_at.as_nanos()),
                format!("base:{base}"),
            ],
            expiry: now.saturating_add(ttl),
        },
    )?;
    let advice = CapitalAdvice {
        signal_id: id,
        from,
        to,
        kind,
        amount_base: movement.amount_base,
        instruct_at: movement.instruct_at,
        needed_by: movement.needed_by,
    };
    Ok((signal, advice))
}

/// A poisoning finding as a gap: the platform needs a source it can trust
/// for what the implicated sources were saying — a data gap — raised as a
/// contradiction, since every class is evidence disagreeing with itself or
/// with the world. The text names the class and the sources, so one
/// campaign re-found every sweep is one research item and not many.
fn poisoning_observation(finding: &PoisoningFinding) -> Observation {
    let sources: Vec<&str> = finding.sources.iter().map(String::as_str).collect();
    let mut evidence = vec![
        format!("poisoning:{}", finding.class.as_str()),
        format!("measured:{}", finding.evidence),
    ];
    evidence.extend(finding.sources.iter().map(|s| format!("source:{s}")));
    evidence.extend(finding.claims.iter().take(8).map(|c| format!("claim:{c}")));
    Observation {
        trigger: GapTrigger::Contradiction,
        wanting: vec![Wanting::Source],
        observation: format!("{} from {}", finding.class.as_str(), sources.join(", ")),
        affected_domains: vec!["evidence".to_string()],
        evidence,
        severity: poisoning_severity(finding.class),
        // The detector measures a pattern, not money; stated zero.
        economic_value: Decimal::ZERO,
        // Nor a position's exposure: a poisoned source is held out of the
        // evidence fabric before it can move a book.
        risk_value: Decimal::ZERO,
    }
}

const fn class_str(class: qip_contracts::expansion::GapClass) -> &'static str {
    use qip_contracts::expansion::GapClass;
    match class {
        GapClass::Data => "data",
        GapClass::Ontology => "ontology",
        GapClass::Causal => "causal",
        GapClass::Memory => "memory",
        GapClass::Model => "model",
        GapClass::Tool => "tool",
        GapClass::Specialist => "specialist",
        GapClass::Execution => "execution",
        GapClass::ComputeQuantumResearch => "compute_quantum_research",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn against(subject: &str, cycle: u64) -> Resolution {
        Resolution {
            proposition: format!("{subject}@{cycle}"),
            outcome: false,
            closed: Vec::new(),
            forecasts: Default::default(),
            ensemble: Some(0.8),
        }
    }

    /// R12-EXPAND-6067, the wiring ADR 0346's closure left untested: the
    /// sweep's belief step feeds the watch from the replayed reviews,
    /// reports a refused read on the round without feeding it, and a refusal
    /// does not reset a run in progress. Mutations: feed nothing in
    /// `read_beliefs` (nothing is ever raised); feed on the `Err` arm too
    /// (the refusal sweep resets the run and the final raise never comes).
    #[test]
    fn the_sweeps_belief_step_raises_on_replayed_reviews_and_a_refusal_neither_raises_nor_resets() {
        let mut research =
            ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
        let mut log: Vec<Vec<Resolution>> = Vec::new();
        let mut raised = 0;
        for n in 1..=u64::from(PERSIST_SWEEPS) {
            log.push(vec![against("macro:rates:move-persists", n)]);
            let mut round = ResearchRound::default();
            if n == 2 {
                // A refused replay between two flagged sweeps.
                let out = research.read_beliefs(
                    Err(qip_core::error::Error::invalid("a review is not trusted")),
                    &mut round,
                );
                assert!(out.is_empty());
                assert!(
                    round
                        .belief_reviews_refused
                        .as_deref()
                        .is_some_and(|m| m.contains("not trusted")),
                    "{round:?}"
                );
                round = ResearchRound::default();
            }
            let out = research.read_beliefs(Ok(log.iter().cloned().map(Ok).collect()), &mut round);
            assert_eq!(round.belief_discrepancies, out.len());
            assert!(round.belief_reviews_refused.is_none());
            raised += out.len();
        }
        assert_eq!(
            raised, 1,
            "one item after {PERSIST_SWEEPS} flagged sweeps, a refusal between them notwithstanding"
        );
    }

    /// R12-EXPAND-6067: one untrusted review in the log no longer disables
    /// the belief watch. The replay refuses the second review in its own
    /// position; the sweep counts it on the round, reads it as nothing, and
    /// the three resolutions against the federation around it still raise
    /// exactly one item. Until 2026-11-23 the whole read was refused on that
    /// one record, every sweep afterwards, and the detector never raised
    /// again.
    ///
    /// Mutation: refuse the whole read when any review is untrusted (collect
    /// the reviews into one `Result` in `read_beliefs`) and nothing raises.
    #[test]
    fn an_untrusted_review_is_counted_and_skipped_and_the_watch_still_raises() {
        let mut research =
            ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
        let subject = "macro:rates:move-persists";
        let mut log: Vec<Result<Vec<Resolution>>> = Vec::new();
        let mut raised = Vec::new();
        for n in 1..=u64::from(PERSIST_SWEEPS) + 1 {
            log.push(if n == 2 {
                Err(qip_core::error::Error::invalid("not trusted as a replay"))
            } else {
                Ok(vec![against(subject, n)])
            });
            let mut round = ResearchRound::default();
            let out = research.read_beliefs(Ok(log.clone()), &mut round);
            assert!(round.belief_reviews_refused.is_none(), "{round:?}");
            assert_eq!(
                round.belief_reviews_untrusted,
                usize::from(n >= 2),
                "the untrusted review is counted on every sweep that reads it"
            );
            assert_eq!(round.belief_discrepancies, out.len());
            raised.extend(out);
        }
        assert_eq!(raised.len(), 1, "{raised:#?}");
        assert_eq!(
            raised[0].evidence,
            [
                "belief-discrepancy".to_string(),
                "detector:persistent_discrepancy".to_string(),
                format!("persistent:{subject}"),
                format!("resolved:{subject}@1"),
                format!("resolved:{subject}@3"),
                format!("resolved:{subject}@4"),
            ]
        );
    }

    /// R12-EXPAND-6067's verification, through the sweep and onto the desk:
    /// a persistent price/belief discrepancy yields exactly one queued item
    /// naming its origin. The sweep is the one `sweep_over` runs after it
    /// reads the journal, over a real platform, handed the federation's
    /// reviews: the federation put `obj-AAA:next-close-up` above one half
    /// on four cycles and the market closed down after each. Nothing is
    /// queued from the belief watch before the third resolution; after it
    /// the desk holds exactly one item whose origin is the
    /// `persistent_discrepancy` detector on that subject, citing the three
    /// resolved propositions; a fourth resolution against queues nothing
    /// more. Until this test the closure's tests drove `BeliefWatch::feed`
    /// and `raise` directly, so nothing proved the sweep queued anything.
    ///
    /// Mutation (the closure's): feed the watch what the anomaly path
    /// flagged — on this quiet platform, nothing — in `read_beliefs`, and
    /// the queue never holds the item.
    #[test]
    fn a_persistent_belief_discrepancy_swept_from_the_log_queues_exactly_one_item_naming_its_origin()
     {
        use qip_core::Context;
        let start = Timestamp::from_secs(1_800_000_000);
        let config = qip_kernel::PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start, config.seed);
        let platform = qip_kernel::Platform::new(
            config,
            context,
            qip_observability::Telemetry::silent(),
            qip_financial::universe::Universe::new(),
            qip_risk::limits::LimitSet::conservative_default(),
        )
        .unwrap_or_else(|e| panic!("the platform assembles: {e}"));
        let subject = "obj-AAA:next-close-up";
        // Every entry the belief watch's gaps put on the desk, by kind. A
        // specialist item the factory cannot yet serve is queued with the
        // tool build it is blocked on, under the same origin; the research
        // item is the one the verification counts.
        let ours = |research: &ResearchLoop| -> Vec<(TaskKind, Vec<String>)> {
            research
                .desk()
                .queue()
                .ranked()
                .into_iter()
                .filter_map(|entry| entry.origin().map(|gap| (entry.kind(), gap)))
                .filter(|(_, gap)| {
                    gap.signal.evidence.first().map(String::as_str) == Some("belief-discrepancy")
                })
                .map(|(kind, gap)| (kind, gap.signal.evidence.clone()))
                .collect()
        };
        let mut research =
            ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
        let mut log: Vec<Result<Vec<Resolution>>> = Vec::new();
        for n in 1..=u64::from(PERSIST_SWEEPS) + 1 {
            log.push(Ok(vec![against(subject, n)]));
            let now = start.saturating_add(Duration::from_days(n as i64));
            let round = research
                .sweep_with_beliefs(
                    &platform,
                    &[],
                    &[],
                    now,
                    &BTreeSet::new(),
                    &BTreeSet::from(["US".to_string()]),
                    Ok(log.clone()),
                )
                .unwrap_or_else(|e| panic!("sweep {n}: {e}"));
            assert!(round.belief_reviews_refused.is_none(), "{round:?}");
            assert_eq!(research.beliefs.read(), log.len(), "every review read");
            if n < u64::from(PERSIST_SWEEPS) {
                assert_eq!(round.belief_discrepancies, 0, "sweep {n}");
                assert!(ours(&research).is_empty(), "queued early at sweep {n}");
            }
            if n == u64::from(PERSIST_SWEEPS) {
                assert_eq!(round.belief_discrepancies, 1, "sweep {n}: {round:?}");
            }
        }
        let queued = ours(&research);
        let (research_items, other): (Vec<_>, Vec<_>) = queued
            .into_iter()
            .partition(|(kind, _)| *kind != TaskKind::ToolBuild);
        assert!(
            other.len() == 1 && other.iter().all(|(kind, _)| *kind == TaskKind::ToolBuild),
            "only the one tool build the item waits on may share its origin: {other:?}"
        );
        let queued: Vec<Vec<String>> = research_items.into_iter().map(|(_, e)| e).collect();
        assert_eq!(
            queued,
            [[
                "belief-discrepancy".to_string(),
                "detector:persistent_discrepancy".to_string(),
                format!("persistent:{subject}"),
                format!("resolved:{subject}@1"),
                format!("resolved:{subject}@2"),
                format!("resolved:{subject}@3"),
            ]],
            "exactly one queued item, naming the detector and the subject it came from"
        );
    }

    /// A priced gap worth more than the scale's 100 units saturates at the
    /// scale's end; `run_market` once declined such a gap as invalid.
    #[test]
    fn an_economic_value_past_the_scale_saturates_and_a_negative_one_is_refused() {
        assert_eq!(
            economic_scale_bp(50.0).ok(),
            Some(qip_contracts::ambient::MAX_SEVERITY_BP / 2)
        );
        assert_eq!(
            economic_scale_bp(5_000.0).ok(),
            Some(qip_contracts::ambient::MAX_SEVERITY_BP)
        );
        assert!(economic_scale_bp(-1.0).is_err());
    }
    use qip_contracts::ambient::AcquisitionStatus;

    /// The router admits held signals by severity x economic value, and the
    /// loop is the producer that knows the value: a gap worth 25 units of
    /// the market's scale carries 2,500 bp, and one whose figure is off the
    /// scale is left unstated (full scale) rather than failing the sweep that
    /// raised the others. Mutation: drop the `with_economic_value_bp` call in
    /// `ResearchLoop::emit` — the valued signal states the full scale.
    #[test]
    fn a_raised_gaps_economic_value_reaches_the_signal_the_router_admits_by() {
        let mut research = ResearchLoop::new(ResearchConfig::default(), BTreeMap::new())
            .unwrap_or_else(|e| panic!("{e}"));
        let raise_worth = |worth: i64| {
            qip_expansion::gap::raise(Observation {
                trigger: GapTrigger::Contradiction,
                wanting: vec![Wanting::Source],
                observation: "two sources disagree".to_string(),
                affected_domains: vec!["evidence".to_string()],
                evidence: vec!["measured:0.4".to_string()],
                severity: 0.5,
                economic_value: Decimal::from_int(worth),
                risk_value: Decimal::ZERO,
            })
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let now = Timestamp::from_secs(1_760_000_000);
        let valued = research.emit(&raise_worth(25), now).expect("emits");
        assert_eq!(valued.economic_value_bp(), 2_500);
        let off_scale = research.emit(&raise_worth(500), now).expect("emits");
        assert_eq!(
            off_scale.economic_value_bp(),
            qip_contracts::ambient::MAX_SEVERITY_BP,
            "premise: an off-scale figure is left unstated, not refused"
        );
        assert!(valued.attention_value() < off_scale.attention_value());
    }

    /// R12-AMBIENT-10175: a signal the loop raises states the urgency of its
    /// own deadline, not zero. The literal zero was the defect that scored
    /// every value-of-information request at zero under the product rank;
    /// at emission the window is unspent, so the urgency is the floor, and
    /// the same deadline reads as more urgent once half the window has gone.
    /// Mutation: restore `urgency_bp: 0` in `ResearchLoop::emit` — the first
    /// assertion fails.
    #[test]
    fn a_signal_raised_detection_carries_the_urgency_of_its_deadline_not_zero() {
        let mut research = ResearchLoop::new(ResearchConfig::default(), BTreeMap::new())
            .unwrap_or_else(|e| panic!("{e}"));
        let raised = qip_expansion::gap::raise(Observation {
            trigger: GapTrigger::Contradiction,
            wanting: vec![Wanting::Source],
            observation: "two sources disagree".to_string(),
            affected_domains: vec!["evidence".to_string()],
            evidence: vec!["measured:0.4".to_string()],
            severity: 0.5,
            economic_value: Decimal::from_int(25),
            risk_value: Decimal::ZERO,
        })
        .unwrap_or_else(|e| panic!("{e}"));
        let now = Timestamp::from_secs(1_760_000_000);
        let signal = research.emit(&raised, now).expect("emits");
        assert_eq!(signal.urgency_bp(), URGENCY_FLOOR_BP);
        // Premise, held at compile time: a zero floor would make the
        // equality above vacuous.
        const _: () = assert!(URGENCY_FLOOR_BP > 0, "premise: the floor is not zero");
        assert_eq!(
            signal.expiry(),
            now.saturating_add(research.config.signal_ttl),
            "the deadline the urgency is measured against is the signal's expiry"
        );
        let half = now.saturating_add(Duration::from_mins(30));
        assert!(urgency_bp(half, signal.expiry(), research.config.signal_ttl) > URGENCY_FLOOR_BP);
    }

    /// R12-AMBIENT-7202: two signals held in one window drain by economic
    /// value, not by arrival. With the activation budget at one, the first
    /// signal of the window is activated and the next two are held; when the
    /// window rolls, the router drains the more valuable held signal first
    /// although it arrived second. The budget is on `ResearchConfig`, which
    /// is what lets a test hold two signals at all; the shipped default of
    /// 256 an hour holds nothing a sweep raises today.
    ///
    /// Mutation: in `AttentionRouter::route`'s drain, pick the first held
    /// signal instead of the one with the greatest `attention_value` — the
    /// earlier, cheaper signal activates first and the assertion fails.
    #[test]
    fn two_held_signals_from_one_window_drain_by_economic_value_not_arrival() {
        use qip_contracts::ambient::Disposition;
        let mut research = ResearchLoop::new(
            ResearchConfig {
                attention_budget_per_hour: 1,
                // Longer than the router's window, so a held signal is still
                // alive when the window rolls; at the default hour both held
                // signals expire on the roll and nothing drains at all.
                signal_ttl: Duration::from_hours(4),
                ..ResearchConfig::default()
            },
            BTreeMap::new(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let raise_worth = |worth: i64, what: &str| {
            qip_expansion::gap::raise(Observation {
                trigger: GapTrigger::Contradiction,
                wanting: vec![Wanting::Source],
                observation: what.to_string(),
                affected_domains: vec!["evidence".to_string()],
                evidence: vec!["measured:0.4".to_string()],
                severity: 0.5,
                economic_value: Decimal::from_int(worth),
                risk_value: Decimal::ZERO,
            })
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let now = Timestamp::from_secs(1_760_000_000);
        let first = research.emit(&raise_worth(5, "first"), now).expect("emits");
        let cheap = research
            .emit(&raise_worth(10, "cheap, arrived second"), now)
            .expect("emits");
        let dear = research
            .emit(&raise_worth(40, "dear, arrived third"), now)
            .expect("emits");
        assert!(cheap.attention_value() < dear.attention_value(), "premise");
        let spent = research
            .router
            .as_mut()
            .expect("the constructor builds a router")
            .route(&first, now)
            .expect("routes");
        assert!(
            spent
                .iter()
                .any(|e| e.disposition == Disposition::Activated),
            "premise: the first signal of the window spends the budget: {spent:?}"
        );
        for signal in [&cheap, &dear] {
            let events = research
                .router
                .as_mut()
                .expect("the constructor builds a router")
                .route(signal, now)
                .expect("routes");
            assert!(
                events
                    .iter()
                    .any(|e| e.disposition == Disposition::Deferred),
                "premise: past the budget the signal is held: {events:?}"
            );
        }
        assert_eq!(
            research
                .router
                .as_ref()
                .expect("the constructor builds a router")
                .deferred_len(),
            2
        );

        let later = now.saturating_add(Duration::from_hours(1) + Duration::from_secs(1));
        let trivial = research
            .emit(&raise_worth(1, "trivial"), later)
            .expect("emits");
        let events = research
            .router
            .as_mut()
            .expect("the constructor builds a router")
            .route(&trivial, later)
            .expect("routes");
        let activated: Vec<&str> = events
            .iter()
            .filter(|e| e.disposition == Disposition::Activated)
            .map(|e| e.signal_id.as_str())
            .collect();
        assert_eq!(
            activated.first().copied(),
            Some(dear.id()),
            "the dearer held signal did not drain first: {events:?}"
        );
        assert!(
            !activated.contains(&cheap.id()),
            "a budget of one admitted both held signals: {events:?}"
        );
    }

    /// The failure this prevents has happened: the loop stated urgency as
    /// zero, which was harmless under the additive rank and, once the rank
    /// became §9.10's product, scored every request at zero — the
    /// value-of-information path had a caller and could launch nothing. A
    /// gap with half the decision's value at stake and 80% uncertainty is
    /// worth the 500 bp re-sweep: 0.5 × 0.8 × 1 × 0.95 = 3800 bp.
    #[test]
    fn a_gap_with_economic_value_launches_on_the_product_rank() {
        let chosen = cheapest_viable(
            5_000,
            8_000,
            qip_contracts::ambient::MAX_SEVERITY_BP,
            true,
            2_000,
        );
        let (source, criteria) = chosen.expect("a significant, uncertain gap is worth a re-sweep");
        assert_eq!(
            source, "resweep",
            "the cheapest viable observation is the re-sweep"
        );
        assert_eq!(criteria.net_value_bp(), 3_800);
        assert!(criteria.net_value_bp() >= MIN_VIABLE_BP);
    }

    /// The other half, so the test above is not passing on a rank that
    /// launches everything: the same gap with no economic significance — what
    /// every detector that measures no money states — is worth no
    /// observation at any cost, and neither is one the loop is certain of.
    /// The Curiosity Engine decides what the sweep's acquisition budget
    /// buys (R12-AMBIENT-3106): the better-ranked request launches even
    /// though it arrived second, and the one the budget no longer covers is
    /// halted as outranked. Mutation: launch candidates in arrival order
    /// (iterate `requests` instead of `rank_acquisitions(&requests)`) —
    /// `info-a` launches, `info-b` is outranked, and both status assertions
    /// fail.
    #[test]
    fn the_sweep_budget_buys_the_best_ranked_request_not_the_first_raised() {
        let config = ResearchConfig {
            acquisition_budget_bp: 2_000,
            ..ResearchConfig::default()
        };
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let at = Timestamp::from_secs(1_800_000_000);
        let request = |id: &str, significance: u32| {
            InfoRequest::new(
                id,
                format!("question {id}"),
                AcquisitionCriteria::new(significance, significance, 10_000, 1_500)
                    .expect("criteria"),
                at.saturating_add(Duration::from_hours(1)),
                at,
            )
            .expect("request")
        };
        let low = request("info-a", 5_000);
        let high = request("info-b", 9_000);
        assert!(
            high.criteria().net_value_bp() > low.criteria().net_value_bp(),
            "premise: the second request ranks higher"
        );
        research.candidates.push((low, "acquisition"));
        research.candidates.push((high, "acquisition"));
        let mut round = ResearchRound::default();

        research
            .launch_ranked(&Metrics::new("test"), &mut round)
            .expect("launches");

        let status = |id: &str| {
            research
                .info_requests()
                .find(|r| r.id() == id)
                .map(InfoRequest::status)
        };
        assert_eq!(status("info-b"), Some(AcquisitionStatus::InProgress));
        assert_eq!(status("info-a"), Some(AcquisitionStatus::Halted));
        assert_eq!((round.info_launched, round.info_outranked), (1, 1));
    }

    /// R12-DATA-3105: a candidate priced as a re-sweep launches as an
    /// additional measurement and its scout job says so; an acquisition
    /// launches as a new source query. Mutation: delete the `with_kind` in
    /// `launch_ranked` — the first assertion fails.
    #[test]
    fn a_resweep_candidate_launches_as_an_additional_measurement() {
        let at = Timestamp::from_secs(1_800_000_000);
        let mut research =
            ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
        let request = |id: &str| {
            InfoRequest::new(
                id,
                format!("question {id}"),
                AcquisitionCriteria::new(9_000, 9_000, 10_000, 100).expect("criteria"),
                at.saturating_add(Duration::from_hours(1)),
                at,
            )
            .expect("request")
        };
        research.candidates.push((request("info-r"), "resweep"));
        research.candidates.push((request("info-a"), "acquisition"));
        let mut round = ResearchRound::default();
        research
            .launch_ranked(&Metrics::new("test"), &mut round)
            .expect("launches");
        let kind = |id: &str| {
            round
                .scouted
                .iter()
                .find(|s| s.request_id == id)
                .map(|s| s.kind)
        };
        assert_eq!(kind("info-r"), Some(AcquisitionKind::AdditionalMeasurement));
        assert_eq!(kind("info-a"), Some(AcquisitionKind::NewSourceQuery));
    }

    /// Urgency is the deadline (R12-AMBIENT-3106): two requests equal in
    /// every other factor, one with its whole window ahead and one a sweep
    /// from its deadline, rank the nearer deadline first, and the budget
    /// for one request buys that one. The ids are chosen so that the
    /// rank's tie-break by id would pick the far request: under the
    /// mutation that returns a constant from `urgency_bp` both rank equal,
    /// `info-a` (the far one) launches, and both status assertions fail.
    #[test]
    fn two_gaps_equal_in_every_other_factor_rank_the_nearer_deadline_first() {
        let at = Timestamp::from_secs(1_800_000_000);
        let window = Duration::from_hours(1);
        let far = urgency_bp(at, at.saturating_add(window), window);
        let near = urgency_bp(at, at.saturating_add(Duration::from_mins(5)), window);
        assert_eq!(far, URGENCY_FLOOR_BP, "a full window ahead is the floor");
        assert_eq!(
            urgency_bp(at, at, window),
            qip_contracts::ambient::MAX_SEVERITY_BP,
            "at the deadline the scale's top"
        );
        assert!(
            near > far,
            "premise: the nearer deadline is the more urgent"
        );

        let config = ResearchConfig {
            acquisition_budget_bp: 2_000,
            ..ResearchConfig::default()
        };
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let request = |id: &str, urgency: u32, deadline: Timestamp| {
            InfoRequest::new(
                id,
                format!("question {id}"),
                AcquisitionCriteria::new(6_000, 6_000, urgency, 1_500).expect("criteria"),
                deadline,
                at,
            )
            .expect("request")
        };
        research.candidates.push((
            request("info-a", far, at.saturating_add(window)),
            "acquisition",
        ));
        research.candidates.push((
            request("info-b", near, at.saturating_add(Duration::from_mins(5))),
            "acquisition",
        ));
        let mut round = ResearchRound::default();
        research
            .launch_ranked(&Metrics::new("test"), &mut round)
            .expect("launches");
        let status = |id: &str| {
            research
                .info_requests()
                .find(|r| r.id() == id)
                .map(InfoRequest::status)
        };
        assert_eq!(status("info-b"), Some(AcquisitionStatus::InProgress));
        assert_eq!(status("info-a"), Some(AcquisitionStatus::Halted));
    }

    /// The uncertainty factor is the gap's own severity (R12-AMBIENT-3106,
    /// ADR 0712 decision 9): two gaps equal in every factor but severity,
    /// admitted through `ResearchLoop::admit` at one instant and deadline,
    /// are priced with `uncertainty_reduction_bp` equal to each one's
    /// severity in basis points, and the more uncertain ranks first. The
    /// failure this prevents: until this test nothing failed if `admit`
    /// priced every gap at one constant uncertainty, which would leave the
    /// rank a product of three factors while reading as four. The links are
    /// chosen so the id tie-break would favour the less uncertain gap.
    ///
    /// Mutation: in `admit`, `let severity = 5_000u32;` in place of the gap's
    /// basis points — both requests read 5000 and the first assertion fails.
    #[test]
    fn a_gaps_severity_is_the_uncertainty_its_information_request_is_ranked_on() {
        let now = Timestamp::from_secs(1_800_000_000);
        let config = ResearchConfig::default();
        let ttl = config.signal_ttl;
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let gap = |domain: &str, severity: f64| {
            qip_expansion::gap::raise(Observation {
                trigger: GapTrigger::Contradiction,
                wanting: vec![Wanting::Specialist],
                observation: format!("two sources disagree on {domain}"),
                affected_domains: vec![domain.to_string()],
                evidence: vec!["measured:0.4".to_string()],
                severity,
                economic_value: Decimal::from_int(100),
                risk_value: Decimal::ZERO,
            })
            .expect("raises")
        };
        let metrics = Metrics::new("test");
        let mut round = ResearchRound::default();
        let none = BTreeSet::new();
        let eligible: BTreeSet<String> = ["US".to_string()].into();
        for (link, domain, severity) in [("a-calm", "rates", 0.4), ("b-uncertain", "credit", 0.8)] {
            research
                .admit(
                    gap(domain, severity),
                    now.saturating_add(ttl),
                    0,
                    Pathway::ResearchTask,
                    link,
                    now,
                    &metrics,
                    &mut round,
                    &none,
                    &eligible,
                )
                .expect("admits");
        }
        assert_eq!(
            research.candidates.len(),
            2,
            "premise: both gaps clear the viability floor: {:?}",
            round.admissions
        );
        let criteria = |id: &str| {
            research
                .candidates
                .iter()
                .find(|(r, _)| r.id() == id)
                .map(|(r, _)| r.criteria().clone())
                .expect("candidate")
        };
        let (calm, uncertain) = (criteria("info-a-calm"), criteria("info-b-uncertain"));
        assert_eq!(
            (
                calm.uncertainty_reduction_bp,
                uncertain.uncertainty_reduction_bp
            ),
            (4_000, 8_000),
            "the uncertainty factor is not each gap's severity"
        );
        assert_eq!(
            (calm.economic_significance_bp, calm.urgency_bp),
            (uncertain.economic_significance_bp, uncertain.urgency_bp),
            "premise: the two differ in severity alone"
        );
        assert!(
            uncertain.net_value_bp() > calm.net_value_bp(),
            "the more uncertain gap does not rank first"
        );
    }

    /// The viability floor is a boundary, not a zero test (R12-AMBIENT-3106,
    /// §9.10's "stop when marginal value falls below cost"): a gap whose best
    /// observation is worth 950 bp — positive, under `MIN_VIABLE_BP` — prices
    /// no request, and the same gap at a severity that lifts it to 1425 bp
    /// does. The failure this prevents: every other test of the floor offered
    /// a gap worth exactly zero, so a floor of one basis point passed them
    /// all, and the committed run's candidates all clear 1000 bp, so it cannot
    /// see the boundary either.
    ///
    /// Mutation: `>= 1` in place of `>= MIN_VIABLE_BP` in `cheapest_viable` —
    /// the 950 bp gap is priced (and then halted by `should_halt`, the second
    /// floor) and the first assertion fails.
    #[test]
    fn a_gap_worth_less_than_the_viability_floor_but_more_than_nothing_prices_no_request() {
        let now = Timestamp::from_secs(1_800_000_000);
        let config = ResearchConfig::default();
        let ttl = config.signal_ttl;
        let eligible: BTreeSet<String> = ["US".to_string()].into();
        let none = BTreeSet::new();
        let metrics = Metrics::new("test");
        let candidates_at = |severity: f64| {
            let mut research =
                ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
            let gap = qip_expansion::gap::raise(Observation {
                trigger: GapTrigger::Contradiction,
                wanting: vec![Wanting::Specialist],
                observation: "two sources disagree on rates".to_string(),
                affected_domains: vec!["rates".to_string()],
                evidence: vec!["measured:0.4".to_string()],
                severity,
                economic_value: Decimal::from_int(100),
                risk_value: Decimal::ZERO,
            })
            .expect("raises");
            let mut round = ResearchRound::default();
            research
                .admit(
                    gap,
                    now.saturating_add(ttl),
                    0,
                    Pathway::ResearchTask,
                    "floor",
                    now,
                    &metrics,
                    &mut round,
                    &none,
                    &eligible,
                )
                .expect("admits");
            // `admit` prices a gap the desk queued or blocked, and only those.
            let priced: usize = ["queued", "blocked"]
                .iter()
                .filter_map(|outcome| round.admissions.get(outcome))
                .sum();
            assert_eq!(
                priced, 1,
                "premise: the gap reached pricing: {:?}",
                round.admissions
            );
            // A request priced and then halted at the floor is still a
            // request the gap bought a price for; under the floor none is made.
            (
                research
                    .candidates
                    .iter()
                    .map(|(r, _)| r.criteria().net_value_bp())
                    .collect::<Vec<_>>(),
                round.info_halted,
            )
        };
        // Premise: at severity 0.2 the cheapest observation (a re-sweep at
        // 500 bp) is worth 10000 x 2000 x 5000 x 9500 / 10000^3 = 950 bp,
        // positive and under the floor; every dearer option is worth less.
        let below = AcquisitionCriteria::new(10_000, 2_000, URGENCY_FLOOR_BP, RESWEEP_COST_BP)
            .expect("criteria")
            .net_value_bp();
        assert!(below > 0 && below < MIN_VIABLE_BP, "premise: {below}");
        assert_eq!(
            candidates_at(0.2),
            (Vec::<u32>::new(), 0),
            "a gap worth {below} bp, under the {MIN_VIABLE_BP} bp floor, priced a request"
        );
        let (above, halted) = candidates_at(0.3);
        assert_eq!(halted, 0, "premise: the priced gap was not halted");
        assert_eq!(
            above.len(),
            1,
            "premise: the same gap above the floor is priced"
        );
        assert!(above[0] >= MIN_VIABLE_BP, "{above:?}");
    }

    /// Urgency reaches the ranking through `admit`, not only through the
    /// helper (R12-AMBIENT-3106): two gaps equal in every factor but their
    /// deadline, admitted at the same instant through `ResearchLoop::admit`
    /// — one the router held until a sweep before its expiry, one raised with
    /// its whole window ahead — compete for a budget that buys one re-sweep,
    /// and the deferred one launches. The feedback links make the tie-break
    /// by id favour the fresh gap, so under the mutation that ranks `admit`'s
    /// requests at a constant urgency (`let urgency = URGENCY_FLOOR_BP;`)
    /// both rank equal, `info-a-fresh` launches and both assertions fail.
    #[test]
    fn a_deferred_gap_admitted_beside_a_fresh_one_ranks_first_through_admit() {
        let now = Timestamp::from_secs(1_800_000_000);
        let config = ResearchConfig {
            acquisition_budget_bp: RESWEEP_COST_BP,
            ..ResearchConfig::default()
        };
        let ttl = config.signal_ttl;
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let gap = |domain: &str| {
            qip_expansion::gap::raise(Observation {
                trigger: GapTrigger::Contradiction,
                wanting: vec![Wanting::Specialist],
                observation: format!("two sources disagree on {domain}"),
                affected_domains: vec![domain.to_string()],
                evidence: vec!["measured:0.4".to_string()],
                severity: 0.6,
                economic_value: Decimal::from_int(60),
                risk_value: Decimal::ZERO,
            })
            .expect("raises")
        };
        let metrics = Metrics::new("test");
        let mut round = ResearchRound::default();
        let none = BTreeSet::new();
        let eligible: BTreeSet<String> = ["US".to_string()].into();
        for (link, domain, deadline) in [
            ("a-fresh", "rates", now.saturating_add(ttl)),
            (
                "b-deferred",
                "credit",
                now.saturating_add(Duration::from_mins(1)),
            ),
        ] {
            research
                .admit(
                    gap(domain),
                    deadline,
                    // No stated urgency: this test ranks on the deadline alone.
                    0,
                    Pathway::ResearchTask,
                    link,
                    now,
                    &metrics,
                    &mut round,
                    &none,
                    &eligible,
                )
                .expect("admits");
        }
        assert_eq!(
            research.candidates.len(),
            2,
            "premise: both gaps are priced as candidates: {:?}",
            round.admissions
        );
        let rank_of = |id: &str| {
            research
                .candidates
                .iter()
                .find(|(r, _)| r.id() == id)
                .map(|(r, _)| r.criteria().net_value_bp())
                .expect("candidate")
        };
        assert!(
            rank_of("info-b-deferred") > rank_of("info-a-fresh"),
            "the nearer deadline ranks higher"
        );
        research
            .launch_ranked(&metrics, &mut round)
            .expect("launches");
        let status = |id: &str| {
            research
                .info_requests()
                .find(|r| r.id() == id)
                .map(InfoRequest::status)
        };
        assert_eq!(
            status("info-b-deferred"),
            Some(AcquisitionStatus::InProgress)
        );
        assert_eq!(status("info-a-fresh"), Some(AcquisitionStatus::Halted));
    }

    /// A repeated-veto gap carries what its gate forwent (R12-EXPAND-6048):
    /// three regretted declines that would have earned 100, 50 and a loss
    /// price the gap at 150, and a gate with as many regrets that forwent
    /// nothing prices at zero. Mutation: call the unpriced
    /// `repeated_vetoes` in `veto_observations` — the first gap prices at
    /// zero and the assertion fails.
    #[test]
    fn a_repeated_veto_gap_carries_the_earnings_its_gate_forwent() {
        use qip_twin::value::Simulated;
        let d = |v: i64| Simulated::of(Decimal::from_int(v));
        let declines = [
            ("tight-gate", true, d(100)),
            ("tight-gate", true, d(50)),
            ("tight-gate", true, d(-20)),
            ("idle-gate", true, d(0)),
            ("idle-gate", true, d(0)),
            ("idle-gate", true, d(0)),
        ];
        let raised = veto_observations(&declines).expect("prices");
        let value_of = |gate: &str| {
            raised
                .iter()
                .find(|o| {
                    o.evidence
                        .iter()
                        .any(|e| e.ends_with(&format!("gate:{gate}")))
                })
                .map(|o| o.economic_value)
        };
        assert_eq!(raised.len(), 2, "premise: both gates repeat: {raised:?}");
        assert_eq!(value_of("tight-gate"), Some(Decimal::from_int(150)));
        assert_eq!(value_of("idle-gate"), Some(Decimal::ZERO));
    }

    /// R12-TICK-2084: the queue of mismatch candidates is bounded and counts
    /// what it refuses. Mutation: delete the `pending >= MAX_MISMATCH_CANDIDATES`
    /// check — all 20 are queued and the dropped count is 0.
    #[test]
    fn the_mismatch_candidate_queue_is_bounded_and_counts_what_it_refuses() {
        let mut research =
            ResearchLoop::new(ResearchConfig::default(), BTreeMap::new()).expect("assembles");
        let at = Timestamp::from_secs(1_800_000_000);
        let challenges: Vec<_> = (0..MAX_MISMATCH_CANDIDATES + 4)
            .map(|n| qip_kernel::mismatch::EvidenceChallenge {
                event: format!("evt-{n}"),
                evidence_quality: 0.05,
                reason: "weak".to_string(),
                instruments: vec![format!("inst-{n}")],
            })
            .collect();
        let offered = research.admit_mismatch_candidates(&[], &challenges, at);
        assert_eq!(
            offered.queued, MAX_MISMATCH_CANDIDATES,
            "premise: the first {MAX_MISMATCH_CANDIDATES} are viable: {offered:?}"
        );
        assert_eq!(offered.dropped, 4, "{offered:?}");
        assert_eq!(research.mismatch_candidates_dropped(), 4);
        assert_eq!(research.candidates.len(), MAX_MISMATCH_CANDIDATES);
    }

    /// R12-TICK-2084, ADR 0609: the scout jobs a mismatch raises are charged
    /// to the same acquisition budget every other scout job is (ADR 0158
    /// A.1(iv)): with budget for one, the weaker challenge is outranked and
    /// launches nothing, and the budget left falls by the launched one's cost.
    /// Mutation: have `admit_mismatch_candidates` push straight onto
    /// `round.scouted` instead of `self.candidates` — the outranked
    /// challenge is scouted and `info_outranked` stays 0.
    #[test]
    fn a_mismatch_scout_job_is_charged_to_the_acquisition_budget() {
        let cost =
            u32::try_from(declared_cost(task_kind(GapClass::Data)).raw() / Decimal::ONE.raw())
                .unwrap_or(u32::MAX)
                .saturating_mul(1_000)
                .min(qip_contracts::ambient::MAX_SEVERITY_BP);
        let config = ResearchConfig {
            acquisition_budget_bp: cost + cost / 2,
            ..ResearchConfig::default()
        };
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let at = Timestamp::from_secs(1_800_000_000);
        let challenge = |event: &str, quality: f64| qip_kernel::mismatch::EvidenceChallenge {
            event: event.to_string(),
            evidence_quality: quality,
            reason: "weak".to_string(),
            instruments: vec![format!("inst-{event}")],
        };
        let offered = research.admit_mismatch_candidates(
            &[],
            &[challenge("weak", 0.05), challenge("less-weak", 0.30)],
            at,
        );
        assert_eq!(
            offered.queued, 2,
            "premise: both challenges are worth offering at cost {cost}: {offered:?}"
        );
        let again = research.admit_mismatch_candidates(&[], &[challenge("weak", 0.05)], at);
        assert_eq!(again.held, 1, "a candidate was offered twice");
        let mut round = ResearchRound::default();
        research
            .launch_ranked(&Metrics::new("test"), &mut round)
            .expect("launches");
        let scouted: Vec<&str> = round
            .scouted
            .iter()
            .map(|s| s.request_id.as_str())
            .collect();
        assert_eq!(scouted, ["mismatch-challenge:weak"], "{round:?}");
        assert_eq!(
            round.info_outranked, 1,
            "the weaker challenge was not outranked"
        );
        assert_eq!(
            research.acquisition_left_bp,
            cost / 2,
            "the launch was not charged"
        );
        assert_eq!(round.scouted[0].entities, ["inst-weak"]);
    }

    /// Every launched request becomes a scout job on the round, in rank
    /// order, carrying the entities its gap named (R12-AMBIENT-9033); an
    /// outranked one becomes none. Mutation: push the scout job before the
    /// budget check — the outranked `info-a` is scouted and the assertion
    /// fails.
    #[test]
    fn a_launched_request_becomes_a_scout_job_in_rank_order_and_an_outranked_one_none() {
        let config = ResearchConfig {
            acquisition_budget_bp: 2_000,
            ..ResearchConfig::default()
        };
        let mut research = ResearchLoop::new(config, BTreeMap::new()).expect("assembles");
        let at = Timestamp::from_secs(1_800_000_000);
        for (id, significance) in [("info-a", 5_000), ("info-b", 9_000), ("info-c", 7_000)] {
            let request = InfoRequest::new(
                id,
                format!("question {id}"),
                AcquisitionCriteria::new(significance, significance, 10_000, 900)
                    .expect("criteria"),
                at.saturating_add(Duration::from_hours(1)),
                at,
            )
            .expect("request");
            research
                .candidate_entities
                .insert(id.to_string(), vec![format!("entity-{id}")]);
            research.candidates.push((request, "acquisition"));
        }
        let mut round = ResearchRound::default();
        research
            .launch_ranked(&Metrics::new("test"), &mut round)
            .expect("launches");
        let scouted: Vec<(&str, &str)> = round
            .scouted
            .iter()
            .map(|s| (s.request_id.as_str(), s.entities[0].as_str()))
            .collect();
        assert_eq!(
            scouted,
            [("info-b", "entity-info-b"), ("info-c", "entity-info-c")],
            "{round:?}"
        );
        assert!(round.scouted[0].rank_bp > round.scouted[1].rank_bp);
        assert!(research.candidate_entities.is_empty());
    }

    /// Realised value is the uncertainty a window was observed to remove
    /// (R12-AMBIENT-10189): a belief class whose calibration did not move
    /// realises nothing, one that moved realises the share of its remaining
    /// miss it closed, and a fill estimate whose standard error shrank
    /// realises the shrinkage. Mutation: return `1.0` from the calibration
    /// arm when the two rates are equal — the first assertion fails.
    // Exact zero is the property: a reduction that is merely small is a
    // window paid for something it did not do.
    #[allow(clippy::float_cmp)]
    #[test]
    fn a_grant_whose_class_calibration_did_not_move_realises_zero() {
        let same = Uncertainty::Calibration {
            hit_rate: Some(0.6),
        };
        assert_eq!(same.reduction_from(&same), 0.0);
        let better = Uncertainty::Calibration {
            hit_rate: Some(0.8),
        };
        assert!((better.reduction_from(&same) - 0.5).abs() < 1e-12);
        let unknown = Uncertainty::Calibration { hit_rate: None };
        assert_eq!(unknown.reduction_from(&same), 0.0);
        assert_eq!(same.reduction_from(&unknown), 0.0);
        let wide = Uncertainty::FillBias {
            standard_error: Some(4.0),
        };
        let narrow = Uncertainty::FillBias {
            standard_error: Some(3.0),
        };
        assert!((narrow.reduction_from(&wide) - 0.25).abs() < 1e-12);
        assert_eq!(
            wide.reduction_from(&narrow),
            0.0,
            "a wider estimate is no reduction"
        );
        assert_eq!(
            standard_error([35.0, 45.0, 35.0, 45.0].into_iter()),
            Some((100.0 / 3.0 / 4.0_f64).sqrt())
        );
        assert_eq!(standard_error([40.0].into_iter()), None);
    }

    #[test]
    fn a_gap_with_a_zero_factor_launches_nothing_at_any_cost() {
        let full = qip_contracts::ambient::MAX_SEVERITY_BP;
        assert!(cheapest_viable(0, full, full, true, 0).is_none());
        assert!(cheapest_viable(full, 0, full, true, 0).is_none());
    }

    /// ADR 0158 decisions 1-2: a grant changes a named budget or is not made,
    /// and no agent bid exists. An agent's compute is bounded by the market's
    /// `agent_budgets` and its manifest `Budget` in the run, so a `WorkKind::Agent`
    /// bid would be a grant with no budget to raise. Pinned so a mapping that
    /// begins to bid `Agent` (or `Solver`) fails here rather than silently
    /// granting compute nothing consumes. The match is exhaustive on purpose:
    /// a new `TaskKind` stops this file compiling until it is classified.
    /// Mutation: map `TaskKind::Experiment` to `WorkKind::Agent` in `work_kind`.
    #[test]
    fn the_bids_the_research_loop_makes_are_only_of_kinds_that_change_a_named_budget() {
        let every_kind = [
            TaskKind::DataAcquisition,
            TaskKind::Simulation,
            TaskKind::Label,
            TaskKind::Experiment,
            TaskKind::Campaign,
            TaskKind::ToolBuild,
        ];
        for kind in every_kind {
            match kind {
                TaskKind::DataAcquisition
                | TaskKind::Simulation
                | TaskKind::Label
                | TaskKind::Experiment
                | TaskKind::Campaign
                | TaskKind::ToolBuild => {}
            }
        }
        let bid: BTreeSet<WorkKind> = every_kind.into_iter().map(work_kind).collect();
        let named: BTreeSet<WorkKind> = [
            WorkKind::Question,
            WorkKind::Simulation,
            WorkKind::DataSource,
            WorkKind::Model,
        ]
        .into_iter()
        .collect();
        assert_eq!(named.len(), 4, "premise: four named-budget kinds");
        assert_eq!(
            bid, named,
            "the loop bids exactly the four named-budget kinds"
        );
        assert!(!bid.contains(&WorkKind::Agent) && !bid.contains(&WorkKind::Solver));
    }

    /// AMBIENT-10093 (ADR 0158 decisions 9-10). A federation request on a held
    /// subject is converted to this loop's ranked request — spread as the
    /// uncertainty it would remove, budget over value as its cost — and
    /// launched through the same ranking as a gap's; one with no licensed
    /// source is refused and one already held is not admitted twice.
    /// Mutation: pass `0` for the spread in `admit_federation_requests` — the
    /// request ranks at nothing, halts as unviable, and the launch assertion
    /// fails.
    #[test]
    fn a_federation_request_on_a_held_subject_reaches_the_research_loop_as_a_ranked_request_and_an_unlicensed_one_does_not()
     {
        use qip_contracts::control::{InformationRequest as Contract, InformationRequestFields};
        let at = Timestamp::from_secs(1_800_000_000);
        let contract = |id: &str, sources: &[&str]| -> Contract {
            Contract::new(InformationRequestFields {
                schema_version:
                    <InformationRequestFields as qip_contracts::Contract>::SCHEMA_VERSION,
                request_id: id.to_string(),
                question: format!("does {id} hold?"),
                expected_information_value: Decimal::from_int(50_000),
                issued_at: at,
                deadline: at.saturating_add(Duration::from_hours(1)),
                allowed_sources: sources.iter().map(|s| (*s).to_string()).collect(),
                budget: Decimal::from_int(5_000),
            })
            .expect("a well-formed request")
        };
        let licensed: BTreeSet<String> = ["licensed-feed".to_string()].into();
        let held = contract("ir:held", &["licensed-feed", "unlicensed-feed"]);
        let unlicensed = contract("ir:unlicensed", &["unlicensed-feed"]);
        let requests = vec![(held, 4_000u32), (unlicensed, 4_000u32)];
        let mut research = ResearchLoop::new(ResearchConfig::default(), BTreeMap::new())
            .unwrap_or_else(|e| panic!("{e}"));
        let metrics = Metrics::new("test");
        let mut round = ResearchRound::default();
        assert_eq!(research.info_requests().count(), 0, "premise: none held");

        research
            .admit_federation_requests(&requests, at, &metrics, &mut round, &licensed)
            .expect("admits");
        research
            .admit_federation_requests(&requests, at, &metrics, &mut round, &licensed)
            .expect("a second admission is a no-op");
        assert_eq!(
            research.candidates.len(),
            1,
            "licensed once, unlicensed never"
        );
        // Read before the launch's purchase shrinks the value still on offer.
        let criteria = research.candidates[0].0.criteria();
        assert_eq!(criteria.uncertainty_reduction_bp, 4_000, "the spread");
        assert_eq!(criteria.acquisition_cost_bp, 1_000, "budget over value");
        research
            .launch_ranked(&metrics, &mut round)
            .expect("launches");

        let launched: Vec<&InfoRequest> = research.info_requests().collect();
        assert_eq!(launched.len(), 1);
        let request = launched[0];
        assert_eq!(request.id(), "fed-ir:held");
        assert_eq!(request.status(), AcquisitionStatus::InProgress);
        assert_eq!(round.info_launched, 1);
        assert_eq!(round.scouted.len(), 1);
    }

    /// R12-AMBIENT-3107, ADR 0158 decision 11. A request raised on a granted
    /// question is bought once at launch; the next window measured a fall in
    /// the question's uncertainty, so it is bought again; the window after
    /// that measured none, so it halts as `no_gain` and is never bought again.
    /// Before this the cost proxy alone shrank a request, production made
    /// exactly one acquisition per request, and the marginal-value halt gated
    /// nothing. The request is injected on the fill-bias question the market
    /// grants because that gap states no economic value of its own; everything
    /// after the injection is the production path (`measure_last_round`).
    ///
    /// Mutation: return before `record_realised_gain` in
    /// `feed_back_realised_gain` — the zero-gain request is never halted as
    /// `no_gain` and the third-window assertion fails.
    #[test]
    fn a_purchase_that_measurably_bought_nothing_is_halted_and_not_repeated() {
        use qip_core::Context;
        let start = Timestamp::from_secs(1_800_000_000);
        let config = qip_kernel::PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start, config.seed);
        let platform = qip_kernel::Platform::new(
            config,
            context,
            qip_observability::Telemetry::silent(),
            qip_financial::universe::Universe::new(),
            qip_risk::limits::LimitSet::conservative_default(),
        )
        .unwrap_or_else(|e| panic!("the platform assembles: {e}"));
        let fills = |post: usize| -> Vec<FillObservation> {
            let at = |mins: i64| start.saturating_add(Duration::from_mins(mins));
            let make = |filled_at: Timestamp, error: f64| FillObservation {
                venue: "XSIM".to_string(),
                object_id: "BTC-USD".to_string(),
                filled_at,
                trade_error_bps: Some(error),
            };
            let mut out: Vec<FillObservation> = (0..10)
                .map(|i| make(at(i - 60), if i % 2 == 0 { 35.0 } else { 45.0 }))
                .collect();
            out.extend(
                (0..post as i64).map(|i| make(at(i + 1), if i % 2 == 0 { 38.0 } else { 42.0 })),
            );
            out
        };
        let sweep = |research: &mut ResearchLoop, post: usize, mins: i64| {
            research
                .sweep_over(
                    &platform,
                    &fills(post),
                    &[],
                    start.saturating_add(Duration::from_mins(mins)),
                    &BTreeSet::new(),
                    &["US".to_string()].into(),
                )
                .unwrap_or_else(|e| panic!("{e}"))
        };
        let mut research = ResearchLoop::new(ResearchConfig::default(), BTreeMap::new())
            .unwrap_or_else(|e| panic!("{e}"));
        let first = sweep(&mut research, 0, 0);
        let question = first
            .desk
            .started
            .iter()
            .find(|q| q.contains("XSIM"))
            .cloned()
            .unwrap_or_else(|| panic!("premise: the residual gap started: {first:?}"));

        // A request raised on that question, bought once as `launch_ranked`
        // buys one.
        let criteria = AcquisitionCriteria::new(10_000, 9_000, 10_000, 1_000).expect("criteria");
        let mut injected = InfoRequest::new(
            "info-injected",
            question.clone(),
            criteria,
            start.saturating_add(Duration::from_hours(6)),
            start,
        )
        .expect("request");
        injected.record_acquisition(1_000).expect("bought once");
        research.retain_request(injected);
        let held = |research: &ResearchLoop| {
            research
                .info_requests()
                .find(|r| r.id() == "info-injected")
                .cloned()
                .expect("held")
        };
        assert_eq!(held(&research).status(), AcquisitionStatus::InProgress);

        // Two new residuals narrowed the bias estimate: a measured gain, so
        // the request is bought again and stays in progress.
        let second = sweep(&mut research, 2, 10);
        assert_eq!(second.measured, 1, "premise: a window measured: {second:?}");
        let gained = held(&research);
        assert!(gained.realised_gain_bp() > 0, "{gained:?}");
        assert_eq!(gained.status(), AcquisitionStatus::InProgress, "{gained:?}");
        assert_eq!(gained.cumulative_cost_bp(), 2_000, "bought again, once");
        assert!(
            second
                .scouted
                .iter()
                .any(|s| s.request_id == "info-injected")
        );

        // The next window gathered nothing and narrowed nothing: no gain.
        let third = sweep(&mut research, 2, 20);
        assert_eq!(third.measured, 1, "{third:?}");
        let stopped = held(&research);
        assert!(stopped.halted_for_no_gain(), "{stopped:?}");
        assert_eq!(stopped.status(), AcquisitionStatus::Halted);
        assert_eq!(stopped.cumulative_cost_bp(), 2_000, "not bought again");

        let fourth = sweep(&mut research, 2, 30);
        assert_eq!(held(&research).cumulative_cost_bp(), 2_000);
        assert!(
            fourth
                .scouted
                .iter()
                .all(|s| s.request_id != "info-injected")
        );
    }
}
