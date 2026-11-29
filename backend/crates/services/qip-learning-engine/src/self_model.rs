//! The self-model: what the platform knows about its own reliability.
//!
//! Blueprint §13.1 asks the platform to hold an estimate of where it is
//! reliable and where it is guessing, per component, and to use it. Until
//! this module existed the answer was nowhere: every detector, every analyst
//! and every rung was weighted as if its record were perfect, because nothing
//! kept a record. A component that had been wrong sixty times in a row
//! contributed to the sixty-first thesis at full weight.
//!
//! Three commitments shape it:
//!
//! * **It is arithmetic** (ADR 0005). A [`CapabilityEstimate`] is a bounded
//!   window of graded outcomes, and [`CapabilityEstimate::estimate`] is a
//!   stated formula over that window — never a number somebody chose.
//! * **It refuses before it guesses.** Below [`MINIMUM_SAMPLE`] outcomes the
//!   estimate is an error naming the count, not `0.5`. A coin-flip reported
//!   as an estimate reads as measured indifference, and a consumer that
//!   scaled by it would halve a component's weight on no evidence at all.
//! * **It is bounded twice.** Each component keeps at most
//!   [`CAPABILITY_WINDOW`] outcomes, and the model keeps at most
//!   [`MAX_COMPONENTS`] components, evicting the least recently updated. An
//!   unbounded record is the retention failure the product direction forbids.
//!
//! What it is *not*: a rate the platform reports about itself and nothing
//! reads. [`SelfModel::origin_factors`] is the one consumer-facing surface —
//! the per-origin factors the REASON stage scales evidence by — and it names
//! only components with a sufficient sample, so an origin nobody has measured
//! is left at full weight rather than at a fabricated one.

use crate::evaluation::Evaluation;
use qip_contracts::degradation::{Capability as TableRow, Freshness};
use qip_core::error::{Error, Result};
use qip_core::time::Timestamp;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// Outcomes each component keeps. Older ones fall off the front.
///
/// One hundred and twenty-eight is a window over which a component's record
/// can change — a detector retuned last quarter should not be judged on the
/// year before — without being so short that one bad week reads as a broken
/// component.
pub const CAPABILITY_WINDOW: usize = 128;

/// Components the model keeps before evicting the stalest.
///
/// The roster, the detector set and the rung set are each a few dozen at
/// most; five hundred and twelve is room for every strategy family beside
/// them, and a cap rather than a forecast.
pub const MAX_COMPONENTS: usize = 512;

/// Outcomes a component needs before an estimate is reported at all.
///
/// The same ten the feedback engine withholds a per-agent rate below: not
/// statistical significance, but the point below which reporting a number
/// would mislead more than withholding it.
pub const MINIMUM_SAMPLE: usize = 10;

/// Pseudo-observations at one half that the hit rate is shrunk toward.
///
/// The sample-size penalty, stated: with `k` pseudo-counts, ten outcomes all
/// correct estimate `(10 + 2) / (10 + 4) = 0.857` rather than `1.0`, and the
/// penalty fades as the sample grows. Four is small enough that a hundred
/// outcomes are barely touched and large enough that the minimum sample is
/// not a certainty.
///
/// Public so the uncertainty reading ([`SelfModel::uncertainty`]) states the
/// share of a grade that comes from the prior against the figure the
/// estimate actually uses, not a second copy of it.
pub const PSEUDO_COUNTS: f64 = 4.0;

/// How much worse the newer half of a component's window may score, in mean
/// Brier, than the older half before the component is called drifting.
///
/// A chosen tolerance, not a derived one: it is the edge a lucky streak in
/// one half of a window must not cross, and the tests pin both sides of it.
/// It only ever lowers a weight, so a tolerance set too high costs a late
/// discount rather than a raised weight.
pub const DRIFT_TOLERANCE: f64 = 0.05;

/// The population stability index at or above which a component's input reads
/// drifted (R12-WORLD-3036, data drift).
///
/// Decided in `docs/blueprint/owner-decisions-2026-11-23.md`, section
/// "Figures decided on 2026-11-24", row R12-WORLD-3036:
/// 0.25 is the conventional "significant shift" threshold and the one
/// `qip_ai::evaluation` already calls drifting. A component whose input
/// distribution has moved this far is reading a market its record was not
/// earned on, so the evidence it produces from that input is withheld rather
/// than weighted by a record about a different distribution.
pub const INPUT_DRIFT_PSI: f64 = 0.25;

/// The weight REASON gives the supporting evidence of an origin the
/// self-model has no graded weight for: full weight, because
/// `qip_reasoning_engine`'s `strengths` leaves an origin
/// [`SelfModel::origin_factors`] does not name at one. Named here so the
/// blind-spot cap ([`SelfModel::blind_spot`]) is stated against the figure
/// REASON actually uses rather than a second copy of it.
pub const UNGRADED_WEIGHT: f64 = 1.0;

/// The share of the weight grading would give that a blind-spot cell keeps:
/// evidence from a component in a (component, sector) cell with no graded
/// resolved thesis weighs `BLIND_SPOT_DISCOUNT x min(UNGRADED_WEIGHT,
/// SelfModel::factor)`.
///
/// Decided in `docs/blueprint/owner-decisions-2026-11-28.md`, decision 2.
/// The two ends were both ruled out there: weight zero starved the shipped
/// review (`qip-fastbrain` `tests/tape.rs`), and a cap equal to the weight
/// the origin already carries changed no weight in any configuration, so
/// the blind spot was a label and nothing else. Half keeps the evidence and
/// still says it is less known. It only ever lowers a weight.
pub const BLIND_SPOT_DISCOUNT: f64 = 0.5;

/// How much of a component's grade is measurement and how much is the prior
/// it is shrunk toward (R12-WORLD-3036, owner decision 2 of 2026-11-28).
///
/// The shrinkage was already applied by [`CapabilityEstimate::estimate`];
/// this makes it readable instead of implicit, and introduces no figure of
/// its own: `prior_share` is `PSEUDO_COUNTS / (PSEUDO_COUNTS + resolved)`,
/// the weight of the pseudo-observations in the estimate's own formula.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UncertaintyReading {
    /// The graded resolved theses behind the grade: the window the estimate
    /// is computed over, so at most [`CAPABILITY_WINDOW`].
    pub resolved: usize,
    /// The share of the grade that is the prior, in `(0, 1]`.
    pub prior_share: f64,
    /// Whether `resolved` is below [`MINIMUM_SAMPLE`], so that no grade is
    /// computed at all and REASON leaves the origin's weight alone.
    pub below_minimum_sample: bool,
}

impl UncertaintyReading {
    /// The reading for a grade over `resolved` outcomes.
    pub fn over(resolved: usize) -> Self {
        let n = resolved as f64;
        Self {
            resolved,
            prior_share: PSEUDO_COUNTS / (PSEUDO_COUNTS + n),
            below_minimum_sample: resolved < MINIMUM_SAMPLE,
        }
    }
}

/// A (component, sector) cell the component has never been graded in, for a
/// component graded elsewhere (R12-WORLD-3036).
#[derive(Clone, Debug, PartialEq)]
pub struct BlindSpot {
    /// The most REASON may weigh the component's supporting evidence by in
    /// this cell: never above its graded weight, never above an ungraded
    /// origin's.
    pub weight: f64,
    /// The weight grading would give the same evidence outside a blind
    /// spot, `min(UNGRADED_WEIGHT, factor)`: what `weight` is
    /// [`BLIND_SPOT_DISCOUNT`] of.
    pub graded_weight: f64,
    /// Why, for the hypothesis's record.
    pub reason: String,
}

/// The kind of component an estimate is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    /// An anomaly detector, keyed by its kind — the hypothesis class it
    /// raises.
    Detector,
    /// An analyst on the roster, keyed by its manifest id.
    Analyst,
    /// A cost-router rung, keyed by the tier name.
    Rung,
    /// A strategy family, keyed by its family name.
    Strategy,
    /// A world-model federation member, keyed by its member id: charged when
    /// a proposition it forecast resolves (R12-MODEL-6016). Not an origin
    /// factor — a member's view reaches REASON through the federation's own
    /// arbitration, not as the origin of a thesis.
    WorldModel,
    /// An ensemble's combined view, keyed by the ensemble's name: the world
    /// model federation's arbitrated probability and the tournament's market
    /// aggregate, charged when the proposition or question they combined on
    /// resolves (R12-MODEL-6016). Scored apart from the members it combines,
    /// because an ensemble can be worse than its best member and that is
    /// only visible if the ensemble has a record of its own. Not an origin
    /// factor either, for the same reason as [`Self::WorldModel`], so it is
    /// kept out of [`SelfModel::sample_facts`].
    Ensemble,
}

impl ComponentKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Detector => "detector",
            Self::Analyst => "analyst",
            Self::Rung => "rung",
            Self::Strategy => "strategy",
            Self::WorldModel => "world_model",
            Self::Ensemble => "ensemble",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "detector" => Some(Self::Detector),
            "analyst" => Some(Self::Analyst),
            "rung" => Some(Self::Rung),
            "strategy" => Some(Self::Strategy),
            "world_model" => Some(Self::WorldModel),
            "ensemble" => Some(Self::Ensemble),
            _ => None,
        }
    }
}

/// One component the platform can be reliable or unreliable at.
///
/// Ordered so a `BTreeMap` of them iterates deterministically — the order
/// reaches the API and the journal, and a replay that reorders is not a
/// replay. Serialised as `kind:id` because a JSON object key must be a
/// string, and the two halves are recoverable from that form.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComponentKey {
    pub kind: ComponentKind,
    pub id: String,
}

impl ComponentKey {
    /// Refuses an empty id: a component with no name cannot be charged
    /// anything, and a blank key would silently pool every unnamed source.
    pub fn new(kind: ComponentKind, id: impl Into<String>) -> Result<Self> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(Error::invalid(format!(
                "a {} component needs an id; an unnamed component cannot hold an estimate",
                kind.as_str()
            )));
        }
        if id.contains(':') {
            return Err(Error::invalid(format!(
                "a component id may not contain ':' ({id:?}); it is the separator the \
                 serialised key uses"
            )));
        }
        Ok(Self { kind, id })
    }

    pub fn detector(id: impl Into<String>) -> Result<Self> {
        Self::new(ComponentKind::Detector, id)
    }

    pub fn analyst(id: impl Into<String>) -> Result<Self> {
        Self::new(ComponentKind::Analyst, id)
    }

    pub fn rung(id: impl Into<String>) -> Result<Self> {
        Self::new(ComponentKind::Rung, id)
    }

    pub fn strategy(id: impl Into<String>) -> Result<Self> {
        Self::new(ComponentKind::Strategy, id)
    }

    fn parse(text: &str) -> Result<Self> {
        let Some((kind, id)) = text.split_once(':') else {
            return Err(Error::invalid(format!(
                "component key {text:?} is not of the form kind:id"
            )));
        };
        let Some(kind) = ComponentKind::parse(kind) else {
            return Err(Error::invalid(format!(
                "component key {text:?} names an unknown kind {kind:?}"
            )));
        };
        Self::new(kind, id)
    }
}

impl fmt::Display for ComponentKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.as_str(), self.id)
    }
}

impl Serialize for ComponentKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ComponentKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(|error| D::Error::custom(error.message()))
    }
}

/// One graded outcome, as the self-model keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScoredOutcome {
    pub hypothesis_id: String,
    /// The confidence the thesis was stated at, in `[0, 1]`.
    pub confidence: f64,
    /// Whether the verdict counted as correct — never a lucky one, because
    /// [`crate::evaluation::Verdict::counts_as_correct`] already refuses those.
    pub correct: bool,
    pub graded_at: Timestamp,
}

impl ScoredOutcome {
    /// Refuses a confidence outside `[0, 1]`: the Brier contribution of one
    /// would be a number about nothing.
    pub fn new(
        hypothesis_id: impl Into<String>,
        confidence: f64,
        correct: bool,
        graded_at: Timestamp,
    ) -> Result<Self> {
        if !(0.0..=1.0).contains(&confidence) {
            return Err(Error::invalid(format!(
                "confidence {confidence} is not a probability; a scored outcome cannot carry it"
            )));
        }
        Ok(Self {
            hypothesis_id: hypothesis_id.into(),
            confidence,
            correct,
            graded_at,
        })
    }

    /// Squared error of the stated confidence against the outcome.
    pub fn brier(&self) -> f64 {
        (self.confidence - f64::from(u8::from(self.correct))).powi(2)
    }
}

/// What a component's record says about it, once there is enough of one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capability {
    /// The estimated accuracy, in `(0, 1)`: the hit rate shrunk toward one
    /// half by [`PSEUDO_COUNTS`] pseudo-observations. See
    /// [`CapabilityEstimate::estimate`] for the formula.
    pub accuracy: f64,
    /// The raw hit rate over the window.
    pub hit_rate: f64,
    /// The mean Brier contribution over the window. Lower is better
    /// calibrated; a component right half the time at confidence 0.5 scores
    /// 0.25, and one right half the time at 0.9 scores worse.
    pub mean_brier: f64,
    pub sample_count: usize,
    pub last_updated: Timestamp,
    /// Set only when the newer half of the window scores worse than the
    /// older by more than [`DRIFT_TOLERANCE`] (R12-WORLD-3036).
    #[serde(default)]
    pub drift: Option<Drift>,
}

impl Capability {
    /// The factor evidence from this component is scaled by.
    ///
    /// The window accuracy, except for a drifting component, which is
    /// weighted by what it has done lately: the smaller of the two. The
    /// window average is the very number drift says is out of date, and
    /// taking the minimum means the discount can only lower a weight, never
    /// lift one above the measured accuracy. The recent accuracy is shrunk
    /// like the window's, so it stays inside `(0, 1)` — a factor of zero
    /// would be refused by REASON rather than discounting anything.
    pub fn weight(&self) -> f64 {
        match &self.drift {
            Some(drift) => self.accuracy.min(drift.recent_accuracy),
            None => self.accuracy,
        }
    }
}

/// A component whose recent record is worse than its older one: the model or
/// the data it reads has moved under it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drift {
    /// Mean Brier over the older half of the window.
    pub earlier_brier: f64,
    /// Mean Brier over the newer half.
    pub recent_brier: f64,
    /// The newer half's hit rate shrunk toward one half like the window's.
    pub recent_accuracy: f64,
}

impl Drift {
    /// How much worse the newer half scored; positive for a drifting one.
    pub fn worsening(&self) -> f64 {
        self.recent_brier - self.earlier_brier
    }
}

/// A bounded record of one component's graded outcomes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CapabilityEstimate {
    /// Oldest first, at most [`CAPABILITY_WINDOW`].
    window: VecDeque<ScoredOutcome>,
}

impl CapabilityEstimate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one outcome, dropping the oldest when the window is full.
    pub fn record(&mut self, outcome: ScoredOutcome) {
        self.window.push_back(outcome);
        while self.window.len() > CAPABILITY_WINDOW {
            self.window.pop_front();
        }
    }

    pub fn sample_count(&self) -> usize {
        self.window.len()
    }

    pub fn hits(&self) -> usize {
        self.window.iter().filter(|o| o.correct).count()
    }

    pub fn brier_sum(&self) -> f64 {
        self.window.iter().map(ScoredOutcome::brier).sum()
    }

    /// When the newest outcome was graded, or `None` for an empty record.
    pub fn last_updated(&self) -> Option<Timestamp> {
        self.window.back().map(|o| o.graded_at)
    }

    /// The outcomes in the window, oldest first.
    pub fn outcomes(&self) -> impl Iterator<Item = &ScoredOutcome> {
        self.window.iter()
    }

    /// Whether [`Self::estimate`] would report rather than refuse.
    pub fn is_estimable(&self) -> bool {
        self.window.len() >= MINIMUM_SAMPLE
    }

    /// The component's estimated accuracy, or a refusal naming the sample.
    ///
    /// The formula, with `h` hits over `n` outcomes and `k` =
    /// [`PSEUDO_COUNTS`]:
    ///
    /// ```text
    /// accuracy = (h + k / 2) / (n + k)
    /// ```
    ///
    /// That is the hit rate shrunk toward one half by `k` pseudo-observations,
    /// the same shape `BaseRate::shrunk` uses for a thin base rate, and it is
    /// the whole of the sample-size penalty: a component is never estimated
    /// at exactly 0 or 1, and the shrinkage is largest where the sample is
    /// smallest. Below [`MINIMUM_SAMPLE`] it is not computed at all — a
    /// consumer must be able to tell "measured at one half" from "not
    /// measured", and returning `0.5` for both would erase that difference.
    pub fn estimate(&self) -> Result<Capability> {
        let n = self.window.len();
        if n < MINIMUM_SAMPLE {
            return Err(Error::invalid(format!(
                "{n} graded outcome(s) is below the {MINIMUM_SAMPLE} a capability estimate \
                 needs; reporting one would be a guess dressed as a measurement"
            )));
        }
        let Some(last_updated) = self.last_updated() else {
            // Unreachable once `n >= MINIMUM_SAMPLE >= 1`; refused rather than
            // unwrapped so the invariant is checked, not assumed.
            return Err(Error::invalid(
                "a non-empty window has no newest outcome; the record is inconsistent",
            ));
        };
        // Statistics, so `f64`: a hit rate is not money.
        let hits = self.hits() as f64;
        let samples = n as f64;
        Ok(Capability {
            accuracy: (hits + PSEUDO_COUNTS / 2.0) / (samples + PSEUDO_COUNTS),
            hit_rate: hits / samples,
            mean_brier: self.brier_sum() / samples,
            sample_count: n,
            last_updated,
            drift: self.drift(),
        })
    }

    /// The drift in this record, or `None` where the record is too short to
    /// judge or has not worsened past [`DRIFT_TOLERANCE`].
    ///
    /// The window is cut in two at its middle, older outcomes first, and each
    /// half's mean Brier is compared. Each half must itself hold
    /// [`MINIMUM_SAMPLE`] outcomes, so a window under twice that is not
    /// judged at all rather than judged on a half too thin to estimate.
    /// Improvement is not reported: a component getting better keeps its
    /// window accuracy until the window itself catches up, the cautious side
    /// of an asymmetry the weight is built around.
    pub fn drift(&self) -> Option<Drift> {
        let window = &self.window;
        let n = window.len();
        if n < 2 * MINIMUM_SAMPLE {
            return None;
        }
        let split = n / 2;
        let older: Vec<&ScoredOutcome> = window.iter().take(split).collect();
        let newer: Vec<&ScoredOutcome> = window.iter().skip(split).collect();
        let mean_brier = |half: &[&ScoredOutcome]| {
            half.iter().map(|o| o.brier()).sum::<f64>() / half.len() as f64
        };
        let earlier_brier = mean_brier(&older);
        let recent_brier = mean_brier(&newer);
        if recent_brier - earlier_brier <= DRIFT_TOLERANCE {
            return None;
        }
        let recent_hits = newer.iter().filter(|o| o.correct).count();
        Some(Drift {
            earlier_brier,
            recent_brier,
            recent_accuracy: (recent_hits as f64 + PSEUDO_COUNTS / 2.0)
                / (newer.len() as f64 + PSEUDO_COUNTS),
        })
    }
}

/// The platform's estimate of its own components, bounded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SelfModel {
    components: BTreeMap<ComponentKey, CapabilityEstimate>,
    /// The newest operational-health reading, or `None` before the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    health: Option<OperationalHealth>,
    /// The asset classes the platform can act in, or `None` where no
    /// boundary has been declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    boundary: Option<BTreeSet<String>>,
    /// Per component, the sectors it has a graded resolved thesis in. A
    /// component graded here but never in a sector is blind in that sector.
    ///
    /// A sector, not an asset class: `docs/blueprint/owner-decisions-2026-11-23.md`,
    /// section "Figures decided on 2026-11-24", row R12-WORLD-3036, defines a
    /// blind spot as a (component, sector) cell. The committed universe is
    /// common stock only, so an asset-class cell could never read blind on
    /// committed configuration; its five sectors can.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    graded_sectors: BTreeMap<ComponentKey, BTreeSet<String>>,
    /// Inputs (instrument ids) whose distribution has shifted by at least
    /// [`INPUT_DRIFT_PSI`], with the index measured, as of the newest reading.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    drifted_inputs: BTreeMap<String, f64>,
    /// Inputs (instrument ids) whose newest bar is older than the kernel's
    /// feed horizon, with the instant that bar closed: the stale areas.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    stale_inputs: BTreeMap<String, Timestamp>,
    /// The instruments the feed serves with fresh bars, or `None` before the
    /// first reading: the capability boundary drawn per instrument
    /// (`docs/blueprint/owner-decisions-2026-11-28.md`, decision 2). The
    /// committed universe holds one asset class, so the class boundary above
    /// fires only when the whole feed has stopped; this one fires when one
    /// instrument's bars stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    served_instruments: Option<BTreeSet<String>>,
}

/// How the platform was running when it last looked at itself
/// (R12-WORLD-3036).
///
/// A record of graded forecasts says how reliable each component has been.
/// It says nothing about whether the platform is halted, or which of the
/// things it sizes on have gone stale. A self-model without that would
/// describe a halted platform reading year-old relationships as one with a
/// good forecasting record. These are facts the kernel already holds; this
/// is where the platform's account of itself keeps them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationalHealth {
    pub observed_at: Timestamp,
    /// Whether the global kill switch was tripped.
    pub halted: bool,
    /// Every row of the §6.2 degradation table that did not read fresh, with
    /// what it read. Empty when every row was fresh.
    pub degraded: BTreeMap<TableRow, Freshness>,
}

impl OperationalHealth {
    /// Whether nothing was wrong at the reading.
    pub fn is_healthy(&self) -> bool {
        !self.halted && self.degraded.is_empty()
    }
}

/// Where a class lies against the platform's declared boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryReading {
    /// Inside the declared boundary.
    Inside,
    /// Declared, and this class is not in it.
    Outside,
    /// No boundary has been declared, so nothing can be said. This is kept
    /// apart from `Inside` on purpose: an undeclared boundary is not
    /// permission.
    Undeclared,
}

impl SelfModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one outcome against one component.
    ///
    /// Over [`MAX_COMPONENTS`] the least recently updated component is
    /// evicted — ties broken by key order, so two replays evict the same one.
    pub fn record(&mut self, key: ComponentKey, outcome: ScoredOutcome) {
        self.components.entry(key).or_default().record(outcome);
        while self.components.len() > MAX_COMPONENTS {
            let stalest = self
                .components
                .iter()
                .min_by_key(|(key, estimate)| (estimate.last_updated(), (*key).clone()))
                .map(|(key, _)| key.clone());
            match stalest {
                Some(key) => {
                    self.components.remove(&key);
                    self.graded_sectors.remove(&key);
                }
                None => break,
            }
        }
    }

    /// Charge one graded evaluation to every component that produced it.
    ///
    /// An inconclusive verdict charges nothing: it is evidence about the
    /// tape, not about the component. Returns how many components were
    /// charged, so a caller can say so in the stage's account.
    pub fn absorb(
        &mut self,
        evaluation: &Evaluation,
        components: &[ComponentKey],
    ) -> Result<usize> {
        if !evaluation.verdict.is_informative() {
            return Ok(0);
        }
        let outcome = ScoredOutcome::new(
            evaluation.hypothesis_id.clone(),
            evaluation.confidence,
            evaluation.verdict.counts_as_correct(),
            evaluation.evaluated_at,
        )?;
        for key in components {
            self.record(key.clone(), outcome.clone());
        }
        Ok(components.len())
    }

    /// Charge one resolved binary forecast to `key`: the side it put more
    /// than half its probability on, at that probability, against what
    /// happened. A forecast of exactly one half took no side and is not
    /// charged — scoring it either way would invent a call it never made.
    /// Returns whether it was charged.
    pub fn absorb_forecast(
        &mut self,
        key: ComponentKey,
        proposition: impl Into<String>,
        probability: f64,
        outcome: bool,
        at: Timestamp,
    ) -> Result<bool> {
        if !(0.0..=1.0).contains(&probability) {
            return Err(Error::invalid(format!(
                "{key} forecast probability {probability} is not in [0, 1]; refuse the forecast \
                 rather than charge it"
            )));
        }
        let says_true = match probability.total_cmp(&0.5) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => return Ok(false),
        };
        let confidence = if says_true {
            probability
        } else {
            1.0 - probability
        };
        let scored = ScoredOutcome::new(proposition, confidence, says_true == outcome, at)?;
        self.record(key, scored);
        Ok(true)
    }

    pub fn get(&self, key: &ComponentKey) -> Option<&CapabilityEstimate> {
        self.components.get(key)
    }

    /// The estimate for one component, refused where the component is
    /// unknown or its sample is thin.
    pub fn estimate(&self, key: &ComponentKey) -> Result<Capability> {
        match self.components.get(key) {
            Some(estimate) => estimate.estimate(),
            None => Err(Error::not_found(format!(
                "{key} has no graded outcomes; nothing it produced has resolved"
            ))),
        }
    }

    /// The factor the REASON stage scales a component's evidence by:
    /// its estimated accuracy, and `None` where there is not enough of a
    /// record to say. `None` means "leave the weight alone", which is the
    /// only honest reading of an unmeasured component.
    pub fn factor(&self, key: &ComponentKey) -> Option<f64> {
        self.estimate(key)
            .ok()
            .map(|capability| capability.weight())
    }

    /// Factors keyed by evidence origin, for every detector and analyst with
    /// a sufficient sample.
    ///
    /// Only those two kinds appear as an evidence origin — the anomaly's
    /// detector on the direct observation, the agent id on each finding — so
    /// only those two are offered. Where a detector and an analyst share an
    /// id the lower factor is kept: the conservative reading, and one a
    /// reader can predict.
    pub fn origin_factors(&self) -> BTreeMap<String, f64> {
        let mut factors = BTreeMap::new();
        for (key, estimate) in &self.components {
            if !matches!(key.kind, ComponentKind::Detector | ComponentKind::Analyst) {
                continue;
            }
            let Ok(capability) = estimate.estimate() else {
                continue;
            };
            factors
                .entry(key.id.clone())
                .and_modify(|held: &mut f64| *held = held.min(capability.weight()))
                .or_insert(capability.weight());
        }
        factors
    }

    /// Record an operational-health reading. A reading older than the one
    /// held is refused: the newest fact is the one that holds, and a replay
    /// that applied readings out of order would leave an old one standing.
    pub fn observe_health(&mut self, health: OperationalHealth) -> Result<()> {
        if let Some(held) = &self.health
            && health.observed_at < held.observed_at
        {
            return Err(Error::invalid(format!(
                "a health reading at {:?} is older than the one held at {:?}; refuse it rather \
                 than let an old reading stand for the platform's state",
                health.observed_at, held.observed_at
            )));
        }
        self.health = Some(health);
        Ok(())
    }

    /// The newest operational-health reading, if any.
    pub fn health(&self) -> Option<&OperationalHealth> {
        self.health.as_ref()
    }

    /// Declare the asset classes the platform can act in. An empty set is a
    /// declaration that it can act in none, and every class then reads
    /// outside, which is not the same as no declaration. A blank class name is
    /// refused: it is a caller bug that would put an unnamed class inside.
    pub fn declare_boundary(&mut self, classes: impl IntoIterator<Item = String>) -> Result<()> {
        let classes: BTreeSet<String> = classes.into_iter().collect();
        if classes.iter().any(|c| c.trim().is_empty()) {
            return Err(Error::invalid(
                "a capability boundary names no blank asset class",
            ));
        }
        self.boundary = Some(classes);
        Ok(())
    }

    /// Where `class` lies against the declared boundary.
    pub fn boundary_of(&self, class: &str) -> BoundaryReading {
        match &self.boundary {
            None => BoundaryReading::Undeclared,
            Some(classes) if classes.contains(class) => BoundaryReading::Inside,
            Some(_) => BoundaryReading::Outside,
        }
    }

    /// Record that `components` were graded on a resolved thesis in `sector`.
    ///
    /// Only components the model already holds a record for are noted, so the
    /// map stays bounded by [`MAX_COMPONENTS`] and an eviction clears both.
    pub fn note_graded_sector(&mut self, components: &[ComponentKey], sector: &str) {
        if sector.trim().is_empty() {
            return;
        }
        for key in components {
            if self.components.contains_key(key) {
                self.graded_sectors
                    .entry(key.clone())
                    .or_default()
                    .insert(sector.to_string());
            }
        }
    }

    /// The sectors `key` has a graded resolved thesis in.
    pub fn graded_sectors(&self, key: &ComponentKey) -> Option<&BTreeSet<String>> {
        self.graded_sectors.get(key)
    }

    /// Replace the drifted-input reading with this cycle's shifts, keeping
    /// only those at or above [`INPUT_DRIFT_PSI`]. A non-finite index is not a
    /// measurement and is kept as drifted: the restrictive reading.
    pub fn observe_input_drift(&mut self, shifts: impl IntoIterator<Item = (String, f64)>) {
        self.drifted_inputs = shifts
            .into_iter()
            .filter(|(_, index)| !index.is_finite() || *index >= INPUT_DRIFT_PSI)
            .collect();
    }

    /// Replace the stale-input reading: each input whose newest bar is past
    /// the feed horizon, with the instant that bar closed.
    pub fn observe_stale_inputs(&mut self, stale: impl IntoIterator<Item = (String, Timestamp)>) {
        self.stale_inputs = stale.into_iter().collect();
    }

    /// Inputs read as stale at the newest reading.
    pub fn stale_inputs(&self) -> &BTreeMap<String, Timestamp> {
        &self.stale_inputs
    }

    /// Inputs read as drifted at the newest reading, with their index.
    pub fn drifted_inputs(&self) -> &BTreeMap<String, f64> {
        &self.drifted_inputs
    }

    /// The asset classes inside the declared boundary, if one is declared.
    pub fn boundary(&self) -> Option<&BTreeSet<String>> {
        self.boundary.as_ref()
    }

    /// Replace the per-instrument boundary with the instruments the feed
    /// serves with fresh bars now. An empty set is a reading that the feed
    /// serves none, and every instrument then reads outside. A blank id is
    /// refused: it would put an unnamed instrument inside.
    pub fn declare_served_instruments(
        &mut self,
        instruments: impl IntoIterator<Item = String>,
    ) -> Result<()> {
        let instruments: BTreeSet<String> = instruments.into_iter().collect();
        if instruments.iter().any(|i| i.trim().is_empty()) {
            return Err(Error::invalid(
                "a capability boundary names no blank instrument",
            ));
        }
        self.served_instruments = Some(instruments);
        Ok(())
    }

    /// The reason the feed row of the last health reading gives, when that
    /// row reads other than fresh: no input the feed served has a bar within
    /// the feed horizon, or the feed has served none (R12-WORLD-3036).
    ///
    /// Two readers. [`Self::withheld_origins`] withholds every origin under
    /// it. And the kernel's boundary refusal names it, because in a cycle a
    /// stopped feed never reaches the withholding: every universe instrument
    /// has then stopped, so the served class and instrument boundaries are
    /// empty and `Platform::synthesise` refuses the thesis before its
    /// evidence is weighed, and a series the universe does not hold raises
    /// no opportunity. Without this the refusal said an asset class was not
    /// served and never that the whole feed had stopped (reader's
    /// refutation of round 2, 2026-11-29).
    pub fn stopped_feed(&self) -> Option<String> {
        let freshness = self.health.as_ref()?.degraded.get(&TableRow::Feed)?;
        Some(format!(
            "stale: the feed row read {}: no input the feed served has a bar within the feed \
             horizon",
            freshness.as_str()
        ))
    }

    /// Where `instrument` lies against the per-instrument boundary.
    pub fn instrument_boundary_of(&self, instrument: &str) -> BoundaryReading {
        match &self.served_instruments {
            None => BoundaryReading::Undeclared,
            Some(served) if served.contains(instrument) => BoundaryReading::Inside,
            Some(_) => BoundaryReading::Outside,
        }
    }

    /// The instruments inside the per-instrument boundary, once read.
    pub fn served_instruments(&self) -> Option<&BTreeSet<String>> {
        self.served_instruments.as_ref()
    }

    /// The uncertainty reading of `key`'s grade, or `None` where the model
    /// holds no record of it.
    pub fn uncertainty(&self, key: &ComponentKey) -> Option<UncertaintyReading> {
        self.components
            .get(key)
            .map(|estimate| UncertaintyReading::over(estimate.sample_count()))
    }

    /// The uncertainty reading of every component the model holds, in key
    /// order, so two replays render the same table.
    pub fn uncertainty_readings(&self) -> BTreeMap<ComponentKey, UncertaintyReading> {
        self.components
            .iter()
            .map(|(key, estimate)| {
                (
                    key.clone(),
                    UncertaintyReading::over(estimate.sample_count()),
                )
            })
            .collect()
    }

    /// Whether `key` is blind in `sector`: graded in at least one sector and
    /// never in this one. Read by key, not by evidence origin, because a
    /// detector is graded under the claim class it raised and its evidence
    /// travels under the detector's own name; the caller knows which key
    /// produced which origin, this model does not.
    pub fn is_blind_in(&self, key: &ComponentKey, sector: &str) -> bool {
        matches!(key.kind, ComponentKind::Detector | ComponentKind::Analyst)
            && self
                .graded_sectors
                .get(key)
                .is_some_and(|sectors| !sectors.is_empty() && !sectors.contains(sector))
    }

    /// The blind spot `key` reads in `sector`, if it is blind there
    /// (R12-WORLD-3036): the weight REASON may give its supporting evidence
    /// in that cell, and the reason.
    ///
    /// The weight is decided in `docs/blueprint/owner-decisions-2026-11-28.md`,
    /// decision 2: [`BLIND_SPOT_DISCOUNT`] of the weight grading would give,
    /// which is the weight an ungraded origin already carries
    /// ([`UNGRADED_WEIGHT`], what REASON gives an origin
    /// [`Self::origin_factors`] does not name) capped at the component's
    /// graded weight ([`Self::factor`], `None` below [`MINIMUM_SAMPLE`]).
    /// Until that decision the weight was the cap alone, which is the weight
    /// the origin carries anyway, so a blind spot changed no weight in any
    /// configuration. Weight 0 is ruled out too: it starved every thesis
    /// outside the first sector graded, which is a refusal nobody decided.
    pub fn blind_spot(&self, key: &ComponentKey, sector: &str) -> Option<BlindSpot> {
        if !self.is_blind_in(key, sector) {
            return None;
        }
        let graded_weight = self
            .factor(key)
            .map_or(UNGRADED_WEIGHT, |graded| graded.min(UNGRADED_WEIGHT));
        let weight = BLIND_SPOT_DISCOUNT * graded_weight;
        Some(BlindSpot {
            weight,
            graded_weight,
            reason: format!(
                "blind spot: {key} has graded outcomes only outside the {sector} sector, \
                 where grading gives {graded_weight:.4}"
            ),
        })
    }

    /// The origins whose supporting evidence REASON must withhold (weight
    /// zero) on a thesis about `subject`, each with the reason
    /// (R12-WORLD-3036).
    ///
    /// Every rule only withholds: nothing here raises a factor, relaxes a
    /// limit or touches sizing. Detectors and analysts alike produce their
    /// evidence from the bars the feed delivered, so a non-fresh ingestion or
    /// feed row and a drifted subject each withhold every origin. The kernel
    /// reads the ingestion row stale while any input the feed served has
    /// stopped, which is how an instrument whose bars stopped reaches the
    /// evidence on every other thesis: a feed that has lost one series is a
    /// feed whose other series nobody has shown to be whole. A blind spot is not read here: it caps a
    /// weight rather than zeroing it, see [`Self::blind_spot`].
    ///
    /// A tripped kill switch is deliberately **not** a reason. It is recorded
    /// on [`OperationalHealth::halted`] and halts trading at ACT, which is the
    /// seam that refuses an order on it and journals the refusal under the
    /// `kill-switch` gate. Withholding here as well left a halted cycle with
    /// no thesis above the review's bar, so ACT had nothing to refuse and the
    /// record named no halt: the platform did nothing and its log blamed the
    /// evidence instead of the operator's switch
    /// (`qip-acceptance` `vertical_slice_decide::a_tripped_kill_switch_halts_the_cycle_before_anything_trades`).
    /// A halt says nothing about whether the bars a component read are true;
    /// a feed fault that does is read by the ingestion and feed rows above.
    pub fn withheld_origins<'a>(
        &self,
        origins: impl IntoIterator<Item = &'a str>,
        subject: &str,
    ) -> BTreeMap<String, String> {
        let Some(shared) = self.shared_withholding(subject) else {
            return BTreeMap::new();
        };
        origins
            .into_iter()
            .map(|origin| (origin.to_string(), shared.clone()))
            .collect()
    }

    /// The reason every origin on `subject` is withheld, if there is one.
    ///
    /// The ingestion row is the one a deployed cycle can see go stale while
    /// the thesis's own subject is still served: the kernel reads it stale
    /// whenever any input the feed has served has stopped (one instrument's
    /// bars stopped while the rest flow), and its reason names those inputs.
    /// A stale *subject* is not a separate arm. The kernel refuses a thesis
    /// on an instrument outside the served boundary before it asks this, and
    /// a stale subject is itself a stale input, so it reads the ingestion row
    /// stale and is withheld under it; an arm keyed on the subject alone was
    /// reachable by no cycle and failed no test when deleted (2026-11-29).
    fn shared_withholding(&self, subject: &str) -> Option<String> {
        if let Some(health) = &self.health {
            // The feed first: a stopped feed makes every input it served
            // stale, so the ingestion row reads stale beside it, and checked
            // second the feed arm was shadowed whenever both were read. One
            // stopped input with the feed still flowing reads only the
            // ingestion row and is reported as that input.
            if let Some(reason) = self.stopped_feed() {
                return Some(reason);
            }
            if let Some(freshness) = health.degraded.get(&TableRow::Ingestion) {
                if self.stale_inputs.is_empty() {
                    return Some(format!(
                        "stale: the ingestion row read {}",
                        freshness.as_str()
                    ));
                }
                let named: Vec<String> = self
                    .stale_inputs
                    .iter()
                    .map(|(input, closed)| format!("the input {input} since {closed}"))
                    .collect();
                return Some(format!(
                    "stale: the ingestion row read {}: no bar within the feed horizon from {}",
                    freshness.as_str(),
                    named.join(", ")
                ));
            }
        }
        self.drifted_inputs
            .get(subject)
            .map(|index| format!("drifted: the input {subject} shifted by a PSI of {index:.3}"))
    }

    pub fn len(&self) -> usize {
        self.components.len()
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Every component and its record, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&ComponentKey, &CapabilityEstimate)> {
        self.components.iter()
    }

    /// The facts the degradation table needs about each component, in key
    /// order: its key, its sample count and when its newest outcome was
    /// graded.
    ///
    /// This is the shape `qip_contracts::SelfModelFreshness::assess` reads —
    /// the §6.2 "self-model stale" row derives from exactly these three and
    /// nothing else. The contracts crate is a lib this service depends on,
    /// not the reverse, so the facts cross as plain values rather than as a
    /// type it could name. Key order is what makes the first thin component
    /// the table names the same one on every replay.
    ///
    /// World-model members are left out. Their record says how well a
    /// federation member forecast a proposition, not whether the components
    /// that originate and size a thesis are measured, and counting it here
    /// let a federation's resolutions read the self-model fresh and lift the
    /// sizing bound the self-model's staleness holds (R12-MODEL-6016).
    ///
    /// Ensembles are left out for the same reason. When
    /// [`ComponentKind::Ensemble`] arrived, the federation's arbitrated
    /// probability was charged on every resolution, and the filter named
    /// only world-model members. So the same resolutions reached this table
    /// a second way: on the fast brain's demonstration tape the self-model
    /// read fresh before LEARN had graded anything, and the budget DECIDE
    /// handed the optimiser was the whole book instead of half of it.
    pub fn sample_facts(&self) -> impl Iterator<Item = (String, usize, Option<Timestamp>)> + '_ {
        self.components
            .iter()
            .filter(|(key, _)| {
                !matches!(
                    key.kind,
                    ComponentKind::WorldModel | ComponentKind::Ensemble
                )
            })
            .map(|(key, estimate)| {
                (
                    key.to_string(),
                    estimate.sample_count(),
                    estimate.last_updated(),
                )
            })
    }
}
