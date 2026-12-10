//! The Temporal Forecast Lattice as the UNDERSTAND stage runs it (blueprint
//! v12.0 §9.7 and §9.14; GCP v3.0 §11.3; WORLD-3082..3085, WORLD-7197,
//! WORLD-9022, WORLD-9024..9027).
//!
//! `qip_world_model::lattice` holds the horizons, the populations, the router
//! and the calibrator; this module is the composition root's half. Each pass
//! it resolves the forecasts reality has now answered and scores them per
//! horizon and per regime, refreshes the ensemble weights (or freezes them
//! at the last safe set if the previous pass's scores never reached the
//! log), issues a calibrated [`Forecast`] at every central horizon whose
//! last one has gone stale — and, out of turn, at every horizon of every
//! instrument the NOW Brain was surprised by, which is the forecast
//! specialist's wake — checks adjacent horizons against each other, and
//! hands the kernel one [`LatticeReview`] to append to the log.
//!
//! # What the central cycle may not issue
//!
//! The microsecond row promotes only to the local reflex. The cycle issues
//! from [`Lane::Central`], and [`qip_world_model::lattice::issue`] refuses
//! that lane at that row, so no central forecast can masquerade as a reflex
//! input. The reflex cell's own microstructure forecasts are not this
//! module's and are not claimed here.
//!
//! # The strategic rows are a separate service
//!
//! Weeks-months and quarters-years are served only while
//! [`LatticeStage::set_strategic_available`] says the strategic service is
//! up. While it is down their questions accumulate as a bounded backlog and
//! nothing else changes: the cycle, and everything downstream of it, runs
//! exactly as before (WORLD-9025).
//!
//! # Advisory, and structurally so
//!
//! Nothing here reaches the order path: no thesis, size or order reads a
//! lattice forecast. The forecasts are journaled whole, so a later reader
//! can score them without trusting this process's memory.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use qip_contracts::forecast::{
    Forecast, ForecastSolver, ForecastState, ForecastTask, ForecastTrigger,
};
use qip_core::time::{Duration, Timestamp};
use qip_events::{EventBody, Topic};
use qip_world_model::causal::CausalGraph;
use qip_world_model::lattice::{
    Calibrator, CatalystExpectation, ForecastContext, Inconsistency, Lane, LatticeHorizon,
    MAX_REGIMES, Population, Question, Resolution, ScoreRecord, Scorecard, StructuralClaim,
    TargetInput, WeightUpdate, constrain, issue, route,
};
use qip_world_model::now::WorldReading;
use serde::{Deserialize, Serialize};

/// Instruments forecast per pass: surprised ones first, then identifier
/// order.
pub const LATTICE_MAX_SUBJECTS: usize = 32;

/// Forecasts awaiting reality. Past it the oldest is abandoned, on the
/// record.
pub const LATTICE_MAX_PENDING: usize = 4_096;

/// Questions the strategic backlog holds while the service is down.
pub const LATTICE_MAX_BACKLOG: usize = 1_024;

/// Forecast misses kept for a reader that has not yet read them (the deep
/// brain's research sweep, R12-AMBIENT-3066). Past it the oldest is dropped
/// and the reader is told how many it lost, so a sweep that fell behind
/// reports a gap rather than a quiet stretch.
pub const LATTICE_MISSES_KEPT: usize = 256;

/// Returns a target needs before it is forecast at all.
pub const LATTICE_MIN_RETURNS: usize = 5;

/// Metric names this stage writes. Labels are [`LatticeHorizon::as_str`].
pub const LATTICE_ISSUED_TOTAL: &str = "qip_lattice_forecasts_issued_total";
pub const LATTICE_BRIER: &str = "qip_lattice_brier_score";
pub const LATTICE_COVERAGE: &str = "qip_lattice_interval_coverage";
pub const LATTICE_PINBALL: &str = "qip_lattice_pinball_loss";
pub const LATTICE_INCONSISTENCIES_TOTAL: &str = "qip_lattice_inconsistencies_total";
pub const LATTICE_WEIGHTS_FROZEN: &str = "qip_lattice_weights_frozen";
/// 1 when a horizon's running calibration is outside its objective, 0 when it
/// meets it. Written only for a horizon with enough resolutions to judge: an
/// unjudged horizon has no series, because a 0 there would read as met.
pub const LATTICE_CALIBRATION_SLO_BREACHED: &str = "qip_lattice_calibration_slo_breached";

/// The running direction-call Brier score a horizon must stay under. A forecast
/// that says nothing (probability one half) scores 0.25 whatever happens, so
/// 0.30 is the line past which a horizon is doing worse than not forecasting
/// direction at all, with room for the sampling noise of a short run.
pub const CALIBRATION_BRIER_BOUND: f64 = 0.30;

/// Resolutions a horizon needs before its score is judged against the bound.
/// Below it a handful of lucky or unlucky calls decide the verdict.
pub const CALIBRATION_MIN_RESOLVED: u64 = 20;

/// Whether `card` breaches the calibration objective, or `None` while it has
/// too few resolutions to say. Pure so the bound, the minimum and the
/// comparison are testable without a cycle.
pub fn calibration_slo_breached(
    card: &qip_world_model::lattice::Scorecard,
    bound: f64,
    minimum: u64,
) -> Option<bool> {
    if card.resolved < minimum {
        return None;
    }
    card.brier().map(|brier| brier > bound)
}

/// What the record's idempotency key starts with.
pub const IDEMPOTENCY_PREFIX: &str = "lattice:";

/// The domain every instrument close is asked in, which the reputation
/// cache is keyed by beside the row and the model (WORLD-9022).
pub const LATTICE_DOMAIN: &str = "markets";

/// How long a macro surprise is read as a pending catalyst for the hours-days
/// row after it became knowable (WORLD-3086): two days, the row's horizon
/// plus one, so a release the cycle learned of this morning widens tomorrow's
/// forecast and one from last week does not.
pub const CATALYST_WINDOW: Duration = Duration::from_days(2);

/// The share of a macro surprise (a fraction of the consensus expectation)
/// expected to pass through to an instrument's close, as an absolute move.
/// One fifth: the hours-days row is widened by the reaction, not moved by it,
/// and a figure larger than the surprise would claim the market reprices by
/// more than the release missed. Capped at [`MAX_CATALYST_MOVE`].
pub const MACRO_PASS_THROUGH: f64 = 0.2;

/// The largest expected absolute reaction a catalyst may carry, as a
/// fraction of the level. A surprise past this is a data error or a crisis,
/// and either way a wider row than this is not a forecast.
pub const MAX_CATALYST_MOVE: f64 = 0.10;

/// What the pass cannot read from the bars: the signals the row specialists
/// consume, set by the composition root before each pass from the world
/// model ([`signals_from_world`]) and cleared by the pass that read them, so
/// a signal is never read twice as if it were fresh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LatticeSignals {
    /// Order-flow imbalance per subject, `[-1, 1]`, buy-positive
    /// (WORLD-3085). Nothing in the kernel yet absorbs a
    /// `qip_world_model::order_flow::FlowObservation`, so this is empty on
    /// every production path today; the seam exists so the flow member
    /// reads flow the day something feeds it.
    pub flow_imbalance: BTreeMap<String, f64>,
    /// A catalyst pending for every subject: a macro surprise that became
    /// knowable inside [`CATALYST_WINDOW`], the largest if several.
    pub pending_catalyst: Option<CatalystExpectation>,
    /// Live causal claims bearing on each subject (WORLD-3088).
    pub structural_claims: BTreeMap<String, Vec<StructuralClaim>>,
}

/// Read the row specialists' signals from the world model as it is known at
/// `now`: every live, unretired causal claim into each subject for the
/// structural member, and the latest macro surprise inside
/// [`CATALYST_WINDOW`] as the pending catalyst for the event member. Point in
/// time on both: a claim retired by `now` is absent, and a surprise not yet
/// knowable at `now` is absent, so a replay at an earlier instant sees what
/// was known then.
pub fn signals_from_world(
    causal: &CausalGraph,
    macro_surprises: &[WorldReading],
    subjects: &[String],
    now: Timestamp,
) -> LatticeSignals {
    let mut structural_claims = BTreeMap::new();
    for subject in subjects {
        let claims: Vec<StructuralClaim> = causal
            .incoming(subject, now)
            .into_iter()
            .map(|edge| StructuralClaim {
                cause: edge.cause.clone(),
                mechanism: edge.mechanism.as_str().to_string(),
                transmission: edge.signed_transmission(),
                lag: edge.lag,
            })
            .collect();
        if !claims.is_empty() {
            structural_claims.insert(subject.clone(), claims);
        }
    }
    let since = now.saturating_sub(CATALYST_WINDOW);
    let pending_catalyst = macro_surprises
        .iter()
        .filter(|r| r.available_at <= now && r.available_at >= since && r.value.is_finite())
        .map(|r| CatalystExpectation {
            source: format!("{}/{}", r.feature, r.subject),
            expected_abs_move: (r.value.abs() * MACRO_PASS_THROUGH).min(MAX_CATALYST_MOVE),
        })
        .fold(None, |best: Option<CatalystExpectation>, c| match best {
            Some(b) if b.expected_abs_move >= c.expected_abs_move => Some(b),
            _ => Some(c),
        });
    LatticeSignals {
        flow_imbalance: BTreeMap::new(),
        pending_catalyst,
        structural_claims,
    }
}

/// The buy-positive imbalance per subject from one cycle's signed aggressor
/// flow (WORLD-3085, ADR 0632), across every venue that printed it.
///
/// Volume-weighted over the venues together, not averaged per venue: two
/// venues printing 1 lot and 1,000 lots on opposite sides are one thousand
/// lots of pressure, not a balanced book. A subject whose flow is empty, whose
/// volume is zero or whose ratio is not finite is **absent**, never `0.0`:
/// the flow member reads an absent subject as "no flow seen" and states the
/// level, whereas a stated zero would be a measured balance it never took.
/// The flow is the paper feed's own signed aggressor prints
/// (`Platform::record_order_flow`) and nothing else; nothing here guesses a
/// side.
pub fn flow_imbalance_by_subject<'a>(
    flows: impl IntoIterator<Item = (&'a str, &'a qip_world_model::order_flow::FlowObservation)>,
) -> BTreeMap<String, f64> {
    let mut volume: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (subject, flow) in flows {
        let entry = volume.entry(subject).or_insert((0.0, 0.0));
        entry.0 += flow.buy_volume.to_f64();
        entry.1 += flow.sell_volume.to_f64();
    }
    volume
        .into_iter()
        .filter_map(|(subject, (buy, sell))| {
            let total = buy + sell;
            let ratio = (buy - sell) / total;
            (total > 0.0 && ratio.is_finite()).then(|| (subject.to_string(), ratio))
        })
        .collect()
}

/// One instrument as the pass reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct LatticeTarget {
    pub subject: String,
    /// `(close_time, close)` of the observed bars, oldest first, every one
    /// closed at or before the pass.
    pub closes: Vec<(Timestamp, f64)>,
    pub regime: String,
    pub held_quantity: f64,
    /// The NOW Brain's latent return for the subject: mean, variance, and
    /// the confidence it reads at now. Absent where nothing is promoted.
    pub now_return: Option<(f64, f64, u32)>,
}

/// Everything one pass reads.
#[derive(Clone, Debug, PartialEq)]
pub struct LatticeInputs {
    pub cycle: u64,
    pub targets: Vec<LatticeTarget>,
    /// Instruments the NOW Brain was surprised by this cycle.
    pub surprised: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Pending {
    subject: String,
    horizon: LatticeHorizon,
    issued_at: Timestamp,
    model_means: BTreeMap<String, f64>,
    quantiles: [f64; 3],
    p_up: f64,
    reference: f64,
    regime: String,
    domain: String,
}

/// The pass, as the log keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatticeReview {
    pub cycle: u64,
    pub at: Timestamp,
    /// Every forecast issued this pass, whole.
    pub issued: Vec<Forecast>,
    /// The §24.9 control-plane projection of each forecast in `issued`, in
    /// the same order: the compact record a control loop reads without the
    /// model internals. Defaulted so a record journaled before the
    /// projection existed still decodes.
    #[serde(default)]
    pub states: Vec<ForecastState>,
    /// Forecasts issued out of turn because the NOW Brain was surprised.
    pub woken: Vec<String>,
    /// Questions answered by the default ensemble because the reputation
    /// cache had nothing for them.
    pub fallbacks: usize,
    pub scored: Vec<ScoreRecord>,
    pub inconsistencies: Vec<Inconsistency>,
    /// Forecasts given up on unscored: reality never answered, or the
    /// pending bound displaced them.
    pub abandoned: Vec<String>,
    pub refused: Vec<(String, String)>,
    /// Strategic questions waiting on the strategic service.
    pub backlog: usize,
    pub weights: WeightUpdate,
    /// The running scorecard per horizon after the pass.
    pub scorecards: BTreeMap<String, Scorecard>,
    /// The forecast router's fan-out this pass (R12-WORLD-10091): for each forecast
    /// the pass issued, one task to each kind of solver, triggered by the
    /// subject's promoted state vector or, where the NOW Brain was surprised
    /// by it, by the surprise. A subject with neither raises none, and a slot
    /// still current raises none again. Journaled with the
    /// review, so who was asked what, and when it fell due, is on the log.
    /// Defaulted so a record journaled before the fan-out still decodes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<ForecastTask>,
    /// What the row specialists were handed at this pass beyond the bars
    /// (ADR 0632), so a replay from the log alone can tell a pass that read
    /// no flow from a pass that was never fed. Empty when nothing was set.
    #[serde(default, skip_serializing_if = "SignalsRead::is_empty")]
    pub signals_read: SignalsRead,
}

/// A summary of the [`LatticeSignals`] one pass consumed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignalsRead {
    /// Buy-positive imbalance per subject, from the paper feed's signed flow.
    pub flow_imbalance: BTreeMap<String, f64>,
    /// Count of live causal claims bearing on each subject.
    pub structural_claims: BTreeMap<String, usize>,
    /// The source of the pending catalyst, if one was read.
    pub catalyst: Option<String>,
}

impl SignalsRead {
    fn of(signals: &LatticeSignals) -> Self {
        Self {
            flow_imbalance: signals.flow_imbalance.clone(),
            structural_claims: signals
                .structural_claims
                .iter()
                .map(|(subject, claims)| (subject.clone(), claims.len()))
                .collect(),
            catalyst: signals.pending_catalyst.as_ref().map(|c| c.source.clone()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.flow_imbalance.is_empty()
            && self.structural_claims.is_empty()
            && self.catalyst.is_none()
    }
}

impl EventBody for LatticeReview {
    const TOPIC: Topic = Topic::WorldModelUpdated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("{IDEMPOTENCY_PREFIX}{}", self.cycle))
    }
}

impl LatticeReview {
    pub fn detail(&self) -> String {
        if self.issued.is_empty() && self.scored.is_empty() && self.backlog == 0 {
            return String::new();
        }
        let backlog = if self.backlog == 0 {
            String::new()
        } else {
            format!(", {} strategic question(s) in backlog", self.backlog)
        };
        let frozen = if self.weights == WeightUpdate::Frozen {
            ", ensemble weights frozen at the last safe set"
        } else {
            ""
        };
        format!(
            "; forecast lattice issued {} forecast(s), scored {}, flagged {} cross-horizon \
             inconsistency(ies){backlog}{frozen}",
            self.issued.len(),
            self.scored.len(),
            self.inconsistencies.len()
        )
    }
}

/// One [`ForecastTask`] per solver kind for a question the lattice has just
/// issued (R12-WORLD-10091). Called only where a forecast for `(subject,
/// horizon)` was issued this pass, so a task is asked once per issue and
/// not again every cycle the slot is still current; and only on the central
/// lane, so the microsecond horizon, which the regional cell evaluates in
/// its own pass (ADR 0008), is never put from the centre. A task the
/// contract refuses is recorded as refused, never dropped.
fn tasks_for(
    subject: &str,
    horizon: LatticeHorizon,
    trigger: ForecastTrigger,
    now: Timestamp,
    refused: &mut Vec<(String, String)>,
) -> Vec<ForecastTask> {
    let mut tasks = Vec::new();
    for solver in ForecastSolver::ALL {
        match ForecastTask::new(
            subject,
            horizon.as_str(),
            horizon.representative(),
            solver,
            trigger,
            now,
        ) {
            Ok(task) => tasks.push(task),
            Err(error) => refused.push((
                format!("{subject}:{}:{}", horizon.as_str(), solver.as_str()),
                error.message().to_string(),
            )),
        }
    }
    tasks
}

/// A resolved forecast whose outcome fell outside its own 80% interval: the
/// expected future state the lattice held at a horizon, and the reality that
/// departed from it (R12-AMBIENT-3066). The facts only — the quantiles and the
/// outcome as scored — so a reader sizes the miss itself and a degenerate
/// interval is refused where it is read rather than repaired here.
#[derive(Clone, Debug, PartialEq)]
pub struct ForecastMiss {
    pub forecast_id: String,
    pub subject: String,
    pub horizon: LatticeHorizon,
    pub issued_at: Timestamp,
    pub observed_at: Timestamp,
    /// The 10th, 50th and 90th percentiles the forecast stated.
    pub quantiles: [f64; 3],
    pub outcome: f64,
}

/// The stage's state across passes.
#[derive(Debug)]
pub struct LatticeStage {
    population: Population,
    calibrator: Calibrator,
    pending: BTreeMap<String, Pending>,
    /// When the latest forecast for each (subject, horizon) was issued and
    /// when it expires. The issue instant is kept beside the expiry so
    /// DECIDE can read how much of a tactical forecast's life is left
    /// ([`Self::tactical_staleness`], R12-WORLD-9024).
    current: BTreeMap<(String, LatticeHorizon), (Timestamp, Timestamp)>,
    strategic_available: bool,
    /// Whether this process answers the strategic rows at all. `false` is
    /// the fast brain's setting: the deep brain is the strategic forecast
    /// service (ADR 0714 d3), so a process that is not it neither issues nor
    /// backlogs those rows, whatever `strategic_available` says.
    strategic_hosted: bool,
    backlog: BTreeSet<(String, LatticeHorizon)>,
    calibrator_available: bool,
    signals: LatticeSignals,
    /// Per subject, per regime label: the sum and count of the bar returns
    /// observed under that label, from which the regime-path member reads
    /// the drift the regime has shown (WORLD-3087). Learned here, on the
    /// default path, from the closes every pass already carries. Bounded:
    /// subjects are forgotten with their forecast slots, and a subject holds
    /// at most [`MAX_REGIMES`] labels.
    regime_returns: BTreeMap<String, BTreeMap<String, (f64, u64)>>,
    /// The close each subject's regime return was last taken through, so a
    /// bar is counted once however many passes see it.
    regime_seen: BTreeMap<String, Timestamp>,
    /// Resolutions outside their 80% interval, newest last, bounded by
    /// [`LATTICE_MISSES_KEPT`]; and how many were ever recorded, the
    /// sequence number of the newest.
    misses: VecDeque<ForecastMiss>,
    missed: u64,
}

impl LatticeStage {
    pub fn new() -> qip_core::error::Result<Self> {
        Ok(Self {
            population: Population::standard()?,
            calibrator: Calibrator::new(),
            pending: BTreeMap::new(),
            current: BTreeMap::new(),
            strategic_available: true,
            strategic_hosted: true,
            backlog: BTreeSet::new(),
            calibrator_available: true,
            signals: LatticeSignals::default(),
            regime_returns: BTreeMap::new(),
            regime_seen: BTreeMap::new(),
            misses: VecDeque::new(),
            missed: 0,
        })
    }

    /// Hand the next pass the signals it cannot read from bars. Read once by
    /// the next [`Self::run`] and then cleared.
    pub fn set_signals(&mut self, signals: LatticeSignals) {
        self.signals = signals;
    }

    /// The drift per bar, as a return, each regime label has shown for
    /// `subject`, for a reader checking what the regime-path member read.
    pub fn regime_drifts(&self, subject: &str) -> BTreeMap<String, f64> {
        self.regime_returns
            .get(subject)
            .map(|by_regime| {
                by_regime
                    .iter()
                    .filter(|(_, (_, n))| *n > 0)
                    .map(|(regime, (sum, n))| (regime.clone(), sum / *n as f64))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Count the newest bar return of `target` under its regime label, once.
    fn learn_regime_return(&mut self, target: &LatticeTarget) {
        let Some(&[(_, previous), (at, latest)]) = target.closes.last_chunk::<2>() else {
            return;
        };
        if !(previous > 0.0 && latest.is_finite()) {
            return;
        }
        if self
            .regime_seen
            .get(&target.subject)
            .is_some_and(|seen| *seen >= at)
        {
            return;
        }
        self.regime_seen.insert(target.subject.clone(), at);
        let by_regime = self
            .regime_returns
            .entry(target.subject.clone())
            .or_default();
        if !by_regime.contains_key(&target.regime) && by_regime.len() >= MAX_REGIMES {
            return;
        }
        let entry = by_regime.entry(target.regime.clone()).or_insert((0.0, 0));
        entry.0 += (latest - previous) / previous;
        entry.1 += 1;
    }

    /// How much of `subject`'s tactical forecasts' life is left at `now`, as
    /// the sizing multiplier ADR 0125 lets an advisory stage apply: the
    /// minimum over the tactical horizons (seconds-to-minutes, hours-to-days)
    /// of `1 - age / life`, in `(0, 1]`.
    ///
    /// `Some(Err(..))` when any tactical forecast the lattice holds for the
    /// subject is past its expiry: the lattice could not refresh it this
    /// pass (a refused route, a failed issue), and a forecast past its expiry
    /// is not used, so DECIDE vetoes the thesis rather than sizing it on
    /// what the lattice no longer stands behind (R12-WORLD-9024). `None`
    /// when the lattice has never forecast the subject: there is nothing to
    /// be stale, and the subject's other sizing controls still apply.
    pub fn tactical_staleness(
        &self,
        subject: &str,
        now: Timestamp,
    ) -> Option<std::result::Result<f64, String>> {
        let mut multiplier: Option<f64> = None;
        for horizon in [LatticeHorizon::SecondsMinutes, LatticeHorizon::HoursDays] {
            let Some(&(issued, expires)) = self.current.get(&(subject.to_string(), horizon)) else {
                continue;
            };
            if expires <= now {
                return Some(Err(format!(
                    "{subject}: the forecast lattice's {} forecast expired at {} and was not \
                     refreshed; a forecast past its expiry is not used, so the thesis is not sized",
                    horizon.as_str(),
                    expires.as_secs()
                )));
            }
            // Statistic, not money: the share of the forecast's life left.
            let life = expires.since(issued).as_secs_f64();
            let left = if life > 0.0 {
                1.0 - now.since(issued).as_secs_f64().max(0.0) / life
            } else {
                0.0
            };
            if !(left > 0.0 && left <= 1.0) {
                return Some(Err(format!(
                    "{subject}: the forecast lattice's {} forecast has no life left to size on",
                    horizon.as_str()
                )));
            }
            multiplier = Some(multiplier.map_or(left, |m: f64| m.min(left)));
        }
        multiplier.map(Ok)
    }

    /// Misses recorded after sequence number `seen`, oldest first, the
    /// sequence number of the newest, and how many were lost because the
    /// reader fell more than [`LATTICE_MISSES_KEPT`] behind.
    pub fn misses_since(&self, seen: u64) -> (Vec<&ForecastMiss>, u64, u64) {
        let oldest_kept = self.missed - self.misses.len() as u64;
        let lost = oldest_kept.saturating_sub(seen);
        let skip = usize::try_from(seen.saturating_sub(oldest_kept)).unwrap_or(usize::MAX);
        (self.misses.iter().skip(skip).collect(), self.missed, lost)
    }

    pub fn calibrator(&self) -> &Calibrator {
        &self.calibrator
    }

    pub fn population(&self) -> &Population {
        &self.population
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Whether the strategic service is serving (WORLD-9025). Set by the
    /// deep brain's run loop from its own health surface before each cycle;
    /// see `qip_deepbrain::node::gate_strategic_service`.
    pub fn set_strategic_available(&mut self, available: bool) {
        self.strategic_available = available;
    }

    /// Decline the strategic rows for the life of this process (WORLD-9025,
    /// ADR 0714 d3). The fast brain's root calls it: the deep brain is the
    /// strategic forecast service, and a fast brain that issued those rows,
    /// or held a backlog of them against a service that is not its own,
    /// would either duplicate the deep brain's forecasts or report an outage
    /// of a service it never runs. There is no way back: a process that
    /// could re-accept the rows could be told to by a stray call.
    pub fn decline_strategic_rows(&mut self) {
        self.strategic_hosted = false;
        self.backlog.clear();
    }

    /// Whether this process answers the strategic rows
    /// ([`Self::decline_strategic_rows`]).
    pub const fn strategic_hosted(&self) -> bool {
        self.strategic_hosted
    }

    /// What [`Self::set_strategic_available`] last said.
    pub const fn strategic_available(&self) -> bool {
        self.strategic_available
    }

    /// Whether the calibrator's last output reached durable storage. The
    /// kernel sets this from the journal's answer; false freezes weights on
    /// the next pass (WORLD-9027).
    pub fn set_calibrator_available(&mut self, available: bool) {
        self.calibrator_available = available;
    }

    /// The last review reached the log: its weights become the safe set a
    /// later freeze returns to (R12-WORLD-9027).
    pub fn confirm_calibration(&mut self) {
        self.calibrator.confirm_safe();
    }

    /// One pass.
    pub fn run(&mut self, inputs: LatticeInputs, now: Timestamp) -> LatticeReview {
        let mut refused = Vec::new();
        let mut abandoned = Vec::new();
        let by_subject: BTreeMap<&str, &LatticeTarget> = inputs
            .targets
            .iter()
            .map(|t| (t.subject.as_str(), t))
            .collect();

        // --- resolve what reality has answered ----------------------------
        let mut scored = Vec::new();
        let ids: Vec<String> = self.pending.keys().cloned().collect();
        for id in ids {
            let Some(p) = self.pending.get(&id) else {
                continue;
            };
            let due = p.issued_at.saturating_add(p.horizon.representative());
            if due > now {
                continue;
            }
            // The answer must close inside one horizon past due: a five-minute
            // forecast is not answered by the next day's close, which is a
            // different question.
            let latest = due.saturating_add(p.horizon.representative()).min(now);
            let answer = by_subject.get(p.subject.as_str()).and_then(|t| {
                t.closes
                    .iter()
                    .find(|(at, _)| *at >= due && *at <= latest)
                    .copied()
            });
            match answer {
                Some((observed_at, outcome)) => {
                    let resolution = Resolution {
                        forecast_id: id.clone(),
                        domain: p.domain.clone(),
                        horizon: p.horizon,
                        regime: p.regime.clone(),
                        model_means: p.model_means.clone(),
                        quantiles: p.quantiles,
                        p_up: p.p_up,
                        reference: p.reference,
                        issued_at: p.issued_at,
                        observed_at,
                        outcome,
                        resolved_at: now,
                    };
                    match self.calibrator.score(&resolution) {
                        Ok(record) => {
                            // Reality outside the interval the lattice held
                            // is the sentinel's finding: kept for the deep
                            // brain's sweep to route, not only scored.
                            if !record.covered {
                                self.misses.push_back(ForecastMiss {
                                    forecast_id: id.clone(),
                                    subject: p.subject.clone(),
                                    horizon: p.horizon,
                                    issued_at: p.issued_at,
                                    observed_at,
                                    quantiles: p.quantiles,
                                    outcome,
                                });
                                self.missed += 1;
                                while self.misses.len() > LATTICE_MISSES_KEPT {
                                    self.misses.pop_front();
                                }
                            }
                            scored.push(record);
                        }
                        Err(e) => refused.push((id.clone(), e.message().to_string())),
                    }
                    self.pending.remove(&id);
                }
                None => {
                    // Reality has had as long again as the horizon, and a
                    // week, to answer; past that the forecast is abandoned
                    // on the record rather than scored against nothing.
                    let grace = p.horizon.representative().max(Duration::from_days(7));
                    if now.since(due) > grace {
                        abandoned.push(id.clone());
                        self.pending.remove(&id);
                    }
                }
            }
        }

        // --- weights: refresh, or freeze at the last safe set ---------------
        let weights = self.calibrator.refresh_weights(self.calibrator_available);

        // --- issue ------------------------------------------------------------
        let mut order: Vec<&LatticeTarget> = inputs
            .targets
            .iter()
            .filter(|t| inputs.surprised.contains(&t.subject))
            .collect();
        order.extend(
            inputs
                .targets
                .iter()
                .filter(|t| !inputs.surprised.contains(&t.subject)),
        );
        order.truncate(LATTICE_MAX_SUBJECTS);
        let mut tasks = Vec::new();
        let mut issued = Vec::new();
        let mut woken = Vec::new();
        let mut fallbacks = 0;
        let mut inconsistencies = Vec::new();
        let signals = std::mem::take(&mut self.signals);
        let signals_read = SignalsRead::of(&signals);
        for target in order {
            let surprised = inputs.surprised.contains(&target.subject);
            self.learn_regime_return(target);
            let Some(mut input) = target_input(target) else {
                continue;
            };
            input.context = self.context_for(target, &signals, &input);
            let mut chain: Vec<Forecast> = Vec::new();
            for horizon in LatticeHorizon::ALL {
                if horizon.lane() != Lane::Central {
                    continue;
                }
                let slot = (target.subject.clone(), horizon);
                let due = self.current.get(&slot).is_none_or(|(_, exp)| *exp <= now);
                if !due && !surprised {
                    continue;
                }
                if horizon.is_strategic() && !self.strategic_hosted {
                    continue;
                }
                if horizon.is_strategic() && !self.strategic_available {
                    if self.backlog.len() < LATTICE_MAX_BACKLOG {
                        self.backlog.insert(slot);
                    }
                    continue;
                }
                self.backlog.remove(&slot);
                let question = Question {
                    target: input.target.clone(),
                    domain: LATTICE_DOMAIN.to_string(),
                    horizon,
                };
                let reputation = self.calibrator.weights();
                let routed = match route(
                    &self.population,
                    &question,
                    (!reputation.is_empty()).then_some(reputation),
                ) {
                    Ok(r) => r,
                    Err(e) => {
                        refused.push((input.target.clone(), e.message().to_string()));
                        continue;
                    }
                };
                if routed.fallback {
                    fallbacks += 1;
                }
                match issue(
                    Lane::Central,
                    &input,
                    horizon,
                    &self.population,
                    &routed,
                    self.calibrator.calibration(horizon, now),
                    now,
                ) {
                    Ok(made) => {
                        let id = made.forecast.forecast_id.clone();
                        self.current.insert(slot, (now, made.forecast.expires_at));
                        self.pending.insert(
                            id.clone(),
                            Pending {
                                subject: target.subject.clone(),
                                horizon,
                                issued_at: now,
                                model_means: made.model_means,
                                quantiles: made.quantiles,
                                p_up: made.p_up,
                                reference: made.reference,
                                regime: target.regime.clone(),
                                domain: question.domain.clone(),
                            },
                        );
                        if surprised {
                            woken.push(id);
                        }
                        // The router's fan-out: a surprise is put to every
                        // kind of solver, and so is a promoted state vector.
                        // A subject the NOW Brain promoted nothing for and
                        // was not surprised by raises no task.
                        let trigger = if surprised {
                            Some(ForecastTrigger::Surprise)
                        } else {
                            target.now_return.map(|_| ForecastTrigger::StateVector)
                        };
                        if let Some(trigger) = trigger {
                            tasks.extend(tasks_for(
                                &target.subject,
                                horizon,
                                trigger,
                                now,
                                &mut refused,
                            ));
                        }
                        chain.push(made.forecast);
                    }
                    Err(e) => refused.push((input.target.clone(), e.message().to_string())),
                }
            }
            let fields: Vec<&qip_contracts::forecast::ForecastFields> =
                chain.iter().map(|f| f.fields()).collect();
            inconsistencies.extend(constrain(&fields));
            issued.extend(chain);
        }
        while self.pending.len() > LATTICE_MAX_PENDING {
            let oldest = self
                .pending
                .iter()
                .min_by_key(|(id, p)| (p.issued_at, (*id).clone()))
                .map(|(id, _)| id.clone());
            let Some(id) = oldest else { break };
            self.pending.remove(&id);
            abandoned.push(id);
        }
        // `current` is bounded by subjects seen times four horizons; forget
        // a slot whose forecast expired and whose subject no longer appears.
        let present: BTreeSet<&str> = by_subject.keys().copied().collect();
        self.current
            .retain(|(s, _), (_, exp)| *exp > now || present.contains(s.as_str()));
        let slotted: BTreeSet<&str> = self.current.keys().map(|(s, _)| s.as_str()).collect();
        self.regime_returns
            .retain(|s, _| present.contains(s.as_str()) || slotted.contains(s.as_str()));
        self.regime_seen
            .retain(|s, _| present.contains(s.as_str()) || slotted.contains(s.as_str()));

        // A forecast that cannot project is refused on the record rather than
        // dropped from `states` silently, which would leave the two lists
        // different lengths with no explanation.
        let mut states = Vec::with_capacity(issued.len());
        for forecast in &issued {
            match forecast.state() {
                Ok(state) => states.push(state),
                Err(e) => refused.push((forecast.target.clone(), e.message().to_string())),
            }
        }

        LatticeReview {
            cycle: inputs.cycle,
            at: now,
            issued,
            states,
            woken,
            fallbacks,
            scored,
            inconsistencies,
            abandoned,
            refused,
            backlog: self.backlog.len(),
            tasks,
            signals_read,
            weights,
            scorecards: LatticeHorizon::ALL
                .iter()
                .filter_map(|h| {
                    self.calibrator
                        .scorecard(*h)
                        .map(|c| (h.as_str().to_string(), *c))
                })
                .collect(),
        }
    }
}

impl LatticeStage {
    /// What the row specialists read for `target`: the regime drifts this
    /// stage has learned (as a drift per day in the target's units), and the
    /// flow, catalyst and claims the composition root handed the pass.
    fn context_for(
        &self,
        target: &LatticeTarget,
        signals: &LatticeSignals,
        input: &TargetInput,
    ) -> ForecastContext {
        let bar_days = bar_days(target).unwrap_or(1.0);
        let regime_drifts = self
            .regime_drifts(&target.subject)
            .into_iter()
            .map(|(regime, per_bar)| (regime, per_bar * input.level / bar_days))
            .collect();
        ForecastContext {
            flow_imbalance: signals.flow_imbalance.get(&target.subject).copied(),
            pending_catalyst: signals.pending_catalyst.clone(),
            regime: Some(target.regime.clone()),
            regime_drifts,
            structural_claims: signals
                .structural_claims
                .get(&target.subject)
                .cloned()
                .unwrap_or_default(),
        }
    }
}

/// The mean spacing of a target's closes in days, or `None` where there are
/// not two closes or they do not advance.
fn bar_days(t: &LatticeTarget) -> Option<f64> {
    let (first, last) = (t.closes.first()?.0, t.closes.last()?.0);
    if t.closes.len() < 2 {
        return None;
    }
    let bar_days = last.since(first).as_days_f64() / (t.closes.len() - 1) as f64;
    (bar_days.is_finite() && bar_days > 0.0).then_some(bar_days)
}

/// The forecast inputs for one target, or `None` where its history is too
/// thin to state a variance. The NOW Brain's latent return, where promoted,
/// supplies the drift and the uncertainty about the level — the higher-level
/// state constraining every horizon — and the observed bar returns supply
/// the variance the target gains per day — the microstructure constraining
/// the higher rows.
fn target_input(t: &LatticeTarget) -> Option<TargetInput> {
    let &(last_at, level) = t.closes.last()?;
    if t.closes.len() <= LATTICE_MIN_RETURNS || !(level.is_finite() && level > 0.0) {
        return None;
    }
    let returns: Vec<f64> = t
        .closes
        .windows(2)
        .filter(|w| w[0].1 > 0.0)
        .map(|w| (w[1].1 - w[0].1) / w[0].1)
        .collect();
    if returns.len() < LATTICE_MIN_RETURNS {
        return None;
    }
    let bar_days = bar_days(t)?;
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let var = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let (drift, level_variance, confidence) = match t.now_return {
        Some((m, v, c)) => (Some(m * level / bar_days), v * level * level, c),
        None => (None, 0.0, 0),
    };
    Some(TargetInput {
        target: format!("{}/close", t.subject),
        level,
        level_variance,
        drift_per_day: drift,
        variance_per_day: var * level * level / bar_days,
        regime_confidence_bp: confidence,
        held_quantity: t.held_quantity,
        evidence: vec![format!(
            "{}#{}@{}",
            crate::now_stage::BAR_SOURCE,
            t.subject,
            last_at
        )],
        context: ForecastContext::default(),
    })
}

/// Test seams. Kept below every shipped item: the acceptance suite's source
/// scans read a file only up to its first test-only attribute.
#[cfg(test)]
impl LatticeStage {
    /// Set a forecast slot's issue and expiry, for a DECIDE test that needs a
    /// tactical forecast in a given state of its life.
    pub(crate) fn set_slot(
        &mut self,
        subject: &str,
        horizon: LatticeHorizon,
        issued: Timestamp,
        expires: Timestamp,
    ) {
        self.current
            .insert((subject.to_string(), horizon), (issued, expires));
    }

    /// The calibrator, for a test that seeds resolved scores.
    pub(crate) fn calibrator_mut(&mut self) -> &mut Calibrator {
        &mut self.calibrator
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thin_target(subject: &str, at: Timestamp) -> LatticeTarget {
        LatticeTarget {
            subject: subject.to_string(),
            closes: vec![(at, 100.0)],
            regime: "calm".to_string(),
            held_quantity: 0.0,
            now_return: None,
        }
    }

    /// R12-WORLD-9024, on the path that produces the veto in a running
    /// binary. DECIDE sees an expired tactical forecast only when the pass
    /// could not reissue a due slot: target_input refused it, the subject
    /// was cut by LATTICE_MAX_SUBJECTS, or routing or issuing failed. The
    /// slot survives to DECIDE only through the `present` clause of the
    /// retain at the end of `run`. The DECIDE test in platform.rs plants the
    /// slot by hand and never runs the pass, so dropping that clause left
    /// every test green while the veto became unreachable: an unrefreshed
    /// forecast would read "never forecast", and the thesis would size at
    /// the full bound exactly when the lattice stood behind it least.
    /// Mutation: the retain reduced to `*exp > now` fails the last
    /// assertion here.
    #[test]
    fn a_due_tactical_slot_the_pass_could_not_reissue_survives_the_pass_and_still_vetoes() {
        let now = Timestamp::from_secs(1_760_000_100);
        let mut stage = LatticeStage::new().expect("the stage builds");
        stage.set_slot(
            "AAPL",
            LatticeHorizon::HoursDays,
            now.saturating_sub(Duration::from_days(2)),
            now.saturating_sub(Duration::from_days(1)),
        );
        let target = thin_target("AAPL", now);
        // Premises: the slot is expired before the pass, and the pass cannot
        // reissue it, because one close is too few returns to forecast on.
        assert!(matches!(
            stage.tactical_staleness("AAPL", now),
            Some(Err(_))
        ));
        assert!(target_input(&target).is_none());

        let _ = stage.run(
            LatticeInputs {
                cycle: 1,
                targets: vec![target],
                surprised: BTreeSet::new(),
            },
            now,
        );

        assert!(
            matches!(
                stage.tactical_staleness("AAPL", now),
                Some(Err(ref refusal)) if refusal.contains("expired")
            ),
            "the pass dropped an unrefreshed expired slot for a subject still in it, so DECIDE \
             reads the subject as never forecast and sizes it at the full bound"
        );
    }

    /// The other half of the same retain: the slot table is bounded by the
    /// subjects the pass still sees. An expired slot whose subject has left
    /// the pass is forgotten, so the veto above cannot become a slot nobody
    /// ever clears. Mutation: the retain made to keep every slot fails here.
    #[test]
    fn an_expired_slot_whose_subject_has_left_the_pass_is_forgotten() {
        let now = Timestamp::from_secs(1_760_000_100);
        let mut stage = LatticeStage::new().expect("the stage builds");
        stage.set_slot(
            "AAPL",
            LatticeHorizon::HoursDays,
            now.saturating_sub(Duration::from_days(2)),
            now.saturating_sub(Duration::from_days(1)),
        );
        assert!(stage.tactical_staleness("AAPL", now).is_some());

        let _ = stage.run(
            LatticeInputs {
                cycle: 1,
                targets: vec![thin_target("MSFT", now)],
                surprised: BTreeSet::new(),
            },
            now,
        );

        assert_eq!(stage.tactical_staleness("AAPL", now), None);
    }

    /// Daily closes ending at `at`, enough for the lattice to forecast on,
    /// with the NOW Brain's latent return where one is promoted.
    fn forecastable_target(
        subject: &str,
        at: Timestamp,
        now_return: Option<(f64, f64, u32)>,
    ) -> LatticeTarget {
        let closes = (0..40)
            .map(|day: i64| {
                let wiggle = ((day * 7919) % 13) as f64 / 13.0 - 0.5;
                (
                    at.saturating_sub(Duration::from_days(39 - day)),
                    100.0 + wiggle,
                )
            })
            .collect();
        LatticeTarget {
            subject: subject.to_string(),
            closes,
            regime: "calm".to_string(),
            held_quantity: 0.0,
            now_return,
        }
    }

    /// R12-WORLD-10091: the forecast router fans each forecast the pass
    /// issues out to every kind of solver. A surprise is surprise-triggered,
    /// a promoted state vector is state-vector-triggered, and a subject with
    /// neither raises no task. The microsecond horizon, the cell's, is never
    /// put from the centre. A second pass with every slot still current asks
    /// nothing again, so the journal does not carry the same questions every
    /// cycle.
    ///
    /// Mutations: drop a solver kind; route the microsecond horizon too;
    /// mark every task state-vector; fan out an unpromoted subject; issue
    /// tasks for current slots too.
    #[test]
    fn a_surprise_fans_one_forecast_task_per_central_horizon_to_every_member_kind() {
        let now = Timestamp::from_secs(1_760_000_100);
        let promoted = Some((0.001, 0.0001, 7_000));
        let mut stage = LatticeStage::new().expect("the stage builds");
        let review = stage.run(
            LatticeInputs {
                cycle: 1,
                targets: vec![
                    forecastable_target("AAPL", now, None),
                    forecastable_target("MSFT", now, promoted),
                    forecastable_target("IBM", now, None),
                ],
                surprised: BTreeSet::from(["AAPL".to_string()]),
            },
            now,
        );
        let issued_horizons = |subject: &str| -> BTreeSet<String> {
            review
                .issued
                .iter()
                .filter(|f| f.target == format!("{subject}/close"))
                .map(|f| LatticeHorizon::of(f.horizon).as_str().to_string())
                .collect()
        };
        let of = |subject: &str| -> Vec<&ForecastTask> {
            review
                .tasks
                .iter()
                .filter(|t| t.subject == subject)
                .collect()
        };
        for subject in ["AAPL", "MSFT"] {
            let horizons = issued_horizons(subject);
            // Premise: the lattice issued forecasts for the subject.
            assert!(!horizons.is_empty(), "{subject}: nothing was issued");
            let tasks = of(subject);
            let pairs: BTreeSet<(String, ForecastSolver)> = tasks
                .iter()
                .map(|t| (t.horizon.clone(), t.solver))
                .collect();
            assert_eq!(
                tasks.len(),
                horizons.len() * ForecastSolver::ALL.len(),
                "{subject}: not one task per issued horizon and solver kind"
            );
            assert_eq!(pairs.len(), tasks.len(), "{subject}: a repeated task");
            for horizon in &horizons {
                for solver in ForecastSolver::ALL {
                    assert!(
                        pairs.contains(&(horizon.clone(), solver)),
                        "{subject}: no {} task at {horizon}",
                        solver.as_str()
                    );
                }
            }
            for task in &tasks {
                assert_ne!(
                    task.horizon,
                    LatticeHorizon::MicrosecondsMs.as_str(),
                    "the centre routed the cell's microsecond horizon"
                );
                assert_eq!(task.due_by, task.issued_at.saturating_add(task.span));
            }
        }
        assert!(
            of("AAPL")
                .iter()
                .all(|t| t.trigger == ForecastTrigger::Surprise)
        );
        assert!(
            of("MSFT")
                .iter()
                .all(|t| t.trigger == ForecastTrigger::StateVector)
        );
        // Premise: IBM was forecast, so its silence is the trigger's doing.
        assert!(
            !issued_horizons("IBM").is_empty(),
            "IBM: nothing was issued"
        );
        assert!(
            of("IBM").is_empty(),
            "an unpromoted, unsurprised subject was fanned out"
        );

        // A later pass with every slot still current asks nothing again.
        let again = stage.run(
            LatticeInputs {
                cycle: 2,
                targets: vec![forecastable_target("MSFT", now, promoted)],
                surprised: BTreeSet::new(),
            },
            now.saturating_add(Duration::from_secs(1)),
        );
        assert!(
            again.tasks.is_empty(),
            "{} tasks re-asked",
            again.tasks.len()
        );
    }

    /// The tasks are a journaled record, so they must survive the journal's
    /// encoding: a reader replaying the log must see the same questions the
    /// router asked, solver, trigger and due instant included. A task field
    /// dropped from the serde shape would leave every in-memory test green
    /// while the replayed record asked nothing.
    ///
    /// Mutation: add `#[serde(skip)]` to `LatticeReview::tasks`; the
    /// round-trip then returns no tasks and this fails.
    #[test]
    fn the_forecast_tasks_on_a_journaled_review_survive_a_round_trip() {
        let now = Timestamp::from_secs(1_760_000_100);
        let mut stage = LatticeStage::new().expect("the stage builds");
        let review = stage.run(
            LatticeInputs {
                cycle: 1,
                targets: vec![forecastable_target("AAPL", now, None)],
                surprised: BTreeSet::from(["AAPL".to_string()]),
            },
            now,
        );
        // Premise: the pass raised tasks, so an empty round trip is a loss.
        assert!(!review.tasks.is_empty(), "the pass raised no tasks");
        let text = serde_json::to_string(&review).expect("a review encodes");
        let back: LatticeReview = serde_json::from_str(&text).expect("a review decodes");
        assert_eq!(back.tasks, review.tasks);
    }
}
