//! The evolution brain, turning: search, score against history, register.
//!
//! Until this module, every driver of the strategy foundry was a test. The
//! grammar could write candidates, the compiler could admit them, the trial
//! ledger could count them — and no running process ever asked. The audit's
//! phrase was "the evolution brain never turns", and this is the crank.
//!
//! One round, on a cadence measured in research cycles:
//!
//! 1. **Sense.** The engine polls its data adapter, hands every record to
//!    [`Platform::observe`] — the research node ran blind before this, which
//!    its own cycle reports said plainly — and tees closed bars into a bounded
//!    per-instrument history.
//! 2. **Search.** The foundry proposes candidates over the bar-derivable
//!    catalogue. The same catalogue drives generation, compilation and
//!    evaluation, so a candidate that references anything the harness cannot
//!    compute fails compilation before it can waste an evaluation.
//! 3. **Score.** Each admitted candidate runs through the backtester on the
//!    subject's own observed history — real bars this process saw, not a
//!    fixture — producing holdout returns, purged folds and a leakage audit
//!    built from the harness's own trace.
//! 4. **Register.** Survivors enter the strategy factory on the bottom rung
//!    with the search's true trial count attached. Promotion stays the
//!    factory's and the gates' decision; nothing here can move a strategy up
//!    a rung, which is the property that makes an automated search safe to
//!    leave running.
//!
//! # What a round refuses
//!
//! Too little history is not evidence: a subject below the minimum bar count
//! is skipped, and a candidate whose holdout would be shorter than the
//! configured floor is discarded rather than registered on a sliver. The
//! trial count still rises for every scored candidate, discarded or not —
//! that is the whole point of the ledger.

use crate::learning::{
    ArtifactRestore, LearningConfig, LearningDesk, LearningRound, LearningStats,
};
use crate::succession::{ChallengeSummary, SuccessionDesk, SuccessionStats};
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, ObjectId, Timestamp};
use qip_evolution::challenger::ChallengerPolicy;
use qip_evolution::cost_model::NetReturns;
use qip_evolution::generate::Candidate;
use qip_evolution::grammar::Grammar;
use qip_evolution::palette::FeaturePalette;
use qip_financial::history::UniverseHistory;
use qip_financial::universe::Universe;
use qip_kernel::campaign_results::{
    CandidateResult, CandidateVerdict, HoldoutStatistics, ResearchCampaignResults,
};
use qip_kernel::central::factory::AlphaFamily;
use qip_kernel::central::foundry::{HoldoutInputs, StrategyFoundry, recorded_manifest};
use qip_kernel::platform::Platform;
use qip_lifecycle::evidence::{CrossValidationRun, FeatureTiming, LeakageAudit};
use qip_market::bar::Bar;
use qip_market_ingestion::adapter::{DataAdapter, SensedRecord};
use qip_simulation_engine::backtest::{BacktestConfig, Backtester};
use qip_simulation_engine::clock::{ExecutionAssumptions, SimulationClock};
use qip_simulation_engine::harness::{CompiledHarness, WARM_UP_BARS, bar_catalogue};
use qip_simulation_engine::validation::PurgedSplit;
use qip_strategy::compile::StrategyCompiler;
use std::collections::BTreeMap;

use crate::campaign::{self, Assembly, CampaignConfig, CampaignSummary, StreamProvenance};
use crate::connectors::ConnectorArm;
use qip_data_finder::admission::{AdmittedSource, StandingAdmission};
use qip_data_finder::campaign::{ConcentrationVerdict, assess_concentration};
use qip_data_finder::reference::SourceOrigin;
use qip_financial::quality::LicensingClass;
pub use qip_kernel::risk_pca::CardProvenance;
use qip_market_ingestion::connector::SourceManifest;

/// How the evolution loop is tuned. Every knob is a policy with a reason,
/// not a magic number discovered in a constructor.
#[derive(Clone, Debug)]
pub struct EvolutionConfig {
    /// Run a round every this many research cycles. Zero disables the loop
    /// entirely, which is a deployment's honest way of saying "search
    /// elsewhere" rather than an undocumented environment variable.
    pub every_cycles: u64,
    /// Candidates proposed per round. Small on purpose: the trial ledger
    /// deflates every holdout by the search size, so an enormous round buys
    /// mostly deflation.
    pub candidates: usize,
    /// Bars a subject must have before it is worth searching on. Below this
    /// the holdout is a sliver and every verdict is noise.
    pub minimum_bars: usize,
    /// Fraction of the return series held out as the final unseen tail.
    pub holdout_fraction: f64,
    /// The largest weight the evaluation lets a signal take.
    pub max_weight: f64,
    /// Bars kept per instrument. Bounded so a long-running research node's
    /// memory is a function of configuration, not uptime.
    pub history_cap: usize,
    /// Challengers minted from the champion each round.
    ///
    /// Small for the same reason `candidates` is, and for one more: every
    /// challenger is folded into the same trial ledger, so a large challenge
    /// round deflates the holdout of everything the generative search finds
    /// alongside it.
    pub challengers: usize,
    /// How the learning desk is tuned.
    ///
    /// Carried here rather than hard-coded inside the desk so a deployment can
    /// turn it off and a test can reach it. A knob nothing can set is a
    /// constant with a longer name.
    pub learning: LearningConfig,
    /// The alpha family every sweep this engine runs is declared to harvest
    /// (§26.1's `family`; §19.2's tier input), and the family the compliance
    /// register judges its promotions by (R12-GOV-6116). The default is
    /// [`BAR_SWEEP_ALPHA_FAMILY`], the declaration committed beside the sweep
    /// it describes. Never read from the environment or a tfvars entry
    /// (decision 33.308): a deploy setting that named the family would choose
    /// its own judge. `None` is an undeclared sweep, and an armed register
    /// refuses its promotions.
    pub alpha_family: Option<AlphaFamily>,
}

/// The alpha family the deep brain's bar sweep harvests (R12-GOV-6116,
/// decision 33.308), declared here beside the sweep's definition in
/// [`EvolutionEngine`]'s foundry: a single-instrument search over closed-bar
/// features (`return_1`, `momentum_5`, `volatility_10`, `range_frac`,
/// `above_momentum` — `qip_simulation_engine::harness::bar_catalogue`), so
/// its rules trade continuation or its absence across bar horizons, which is
/// `MomentumAndTrend` (§26.1). It sees no order flow, no second venue and no
/// carry, so no other family's source is in reach of its grammar. Changing
/// the grammar to reach one is a change to this line in the same commit.
pub const BAR_SWEEP_ALPHA_FAMILY: AlphaFamily = AlphaFamily::MomentumAndTrend;

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self {
            every_cycles: 4,
            candidates: 8,
            minimum_bars: minimum_bars_for_the_holdout_gate(0.25),
            holdout_fraction: 0.25,
            max_weight: 0.5,
            history_cap: 2048,
            challengers: 4,
            learning: LearningConfig::default(),
            alpha_family: Some(BAR_SWEEP_ALPHA_FAMILY),
        }
    }
}

impl EvolutionConfig {
    /// Read the two operator-facing knobs from the environment.
    pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Self> {
        let mut config = Self::default();
        if let Some(raw) = lookup("QIP_DEEPBRAIN_EVOLUTION_EVERY") {
            config.every_cycles = raw.trim().parse().map_err(|_| {
                Error::invalid(format!(
                    "QIP_DEEPBRAIN_EVOLUTION_EVERY is {raw:?}, not a cycle count; 0 disables \
                     the evolution loop"
                ))
            })?;
        }
        if let Some(raw) = lookup("QIP_DEEPBRAIN_EVOLUTION_CANDIDATES") {
            let parsed: usize = raw.trim().parse().map_err(|_| {
                Error::invalid(format!(
                    "QIP_DEEPBRAIN_EVOLUTION_CANDIDATES is {raw:?}, not a candidate count"
                ))
            })?;
            if parsed == 0 {
                return Err(Error::invalid(
                    "a round of zero candidates is not a smaller search; set \
                     QIP_DEEPBRAIN_EVOLUTION_EVERY=0 to disable the loop instead",
                ));
            }
            config.candidates = parsed;
        }
        Ok(config)
    }
}

/// The most refusal reasons one round's summary carries.
///
/// A bound rather than none: the reasons reach an operator's cycle line, and
/// a round that refused a hundred candidates would otherwise write a hundred
/// paragraphs to it.
const MAX_REFUSALS_REPORTED: usize = 4;

/// The least history a search may run on, derived from the gate that will
/// judge what it finds.
///
/// The holdout gate refuses a Sharpe computed on fewer than
/// `HoldoutPolicy::minimum_observations` held-out observations — a year of
/// daily bars, below which the standard error is too wide to say anything.
/// Only `holdout_fraction` of a run's bars are held out, so the run needs the
/// whole of that divided by the fraction before it can possibly clear the
/// check.
///
/// # Why this is derived and not chosen
///
/// It was `WARM_UP_BARS * 6` — about 188 bars, which holds out 47 against a
/// minimum of 250. Every round before roughly a thousand bars therefore
/// registered candidates the gate *structurally could not admit*, and that
/// was not merely wasted work: every candidate is charged to the family's
/// cumulative trial count, and the count deflates the Sharpe every later
/// candidate is judged against. A search that cannot pass still raises the
/// bar for the searches that could, so the early futile rounds were making
/// the later real ones harder, permanently and silently. That is the
/// multiple-comparisons problem the trial book exists to police, arriving
/// through the one door nobody was watching.
///
/// Derived from `HoldoutPolicy` rather than written down again, so a change
/// to the gate's minimum moves this with it. Two constants that must agree
/// and are maintained apart are two constants that will eventually disagree.
fn minimum_bars_for_the_holdout_gate(holdout_fraction: f64) -> usize {
    let needed = qip_lifecycle::gates::HoldoutPolicy::default().minimum_observations;
    let from_gate = (needed as f64 / holdout_fraction).ceil() as usize;
    // The harness still needs its warm-up before the first bar a strategy can
    // act on, so the floor is whichever is larger.
    from_gate.max(WARM_UP_BARS * 6)
}

/// What one round did, for the operator's cycle line.
#[derive(Clone, Debug, Default)]
pub struct RoundSummary {
    pub subject: String,
    pub proposed: usize,
    pub admitted: usize,
    pub registered: usize,
    pub discarded: usize,
    /// Candidates the holdout gate admitted, so they left `Candidate` for the
    /// first rung of the ladder.
    pub promoted: usize,
    /// Why the gate refused, one entry per refusal up to
    /// [`MAX_REFUSALS_REPORTED`].
    pub gate_refusals: Vec<String>,
    /// Candidates the holdout gate refused. Not a failure of the round: the
    /// gate doing its work is the point, and a search whose every candidate
    /// is refused is a search that found nothing worth funding — which is a
    /// result, and one nothing recorded before this counted it.
    pub gate_refused: usize,
    /// Candidates registered and *not* put in front of the holdout gate,
    /// because the subject's data class is backed by fewer independent
    /// sources than §22.3 requires for promotion past validation (rule 31).
    /// They stay `Candidate`; nothing about them was judged, and the count
    /// says so rather than folding them into `gate_refused`.
    pub held_back: usize,
    /// The concentration verdict the round applied, where a round ran.
    pub concentration: Option<ConcentrationVerdict>,
    /// The search's cumulative trial count after this round — the number
    /// every holdout is deflated by.
    pub trials: usize,
    /// What the champion/challenger contest concluded, where one ran.
    pub challenge: Option<ChallengeSummary>,
    /// Candidates whose edge was re-measured against reacting counterparties
    /// (ADR 0059). Measured on the ones that produced evidence, not on every
    /// candidate generated: two extra simulator runs each is a cost worth
    /// paying on a shortlist and not on a search.
    pub crowding_measured: usize,
    /// Of those, how many saw their edge change sign under company.
    ///
    /// **Reported, never acted on.** The panel is uncalibrated and the runs
    /// say so; refusing a candidate on this number would be a promotion
    /// decision made on parameters nobody measured. ADR 0059 names what would
    /// have to change first.
    pub crowding_inverted: usize,
    /// Of those, how many faced a panel that placed no order at all. A
    /// comparison the counterparties sat out is not evidence of robustness,
    /// and reading the cost without this number is how it would be mistaken
    /// for some.
    pub crowding_uncontested: usize,
    /// Of those, how many left the strategy's fills at exactly the price they
    /// had — the panel traded and the book did not move.
    ///
    /// Counted separately from `crowding_uncontested` because the two look
    /// alike in the cost and are different facts: one is a panel that did not
    /// show up, the other a panel whose takers did not outlast the displayed
    /// depth at the touch. **Neither is evidence that the edge survives
    /// company**, and a zero cost read without them says exactly that.
    ///
    /// This is not hypothetical. On the committed synthetic tape the panel
    /// places thousands of orders per round and every comparison comes back
    /// with a cost of zero to the last digit, because the book's displayed
    /// size at the touch is far larger than the panel's clips. ADR 0059 names
    /// that as one of the two things that would make the decision wrong, and
    /// the honest response is to count it rather than enlarge the panel until
    /// the number moves — which would be tuning an uncalibrated model until it
    /// said something.
    pub crowding_unmoved: usize,
    /// One line per measurement, up to [`MAX_REFUSALS_REPORTED`], each opening
    /// with the calibration statement its run carried.
    pub crowding: Vec<String>,
    /// Registered candidates whose largest position was put through the
    /// standard scenario library (ADR 0408). **Measured, never gated**: no
    /// tolerance for a candidate's stressed loss has been given.
    pub stress_measured: usize,
    /// Of those, how many the factor model had no beta for, so no shock
    /// reached the position and the loss is the stressed exit alone.
    pub stress_unmodelled: usize,
    /// The worst stressed loss of the round, by scenario, as a fraction of
    /// the equity the candidate's run held when it carried the position.
    pub stress_worst: Option<(String, f64)>,
    /// Why a registered candidate was not stressed, up to
    /// [`MAX_REFUSALS_REPORTED`].
    pub stress_refusals: Vec<String>,
    /// The campaign the round's window was assembled through (§22.4), where
    /// a round ran: the id the manifest the backtest's inputs are recorded
    /// on was journaled under. Until 2026-10-31 the strategy turn backtested
    /// over bars taken straight from the engine's history, so the window a
    /// candidate's holdout was scored on was referenced on no ledger and
    /// described by no manifest; only the learning round went through the
    /// campaign. The cycle line and the tests read this to tell which
    /// campaign a round's backtest ran over.
    pub campaign: Option<CampaignSummary>,
    /// Why the round opened no campaign and searched nothing: the stream was
    /// refused at the door — a standing admission that stopped granting, or
    /// a source the platform holds no admission for. Carried on the round
    /// rather than returned as `None`, because `None` is "not this cycle",
    /// and a licence that lapsed must not read as a quiet cadence.
    pub refused_at_door: Option<String>,
}

impl RoundSummary {
    /// A round that opened no campaign because the door refused the stream.
    /// Every count stays at zero: nothing was proposed, searched or judged.
    pub fn refused_at_door(subject: &str, reason: impl Into<String>) -> Self {
        Self {
            subject: subject.to_string(),
            refused_at_door: Some(reason.into()),
            ..Self::default()
        }
    }

    pub fn describe(&self) -> String {
        if let Some(reason) = &self.refused_at_door {
            return format!(
                "evolution: no search on {} — refused at the door: {reason}",
                self.subject
            );
        }
        // The campaign clause closes the line so the counts an operator
        // scans for keep their place; a round that ran has a campaign.
        let campaign = self
            .campaign
            .as_ref()
            .map_or_else(String::new, |campaign| format!("; {}", campaign.describe()));
        format!(
            "evolution: {} proposed {} on {}, {} admitted, {} registered, {} discarded, \
             {} promoted, {} refused at the gate, {} held back ({}), {} trial(s) on the ledger",
            self.proposed,
            if self.proposed == 1 {
                "candidate"
            } else {
                "candidates"
            },
            self.subject,
            self.admitted,
            self.registered,
            self.discarded,
            self.promoted,
            self.gate_refused,
            self.held_back,
            self.concentration
                .as_ref()
                .map_or_else(|| "no concentration verdict".to_string(), |v| v.describe()),
            self.trials
        ) + &self.crowding_clause()
            + &self.stress_clause()
            + &campaign
    }

    /// Count one registered candidate's stress result.
    fn record_stress(&mut self, stress: std::result::Result<CandidateStress, String>) {
        match stress {
            Ok(stress) => {
                self.stress_measured += 1;
                if stress.unmodelled {
                    self.stress_unmodelled += 1;
                }
                let worse = self
                    .stress_worst
                    .as_ref()
                    .is_none_or(|(_, loss)| stress.worst_loss_fraction > *loss);
                if worse {
                    self.stress_worst = Some((stress.worst_scenario, stress.worst_loss_fraction));
                }
            }
            Err(why) => {
                if self.stress_refusals.len() < MAX_REFUSALS_REPORTED {
                    self.stress_refusals.push(why);
                }
            }
        }
    }

    /// What the scenario library found, appended to the round line; empty
    /// where nothing was stressed.
    fn stress_clause(&self) -> String {
        let Some((scenario, loss)) = &self.stress_worst else {
            return String::new();
        };
        format!(
            ", {} candidate(s) stressed with {} unmodelled, worst {scenario} at {:.2}% of \
             equity (measured, not gated: ADR 0408)",
            self.stress_measured,
            self.stress_unmodelled,
            loss * 100.0
        )
    }

    /// What the crowding measurement found, appended to the round line.
    ///
    /// Empty where nothing was measured, so a round that registered nothing
    /// does not carry a sentence about zero comparisons. The uncontested count
    /// is named beside the inversions on purpose: a panel that placed no order
    /// produces a difference of zero, which reads as a robust strategy and is
    /// a panel that sat the round out.
    fn crowding_clause(&self) -> String {
        if self.crowding_measured == 0 {
            return String::new();
        }
        format!(
            ", {} crowding comparison(s) with {} inverting, {} uncontested and {} leaving the \
             book unmoved (reported, not gated: ADR 0059)",
            self.crowding_measured,
            self.crowding_inverted,
            self.crowding_uncontested,
            self.crowding_unmoved
        )
    }
}

/// Running totals across the node's lifetime, for the shutdown report.
#[derive(Clone, Copy, Debug, Default)]
pub struct EvolutionStats {
    pub rounds: u64,
    pub registered: u64,
    pub discarded: u64,
}

/// Manifests the engine keeps for inspection.
pub const DOCUMENT_MANIFESTS_KEPT: usize = 256;

/// The crank. Owns the data adapter, the per-subject histories and foundries.
pub struct EvolutionEngine {
    config: EvolutionConfig,
    adapter: Box<dyn DataAdapter>,
    seed: u64,
    /// The instruments a backtest may trade.
    ///
    /// The same universe the platform was assembled with, and not a fresh
    /// empty one. A backtest against an empty universe rejects every order as
    /// an unknown instrument, fills nothing, and returns a perfectly flat
    /// equity curve -- which the gate then reads as a strategy with no
    /// volatility rather than as a strategy that never traded.
    universe: Universe,
    /// The platform's universe history as it stood when the current round
    /// began (R12-TICK-2090): membership by instant, delistings and venue
    /// outages, snapshotted in [`Self::maybe_turn`] so every candidate of one
    /// round is backtested against the same account of what was listed and
    /// which venue was out, a round never reads a delisting a later round
    /// learned of, and a backtest over a past window judges a candidate
    /// against the names that existed then rather than the survivors the
    /// present universe holds.
    universe_history: UniverseHistory,
    history: BTreeMap<String, Vec<Bar>>,
    foundries: BTreeMap<String, StrategyFoundry>,
    /// Fused posterior per instrument, as the tick desk last stated it
    /// ([`Self::set_priors`]); a subject absent from it searches at the
    /// neutral size.
    priors: BTreeMap<String, f64>,
    desk: SuccessionDesk,
    learning: LearningDesk,
    /// The tape source and provenance the Risk Brain's card is registered
    /// with by the first learning round (R12-RISK-4094), as the stream
    /// declared it at construction (decision 33.325). `None` once the card
    /// has been refused for good.
    risk_card: Option<(String, CardProvenance)>,
    stats: EvolutionStats,
    /// Source discovery (§7.4-§7.6.2), on its own cadence. `None` is the
    /// default and every deployment today: this engine states no view on
    /// where a candidate list comes from, and [`Self::with_discovery`] is
    /// the one door that attaches one.
    discovery: Option<crate::discovery::DiscoveryDesk>,
    /// The bounds every learning round's campaign runs under (§22.4).
    campaign_config: CampaignConfig,
    /// The licensing gate held open for a stream recorded from a shipped
    /// connector, with that connector's manifest — `None` for the
    /// synthetic exchange, a tape and an undeclared replay. Re-asked at
    /// every due learning round and copied into the platform's admission
    /// table before the campaign resolves its door, so the ledger's
    /// admission is the gate's current answer and a licence that lapses
    /// mid-run refuses the next round rather than the next restart.
    admission: Option<(StandingAdmission, SourceManifest)>,
    /// Catalogued connectors polled beside the own stream, each under its
    /// own standing gate, each referenced on the platform's ledger. Empty in
    /// every shipped deployment; see [`crate::connectors`].
    connectors: Vec<ConnectorArm>,
    /// Re-fetch the connector arms' referenced extents every this many
    /// cycles (R12-DATA-1037). Zero, the default, never does.
    refetch_every: u64,
    /// Scores each connector against the own stream (R12-DATA-2022, 2025,
    /// 1105). `None`, the default, observes and scores nothing.
    source_alpha: Option<crate::source_alpha::SourceAlphaDesk>,
    /// The latest version-2 manifests of accepted connector fetches
    /// (R12-DATA-8013), oldest first, bounded.
    document_manifests: std::collections::VecDeque<qip_financial::manifest::SourceManifest>,
    /// Where accepted manifests are kept beyond the bounded queue above
    /// (R12-DATA-8014). `None` — the default and every environment without a
    /// Spanner database — keeps only the queue.
    manifest_sink: Option<std::sync::Arc<dyn crate::manifest_registry::ManifestSink>>,
    /// Manifests the registry held a different version of: the bytes at
    /// that address changed. Counted, not fatal; the revision is journaled
    /// elsewhere and the registry keeps what was first read.
    manifest_revisions: u64,
}

impl std::fmt::Debug for EvolutionEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EvolutionEngine")
            .field("config", &self.config)
            .field("subjects", &self.history.len())
            .field("champions", &self.desk.champions())
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl EvolutionEngine {
    /// Build the crank.
    ///
    /// Refuses a configuration whose challenge round is empty rather than
    /// treating it as "challenges off": a desk that mints nothing still holds
    /// champions and still reports rounds, which reads as a comparison that
    /// happened and found nothing. `every_cycles = 0` is how a deployment says
    /// it does not want this loop, and it says so visibly.
    ///
    /// `provenance` is what the stream is, declared by whoever built it, and
    /// there is no default (decision 33.325): the adapter can say only
    /// whether its bytes are live or read back, and "live" is both the
    /// platform's simulation and a vendor's feed. The declaration is held to
    /// the adapter's own word — `Replayed` only over a replaying adapter,
    /// `Synthetic` or `Market` only over a live one — and a contradiction is
    /// refused here rather than stamped on a card. A `Market` declaration is
    /// further held to the catalogue: its card registers only once a standing
    /// admission is attached (`with_standing_admission`).
    pub fn new(
        config: EvolutionConfig,
        adapter: Box<dyn DataAdapter>,
        provenance: CardProvenance,
        seed: u64,
        universe: Universe,
    ) -> Result<Self> {
        let source = adapter.descriptor().name;
        match (provenance, adapter.provenance()) {
            (CardProvenance::Replayed, StreamProvenance::Replayed)
            | (CardProvenance::Synthetic | CardProvenance::Market, StreamProvenance::Live) => {}
            (declared, read) => {
                return Err(Error::invalid(format!(
                    "the stream {source} is declared {} and its adapter reports {read:?} bytes; a \
                     replay is declared replayed, and only a live stream is synthetic or market \
                     (decision 33.325, ADR 0057)",
                    declared.as_str()
                )));
            }
        }
        let desk = SuccessionDesk::new(config.challengers, ChallengerPolicy::default())?;
        let config_learning = config.learning.clone();
        Ok(Self {
            config,
            adapter,
            seed,
            universe,
            universe_history: UniverseHistory::new(),
            history: BTreeMap::new(),
            foundries: BTreeMap::new(),
            priors: BTreeMap::new(),
            desk,
            learning: LearningDesk::new(config_learning, seed).requiring_provenance(),
            stats: EvolutionStats::default(),
            discovery: None,
            campaign_config: CampaignConfig::standard()?,
            admission: None,
            connectors: Vec::new(),
            refetch_every: 0,
            source_alpha: None,
            document_manifests: std::collections::VecDeque::new(),
            manifest_sink: None,
            manifest_revisions: 0,
            risk_card: Some((source, provenance)),
        })
    }

    /// Poll `arm` beside the own stream on every sense, under its own gate,
    /// with every fetch referenced on the platform's ledger. May be called
    /// once per source; the configuration refuses a source named twice.
    pub fn with_connector(mut self, arm: ConnectorArm) -> Self {
        self.connectors.push(arm);
        self
    }

    /// The connector arms, for the banner and the tests.
    pub fn connectors(&self) -> &[ConnectorArm] {
        &self.connectors
    }

    /// Hold the licensing gate open for the connector source this engine's
    /// stream was recorded from, so every learning round researches through
    /// the catalogue door under that source's admission.
    ///
    /// The composition root opens the gate — `StandingAdmission::open`,
    /// which refuses a source whose terms are unread — and hands it here
    /// with the source's shipped manifest, after giving the replay that
    /// source's name and class. Nothing about a stream is admitted by this
    /// call: the gate is re-asked on every due round, and its refusal is a
    /// round refused at the door.
    pub fn with_standing_admission(
        mut self,
        admission: StandingAdmission,
        manifest: SourceManifest,
    ) -> Self {
        self.admission = Some((admission, manifest));
        self
    }

    /// Re-fetch every arm's referenced extents every `every` cycles; zero
    /// disables the pass.
    pub fn with_refetch(mut self, every: u64) -> Self {
        self.refetch_every = every;
        self
    }

    /// Run a re-fetch pass over every connector arm if this cycle is on its
    /// cadence; `Ok(None)` otherwise. A licence refusal stops the pass and
    /// is returned, as a poll's does.
    pub fn maybe_refetch(
        &mut self,
        platform: &mut Platform,
        cycle: u64,
        now: Timestamp,
    ) -> Result<Option<Vec<qip_data_finder::refetch::ReFetchFinding>>> {
        if self.refetch_every == 0 || !cycle.is_multiple_of(self.refetch_every) {
            return Ok(None);
        }
        let mut findings = Vec::new();
        for arm in &mut self.connectors {
            findings.extend(arm.refetch(platform, crate::connectors::REFETCH_BUDGET, now)?);
        }
        Ok(Some(findings))
    }

    /// A replay of a past document asks every arm's source for the extents it
    /// touches again and compares their hash with the one first read
    /// (R12-DATA-8018). Not on the cadence of [`Self::maybe_refetch`]: the
    /// replay is the trigger, so a replay never reads a stored copy of what a
    /// provider can serve again. A licence refusal stops the pass.
    pub fn refetch_for_replay(
        &mut self,
        platform: &mut Platform,
        subjects: &std::collections::BTreeSet<String>,
        period: qip_data_finder::reference::DataPeriod,
        now: Timestamp,
    ) -> Result<Vec<qip_data_finder::refetch::ReFetchFinding>> {
        let mut findings = Vec::new();
        for arm in &mut self.connectors {
            findings.extend(arm.refetch_for_replay(platform, subjects, period, now)?);
        }
        Ok(findings)
    }

    /// Score every connector arm against the own stream every `every`
    /// cycles; zero attaches nothing, so nothing is observed either.
    pub fn with_source_alpha(mut self, every: u64) -> Self {
        self.source_alpha = (every > 0).then(|| crate::source_alpha::SourceAlphaDesk::new(every));
        self
    }

    /// Rebuild the attached desk's score history from the log (R12-EVID-8108).
    /// Zero when no desk is attached.
    pub fn restore_source_alpha(&mut self, platform: &Platform) -> Result<usize> {
        match self.source_alpha.as_mut() {
            Some(desk) => desk.restore(&platform.source_alpha_rounds()?),
            None => Ok(0),
        }
    }

    /// The source-alpha desk, when one is attached.
    /// The manifests of the connector fetches accepted most recently.
    pub fn document_manifests(
        &self,
    ) -> impl Iterator<Item = &qip_financial::manifest::SourceManifest> {
        self.document_manifests.iter()
    }

    /// Read the scout bucket's immutable connector records and keep each valid
    /// record's manifest through [`Self::keep_manifest`] (R12-DATA-8014,
    /// decision 33.101, ADR 0144 decision 4). Objects that fail validation are
    /// absent and counted, never registered.
    pub fn absorb_scout_bucket(
        &mut self,
        store: &dyn qip_storage::BlobStore,
    ) -> Result<crate::scout_records::ScoutBucketRound> {
        let read = crate::scout_records::read_scout_bucket(store)?;
        self.keep_scout_bucket(read)
    }

    /// Keep the manifests of an already read scout bucket pass through
    /// [`Self::keep_manifest`]: the registry sink is written first and the
    /// bounded queue second, so a bucket record never reaches the queue
    /// without the registry taking it (the Knowledge Persistence Invariant).
    pub fn keep_scout_bucket(
        &mut self,
        read: crate::scout_records::ScoutBucketRead,
    ) -> Result<crate::scout_records::ScoutBucketRound> {
        let rejected = read.rejected.len();
        let mut kept = 0;
        for record in &read.valid {
            Self::keep_manifest(
                &mut self.document_manifests,
                self.manifest_sink.as_deref(),
                &mut self.manifest_revisions,
                record.manifest().clone(),
            )?;
            kept += 1;
        }
        Ok(crate::scout_records::ScoutBucketRound { kept, rejected })
    }

    pub fn source_alpha(&self) -> Option<&crate::source_alpha::SourceAlphaDesk> {
        self.source_alpha.as_ref()
    }

    /// Score the sources if this cycle is on the desk's cadence, and put the
    /// round on the log so a replay reads back the scores it produced
    /// (R12-EVID-8108). A write the log refuses is raised with the round
    /// already scored; the caller decides whether that stops anything.
    pub fn maybe_score_sources(
        &mut self,
        platform: &mut Platform,
        cycle: u64,
        now: Timestamp,
    ) -> (Option<crate::source_alpha::SourceAlphaRound>, Result<()>) {
        // What LEARN last attributed to each source's decisions goes to the
        // desk before it scores, so the round carries it (R12-DATA-2025).
        // A grouping that cannot be built leaves the previous figures.
        if let (Some(desk), Some(pass)) = (self.source_alpha.as_mut(), platform.last_attribution())
            && let Ok(figures) =
                qip_kernel::source_decision_attribution::decision_contributions(pass)
        {
            desk.observe_decisions(figures);
        }
        let round = self
            .source_alpha
            .as_mut()
            .and_then(|desk| desk.maybe_score(cycle, now));
        // A round that scored no pair and carries no new decision figure is
        // not journaled: on a node with no connector arm that is most
        // rounds, the topic is kept indefinitely, and an empty record a
        // cycle is log growth that explains nothing. A round whose
        // attributed figures changed is journaled even with no pair scored
        // (R12-DATA-2025): no committed environment configures an arm, so
        // gating on scored pairs alone computed each source's realised
        // contribution to its decisions every cycle and dropped it.
        let due = round.as_ref().filter(|round| {
            !round.scores.is_empty()
                || self
                    .source_alpha
                    .as_ref()
                    .is_some_and(|desk| desk.attribution_unjournaled(round))
        });
        let journaled = match due {
            Some(round) => {
                let written = platform
                    .journal_source_alpha_round(round.record(cycle, now))
                    .map(|_| ());
                if written.is_ok()
                    && let Some(desk) = self.source_alpha.as_mut()
                {
                    desk.note_journaled(round);
                }
                written
            }
            None => Ok(()),
        };
        (round, journaled)
    }

    /// Attach a discovery desk (§7.4-§7.6.2). Replaces one attached before.
    pub fn with_discovery(mut self, desk: crate::discovery::DiscoveryDesk) -> Self {
        self.discovery = Some(desk);
        self
    }

    /// Run every learning round's campaign under `config` instead of the
    /// standard bounds. For a test that wants to hold the sketch's declared
    /// error against the fit's tolerance and watch the refusal fire.
    pub fn with_campaign_config(mut self, config: CampaignConfig) -> Self {
        self.campaign_config = config;
        self
    }

    /// Run a discovery pass if this cycle is on its cadence and a desk is
    /// attached; `Ok(None)` otherwise, for either reason.
    pub fn maybe_discover(
        &mut self,
        platform: &mut Platform,
        cycle: u64,
        now: Timestamp,
    ) -> Result<Option<qip_kernel::SourceAssessment>> {
        match &mut self.discovery {
            Some(desk) => desk.maybe_run(platform, cycle, now),
            None => Ok(None),
        }
    }

    /// Access the discovery desk if one is attached (EXPAND-060). Allows
    /// callers to get licensed_sources and eligible_jurisdictions for use by
    /// ResearchQueue::admit.
    pub fn discovery_desk(&self) -> Option<&crate::discovery::DiscoveryDesk> {
        self.discovery.as_ref()
    }

    /// The discovery desk, to hand it the research loop's scout jobs.
    pub fn discovery_desk_mut(&mut self) -> Option<&mut crate::discovery::DiscoveryDesk> {
        self.discovery.as_mut()
    }

    /// Build the crank over the synthetic exchange, with the exchange's own
    /// instruments as the reference universe.
    ///
    /// The composition root's constructor for the default deployment path.
    /// Before it, `main.rs` passed `Universe::new()` with a comment saying the
    /// node had no reference-data source yet — and against an empty universe
    /// the backtester rejects every order as an unknown instrument, the
    /// no-fill refusal discards every candidate, and the loop is off. Taking
    /// the environment by value here, before it is boxed behind
    /// `dyn DataAdapter`, is what lets the reference data and the bars come
    /// from the one instrument list; after boxing, the list is unreachable.
    pub fn over_synthetic(
        config: EvolutionConfig,
        environment: qip_market_ingestion::synthetic::SyntheticEnvironment,
        seed: u64,
        at: Timestamp,
    ) -> Result<Self> {
        let universe = crate::reference::synthetic_universe(&environment, at)?;
        let mut engine = Self::new(
            config,
            Box::new(environment),
            CardProvenance::Synthetic,
            seed,
            universe,
        )?;
        // The Risk Brain's principal component is fitted on this engine's
        // tape, which is the synthetic exchange's, so its card says so
        // (R12-RISK-4094; 2026-11-28 decision 4). Registered by the first
        // learning round, not here: a process starts with an empty registry
        // that the log refills, and a card registered before that refill
        // would be a second source for the cards the log already holds. `new`
        // takes the declaration as an argument, with no default (decision
        // 33.325); this constructor is the synthetic arm, so it declares that.
        engine.risk_card = Some(("synthetic-exchange".to_string(), CardProvenance::Synthetic));
        Ok(engine)
    }

    /// The learning round's card-forecast step (ADR 0390; R12-RISK-4099):
    /// each production card on the subject offers its forecast in `regime`,
    /// the regime the round read once from the platform, with the live row it
    /// was scored on, so the platform judges all six model-risk classes. A
    /// method of its own so a test drives the step the round runs rather than
    /// the desk call beneath it.
    pub(crate) fn offer_round_card_forecasts(
        &mut self,
        platform: &mut Platform,
        bars: &[Bar],
        regime: &str,
        now: Timestamp,
    ) -> Result<crate::learning::CardOffers> {
        self.learning
            .offer_card_forecasts_in(platform, bars, regime, now)
    }

    /// Replace the learning desk, for a test that has already brought a card
    /// to production on it.
    #[cfg(test)]
    pub(crate) fn with_learning_desk(mut self, desk: LearningDesk) -> Self {
        self.learning = desk;
        self
    }

    /// What the succession desk has done across the node's lifetime.
    pub const fn succession_stats(&self) -> SuccessionStats {
        self.desk.stats()
    }

    /// What the learning desk has done across the node's lifetime.
    /// Store every promoted model's bytes in `store` before its promotion
    /// record (R12-MODEL-9003). See `LearningDesk::with_artifact_store`.
    pub fn with_model_artifact_store(
        mut self,
        store: std::sync::Arc<dyn qip_storage::BlobStore>,
    ) -> Self {
        self.learning = self.learning.with_artifact_store(store);
        self
    }

    /// Fetch every promoted and displaced model's artifact the platform's
    /// log names, so the learning desk can rescore a restored incumbent and
    /// reactivate a restored predecessor (R12-MODEL-9003). See
    /// `LearningDesk::restore_artifacts`.
    pub fn restore_model_artifacts(
        &mut self,
        platform: &Platform,
        fetch: impl Fn(&str) -> Result<qip_ai::serving::ModelArtifact>,
    ) -> Result<ArtifactRestore> {
        self.learning.restore_artifacts(platform, fetch)
    }

    pub const fn learning_stats(&self) -> LearningStats {
        self.learning.stats()
    }

    /// Fit a model on the deepest subject and measure the standing ones for
    /// drift, on the learning desk's own cadence.
    ///
    /// Separate from [`Self::maybe_turn`] and on its own cadence, because
    /// fitting a function and searching for a strategy answer different
    /// questions at different rates. They share a subject: the one the node can
    /// most readily trade is also the one whose bars carry the most signal to
    /// learn from.
    ///
    /// The window is assembled through a fetch campaign (§22.4) — see
    /// [`crate::campaign`] — so the bars the desk fits on have been
    /// referenced on the platform's ledger, checked against the last
    /// reference to the same extent, read back out of a bounded cache, and
    /// recorded on a manifest the platform journals. A subject whose own
    /// stream no longer holds enough history is assembled from the fallback
    /// series. `None` is the cadence not being due, or no subject having
    /// enough history anywhere.
    pub fn maybe_learn(
        &mut self,
        platform: &mut Platform,
        cycle: u64,
        now: Timestamp,
    ) -> Result<Option<LearningRound>> {
        if !self.learning_due(cycle) {
            return Ok(None);
        }
        // A restarted process's registry is empty; the log is not
        // (R12-MODEL-9003). Refilled once, before anything reads it.
        self.learning.restore_registry(platform);
        for (refused, reason) in self.learning.take_cap_refusals() {
            platform.refuse_model_registration(&refused, &reason, now)?;
        }
        // The Risk Brain's card (R12-RISK-4094), once the log has refilled
        // the registry: absent, it is registered and journalled with this
        // round's cards; a full registry refuses it on the log under its
        // reference, as any card refused at the cap is.
        if let Some((source, provenance)) = self.risk_card.clone()
            && !self
                .learning
                .registry()
                .iter()
                .any(|card| card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID)
        {
            if provenance == CardProvenance::Market && self.admission.is_none() {
                // A market card stands on the catalogue's admission. With
                // none attached the stream is live and unproven, so the card
                // is refused once, on the log, and not offered again.
                platform.refuse_model_registration(
                    qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID,
                    &format!(
                        "the stream {source} is declared market and holds no catalogue \
                         admission; a market card is registered only under one"
                    ),
                    now,
                )?;
                self.risk_card = None;
            } else if self.learning.registry_full() {
                platform.refuse_model_registration(
                    qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID,
                    "the registry is at its cap",
                    now,
                )?;
            } else {
                self.learning
                    .register_risk_brain_card(&source, provenance, now)?;
            }
        }
        // The standing gate, asked before a subject is chosen, so a licence
        // that has lapsed is withdrawn from the platform on the round it
        // lapsed whether or not there is anything to fit this round. A
        // refusal is a round refused at the door — a fact about this subject
        // and this round — and not an error that leaves the node loop.
        let gate = self.standing_admission_gate(platform, now);
        let Some((subject, bars)) = self
            .history
            .iter()
            .filter_map(|(subject, bars)| depth(bars).map(|depth| (subject, bars, depth)))
            .max_by(|left, right| left.2.total_cmp(&right.2))
            .map(|(subject, bars, _)| (ObjectId::from_string(subject), bars.clone()))
        else {
            return Ok(None);
        };
        if let Err(refusal) = gate {
            campaign::count_door_refusal(platform);
            self.learning.note_door_refusal();
            return Ok(Some(LearningRound::refused_at_door(
                &subject,
                refusal.message(),
            )));
        }
        // A full registry would refuse the fit's card after the fit had run,
        // so the round is refused before it starts, visibly (R12-MODEL-9003).
        if self.learning.registry_full() {
            let reason = format!(
                "the model registry holds {} cards, its cap; no fit for {} is started",
                qip_ai::registry::MAX_CARDS,
                subject.as_str()
            );
            platform.refuse_model_registration(subject.as_str(), &reason, now)?;
            return Ok(Some(LearningRound::refused_at_door(&subject, reason)));
        }
        // The regime the platform classified for this subject, read once and
        // handed to the desk: the key its model-class board scores under.
        let regime = platform.regime_context(subject.as_str());
        let descriptor = self.adapter.descriptor();
        let window = match campaign::assemble(
            platform,
            &descriptor,
            self.provenance(),
            &subject,
            &bars,
            self.learning.minimum_bars(),
            cycle,
            now,
            &self.campaign_config,
        )? {
            Assembly::Window(window) => *window,
            Assembly::NotYet => return Ok(None),
            Assembly::RefusedAtDoor(reason) => {
                self.learning.note_door_refusal();
                return Ok(Some(LearningRound::refused_at_door(&subject, reason)));
            }
        };
        // The campaign this window came through and the build running the
        // fit, written onto the cards the fit registers (R12-EXPAND-6076).
        self.learning.note_provenance(
            window.summary.id.clone(),
            qip_kernel::decision_record::code_version(),
        );
        // R12-TICK-1051: the source the window was read under is the round's
        // entitlement, admitted or generated. It is derived from the
        // campaign's own reference, never from a separate declaration.
        self.learning
            .note_entitlement(window.summary.source_id.clone());
        let mut round = self
            .learning
            .learn_window(&subject, &window.bars, &regime, now)?;
        round.campaign = Some(window.summary);
        // R12-MODEL-4005: evaluate the round's distilled student against the
        // teacher's mean absolute error on the same holdout, measured this
        // round, and journal the gap and verdict. The evaluation stays off the
        // hot lane and outlives the process on the Learn group of the log.
        if let Some(record) = round.distillation_record(now) {
            platform.journal_distillation_evaluation(record, now)?;
        }
        // The promote stage, with the platform in hand: the desk fitted
        // without one, and the provider that rescores the candidate and its
        // incumbents is the platform's (ADR 0083 §4). Its outcome rides the
        // round so the cycle line says what happened to the fit.
        round.promotion = self.learning.promote_candidate(platform, now)?;
        // A model that has drifted past its own threshold is retired and the
        // one it displaced comes back (MODEL-045): after the promotion, so a
        // candidate that already displaced the degraded model is not undone.
        // A production model on this subject whose market crossed a regime
        // boundary since it was last evaluated is evaluated again on rows
        // after the crossing, re-verified, and rolled back where refuted
        // (R12-MODEL-10096): after the promotion, so a candidate that already
        // displaced it is not undone, and before the drift rollback, which
        // then reads the registry as this left it.
        round.reverified = self.learning.reverify_after_crossing(platform, now)?;
        round.rolled_back = self.learning.roll_back_degraded(platform, now)?;
        // Last, so the cards offered are the ones standing after this
        // round's promotion, renewal and rollbacks: each production card on
        // the subject forecasts its own instrument's next bar from its own
        // held-out error and enters the tournament on it (ADR 0390).
        round.card_forecasts =
            Some(self.offer_round_card_forecasts(platform, &window.bars, &regime, now)?);
        // The microstructure models the cells' folded residuals support,
        // registered before the journal below so a restart rebuilds them
        // (R12-MODEL-7022). Registers only; a refusal is a declined entry,
        // never a stopped round.
        self.learning.train_microstructure_models(platform, now)?;
        // Every card the round registered, evaluated, drifted, promoted or
        // rolled back, on the log, so a restart rebuilds it (R12-MODEL-9003).
        platform.journal_model_registry(self.learning.registry(), now)?;
        Ok(Some(round))
    }

    /// Where this engine's own stream's bytes come from — the adapter's own
    /// answer, `DataAdapter::provenance`. Until 2026-09-12 this was inferred
    /// from whether a standing admission was attached, a fact about the
    /// configuration rather than the bytes: an undeclared replay read as
    /// live, and nothing pinned the inference at this level, so a mutation
    /// to "always live" was caught by no test.
    fn provenance(&self) -> StreamProvenance {
        self.adapter.provenance()
    }

    /// Re-ask the standing admission at this round's instant and copy the
    /// answer into the platform before any door is resolved. `Err` is the
    /// gate's refusal, for the caller to carry on its round as "refused at
    /// the door" — never to propagate with `?`, because a licence that
    /// lapsed is a round refused, not a node that stops.
    ///
    /// One helper for both rounds, deliberately. The learning round and the
    /// strategy turn each resolve the same admission before they assemble a
    /// window through the campaign, and two copies of this gate would be two
    /// places for the withdrawal to go missing from. A refusal used to leave
    /// the previous `AdmittedSource` in the platform, where the ledger went
    /// on counting the source as live backing for every subject it had ever
    /// named; the withdrawal here is what closed that.
    fn standing_admission_gate(&mut self, platform: &mut Platform, now: Timestamp) -> Result<()> {
        match &mut self.admission {
            Some((admission, manifest)) => match admission
                .check(now)
                .and_then(|decision| AdmittedSource::from_decision(&decision, manifest))
            {
                Ok(admitted) => {
                    platform.admit_source(admitted);
                    Ok(())
                }
                Err(refusal) => {
                    platform.withdraw_source(&manifest.source_id);
                    Err(refusal)
                }
            },
            None => Ok(()),
        }
    }

    /// The distinct sources backing `subject`, each with its door: this
    /// engine's own stream — through the catalogue door if the platform
    /// holds its admission and this process fetched the bytes, the replayed
    /// door if it holds the admission for a file, the generated door if it
    /// is synthetic, and through no door at all otherwise — plus every
    /// source the platform's reference ledger holds a reference from naming
    /// it. What `assess_concentration` is asked about; it counts the vendor
    /// doors, and the replayed door is not one.
    fn sources_backing(&self, platform: &Platform, subject: &str) -> Vec<(String, SourceOrigin)> {
        let mut backing = platform.sources_backing(subject);
        let descriptor = self.adapter.descriptor();
        if platform.admitted_source(&descriptor.name).is_some() {
            let origin = match self.provenance() {
                StreamProvenance::Live => SourceOrigin::CatalogueAdmitted,
                StreamProvenance::Replayed => SourceOrigin::ReplayedAdmitted,
            };
            backing.insert(descriptor.name, origin);
        } else if descriptor.licensing == LicensingClass::Synthetic {
            backing.insert(descriptor.name, SourceOrigin::Generated);
        }
        backing.into_iter().collect()
    }

    pub const fn stats(&self) -> EvolutionStats {
        self.stats
    }

    pub const fn enabled(&self) -> bool {
        self.config.every_cycles > 0
    }

    /// Whether the adapter owns time — a tape — so the loop takes each
    /// cycle's instant from [`Self::advance`] rather than the wall clock.
    /// The platform's historical universe as the last round judged against
    /// it; empty before the first round.
    pub fn universe_history(&self) -> &UniverseHistory {
        &self.universe_history
    }

    pub fn owns_time(&self) -> bool {
        self.adapter.owns_time()
    }

    /// Move a time-owning adapter to its next instant and return it, or
    /// `None` when it is spent. See `DataAdapter::advance`.
    pub fn advance(&mut self) -> Option<Timestamp> {
        self.adapter.advance()
    }

    /// Poll the adapter and every connector arm, feed the platform, tee the
    /// bars. Returns how many records the platform absorbed, for the cycle
    /// line.
    ///
    /// Each source is observed — and its bars teed — immediately after its
    /// own poll succeeds, and the counts are summed; nothing accumulates
    /// across the loop. The arms are polled after the own stream and each is
    /// referenced on the platform's ledger between its poll and its
    /// checkpoint commit, and a gate that has stopped granting withdraws its
    /// source and stops the node here, as it stops the fast brain (see
    /// [`crate::connectors`]). Until 2026-09-12 every poll's records were
    /// collected into one batch and observed at the end, so an arm whose
    /// poll refused after an earlier arm had already referenced, journaled
    /// and committed its fetch left that earlier batch neither delivered
    /// nor re-fetchable — the loss `ConnectorFeed::poll_referencing` closes
    /// inside one poll, re-opened one seam up.
    pub fn sense(&mut self, platform: &mut Platform, until: Timestamp) -> Result<usize> {
        let released = self.adapter.poll_released(until)?;
        let (own, own_releases): (Vec<SensedRecord>, Vec<Option<Timestamp>>) =
            released.into_iter().unzip();
        if let Some(desk) = self.source_alpha.as_mut() {
            desk.observe_own(&own);
        }
        let mut absorbed = Self::absorb(
            &mut self.history,
            self.config.history_cap,
            platform,
            own,
            &own_releases,
        );
        for arm in &mut self.connectors {
            let records = arm.poll(platform, until)?;
            for manifest in arm.drain_document_manifests() {
                Self::keep_manifest(
                    &mut self.document_manifests,
                    self.manifest_sink.as_deref(),
                    &mut self.manifest_revisions,
                    manifest,
                )?;
            }
            if let Some(desk) = self.source_alpha.as_mut() {
                desk.observe_source(arm.source_id(), &records);
            }
            absorbed += Self::absorb(
                &mut self.history,
                self.config.history_cap,
                platform,
                records,
                &[],
            );
        }
        if let Some(desk) = self.source_alpha.as_mut() {
            desk.end_sense();
        }
        Ok(absorbed)
    }

    /// Keep one accepted manifest: in the registry first, then in the bounded
    /// queue. A registry that cannot take it is an error and the manifest is
    /// not queued, so the queue never holds a manifest the platform failed to
    /// persist (the Knowledge Persistence Invariant); a revision is counted
    /// and does not stop ingestion. An associated function over the fields it
    /// needs, as `absorb` is, for the same borrow reason.
    pub(crate) fn keep_manifest(
        queue: &mut std::collections::VecDeque<qip_financial::manifest::SourceManifest>,
        sink: Option<&dyn crate::manifest_registry::ManifestSink>,
        revisions: &mut u64,
        manifest: qip_financial::manifest::SourceManifest,
    ) -> Result<()> {
        if let Some(sink) = sink
            && let crate::manifest_registry::Registration::Revised(_) = sink.register(&manifest)?
        {
            *revisions += 1;
        }
        if queue.len() == DOCUMENT_MANIFESTS_KEPT {
            queue.pop_front();
        }
        queue.push_back(manifest);
        Ok(())
    }

    /// Keep accepted manifests in `sink` as well (R12-DATA-8014).
    pub fn with_manifest_sink(
        mut self,
        sink: std::sync::Arc<dyn crate::manifest_registry::ManifestSink>,
    ) -> Self {
        self.manifest_sink = Some(sink);
        self
    }

    /// How many accepted manifests the registry already held a different
    /// version of.
    pub fn manifest_revisions(&self) -> u64 {
        self.manifest_revisions
    }

    /// Tee one source's bars into the per-subject history and hand the
    /// records to the platform. An associated function over the fields it
    /// needs rather than a method, so `sense` can call it while it still
    /// holds the connector arms mutably.
    fn absorb(
        history: &mut BTreeMap<String, Vec<Bar>>,
        history_cap: usize,
        platform: &mut Platform,
        records: Vec<SensedRecord>,
        releases: &[Option<Timestamp>],
    ) -> usize {
        for record in &records {
            if let SensedRecord::Bar(bar) = record {
                let bars = history
                    .entry(bar.object_id.as_str().to_string())
                    .or_default();
                bars.push((**bar).clone());
                if bars.len() > history_cap {
                    let excess = bars.len() - history_cap;
                    bars.drain(..excess);
                }
            }
        }
        platform.observe_released(records, releases)
    }

    /// Release every connector arm's session at `at`, the instant the root
    /// owns. `ConnectorArm::shutdown` existed with no caller until
    /// 2026-09-12, so a node that stopped cleanly released its connectors'
    /// sessions not at all; the root calls this after the node loop
    /// returns. The first failure is returned after every arm has been
    /// asked, so one arm that cannot stop does not keep the others open.
    pub fn shutdown_connectors(&mut self, at: Timestamp) -> Result<()> {
        let mut first_failure = None;
        for arm in &mut self.connectors {
            if let Err(failure) = arm.shutdown(at)
                && first_failure.is_none()
            {
                first_failure = Some(failure);
            }
        }
        first_failure.map_or(Ok(()), Err)
    }

    /// Run one round if the cadence says so and any subject has enough
    /// history. `None` means "not this cycle", which is normal, or "no
    /// subject is ready", which the caller's cycle line makes visible by the
    /// absence of an evolution line.
    /// Hand the engine the fusion engine's posteriors (R12-TICK-2085): the
    /// search sizes each subject's round from its own.
    pub fn set_priors(&mut self, priors: BTreeMap<String, f64>) {
        self.priors = priors;
    }

    /// The fused priors the engine will size its next rounds from.
    pub const fn priors(&self) -> &BTreeMap<String, f64> {
        &self.priors
    }

    /// Posteriors whose key names no subject in this engine's assembled
    /// universe (R12-TICK-2085). Reported rather than silently dropped: a
    /// watch-graph key that does not resolve to a subject changes no round and
    /// an operator should see that it did not.
    pub fn posteriors_naming_no_subject(&self, posteriors: &BTreeMap<String, f64>) -> Vec<String> {
        posteriors
            .keys()
            .filter(|key| {
                self.universe
                    .get(&ObjectId::from_string(key.as_str()))
                    .is_none()
            })
            .cloned()
            .collect()
    }

    /// Whether a search round is due on `cycle`. The one statement of the
    /// cadence, read by [`Self::maybe_turn`] and by the run loop when it
    /// holds a due round in the research backlog instead (ADR 0214): two
    /// copies would let the loop queue a round the engine would not have run.
    pub fn search_due(&self, cycle: u64) -> bool {
        self.config.every_cycles != 0 && cycle.is_multiple_of(self.config.every_cycles)
    }

    /// Whether a learning round is due on `cycle`; see [`Self::search_due`].
    pub fn learning_due(&self, cycle: u64) -> bool {
        self.learning.due(cycle)
    }

    pub fn maybe_turn(
        &mut self,
        platform: &mut Platform,
        cycle: u64,
        now: Timestamp,
    ) -> Result<Option<RoundSummary>> {
        if !self.search_due(cycle) {
            return Ok(None);
        }
        // The same standing gate the learning round asks, asked here before
        // the subject is chosen, for the same reason: a lapsed licence is
        // withdrawn from the platform on the round it lapsed.
        let gate = self.standing_admission_gate(platform, now);
        let minimum_bars = self.config.minimum_bars;
        let Some((subject, bars)) = self
            .history
            .iter()
            // A subject is searchable when the campaign can assemble a
            // window for it: its own stream holds enough history, or §22.1's
            // fallback series does, which `campaign::assemble` then reads
            // instead — the same insurance the learning round already draws
            // on. Until 2026-11-23 only the first counted, so the turn's
            // window was always the engine's own history byte for byte and
            // nothing could show the backtest read the campaign's window
            // rather than the raw one beside it.
            //
            // The window a subject would be searched over — its own history,
            // or the fallback series where that is what the campaign will
            // read — is also what it is ranked on below.
            .filter_map(|(subject, bars)| {
                let fallback = platform.fallback_bars(subject.as_str());
                if bars.len() >= minimum_bars {
                    Some((subject, bars, bars.as_slice()))
                } else if fallback.len() >= minimum_bars {
                    Some((subject, bars, fallback))
                } else {
                    None
                }
            })
            // Ranked by liquidity, not by bar count. Every subject on this
            // feed accumulates bars at the same rate, so ranking by count is
            // really ranking by key order -- and the synthetic exchange's
            // illiquid government bond sorts last, so every round this node had
            // ever run searched the instrument whose orders the impact model
            // most often refuses. Thin bars give rejected orders, rejected
            // orders give a flat equity curve, and a flat curve is a round that
            // spent its trials on a question with no answer.
            //
            // The statistic is the one `tradeable_capital` sizes against, so
            // "where can we trade" and "how much can we trade" are one rule
            // rather than two that happen to agree.
            .filter_map(|(subject, bars, searched)| {
                depth(searched).map(|depth| (subject, bars, depth))
            })
            .max_by(|left, right| left.2.total_cmp(&right.2))
            .map(|(subject, bars, _)| (subject.clone(), bars.clone()))
        else {
            return Ok(None);
        };
        if let Err(refusal) = gate {
            campaign::count_door_refusal(platform);
            return Ok(Some(RoundSummary::refused_at_door(
                &subject,
                refusal.message(),
            )));
        }

        // The window the search backtests over comes through the same
        // campaign the learning round's does (§22.4, R12-REASON-3003):
        // referenced on the platform's ledger, verified against the last
        // reference to the same extent, read back out of the bounded cache,
        // and described by a manifest the platform journals before a single
        // candidate is scored on it. Until 2026-10-31 the turn took `bars`
        // straight from `self.history`, so every holdout the gate below
        // judged was scored on a window no manifest described — the
        // "backtest" in the campaign arrow fetch -> verify -> backtest ->
        // manifest did not hold on the shipped path. `assemble` counts its
        // own door refusal; `NotYet` cannot occur here, because the subject
        // was chosen for holding at least `minimum_bars` in its own stream or
        // in the fallback series, and is mapped to the cadence's `None`
        // rather than invented into a round.
        let object = ObjectId::from_string(&subject);
        let descriptor = self.adapter.descriptor();
        let window = match campaign::assemble(
            platform,
            &descriptor,
            self.provenance(),
            &object,
            &bars,
            self.config.minimum_bars,
            cycle,
            now,
            &self.campaign_config,
        )? {
            Assembly::Window(window) => *window,
            Assembly::NotYet => return Ok(None),
            Assembly::RefusedAtDoor(reason) => {
                return Ok(Some(RoundSummary::refused_at_door(&subject, reason)));
            }
        };

        self.universe_history = platform.universe_history().clone();
        let (mut summary, results) = self.turn(platform, &subject, window.bars, now)?;
        // Emit the results under the campaign (§22.4's "emit results,
        // statistics, manifest"). The manifest went to the log when the
        // campaign closed; the backtest's results go now, keyed on the same
        // id, so the log alone ties every strategy this round registered —
        // and the exact bars it was scored on — to the campaign that
        // fetched and verified them. Before 2026-11-23 the id reached only
        // this summary and the cycle line, and a replay of the log could not
        // say which campaign any strategy backtest ran over.
        let record = ResearchCampaignResults {
            campaign_id: window.summary.id.clone(),
            subject: subject.clone(),
            at: now,
            window: results.window,
            proposed: summary.proposed,
            registered: summary.registered,
            discarded: summary.discarded,
            promoted: summary.promoted,
            gate_refused: summary.gate_refused,
            held_back: summary.held_back,
            trials: summary.trials,
            candidates: results.candidates,
        };
        if !platform.journal_campaign_results(record)? {
            return Err(Error::invalid(format!(
                "the log already holds results under campaign `{}`, which this round has just \
                 closed; the results of this backtest are therefore not on the log, and a \
                 campaign id the log already holds is a collision to find rather than a round \
                 to report",
                window.summary.id
            )));
        }
        summary.campaign = Some(window.summary);
        self.stats.rounds += 1;
        self.stats.registered += summary.registered as u64;
        self.stats.discarded += summary.discarded as u64;
        Ok(Some(summary))
    }

    fn turn(
        &mut self,
        platform: &mut Platform,
        subject: &str,
        bars: Vec<Bar>,
        now: Timestamp,
    ) -> Result<(RoundSummary, TurnResults)> {
        let object = ObjectId::from_string(subject);
        // What the backtest below consumes, by content: the record that ties
        // these results to their campaign carries it, so a backtest that ran
        // on anything but the campaign's window disagrees with its manifest.
        let window = recorded_manifest(&object, &bars)?;
        let mut candidates: Vec<CandidateResult> = Vec::new();
        // §22.3's table, and §56.3's rule 31: "a data class with only one
        // viable source is a concentration risk, and a universe with fewer
        // than two cannot be promoted past validation." The verdict is taken
        // once per round, before any candidate is judged, and applied at the
        // promotion step below: a candidate on a single-source subject is
        // registered — the search happened and the trial is charged — and
        // held at `Candidate`, unjudged, rather than put in front of a gate
        // whose admission it could not be allowed to keep. In the shipped
        // deployment the deep brain's one stream is the synthetic exchange,
        // so every round is held back until a second source backs the
        // subject; that is the rule working, and the round line says so.
        let backing = self.sources_backing(platform, subject);
        let concentration =
            assess_concentration(backing.iter().map(|(id, origin)| (id.as_str(), *origin)));
        let foundry = match self.foundries.entry(subject.to_string()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let catalogue = bar_catalogue(&object)?;
                let grammar = Grammar::over(FeaturePalette::from_catalogue(
                    &bar_catalogue(&object)?,
                    &object,
                )?);
                // The seed is folded with the subject so two subjects search
                // different corners, and the foundry folds it into the
                // identity prefix so two searches cannot mint colliding ids.
                let seed = self.seed ^ fold(subject);
                entry.insert(
                    StrategyFoundry::new(
                        catalogue,
                        grammar,
                        "central-research",
                        VenueId::new(FOUNDRY_VENUE),
                        format!("evo-{subject}"),
                        seed,
                    )?
                    .with_alpha_family(self.config.alpha_family),
                )
            }
        };

        let prior = self
            .priors
            .get(subject)
            .copied()
            .unwrap_or(qip_kernel::central::foundry::NEUTRAL_PRIOR);
        let round = foundry.search_with_prior(self.config.candidates, prior)?;
        let mut summary = RoundSummary {
            subject: subject.to_string(),
            proposed: round.requested,
            admitted: round.accepted,
            trials: round.trials,
            concentration: Some(concentration.clone()),
            ..RoundSummary::default()
        };

        // The foundry holds the arena its candidates were compiled into and
        // does not lend it out. Rather than reaching into the kernel for an
        // accessor, each candidate's *spec* — which is public precisely so a
        // byte-identity check across runs is possible — is recompiled into a
        // local arena for evaluation. The compiler is deterministic over the
        // same catalogue, and the harness's own plan-versus-arena check would
        // refuse the pairing if that ever stopped being true.
        let pending: Vec<Candidate> = foundry.pending().to_vec();
        let object = ObjectId::from_string(subject);
        let mut admitted: Vec<Candidate> = Vec::new();
        for candidate in pending {
            let id = candidate.id().clone();
            let scored = self.evaluate(&object, candidate.spec(), &bars);
            let foundry = self
                .foundries
                .get_mut(subject)
                .ok_or_else(|| Error::not_found("the foundry that just searched"))?;
            match scored {
                Ok(scored) => {
                    let scored_window = scored.holdout.manifest.clone();
                    match foundry.register(
                        platform.central_mut().factory_mut(),
                        &id,
                        scored.holdout,
                        now,
                    ) {
                        Ok(()) => {
                            summary.registered += 1;
                            summary.record_stress(scored.stress);
                            // Ask whether the edge just registered survives
                            // company (ADR 0059). A refusal to measure is a
                            // reported problem and not a failed round: the
                            // candidate's evidence stands either way, because
                            // this measurement is not allowed to judge it.
                            match self.measure_crowding(&object, candidate.spec(), &bars) {
                                Ok(outcome) => {
                                    summary.crowding_measured += 1;
                                    if outcome.inverted() {
                                        summary.crowding_inverted += 1;
                                    }
                                    if !outcome.panel_participated() {
                                        summary.crowding_uncontested += 1;
                                    }
                                    if !outcome.moved_the_book() {
                                        summary.crowding_unmoved += 1;
                                    }
                                    if summary.crowding.len() < MAX_REFUSALS_REPORTED {
                                        summary.crowding.push(outcome.summarise());
                                    }
                                }
                                Err(error) => {
                                    if summary.crowding.len() < MAX_REFUSALS_REPORTED {
                                        summary
                                            .crowding
                                            .push(format!("not measured: {}", error.message()));
                                    }
                                }
                            }
                            // Put the evidence the search just produced in
                            // front of the gate that exists to judge it.
                            //
                            // Nothing did this before, and the consequence was
                            // the whole ladder standing still: `promote` had
                            // no caller outside tests, so every candidate this
                            // loop registered stayed a `Candidate` for ever,
                            // no baseline was ever written, and §20.3's
                            // retirement machinery — which skips any strategy
                            // without a pilot baseline — observed nothing in
                            // any deployment. A pipeline that searches,
                            // scores and registers, and then never asks the
                            // question it gathered the evidence for, reads as
                            // a working lifecycle and is a dead end.
                            //
                            // One rung only, and deliberately. The gate for
                            // each stage reads that stage's own evidence, and
                            // the foundry attaches holdout evidence alone; the
                            // rungs above want paper and shadow records the
                            // strategy has not had the chance to make yet.
                            // Walking further would be asking gates to rule on
                            // evidence nobody gathered, and their refusals
                            // would say exactly that, at length, every round.
                            //
                            // No approval is passed because none is required:
                            // `GateStage::requires_human_approval` is true for
                            // `Pilot` and `Scaled` only, which are the rungs
                            // where capital is at stake, and neither is
                            // reachable from here.
                            //
                            // Unless the subject's data class is backed by
                            // too few sources to be promoted past validation
                            // at all — see the verdict taken above — in
                            // which case the candidate is held where it is
                            // and counted as held, not judged.
                            let verdict = if concentration.is_sufficient() {
                                platform.central_mut().factory_mut().promote(
                                    &id,
                                    None,
                                    "the holdout gate read the search's own evidence",
                                    now,
                                )
                            } else {
                                summary.held_back += 1;
                                candidates.push(CandidateResult {
                                    strategy_id: id.to_string(),
                                    window: scored_window,
                                    verdict: CandidateVerdict::HeldBack,
                                    // The gate was not asked, so no trial was
                                    // charged: observed figures, no deflation.
                                    statistics: HoldoutStatistics::read(
                                        platform.central().factory(),
                                        &id,
                                        false,
                                    ),
                                });
                                admitted.push(candidate);
                                continue;
                            };
                            match verdict {
                                Ok(_) => {
                                    let statistics = HoldoutStatistics::read(
                                        platform.central().factory(),
                                        &id,
                                        true,
                                    );
                                    summary.promoted += 1;
                                    candidates.push(CandidateResult {
                                        strategy_id: id.to_string(),
                                        window: scored_window,
                                        verdict: CandidateVerdict::Promoted,
                                        statistics,
                                    });
                                }
                                // A refused gate is an outcome, not an error,
                                // and it must not leave this loop: `?` here
                                // would abandon the rest of the round because
                                // one candidate was judged and found wanting,
                                // which is the gate working. Only `Guard` is
                                // the gate speaking — every other class is a
                                // fault in the caller (an unregistered
                                // strategy, a ledger that cannot take the
                                // record) and is returned rather than counted
                                // as a verdict nobody reached.
                                Err(qip_core::Error::Guard(why)) => {
                                    let statistics = HoldoutStatistics::read(
                                        platform.central().factory(),
                                        &id,
                                        true,
                                    );
                                    summary.gate_refused += 1;
                                    candidates.push(CandidateResult {
                                        strategy_id: id.to_string(),
                                        window: scored_window,
                                        verdict: CandidateVerdict::GateRefused,
                                        statistics,
                                    });
                                    // The reason travels with the count. A
                                    // round that says two candidates were
                                    // refused and not why is a round an
                                    // operator cannot act on, and the
                                    // difference between "the gate is doing
                                    // its job" and "the evidence is malformed
                                    // and every candidate is refused for a
                                    // reason nobody looked at" is exactly
                                    // what these strings carry. Bounded,
                                    // because a round's refusals reach a
                                    // summary line and an unbounded field is
                                    // an unbounded record.
                                    if summary.gate_refusals.len() < MAX_REFUSALS_REPORTED {
                                        summary.gate_refusals.push(why);
                                    }
                                }
                                Err(error) => return Err(error),
                            }
                            admitted.push(candidate);
                        }
                        Err(_) => {
                            foundry.discard(&id);
                            summary.discarded += 1;
                        }
                    }
                }
                Err(_) => {
                    foundry.discard(&id);
                    summary.discarded += 1;
                }
            }
        }
        summary.challenge = Some(self.contest(platform, subject, &object, &bars, &admitted, now)?);
        // Read after the contest: a challenge round mints challengers, and
        // every one of them is a trial. Reading the count before would report
        // a smaller search than the one the holdouts were deflated by.
        if let Some(foundry) = self.foundries.get(subject) {
            summary.trials = foundry.trials();
        }
        Ok((summary, TurnResults { window, candidates }))
    }

    /// Install a first champion, or mount a challenge against the one there is.
    ///
    /// Runs after registration because a champion has to be a strategy the
    /// factory's gate admitted. A candidate the gate refused is not a champion
    /// that happens to be unproven; it is one the platform has already declined.
    fn contest(
        &mut self,
        platform: &mut Platform,
        subject: &str,
        object: &ObjectId,
        bars: &[Bar],
        admitted: &[Candidate],
        now: Timestamp,
    ) -> Result<ChallengeSummary> {
        let mut summary = ChallengeSummary {
            subject: subject.to_string(),
            ..ChallengeSummary::default()
        };

        // A demoted champion must stop being the parent every challenger is
        // mutated from. A search descending from a strategy the platform has
        // already stopped trusting is the quiet way an automated loop keeps
        // investing in a dead line.
        summary.refusals.extend(
            self.desk
                .retire_demoted(platform.central().factory().ledger()),
        );

        if self.desk.champion(subject).is_none() {
            // The bootstrap. Deliberately the *first* candidate the gate
            // admitted this round and not the highest-scoring one: picking the
            // best of a fresh search is precisely the multiple-comparisons
            // error the trial ledger exists to deflate, and a bootstrap has
            // nothing to deflate against. The challenge loop is what improves
            // on it, under a count.
            let Some(first) = admitted.first() else {
                return Ok(summary);
            };
            match self
                .desk
                .install_first(platform.central().factory().ledger(), object, first, now)
            {
                Ok(succession) => summary.crowned = Some(succession.champion.to_string()),
                Err(error) => summary.refusals.push(error.message().to_string()),
            }
            return Ok(summary);
        }

        let Some(champion) = self.desk.champion(subject).cloned() else {
            return Ok(summary);
        };

        // Champion and challengers are compiled into one arena, over the same
        // catalogue, so a challenger is type-checked against exactly the
        // vocabulary its parent was.
        let mut compiler = StrategyCompiler::new(bar_catalogue(object)?);
        let grammar = Grammar::over(FeaturePalette::from_catalogue(
            &bar_catalogue(object)?,
            object,
        )?);
        // A different corner of the stream from the generative search on the
        // same subject, so the two are not drawing the same edits.
        let seed = self.seed ^ fold(subject) ^ 0x9e37_79b9_7f4a_7c15;

        let run = {
            let Self {
                desk, foundries, ..
            } = self;
            let foundry = foundries
                .get_mut(subject)
                .ok_or_else(|| Error::not_found("the foundry that just searched"))?;
            desk.mint(subject, foundry, &mut compiler, grammar, seed)
        };
        let Some(run) = run else {
            return Ok(summary);
        };
        summary.minted = run.accepted().len() + run.rejected().len();
        summary.refused = run.rejected().len();

        // The champion is re-scored on this round's window rather than
        // compared against whatever it scored when it was crowned. A number
        // from an older, shorter window is not evidence about this one, and
        // the challenger test refuses two series of different lengths for
        // exactly that reason.
        let champion_net = match self.evaluate(object, champion.spec(), bars) {
            Ok(scored) => scored.net,
            Err(error) => {
                summary
                    .refusals
                    .push(format!("the champion could not be re-scored: {error}"));
                return Ok(summary);
            }
        };

        // Scored first, judged second: scoring needs the engine immutably and
        // judging needs the desk mutably.
        let mut scored: Vec<(usize, NetReturns)> = Vec::new();
        for (index, challenger) in run.accepted().iter().enumerate() {
            match self.evaluate(object, challenger.candidate().spec(), bars) {
                Ok(result) => scored.push((index, result.net)),
                Err(error) => summary.refusals.push(error.message().to_string()),
            }
        }

        let ledger = platform.central().factory().ledger();
        // Read once, off the live platform, and handed to every judgement in
        // this round rather than recomputed per challenger: two challengers
        // scored in the same round are scored in the same regime, and a
        // recomputed read could disagree with itself mid-round if a sensed
        // observation landed between them.
        let regime = platform.regime_context(subject);
        let Self {
            desk, foundries, ..
        } = self;
        let foundry = foundries
            .get(subject)
            .ok_or_else(|| Error::not_found("the foundry that just searched"))?;
        for (index, net) in scored {
            let Some(challenger) = run.accepted().get(index) else {
                continue;
            };
            match desk.judge(
                ledger,
                object,
                challenger,
                champion_net.clone(),
                net,
                PERIODS_PER_YEAR,
                foundry,
                &regime,
                now,
            ) {
                Ok(Some(succession)) => {
                    summary.compared += 1;
                    summary.winners += 1;
                    summary.crowned = Some(succession.champion.to_string());
                    // One succession per round. A second would crown a
                    // challenger of a champion that no longer reigns, which is
                    // a comparison against something that is no longer there.
                    break;
                }
                Ok(None) => summary.compared += 1,
                // A refusal is not a loss. "The comparison could not be made"
                // and "the challenger lost" are different facts, and counting
                // the first as the second would make the champion look like it
                // keeps surviving.
                Err(error) => summary.refusals.push(error.message().to_string()),
            }
        }
        Ok(summary)
    }

    /// Re-measure a registered candidate's edge against reacting counterparties.
    ///
    /// ADR 0059, blueprint §15.3. The tape a candidate was scored on is a
    /// recording, and a recording has no counterparties that respond — so a
    /// candidate whose apparent edge consists entirely of being the only
    /// participant on its side scored exactly like one whose edge would
    /// survive company, and nothing in this loop could tell them apart.
    ///
    /// Run only on candidates that produced evidence. It costs two extra
    /// simulator passes over the tape, which is worth paying on a shortlist and
    /// not on every candidate the grammar generates.
    ///
    /// **The result never refuses anything.** The counterparty panel is
    /// uncalibrated — `FlowCalibration` has one arm and every run says so —
    /// and gating a promotion on it would be a decision made on parameters
    /// nobody measured. That is the mirror of `MaxExpectedShortfall`: the
    /// defect there was a control that could never fire, and a control firing
    /// confidently on invented inputs is worse, because it fails closed and
    /// silently.
    fn measure_crowding(
        &self,
        subject: &ObjectId,
        spec: &qip_strategy::ir::StrategySpec,
        bars: &[Bar],
    ) -> Result<qip_simulation_engine::crowding::CrowdingOutcome> {
        let object = self.universe.get(subject).ok_or_else(|| {
            Error::not_found(format!(
                "{} is not in the universe, so its book shape cannot be derived from an \
                     observed liquidity profile; a shape guessed here is a fill price guessed",
                subject.as_str()
            ))
        })?;
        let shape =
            qip_simulation_engine::crowding::book_shape(subject.as_str(), &object.liquidity, bars)?;
        // The same capital the evaluation sized against, so the crowded run is
        // the same strategy at the same size and not a second experiment.
        let capital = tradeable_capital(bars, self.config.max_weight)?;
        qip_simulation_engine::crowding::measure_crowding(
            bars.to_vec(),
            shape,
            CROWDING_VENUE,
            self.seed,
            capital,
            || {
                let mut compiler =
                    qip_strategy::compile::StrategyCompiler::new(bar_catalogue(subject)?);
                let compiled = compiler.compile(spec)?;
                CompiledHarness::new(compiled, compiler.into_program(), self.config.max_weight)
            },
        )
    }

    /// Score one candidate on the subject's own history.
    ///
    /// Returns the gate's evidence and the same holdout tail as a cost-charged
    /// series, because the challenger test refuses a window that was charged
    /// nothing -- a strategy that traded for a year and paid nothing has a
    /// backtest, not a result.
    fn evaluate(
        &self,
        subject: &ObjectId,
        spec: &qip_strategy::ir::StrategySpec,
        bars: &[Bar],
    ) -> Result<Scored> {
        let mut compiler = qip_strategy::compile::StrategyCompiler::new(bar_catalogue(subject)?);
        let compiled = compiler.compile(spec)?;
        let mut harness =
            CompiledHarness::new(compiled, compiler.into_program(), self.config.max_weight)?;
        // The lag is the data's own spacing, not a day.
        // `ExecutionAssumptions::next_bar` hard-codes `Duration::from_days(1)`
        // and is documented as the default *for a daily strategy*; these bars
        // are minutes apart. Asked for a day of lag on minute bars, every
        // decision in the final 1,440 bars became unexecutable and every
        // earlier one was superseded before it came due -- two thousand
        // rebalances, zero fills, and a flat equity curve that the holdout
        // gate scored as a real result. `allow_same_bar_fill` stays false, so
        // this is still "decide on this bar, trade at the next" and never on
        // the bar that produced the signal.
        let mut clock = SimulationClock::new(
            bars.to_vec(),
            ExecutionAssumptions::intraday(bar_interval(bars)),
        )?;
        // Capital sized to the data, not to an institutional default.
        // `BacktestConfig::default` starts with ten million, which against a
        // one-minute bar of this synthetic exchange is a full-weight order
        // worth three thousand times the volume traded in the window. The
        // impact model refuses it -- correctly, since the square-root law is
        // calibrated on modest participation and extrapolating it "would
        // return a number rather than an answer" -- so every order was
        // rejected and the equity curve was flat. A backtest whose orders
        // cannot execute against the observed volume is measuring the size,
        // not the strategy.
        let config = BacktestConfig {
            initial_capital: tradeable_capital(bars, self.config.max_weight)?,
            ..BacktestConfig::default()
        };
        let result = Backtester::new(config)?.run_with_history(
            &mut harness,
            &mut clock,
            &self.universe,
            &self.universe_history,
        )?;

        // A run that never traded is not a strategy with no volatility; it is
        // no evidence at all. Refusing here is what stops a flat line reaching
        // the gate as a Sharpe ratio, and it names the two causes worth
        // checking rather than reporting a bare zero.
        if result.fills.is_empty() {
            return Err(Error::invalid(format!(
                "{} rebalance(s) produced no fill over {} period(s): {} order(s) were refused \
                 and {} were superseded before they came due. A holdout in which nothing \
                 traded is not evidence, whatever Sharpe ratio it computes",
                result.rebalance_count,
                result.returns.len(),
                result.rejected.len(),
                result.superseded,
            )));
        }

        let charges = period_charges(&result);
        let returns = result.returns.clone();
        let holdout_len = ((returns.len() as f64) * self.config.holdout_fraction) as usize;
        if holdout_len < WARM_UP_BARS {
            return Err(Error::invalid(format!(
                "a holdout of {holdout_len} return(s) is a sliver, not evidence; the subject \
                 needs more history before a verdict means anything"
            )));
        }
        let split = returns.len() - holdout_len;
        let (pre, tail) = returns.split_at(split);

        // The folds come from `PurgedSplit`, the same splitter the holdout
        // gate rebuilds them with, and the counts reported below are the
        // splitter's own.
        //
        // They were hand-rolled here until 2026-09-08, and the arithmetic
        // disagreed: this counted a fold's leading purge *and* its trailing
        // label horizon as purged, where the splitter counts the horizon once,
        // so a three-fold split over the same data reported four purged where
        // the splitter found two. The gate compares the two and refused every
        // candidate on `purging_and_embargo_applied` — correctly, because a
        // run whose folds cannot be rebuilt from its own description is a run
        // nobody can check. The defect was never in the gate; it was two
        // implementations of one split, which is what the gate exists to
        // catch. There is now one, and this arm cannot drift from it again
        // because it no longer has arithmetic of its own to drift with.
        const FOLDS: usize = 3;
        const LABEL_HORIZON: usize = 1;
        const EMBARGO: usize = 1;
        let splits = PurgedSplit::new(FOLDS, LABEL_HORIZON, EMBARGO)
            .and_then(|split| split.split(pre.len()))
            .map_err(|error| {
                Error::invalid(format!(
                    "the pre-holdout region of {} observation(s) cannot be split into {FOLDS} \
                     purged folds: {}",
                    pre.len(),
                    error.message()
                ))
            })?;
        let mut in_sample = Vec::with_capacity(splits.len());
        let mut out_of_sample = Vec::with_capacity(splits.len());
        let mut purged = 0usize;
        let mut embargoed = 0usize;
        for split in &splits {
            in_sample.push(split.train.iter().map(|&i| pre[i]).collect::<Vec<f64>>());
            out_of_sample.push(split.test.iter().map(|&i| pre[i]).collect::<Vec<f64>>());
            purged += split.purged;
            embargoed += split.embargoed;
        }

        let trace = harness.trace();
        let timings = trace
            .timings
            .iter()
            .map(|(feature, (used_at, known_at))| FeatureTiming {
                feature: feature.clone(),
                known_at: *known_at,
                used_at: *used_at,
            })
            .collect();

        // The charge series is built alongside the equity curve the returns
        // come from, so the two are aligned by construction and the tail slice
        // is the same window on both.
        let charged = &charges[split..];
        let gross: Vec<f64> = tail
            .iter()
            .zip(charged)
            .map(|(net, charge)| net + charge)
            .collect();
        let net = NetReturns::of(&gross, charged)?;

        let holdout = HoldoutInputs {
            returns: tail.to_vec(),
            in_sample_folds: in_sample,
            out_of_sample_folds: out_of_sample,
            periods_per_year: PERIODS_PER_YEAR,
            cross_validation: CrossValidationRun {
                folds: FOLDS,
                label_horizon: LABEL_HORIZON,
                embargo: EMBARGO,
                observations: pre.len(),
                purged,
                embargoed,
            },
            leakage: LeakageAudit {
                timings,
                restated_without_snapshots: Vec::new(),
            },
            // The bars the clock above actually walked, by content, so the
            // gate can tell this series came out of a simulation.
            manifest: recorded_manifest(subject, bars)?,
        };
        // Stressed here, from the run just scored, so the position the
        // library is applied to is one this candidate chose to hold on this
        // window and not a figure reconstructed later from somewhere else.
        let stress = self
            .stress_peak(subject, &result)
            .map_err(|error| error.message().to_string());
        Ok(Scored {
            holdout,
            net,
            stress,
        })
    }

    /// Apply the standard scenario library to the largest position a
    /// candidate's run held (§3's "stress", R12-MODEL-1159; ADR 0408).
    ///
    /// The strategy factory backtested what it generated and never asked what
    /// a gap, a credit event or a liquidity drought would have done to the
    /// book a candidate was willing to carry: `StressTester` stressed the
    /// platform's open book and nothing a search produced. The beta is the
    /// one the platform's own stage reads, `MarketFactor` over the closes
    /// this engine holds, and the exit is priced off the backtest's own cost
    /// model, so no figure is written at this seam. A subject the factor
    /// cannot measure is stressed by nothing and says so on `unmodelled`,
    /// rather than reporting the liquidation cost alone as a loss.
    ///
    /// **Measured, not gated.** No loss tolerance for a strategy candidate
    /// has been given, and inventing one here would be a promotion rule
    /// nobody set (ADR 0408).
    fn stress_peak(
        &self,
        subject: &ObjectId,
        result: &qip_simulation_engine::backtest::BacktestResult,
    ) -> Result<CandidateStress> {
        let (notional, equity) = peak_exposure(result, subject.as_str())?.ok_or_else(|| {
            Error::invalid(format!(
                "the run held no position on {subject}, so there is nothing to stress"
            ))
        })?;
        let tape: BTreeMap<String, Vec<f64>> = self
            .history
            .iter()
            .map(|(name, bars)| {
                (
                    name.clone(),
                    bars.iter().map(|bar| bar.close.to_f64()).collect(),
                )
            })
            .collect();
        let market = qip_risk::market_factor::MarketFactor::estimate(&tape);
        let mut betas = BTreeMap::new();
        if let Some(beta) = market.beta_of(subject.as_str()) {
            betas.insert(qip_risk::market_factor::EQUITY_SHOCK.to_string(), beta);
        }
        let unmodelled = betas.is_empty();
        let costs = &result.config.costs;
        let tester = qip_simulation_engine::scenario::StressTester::new(
            costs.commission_bps + costs.half_spread_bps + costs.tax_bps,
        );
        let exposure = qip_simulation_engine::scenario::FactorExposure {
            object_id: subject.as_str().to_string(),
            notional,
            betas,
        };
        let results = tester.apply_all(
            &qip_simulation_engine::scenario::standard_library(),
            &[exposure],
            equity,
            result.finished_at,
        )?;
        let worst = results
            .first()
            .ok_or_else(|| Error::invalid("the scenario library applied no scenario"))?;
        Ok(CandidateStress {
            scenarios: results.len(),
            worst_scenario: worst.scenario.clone(),
            worst_loss_fraction: worst.loss_fraction,
            unmodelled,
        })
    }
}

/// What the scenario library did to a candidate's largest position.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidateStress {
    /// Scenarios applied: the whole library, every time.
    pub scenarios: usize,
    /// The scenario that cost the most.
    pub worst_scenario: String,
    /// Its loss, as a positive fraction of the equity the run had when it
    /// held that position.
    pub worst_loss_fraction: f64,
    /// Whether the factor model had no beta for the subject, so the loss is
    /// the stressed exit cost alone and no shock reached the position.
    pub unmodelled: bool,
}

/// The largest signed notional a run held on `subject`, and the equity it
/// had at that instant.
///
/// The largest and not the last: a strategy that ends a window flat would
/// otherwise be stressed at nothing, however large the book it carried an
/// hour earlier, and a stress test that only ever looks at the closing bell
/// measures when the window ended rather than what the strategy risks.
/// `None` when the run never held a position on the subject; an error when
/// a notional overflows, which is refused rather than saturated.
fn peak_exposure(
    result: &qip_simulation_engine::backtest::BacktestResult,
    subject: &str,
) -> Result<Option<(Decimal, f64)>> {
    let mut held = Decimal::ZERO;
    let mut peak: Option<(Decimal, f64)> = None;
    for fill in result.fills.iter().filter(|fill| fill.object_id == subject) {
        held += fill.quantity;
        let notional = held.checked_mul(fill.price).ok_or_else(|| {
            Error::numeric(format!(
                "the position on {subject} overflowed at {}",
                fill.at.to_rfc3339()
            ))
        })?;
        let larger = peak.is_none_or(|(best, _)| notional.abs() > best.abs());
        if larger && !notional.is_zero() {
            let equity = result
                .equity_curve
                .iter()
                .take_while(|(at, _)| *at <= fill.at)
                .last()
                .map_or(result.config.initial_capital, |(_, equity)| *equity);
            peak = Some((notional, equity.to_f64()));
        }
    }
    Ok(peak)
}

/// What a turn's backtest produced beyond its counts: the bars it consumed
/// and every registered candidate's verdict, for the results record
/// `maybe_turn` journals under the campaign.
struct TurnResults {
    window: qip_lifecycle::evidence::DatasetManifest,
    candidates: Vec<CandidateResult>,
}

/// One candidate scored: the gate's evidence, and the holdout tail as a
/// cost-charged series.
struct Scored {
    holdout: HoldoutInputs,
    net: NetReturns,
    /// The scenario library over the run's largest position, or why it
    /// could not be applied.
    stress: std::result::Result<CandidateStress, String>,
}

/// Recover, per period, the cost the equity curve already absorbed.
///
/// The backtester's returns are net: the fills' commission, spread and impact
/// are inside the equity curve before the return is taken. `NetReturns` wants
/// the deduction visible next to the result it changed, so the charge is
/// reconstructed here from the fills rather than asserted -- and
/// `NetReturns::is_costless` can then notice a window that paid nothing, which
/// is a cost model that is switched off rather than a strategy that is free.
///
/// A fill at instant `t` belongs to the period ending at the first curve point
/// at or after it, matching `equity_returns`, which takes each return over the
/// interval between consecutive curve points. The charge is expressed in
/// return units by dividing by the equity the period started from -- the same
/// denominator the return itself uses.
///
/// This is the crossing point between money and statistics: fills carry
/// `Decimal` costs, and everything downstream of here is `f64` because a
/// Sharpe ratio is not money.
fn period_charges(result: &qip_simulation_engine::backtest::BacktestResult) -> Vec<f64> {
    let curve = &result.equity_curve;
    let periods = curve.len().saturating_sub(1);
    let mut charges = vec![0.0; periods];
    if periods == 0 {
        return charges;
    }
    for fill in &result.fills {
        // The period whose closing instant is the first at or after the fill.
        let index = curve.partition_point(|(at, _)| *at < fill.at);
        if index == 0 || index > periods {
            continue;
        }
        let opening = curve[index - 1].1.to_f64();
        if opening.abs() < 1e-12 {
            continue;
        }
        charges[index - 1] += fill.cost.total() / opening;
    }
    charges
}

/// The capital a full-weight position can be taken with against this data.
///
/// A position of `max_weight` must sit inside the impact model's participation
/// limit on the bars the strategy actually trades on, or the order is refused
/// and the run measures nothing.
///
/// Sized off the tenth percentile of traded notional rather than the median,
/// because the binding case is the thin bar and not the typical one: at the
/// median, nine tenths of a run clears and the tenth is refused, which is
/// enough to leave a candidate with four fills over a hundred and eighty
/// decisions. `PARTICIPATION` is then half the impact model's own 20% ceiling,
/// so an ordinary bar has room to spare.
///
/// A quantile rather than the mean: one opening print many times the typical
/// size would drag a mean upward and size every order in the run off a bar
/// that happened once.
///
/// Refuses rather than defaults when the data has no volume at all. A run
/// against an instrument nothing traded cannot produce evidence, and quietly
/// choosing a capital figure would produce a backtest that looks like one.
/// The venue the crowding replay trades on.
///
/// The same simulated venue the foundry mints its candidates against, so the
/// re-measurement is not quietly a different market.
const CROWDING_VENUE: &str = FOUNDRY_VENUE;

/// The simulated venue every foundry candidate is minted against. Named so
/// the paper eligibility seed's acceptance suite can read the venue the deep
/// brain declares its strategies at from the code that declares it, rather
/// than from a copy of the literal (R12-GOV-6116, decision 33.318).
pub const FOUNDRY_VENUE: &str = "XSIM";

fn tradeable_capital(bars: &[Bar], max_weight: f64) -> Result<Decimal> {
    /// Half the impact model's own ceiling, leaving room on a thin bar.
    const PARTICIPATION: f64 = 0.10;

    let mut traded: Vec<f64> = bars
        .iter()
        .map(|bar| bar.volume.to_f64() * bar.close.to_f64())
        .filter(|notional| *notional > 0.0)
        .collect();
    if traded.is_empty() {
        return Err(Error::invalid(format!(
            "no bar of the {} observed traded at all; an instrument nothing traded cannot be \
             backtested, and choosing a capital figure anyway would produce a run that looks \
             like evidence",
            bars.len()
        )));
    }
    traded.sort_by(f64::total_cmp);
    // The tenth percentile of the bars that traded, not the median: the
    // binding case is the thin bar, not the typical one. At the median, nine
    // tenths of a run clears and the tenth is refused -- measured, that left a
    // candidate with four fills across a hundred and eighty decisions.
    //
    // Quiet bars are not a defect at this frequency. An order landing on one
    // is refused for that bar and the run continues; what must not happen is
    // every order being refused, which is what an institutional default does
    // against a one-minute bar.
    let thin = traded[traded.len() / 10];
    // `max_weight` is the ceiling the harness scales conviction against, so
    // this is the largest position a candidate can ask for.
    let weight = if max_weight > 0.0 { max_weight } else { 1.0 };
    Decimal::from_f64(thin * PARTICIPATION / weight).ok_or_else(|| {
        Error::numeric(format!(
            "a thin-bar notional of {thin} does not yield a representable capital figure"
        ))
    })
}

/// How much this instrument trades: mean notional across every bar.
///
/// The statistic a subject is *chosen* by, which is a different question from
/// the one it is *sized* by above. Depth asks "where can a search produce
/// evidence at all"; the thin-bar percentile asks "how large an order clears
/// there". Averaging across every bar rather than only the traded ones is what
/// makes the difference visible: an instrument quiet in nine bars of ten has a
/// tenth the depth of one that trades continuously, however similar their
/// traded bars look.
///
/// `None` when nothing traded in any bar.
fn depth(bars: &[Bar]) -> Option<f64> {
    if bars.is_empty() {
        return None;
    }
    let total: f64 = bars
        .iter()
        .map(|bar| bar.volume.to_f64() * bar.close.to_f64())
        .sum();
    (total > 0.0).then(|| total / bars.len() as f64)
}

/// The spacing of the data, taken as the gap between the first two bars.
///
/// Used as the execution lag so a decision trades at the *next* bar whatever
/// the bar is. Falls back to a day when there is nothing to measure, matching
/// [`ExecutionAssumptions::next_bar`] -- a single bar cannot be backtested
/// anyway, and the minimum-history bar refuses long before this is reached.
fn bar_interval(bars: &[Bar]) -> qip_core::Duration {
    match bars {
        [first, second, ..] => qip_core::Duration::from_secs(
            second
                .close_time()
                .as_secs()
                .saturating_sub(first.close_time().as_secs())
                .max(1),
        ),
        _ => qip_core::Duration::from_days(1),
    }
}

/// Daily bars. Stated once so the holdout evidence and the challenger
/// comparison annualise on the same basis -- two annualisations of the same
/// series that disagree produce two Sharpe ratios for one strategy.
const PERIODS_PER_YEAR: f64 = 252.0;

/// A tiny deterministic fold of a subject name into the seed. Not a hash
/// with any properties beyond "different names, almost always different
/// corners" — collisions cost nothing but two subjects sharing a search
/// stream.
fn fold(subject: &str) -> u64 {
    subject.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, byte| {
        (acc ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;
    use qip_contracts::FeatureKey;
    use qip_contracts::SignalKind;
    use qip_core::{Context, Duration};
    use qip_evolution::cost_model::NetReturns;
    use qip_financial::universe::Universe;
    use qip_kernel::config::PlatformConfig;
    use qip_lifecycle::ledger::LifecycleLedger;
    use qip_market_ingestion::synthetic::{EnvironmentConfig, SyntheticEnvironment};
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;
    use qip_strategy::ir::{Expr, Rule, StrategySpec};

    fn start() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    fn platform() -> Result<Platform> {
        let config = PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start(), config.seed);
        Platform::new(
            config,
            context,
            Telemetry::silent(),
            Universe::new(),
            LimitSet::conservative_default(),
        )
    }

    fn engine(every: u64) -> EvolutionEngine {
        engine_with(EvolutionConfig {
            every_cycles: every,
            ..EvolutionConfig::default()
        })
    }

    fn engine_with(config: EvolutionConfig) -> EvolutionEngine {
        let step = Duration::from_mins(1);
        let synthetic = EnvironmentConfig {
            seed: 7,
            step,
            ..EnvironmentConfig::default()
        };
        // The production constructor, deliberately: every round test in this
        // module then runs against the reference universe a deployment gets,
        // not a fixture that could quietly diverge from it.
        EvolutionEngine::over_synthetic(
            config,
            SyntheticEnvironment::demo(start(), synthetic),
            7,
            start(),
        )
        .expect("the demo environment yields a reference universe")
    }

    /// The longest array anywhere in `value`.
    fn longest_array(value: &serde_json::Value) -> usize {
        match value {
            serde_json::Value::Array(items) => items
                .iter()
                .map(longest_array)
                .max()
                .unwrap_or(0)
                .max(items.len()),
            serde_json::Value::Object(fields) => {
                fields.values().map(longest_array).max().unwrap_or(0)
            }
            _ => 0,
        }
    }

    /// The closed campaign record keeps the manifest and not the cache. An
    /// extract of the window is a per-bar array, so none may reach
    /// `MIN_EXTRACT` elements. An earlier version asserted a `cache` field
    /// was absent, which no type here has, so it could not fail.
    fn assert_no_window_extract(persisted: &serde_json::Value) {
        const MIN_EXTRACT: usize = 8;
        assert_eq!(
            longest_array(&serde_json::json!({"x": [0, 1, 2, 3, 4, 5, 6, 7]})),
            MIN_EXTRACT,
            "premise: the detector sees an extract of that length"
        );
        let longest = longest_array(persisted);
        assert!(
            longest < MIN_EXTRACT,
            "the closed record carries an array of {longest} elements, an extract of the window the cache held: {persisted}"
        );
    }

    /// The statistics the gate read ride every candidate (§22.4). Each is
    /// checked against the evidence the factory holds and the gate's own
    /// arithmetic, so a record that invented or dropped a figure disagrees.
    /// Returns how many candidates carried a deflation.
    // The equalities compare figures the gate computed twice over one series,
    // which must agree exactly, not approximately.
    #[allow(clippy::float_cmp)]
    fn assert_statistics_are_the_gates(
        platform: &Platform,
        record: &ResearchCampaignResults,
    ) -> Result<usize> {
        use qip_kernel::campaign_results::CandidateVerdict;
        for candidate in &record.candidates {
            let stats = candidate.statistics.as_ref().ok_or_else(|| {
                Error::not_found(format!("statistics on {}", candidate.strategy_id))
            })?;
            let id = qip_contracts::signal::StrategyId::new(candidate.strategy_id.clone());
            let evidence = platform
                .central()
                .factory()
                .candidate(&id)
                .ok_or_else(|| Error::not_found("the registered candidate"))?
                .evidence();
            let returns = &evidence
                .holdout
                .as_ref()
                .ok_or_else(|| Error::not_found("holdout evidence"))?
                .holdout_returns;
            assert!(
                !returns.is_empty(),
                "premise: the candidate has a holdout series"
            );
            assert_eq!(stats.observations, returns.len());
            let growth: f64 = returns.iter().fold(1.0, |g, r| g * (1.0 + r));
            assert!((stats.cumulative_return - (growth - 1.0)).abs() < 1e-12);
            let observed = qip_simulation_engine::validation::deflated_sharpe(
                returns,
                1,
                evidence
                    .holdout
                    .as_ref()
                    .map_or(1.0, |h| h.periods_per_year),
            )?;
            assert_eq!(stats.observed_sharpe, observed.observed);
            // Held back before the gate: nothing was charged, so no deflation.
            // Otherwise the deflation is the gate's own, over the lifetime
            // count the ledger holds, never fewer than this round's.
            assert_eq!(
                stats.deflation.is_some(),
                candidate.verdict != CandidateVerdict::HeldBack,
                "a deflation was quoted for a candidate the gate never saw, or withheld from one it judged"
            );
            if let Some(deflation) = stats.deflation {
                assert!(
                    deflation.trials >= record.trials,
                    "the deflating count is the lifetime one"
                );
                let gate = qip_simulation_engine::validation::deflated_sharpe(
                    returns,
                    deflation.trials,
                    evidence
                        .holdout
                        .as_ref()
                        .map_or(1.0, |h| h.periods_per_year),
                )?;
                assert_eq!(deflation.expected_maximum, gate.expected_maximum);
                assert_eq!(
                    deflation.probability.is_some(),
                    gate.observed > gate.expected_maximum
                );
                if let Some(probability) = deflation.probability {
                    assert_eq!(probability, gate.probability);
                }
            }
        }
        Ok(record
            .candidates
            .iter()
            .filter(|c| c.statistics.is_some_and(|s| s.deflation.is_some()))
            .count())
    }

    /// Sense enough minutes that a subject crosses the minimum-history bar,
    /// then run `rounds` rounds, feeding more history between each.
    fn run_rounds(rounds: u64) -> Result<(Platform, EvolutionEngine, Vec<RoundSummary>)> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut summaries = Vec::new();
        for round in 1..=rounds {
            if let Some(summary) = engine.maybe_turn(&mut platform, round, now)? {
                summaries.push(summary);
            }
            for _ in 0..120 {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
        }
        Ok((platform, engine, summaries))
    }

    /// R12-TICK-2073: `EvolutionEngine::sense` must carry each tape bar's
    /// `known_at` release instant into the platform beside the bar. A bar
    /// released six hours after its close is refused before release and
    /// admitted with that release instant at release.
    ///
    /// Mutation: pass `&[]` instead of `&own_releases` to `absorb` and the
    /// recorded release instant vanishes.
    #[test]
    fn sense_carries_a_tapes_release_instant_into_the_platform_history() -> Result<()> {
        use qip_market::bar::Interval;
        use qip_market_ingestion::tape::{
            SCHEMA_VERSION, Tape, TapeDocument, TapeFeed, TapeObservation,
        };
        let close = Timestamp::parse_rfc3339("2025-01-03T00:00:00Z").expect("a close");
        let release = Timestamp::parse_rfc3339("2025-01-03T06:00:00Z").expect("a release");
        let price = || qip_core::Decimal::from_int(110);
        let tape = Tape::from_document(TapeDocument {
            schema_version: SCHEMA_VERSION,
            name: "evolution-release".to_string(),
            description: "one daily bar released six hours after its close".to_string(),
            interval: Interval::Day,
            observations: vec![TapeObservation {
                object_id: "OBJ-REL".to_string(),
                venue: "XNYS".to_string(),
                at: close.to_rfc3339(),
                known_at: release.to_rfc3339(),
                open: price(),
                high: price(),
                low: price(),
                close: price(),
                volume: qip_core::Decimal::from_int(1_000),
            }],
            macro_releases: Vec::new(),
            alternative_data: Vec::new(),
            dividend_declarations: Vec::new(),
            listing_changes: Vec::new(),
        })?;
        let mut engine = EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 0,
                ..EvolutionConfig::default()
            },
            Box::new(TapeFeed::new(tape)),
            CardProvenance::Replayed,
            7,
            Universe::new(),
        )?;
        let mut platform = platform()?;
        assert_eq!(
            engine.sense(&mut platform, close)?,
            0,
            "a closed bar was absorbed before its release"
        );
        assert_eq!(
            engine.sense(&mut platform, release)?,
            1,
            "the tape bar was not absorbed at its release"
        );
        let open_time = close.saturating_sub(Interval::Day.duration());
        assert_eq!(
            platform.bar_release_instant("OBJ-REL", "XNYS", open_time, close),
            Some(release),
            "EvolutionEngine::sense dropped the bar's release instant"
        );
        Ok(())
    }

    #[test]
    fn a_round_registers_only_when_the_reference_universe_is_populated() -> Result<()> {
        // The reference-data gap, driven end to end. The composition root
        // assembled this engine with `Universe::new()` because the node had no
        // reference-data source: the backtester then rejected every order as
        // an unknown instrument, the no-fill refusal discarded every
        // candidate, and the loop was visibly off. The same feed is run
        // through both assemblies below, so the universe is the only
        // difference between the round that registers and the round that
        // cannot.
        let step = Duration::from_mins(1);
        let synthetic = EnvironmentConfig {
            seed: 7,
            step,
            ..EnvironmentConfig::default()
        };
        let environment = SyntheticEnvironment::demo(start(), synthetic.clone());
        let universe = crate::reference::synthetic_universe(&environment, start())?;
        // The premise, part one: the derived universe is populated, and by
        // exactly the instruments the feed stamps its bars with.
        assert!(
            !universe.is_empty(),
            "the derived universe is empty, which is the defect itself"
        );
        assert_eq!(
            universe.len(),
            environment.instruments().len(),
            "the universe does not cover the feed's instrument list"
        );

        let round = |universe: Universe| -> Result<RoundSummary> {
            let mut platform = platform()?;
            let mut engine = EvolutionEngine::new(
                EvolutionConfig {
                    every_cycles: 1,
                    ..EvolutionConfig::default()
                },
                Box::new(SyntheticEnvironment::demo(start(), synthetic.clone())),
                CardProvenance::Synthetic,
                7,
                universe,
            )?;
            let mut now = start();
            for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
            engine
                .maybe_turn(&mut platform, 1, now)?
                .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))
        };

        // The premise, part two: over an empty universe the same search
        // proposes candidates and registers none of them. Without this half,
        // "registered >= 1" below could be true of a gate that admits
        // everything regardless of whether anything filled.
        let starved = round(Universe::new())?;
        assert!(
            starved.proposed >= 1,
            "the search proposed nothing, so the contrast is about the search: {starved:?}"
        );
        assert_eq!(
            starved.registered, 0,
            "a candidate registered against an empty universe; no order can have filled,              so its evidence is a flat line: {starved:?}"
        );
        assert!(
            starved.discarded >= 1,
            "nothing was discarded over the empty universe: {starved:?}"
        );

        let fed = round(universe)?;
        assert!(
            fed.registered >= 1,
            "no candidate registered against the populated universe: {fed:?}. Registration              requires `evaluate` to return evidence, and `evaluate` refuses a run with no              fills -- so this also asserts the backtests actually traded"
        );
        Ok(())
    }

    #[test]
    fn every_registered_candidate_is_stressed_against_the_whole_scenario_library() -> Result<()> {
        // R12-MODEL-1159's "stress": until ADR 0408 the factory backtested
        // what it generated and nothing applied a scenario to a candidate, so
        // the strategy factory's scope had no stress at all on the path from
        // the deep brain's root.
        let (_platform, _engine, summaries) = run_rounds(1)?;
        let first = summaries
            .first()
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        // Premise: something registered, or equality at zero proves nothing.
        assert!(
            first.registered >= 1,
            "no candidate was registered, so the stress step is untested: {first:?}"
        );
        assert_eq!(
            first.stress_measured, first.registered,
            "{} registered and {} stressed; refusals: {:?}",
            first.registered, first.stress_measured, first.stress_refusals
        );
        let library: Vec<String> = qip_simulation_engine::scenario::standard_library()
            .into_iter()
            .map(|scenario| scenario.name)
            .collect();
        let (scenario, loss) = first
            .stress_worst
            .clone()
            .ok_or_else(|| Error::not_found("a worst stressed loss"))?;
        assert!(
            library.contains(&scenario),
            "{scenario} is not a scenario of the library: {library:?}"
        );
        // A loss above zero: the stressed exit alone costs something, so a
        // zero here is a position of nothing or a tester never called.
        assert!(loss > 0.0, "the worst stressed loss was {loss}");
        assert!(
            first.describe().contains("measured, not gated: ADR 0408"),
            "the round line does not report the stress: {}",
            first.describe()
        );
        Ok(())
    }

    #[test]
    fn a_candidate_is_stressed_at_the_largest_position_its_run_held_and_not_the_one_it_ended_on()
    -> Result<()> {
        use qip_simulation_engine::backtest::{BacktestResult, SimulatedFill};
        let at = |minute: i64| Timestamp::from_millis(minute * 60_000);
        let fill = |minute: i64, quantity: i64| SimulatedFill {
            at: at(minute),
            object_id: "obj-AAA".to_string(),
            quantity: Decimal::from_int(quantity),
            price: Decimal::from_int(10),
            cost: Default::default(),
        };
        let config = BacktestConfig::default();
        let result = BacktestResult {
            strategy: "s".to_string(),
            started_at: at(0),
            finished_at: at(10),
            config,
            equity_curve: vec![
                (at(0), Decimal::from_int(1_000)),
                (at(2), Decimal::from_int(900)),
            ],
            returns: Vec::new(),
            // Long thirty, then out to five, then flat: the run ends holding
            // nothing, and the book it carried is three hundred.
            fills: vec![
                fill(1, 30),
                fill(3, -25),
                fill(4, -5),
                SimulatedFill {
                    object_id: "obj-BBB".to_string(),
                    ..fill(5, 1_000)
                },
            ],
            rejected: Vec::new(),
            missing_prices: Vec::new(),
            total_commission: 0.0,
            total_spread: 0.0,
            total_impact: 0.0,
            rebalance_count: 0,
            guarded_reads: 0,
            position_lifecycle: BTreeMap::new(),
            superseded: 0,
            outages: Vec::new(),
        };
        let (notional, equity) = peak_exposure(&result, "obj-AAA")?
            .ok_or_else(|| Error::not_found("a peak position"))?;
        assert_eq!(notional, Decimal::from_int(300));
        // The equity the run had when it held the peak (the minute-0 mark),
        // not the later 900 it ended on.
        assert!(
            (equity - 1_000.0).abs() < 1e-9,
            "equity at the peak was {equity}"
        );
        assert!(peak_exposure(&result, "obj-CCC")?.is_none());
        Ok(())
    }

    #[test]
    fn every_registered_candidate_has_its_edge_re_measured_against_company() -> Result<()> {
        // The gap ADR 0059 closes. A tape has no counterparties that respond,
        // so a candidate whose apparent edge consists entirely of being the
        // only participant on its side scored exactly like one whose edge
        // would survive company — and `with_agents`, which is what tells them
        // apart, had no caller outside a test in its own crate.
        let (_platform, _engine, summaries) = run_rounds(1)?;
        let first = summaries
            .first()
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        // Premise: something registered. A round that registered nothing has
        // nothing to re-measure and would satisfy the equality below at zero.
        assert!(
            first.registered >= 1,
            "no candidate was registered, so the crowding wire is untested: {first:?}"
        );
        assert_eq!(
            first.crowding_measured, first.registered,
            "{} candidate(s) registered and {} were re-measured; a candidate that \
             reached the ladder without the comparison is the gap this closes: {:?}",
            first.registered, first.crowding_measured, first.crowding
        );
        // The comparison has to be an experiment. A panel that places nothing
        // makes both runs the same run, the difference zero, and a reader
        // takes that for a strategy that survives company.
        assert_eq!(
            first.crowding_uncontested, 0,
            "the panel sat out {} of {} comparison(s), so those differences are \
             between two identical runs: {:?}",
            first.crowding_uncontested, first.crowding_measured, first.crowding
        );
        // **What this tape actually shows, asserted rather than assumed.** The
        // panel places thousands of orders and every comparison comes back
        // with a cost of zero to the last digit: the book's displayed size at
        // the touch is far larger than the panel's clips, so the strategy
        // arrives to the same quote either way. That is a real physical
        // outcome and it is *not* evidence the edge survives company — it is
        // ADR 0059's "the panel being so small it changes nothing", observed.
        //
        // The count is what keeps the two apart, and this assertion is
        // deliberately the strict one: if a change ever makes the panel bite
        // on this tape, this test fails and somebody has to decide whether
        // that is a better measurement or a panel quietly enlarged until it
        // said something. A silently improving number is the outcome worth
        // preventing here.
        assert_eq!(
            first.crowding_unmoved, first.crowding_measured,
            "the panel moved the book on this tape, where it has always left it \
             unmoved. If that is deliberate, say so; if it is a panel enlarged \
             until the number spoke, ADR 0059 forbids it: {:?}",
            first.crowding
        );
        // And every line says what it rests on, first thing.
        for line in &first.crowding {
            assert!(
                line.starts_with(qip_simulation_engine::agents::NOT_CALIBRATED_STATEMENT),
                "a crowding line does not open with the calibration statement: {line}"
            );
        }
        // The measurement decides nothing. `promoted`, `gate_refused` and
        // `held_back` account for every registered candidate — the third is
        // the concentration verdict's own count of candidates it kept away
        // from the gate (rule 31), which is a deterministic control and not
        // this measurement — and an inversion subtracts from none of them:
        // ADR 0059's load-bearing half, asserted rather than left to the
        // comment that says it. The identity is the one
        // `every_candidate_the_round_registers_is_put_in_front_of_the_holdout_gate`
        // already asserts; this test said `promoted + gate_refused` until
        // the lane that added `held_back` and the lane that added this
        // measurement met.
        assert_eq!(
            first.promoted + first.gate_refused + first.held_back,
            first.registered,
            "a registered candidate reached neither promotion, a gate refusal nor the \
             concentration hold, so something other than the gate judged it: {first:?}"
        );
        Ok(())
    }

    #[test]
    fn the_first_round_crowns_a_champion_from_a_candidate_the_gate_admitted() -> Result<()> {
        // Before this module nothing was ever named the strategy that speaks
        // for an instrument, so nothing could ever be replaced and the whole
        // champion/challenger apparatus was unreachable from any deployed
        // path.
        let (_platform, engine, summaries) = run_rounds(1)?;
        let first = summaries
            .first()
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        // The premise: the gate admitted something. A round that registered
        // nothing has no candidate to crown and would pass this vacuously.
        assert!(
            first.registered >= 1,
            "no candidate was registered, so the crowning is untested: {first:?}"
        );
        let challenge = first
            .challenge
            .as_ref()
            .ok_or_else(|| Error::not_found("the contest that follows registration"))?;
        assert!(
            challenge.crowned.is_some(),
            "the first round installed no champion: {:?}",
            challenge.refusals
        );
        assert_eq!(engine.succession_stats().installations, 1);
        assert_eq!(engine.desk.champions(), 1);
        // And a bootstrap is not a comparison: nothing was minted or judged.
        assert_eq!(challenge.minted, 0);
        assert_eq!(engine.succession_stats().comparisons, 0);
        Ok(())
    }

    #[test]
    fn a_champion_the_ledger_has_not_demoted_survives_into_the_next_round() -> Result<()> {
        // Written against a real regression. The desk first used
        // `ChampionBook::stale`, which returns champions whose stage no longer
        // holds capital -- true of every candidate-stage champion, because a
        // bottom-rung strategy has never held capital. It dethroned the
        // incumbent every round: three rounds produced three installations,
        // zero challenges, and a contest that could never run.
        let (_platform, engine, summaries) = run_rounds(3)?;
        assert!(
            summaries.len() >= 3,
            "the premise failed: only {} round(s) ran",
            summaries.len()
        );
        assert_eq!(
            engine.succession_stats().installations,
            1,
            "the champion was reinstalled, so it did not survive its round"
        );
        assert!(
            engine.succession_stats().challenges >= 2,
            "no challenge round ran after the bootstrap: {:?}",
            engine.succession_stats()
        );
        Ok(())
    }

    #[test]
    fn every_challenger_minted_is_counted_as_a_trial() -> Result<()> {
        // The multiple-comparisons invariant. Minting challengers from the
        // champion and reporting the best one, deflated only by the generative
        // search that produced their parent, is the problem the trial ledger
        // exists to prevent -- with extra steps.
        let (_platform, engine, summaries) = run_rounds(2)?;
        let (first, second) = match summaries.as_slice() {
            [first, second, ..] => (first, second),
            other => {
                return Err(Error::not_found(format!("two rounds; got {}", other.len())));
            }
        };
        let challenge = second
            .challenge
            .as_ref()
            .ok_or_else(|| Error::not_found("the second round's contest"))?;
        // The premise: challengers were actually minted. With none, the trial
        // arithmetic below would hold for the wrong reason.
        assert!(
            challenge.minted > 0,
            "no challenger was minted, so the count is untested: {challenge:?}"
        );
        assert_eq!(
            second.trials - first.trials,
            engine.config.candidates + challenge.minted,
            "the ledger grew by the generative search alone; the {} challenger(s) minted \
             from the champion were not counted",
            challenge.minted
        );
        assert_eq!(engine.succession_stats().challenges, 1);
        Ok(())
    }

    #[test]
    fn an_instrument_nothing_traded_is_not_searched_even_when_it_is_the_only_candidate()
    -> Result<()> {
        // The ranking already puts an untradeable instrument last, so this is
        // the case only the filter can decide: it is the sole subject with
        // enough history, and the round must refuse rather than search it.
        // Every order would be rejected by the impact model, the equity curve
        // would be flat, and the trials would be spent on a question with no
        // answer.
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }

        let untradeable = "OBJ000000000000000UST10Y";
        // Real bars from the illiquid bond, with every traded volume set to
        // zero: an instrument nothing traded on, which is the case under test.
        //
        // The bond's own volumes were used until 2026-09-08, on the strength
        // of its being thin enough that `tradeable_capital` refused it. That
        // held only for the short window the engine then searched on. Once a
        // search waited for the history its gate requires, the same bond
        // accumulated enough traded notional to be backtestable and the
        // premise failed — the test had been resting on how little data the
        // engine happened to collect rather than on anything about the
        // instrument. Zeroing the volumes makes the premise structural, and
        // true at any window length.
        let bars: Vec<Bar> = engine
            .history
            .get(untradeable)
            .cloned()
            .ok_or_else(|| Error::not_found("the bond's own history"))?
            .into_iter()
            .map(|mut bar| {
                bar.volume = Decimal::ZERO;
                bar
            })
            .collect();
        // The premise, in two parts: it has enough history to be eligible, and
        // it genuinely cannot be traded.
        assert!(
            bars.len() >= engine.config.minimum_bars,
            "the premise failed: too little history to be eligible anyway"
        );
        assert!(
            tradeable_capital(&bars, engine.config.max_weight).is_err(),
            "the premise failed: a series with no traded volume was accepted as backtestable, \
             so this proves nothing"
        );

        engine.history.clear();
        engine.history.insert(untradeable.to_string(), bars);
        assert!(
            engine.maybe_turn(&mut platform, 1, now)?.is_none(),
            "the round searched an instrument on which nothing traded"
        );
        // And the trial ledger did not move: a refused round is not a search.
        assert_eq!(platform.central().factory().candidates().count(), 0);
        Ok(())
    }

    #[test]
    fn a_run_in_which_nothing_traded_is_refused_rather_than_scored() -> Result<()> {
        // The failure this whole change exists for. Before it, an empty
        // universe and a day-long decision lag on minute bars meant every
        // backtest returned a perfectly flat equity curve, and the holdout
        // gate scored that flat line as a Sharpe ratio.
        let (_platform, engine, summaries) = run_rounds(1)?;
        let subject = ObjectId::from_string(
            summaries
                .first()
                .map(|summary| summary.subject.clone())
                .ok_or_else(|| Error::not_found("a round"))?,
        );
        let bars = engine
            .history
            .get(subject.as_str())
            .cloned()
            .ok_or_else(|| Error::not_found("the subject's own history"))?;
        // The premise: this instrument is tradeable, so nothing about the data
        // is what stops the run. Only the strategy is.
        assert!(
            tradeable_capital(&bars, engine.config.max_weight).is_ok(),
            "the premise failed: the subject cannot be backtested at all"
        );

        // A strategy that compiles, reads a real feature, fires on every bar
        // and stands down every time. It is the shape every generated
        // candidate had before the grammar fix, and it must not be scoreable.
        let spec = StrategySpec::new(
            qip_contracts::StrategyId::new("always-stands"),
            subject.clone(),
            Duration::from_secs(60),
        )
        .with_rule(Rule::new(
            "stand",
            SignalKind::Stand,
            Expr::feature(FeatureKey::new("up_bar", subject.clone())),
            Expr::Exact(qip_core::Decimal::ONE),
            Expr::Statistic(0.5),
            100,
        ));

        let error = match engine.evaluate(&subject, &spec, &bars) {
            Err(error) => error,
            Ok(_) => {
                return Err(Error::invalid(
                    "a strategy that never took a position was scored as evidence",
                ));
            }
        };
        assert!(
            error.message().contains("is not evidence"),
            "the refusal does not name the cause: {}",
            error.message()
        );
        Ok(())
    }

    #[test]
    fn the_deeper_instrument_is_searched_even_when_a_thinner_one_has_more_history() -> Result<()> {
        // Ranking by bar count is really ranking by key order on this feed:
        // every subject accumulates bars at the same rate, so the tie is broken
        // by name. That is how the synthetic exchange's illiquid government
        // bond -- which sorts last -- came to be the subject of every round
        // this node had ever run.
        //
        // Both subjects below are tradeable, so the depth *filter* cannot
        // decide this; only the ranking can.
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }

        let deep = "OBJ00000000000000000VNTG";
        let thin = "OBJ00000000000000000ATFB";
        let mut deep_bars = engine
            .history
            .get(deep)
            .cloned()
            .ok_or_else(|| Error::not_found("the deep instrument's history"))?;
        let thin_bars = engine
            .history
            .get(thin)
            .cloned()
            .ok_or_else(|| Error::not_found("the thin instrument's history"))?;

        // Give the deeper instrument *less* history, so bar count and depth
        // point at different subjects and only one of them can be deciding.
        deep_bars.truncate(engine.config.minimum_bars + 1);
        let deep_depth = depth(&deep_bars).ok_or_else(|| Error::not_found("the deep depth"))?;
        let thin_depth = depth(&thin_bars).ok_or_else(|| Error::not_found("the thin depth"))?;
        assert!(
            deep_depth > thin_depth,
            "the premise failed: {deep} is not the deeper of the two"
        );
        assert!(
            deep_bars.len() < thin_bars.len(),
            "the premise failed: the deeper instrument does not have less history"
        );
        assert!(
            tradeable_capital(&thin_bars, engine.config.max_weight).is_ok(),
            "the premise failed: the thinner instrument is filtered out anyway, so the \
             ranking is not what decides"
        );

        engine.history.clear();
        engine.history.insert(deep.to_string(), deep_bars);
        engine.history.insert(thin.to_string(), thin_bars);

        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round over two eligible subjects"))?;
        assert_eq!(
            summary.subject, deep,
            "the round searched the instrument with more bars rather than the one it can \
             most readily trade"
        );
        Ok(())
    }

    #[test]
    fn a_challenger_derived_from_a_different_champion_is_not_judged_against_this_one() -> Result<()>
    {
        // A verdict is about a pair. Judging a challenger that mutated some
        // other parent would report a comparison that was never made, and the
        // succession it could produce would crown a strategy against a champion
        // it had never faced.
        let subject = ObjectId::from_string("OBJ00000000000000000VNTG");
        let mut foundry = StrategyFoundry::new(
            bar_catalogue(&subject)?,
            Grammar::over(FeaturePalette::from_catalogue(
                &bar_catalogue(&subject)?,
                &subject,
            )?),
            "central-research",
            qip_contracts::venue::VenueId::new("XSIM"),
            "test",
            11,
        )?;
        foundry.search(4)?;
        let candidates: Vec<Candidate> = foundry.pending().to_vec();
        // The premise: two *distinct* candidates, so "derived from a different
        // champion" is a real difference and not the same strategy twice.
        assert!(
            candidates.len() >= 2,
            "the search produced {} candidate(s); two are needed",
            candidates.len()
        );
        assert_ne!(candidates[0].id(), candidates[1].id());

        let ledger = LifecycleLedger::new();
        let mut here = SuccessionDesk::new(2, ChallengerPolicy::default())?;
        let mut elsewhere = SuccessionDesk::new(2, ChallengerPolicy::default())?;
        here.install_first(&ledger, &subject, &candidates[0], start())?;
        elsewhere.install_first(&ledger, &subject, &candidates[1], start())?;

        let mut compiler = StrategyCompiler::new(bar_catalogue(&subject)?);
        let grammar = Grammar::over(FeaturePalette::from_catalogue(
            &bar_catalogue(&subject)?,
            &subject,
        )?);
        let run = elsewhere
            .mint(subject.as_str(), &mut foundry, &mut compiler, grammar, 13)
            .ok_or_else(|| Error::not_found("a challenge round from the other champion"))?;
        let challenger = run
            .accepted()
            .first()
            .ok_or_else(|| Error::not_found("an accepted challenger"))?;
        // The premise: this challenger really did mutate the other champion.
        assert_eq!(challenger.champion(), candidates[1].id());

        let returns = vec![0.001_f64; 300];
        let error = match here.judge(
            &ledger,
            &subject,
            challenger,
            NetReturns::flat_bps(&returns, 5.0)?,
            NetReturns::flat_bps(&returns, 5.0)?,
            PERIODS_PER_YEAR,
            &foundry,
            "trending/normal",
            start(),
        ) {
            Err(error) => error,
            Ok(_) => {
                return Err(Error::invalid(
                    "a challenger of another champion was judged against this one",
                ));
            }
        };
        assert!(
            error.message().contains("mutated a different parent"),
            "the refusal does not name the cause: {}",
            error.message()
        );
        Ok(())
    }

    /// R12-MODEL-9003: a desk whose registry is at its cap starts no fit,
    /// and the refusal is counted and journaled naming the subject, so
    /// learning that stopped says why on the log. Mutation: drop the
    /// `registry_full` check in `maybe_learn` — the round fits, the
    /// registry refuses the card after the fit has run, and the round
    /// fails instead of being refused; the journaled-refusal assertion fails.
    #[test]
    fn a_full_registry_refuses_the_round_and_journals_why() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        for n in 0..qip_ai::registry::MAX_CARDS {
            engine
                .learning
                .registry_mut()
                .register(qip_ai::registry::ModelCard::new(
                    qip_core::ModelId::from_string(format!("m-full-{n}")),
                    "filler",
                    format!("9.{n}.0"),
                    "research",
                    start(),
                ))?;
        }
        assert!(
            engine.learning.registry_full(),
            "premise: the registry is full"
        );

        let mut refused = None;
        for cycle in 1..=16u64 {
            if let Some(round) = engine.maybe_learn(&mut platform, cycle, now)? {
                refused = Some(round);
                break;
            }
            now = now.saturating_add(Duration::from_mins(1));
        }
        let round = refused.ok_or_else(|| Error::not_found("a learning round"))?;
        let reason = round
            .refused_by_door
            .as_deref()
            .ok_or_else(|| Error::invalid("a full registry started a fit"))?;
        assert!(reason.contains("its cap"), "{reason}");
        assert!(
            round.registration.is_none(),
            "a card was registered past the cap"
        );
        let journaled = platform.refused_model_registrations()?;
        assert!(
            journaled
                .iter()
                .any(|record| record.refused == round.subject && record.reason == reason),
            "the refusal is not on the log: {journaled:?}"
        );
        Ok(())
    }

    #[test]
    fn the_node_fits_and_registers_a_model_rather_than_only_being_able_to() -> Result<()> {
        // The defect this closes was not that the model machinery was wrong.
        // It was that no running process built a registry, fitted anything, or
        // called `register_fit` -- so `drift_score` was 0.0 on every card that
        // could exist and the drift branch of `decision_eligibility` could not
        // fire. A desk that compiles and is never called is the same gap in a
        // new place, so this test drives it through the engine.
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        // The premise: nothing has been fitted, and the cadence is about to
        // permit one.
        assert_eq!(engine.learning_stats().rounds, 0);

        let mut round = None;
        for cycle in 1..=16u64 {
            if let Some(produced) = engine.maybe_learn(&mut platform, cycle, now)? {
                round = Some(produced);
                break;
            }
        }
        let round = round.ok_or_else(|| {
            Error::not_found("a learning round within sixteen cycles of the default cadence")
        })?;
        assert!(
            round.registration.is_some(),
            "the round fitted nothing: {:?}",
            round.ineligible
        );
        assert!(
            engine.learning_stats().registered + engine.learning_stats().without_skill >= 1,
            "a model was registered without the desk counting it"
        );
        // And the window was assembled through a campaign the platform
        // journaled: the production round is §22.4's caller, not a test.
        let campaign = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the campaign the round was assembled through"))?;
        assert_eq!(campaign.subject, round.subject);
        assert_eq!(campaign.ledger, "first");
        assert_eq!(
            platform
                .event_log()
                .by_topic(qip_events::Topic::ResearchCampaignClosed)
                .len(),
            1,
            "one campaign closed, one manifest journaled"
        );
        Ok(())
    }

    /// R12-REASON-3003. The Cognitive Core's research campaign, as the
    /// shipped synthetic arm runs it (`main.rs` builds this engine through
    /// `EvolutionEngine::over_synthetic` and calls `maybe_learn` on the node
    /// loop): a learning round fetches the window into the campaign's TTL
    /// cache, verifies it on the ledger, backtests the fit over it, and
    /// emits results and a manifest — and the cache does not survive the
    /// campaign. The seam is `campaign::assemble`, the one caller of
    /// `FetchCampaign` outside tests.
    ///
    /// Three facts, each one a way this has failed or could: the manifest is
    /// on the log (a campaign closed in memory and never journaled is a fit
    /// nobody can be shown the inputs of); the manifest carries the fetch
    /// and the sketched result, not only an id; and the journaled record
    /// holds none of the window's bytes — the cache was deleted at close and
    /// what persists is the manifest. The requirement names its own
    /// mutation: removing the manifest emission. Mutated by replacing
    /// `platform.journal_campaign(closed, now)?` in `campaign::assemble`
    /// with `true` — the round still fits, the log holds no record, and
    /// this fails on the count; restored byte for byte.
    #[test]
    fn a_learning_round_emits_a_campaign_manifest_and_deletes_its_ttl_cache() -> Result<()> {
        use qip_events::Topic;
        use qip_kernel::references::ResearchCampaignClosed;
        use qip_streaming::envelope::StreamEnvelope;

        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        // Premise: no campaign has closed before the round runs.
        assert!(
            platform
                .event_log()
                .by_topic(Topic::ResearchCampaignClosed)
                .is_empty(),
            "a campaign closed before any learning round ran"
        );

        let mut round = None;
        for cycle in 1..=16u64 {
            if let Some(produced) = engine.maybe_learn(&mut platform, cycle, now)? {
                round = Some(produced);
                break;
            }
        }
        let round = round.ok_or_else(|| {
            Error::not_found("a learning round within sixteen cycles of the default cadence")
        })?;
        let summary = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the campaign the round was assembled through"))?;
        assert!(
            summary.bars >= engine.learning.minimum_bars(),
            "{}",
            summary.bars
        );

        // The manifest is emitted: one closed record on the log, under the
        // campaign's own id, carrying the fetch and the result.
        let frames = platform.event_log().by_topic(Topic::ResearchCampaignClosed);
        assert_eq!(
            frames.len(),
            1,
            "one campaign closed, one manifest journaled"
        );
        let closed: ResearchCampaignClosed = StreamEnvelope::from_frame(frames[0])?
            .decode::<ResearchCampaignClosed>()?
            .body;
        assert_eq!(closed.campaign_id, summary.id);
        assert_eq!(closed.subject, round.subject);
        let entries = closed.manifest.entries();
        assert_eq!(entries.len(), 1, "the one fetch the campaign made");
        let history = engine
            .history
            .get(round.subject.as_str())
            .ok_or_else(|| Error::not_found("the subject's history"))?;
        let interval = history
            .first()
            .ok_or_else(|| Error::not_found("a bar in the subject's history"))?
            .interval;
        assert_eq!(
            entries[0].reference().locator(),
            crate::campaign::locator_for(
                &summary.source_id,
                &ObjectId::from_string(&round.subject),
                interval
            ),
            "the manifest entry names the extent the round fitted on"
        );
        assert_eq!(
            closed.manifest.statistics().len(),
            1,
            "the campaign's result — the sketched bar count — rides the manifest"
        );
        assert_eq!(
            closed.manifest.statistics()[0].estimate(),
            summary.bars as u64
        );

        // The backtest: the fit was scored out of sample on the held-out tail
        // of the window read back from the cache, against the classical
        // baseline, and that result is on the card the round registered —
        // the research result the campaign exists to produce. A round that
        // fetched, verified and journaled but fitted nothing would pass the
        // manifest assertions above and fail here.
        let registration = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("the model the round fitted on the window"))?;
        let card = engine
            .learning
            .registry()
            .get(&registration.reference)
            .ok_or_else(|| Error::not_found("the registered card"))?;
        assert_eq!(
            card.campaign_id.as_deref(),
            Some(summary.id.as_str()),
            "the fit was not scored on this campaign's window"
        );
        let evaluation = card
            .evaluations
            .last()
            .ok_or_else(|| Error::not_found("the holdout evaluation on the card"))?;
        let holdout_rows = evaluation
            .metrics
            .get("holdout_observations")
            .copied()
            .ok_or_else(|| Error::not_found("holdout_observations on the evaluation"))?;
        assert!(
            holdout_rows >= 1.0 && evaluation.metrics.contains_key("holdout_rmse"),
            "the out-of-sample result is missing from the evaluation: {:?}",
            evaluation.metrics
        );
        assert_eq!(evaluation.passed, registration.passed);

        // The TTL cache is deleted: the record that persists is the manifest,
        // and it holds none of the window the cache held. A record carrying
        // the extract would be a second history beside the event log.
        let persisted = serde_json::to_value(&closed)?;
        assert_no_window_extract(&persisted);
        let persisted_bytes = serde_json::to_vec(&closed)?;
        let window_bytes = serde_json::to_vec(history)?;
        assert!(
            persisted_bytes.len() < window_bytes.len() / 4,
            "the manifest ({} bytes) is the size of the window it describes ({} bytes); the \
             cache survived the campaign",
            persisted_bytes.len(),
            window_bytes.len()
        );
        Ok(())
    }

    /// R12-REASON-3003, the strategy half. "Backtest" in the campaign arrow
    /// is the strategy backtest — the purged-split holdout the turn scores
    /// every candidate on — and until 2026-10-31 that backtest ran over bars
    /// taken straight from the engine's history: no ledger reference, no
    /// manifest, no cache, while only the learning round's forecaster fit
    /// went through the campaign. This drives the production engine
    /// (`EvolutionEngine::over_synthetic`, the one `main.rs` builds for the
    /// shipped synthetic arm) through `maybe_turn`, the call `node.rs` makes,
    /// and asserts the arrow holds there: the round names the campaign its
    /// window came through, exactly one `ResearchCampaignClosed` record is on
    /// the log under that id, the manifest carries the fetch of the extent
    /// and the sketched result, the round backtested over it (the search
    /// charged trials and every registered candidate was judged, refused or
    /// held back — the holdout gate ran), and the journaled record carries no
    /// cache.
    ///
    /// The requirement names its own mutation: removing the manifest
    /// emission. Mutated by replacing `platform.journal_campaign(closed,
    /// now)?` in `campaign::assemble` with `true` — the turn still searches
    /// and registers, the log holds no record, and this fails on the count
    /// "one campaign closed, one manifest journaled"; restored byte for byte.
    #[test]
    fn a_strategy_round_backtests_over_a_campaign_window_and_journals_its_manifest() -> Result<()> {
        use qip_events::Topic;
        use qip_kernel::references::ResearchCampaignClosed;
        use qip_streaming::envelope::StreamEnvelope;

        let (platform, engine, summaries) = run_rounds(1)?;
        // Premise: the round ran, through the door, and names its campaign.
        assert_eq!(
            summaries.len(),
            1,
            "one cycle on a cadence of every cycle is one round"
        );
        let round = &summaries[0];
        assert!(
            round.refused_at_door.is_none(),
            "the synthetic stream was refused at the door: {:?}",
            round.refused_at_door
        );
        let summary = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the campaign the round's window came through"))?;
        assert_eq!(summary.subject, round.subject);
        assert!(
            summary.bars >= engine.config.minimum_bars,
            "the window ({} bars) is under the search's minimum ({})",
            summary.bars,
            engine.config.minimum_bars
        );

        // The manifest is emitted: one closed record on the log, under the
        // campaign's own id, carrying the fetch and the result.
        let frames = platform.event_log().by_topic(Topic::ResearchCampaignClosed);
        assert_eq!(
            frames.len(),
            1,
            "one campaign closed, one manifest journaled"
        );
        let closed: ResearchCampaignClosed = StreamEnvelope::from_frame(frames[0])?
            .decode::<ResearchCampaignClosed>()?
            .body;
        assert_eq!(closed.campaign_id, summary.id);
        assert_eq!(closed.subject, round.subject);
        let entries = closed.manifest.entries();
        assert_eq!(entries.len(), 1, "the one fetch the campaign made");
        let interval = engine
            .history
            .get(round.subject.as_str())
            .and_then(|bars| bars.first())
            .ok_or_else(|| Error::not_found("a bar in the subject's history"))?
            .interval;
        assert_eq!(
            entries[0].reference().locator(),
            crate::campaign::locator_for(
                &summary.source_id,
                &ObjectId::from_string(&round.subject),
                interval
            ),
            "the manifest entry names the extent the round backtested over"
        );
        assert_eq!(
            closed.manifest.statistics().len(),
            1,
            "the campaign's result — the sketched bar count — rides the manifest"
        );
        assert_eq!(
            closed.manifest.statistics()[0].estimate(),
            summary.bars as u64
        );

        // The backtest ran over that window: the search charged trials, it
        // registered candidates, and each registered candidate was put in
        // front of the holdout gate (promoted or refused) or held back from
        // it by rule 31 — which on the shipped single-stream arm is every
        // one of them, the verdict the manifest itself carries. A round that
        // fetched, verified and journaled and searched nothing would pass
        // the manifest assertions above and fail here.
        assert!(round.trials >= 1, "no trial was charged: {round:?}");
        assert!(round.registered >= 1, "nothing was registered: {round:?}");
        assert_eq!(
            round.promoted + round.gate_refused + round.held_back,
            round.registered,
            "a registered candidate was neither judged nor held back: {round:?}"
        );
        assert_eq!(
            round
                .concentration
                .as_ref()
                .map(ConcentrationVerdict::is_sufficient),
            Some(summary.concentration.is_sufficient()),
            "the round and its campaign disagree about the backing"
        );

        // The TTL cache is deleted: the record that persists is the manifest,
        // and it holds none of the window the cache held.
        let persisted = serde_json::to_value(&closed)?;
        assert_no_window_extract(&persisted);
        Ok(())
    }

    /// R12-REASON-3003, "emit results". The manifest reaches the log when
    /// the campaign closes, before anything is scored; until 2026-11-23 the
    /// backtest's results reached only the in-memory round summary, the
    /// factory journals no registration, and nothing on the log tied a
    /// strategy the search registered to the campaign whose window it was
    /// scored on. This drives the production engine through `maybe_turn`
    /// and asserts the log holds exactly one results record, under the
    /// campaign the round names, whose counts are the round's, whose window
    /// is the campaign's extent, and which lists every registered candidate
    /// — each scored over that same window — with the gate's verdict.
    ///
    /// Mutation: replace `platform.journal_campaign_results(record)?` in
    /// `maybe_turn` with `true` — the round still searches and the manifest
    /// is still journaled, and this fails on "one round, one results record".
    #[test]
    fn a_strategy_rounds_results_are_journaled_under_the_campaign_its_window_came_through()
    -> Result<()> {
        use qip_kernel::campaign_results::CandidateVerdict;

        let (platform, _engine, summaries) = run_rounds(1)?;
        assert_eq!(summaries.len(), 1, "premise: one round ran");
        let round = &summaries[0];
        let campaign = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the campaign the round's window came through"))?;
        assert!(
            round.registered >= 1,
            "premise: the round registered: {round:?}"
        );

        let results = platform.campaign_results()?;
        assert_eq!(results.len(), 1, "one round, one results record");
        let record = &results[0];
        assert_eq!(
            record.campaign_id, campaign.id,
            "the results name the campaign"
        );
        assert_eq!(record.subject, round.subject);
        // The window is the campaign's extent, by count and by its two ends.
        assert_eq!(record.window.bars, campaign.bars);
        assert_eq!(record.window.subject, round.subject);
        assert_eq!(record.window.first_open, campaign.period.start());
        // The counts are the round's.
        assert_eq!(
            (
                record.proposed,
                record.registered,
                record.discarded,
                record.promoted,
                record.gate_refused,
                record.held_back,
                record.trials
            ),
            (
                round.proposed,
                round.registered,
                round.discarded,
                round.promoted,
                round.gate_refused,
                round.held_back,
                round.trials
            )
        );
        // Every registered candidate, each scored over the campaign's window,
        // each with the verdict the round counted.
        assert_eq!(record.candidates.len(), round.registered);
        for candidate in &record.candidates {
            assert_eq!(
                candidate.window, record.window,
                "{} was scored over bars other than the campaign's window",
                candidate.strategy_id
            );
        }
        // On the committed single-stream arm every candidate is held back by
        // rule 31 before the gate, so none carries a deflation; the arm where
        // the gate speaks is the next test.
        assert_eq!(assert_statistics_are_the_gates(&platform, record)?, 0);
        assert_eq!(record.candidates.len(), round.held_back);
        let tally = |verdict: CandidateVerdict| {
            record
                .candidates
                .iter()
                .filter(|candidate| candidate.verdict == verdict)
                .count()
        };
        assert_eq!(tally(CandidateVerdict::Promoted), round.promoted);
        assert_eq!(tally(CandidateVerdict::GateRefused), round.gate_refused);
        assert_eq!(tally(CandidateVerdict::HeldBack), round.held_back);
        let distinct: std::collections::BTreeSet<&str> = record
            .candidates
            .iter()
            .map(|candidate| candidate.strategy_id.as_str())
            .collect();
        assert_eq!(
            distinct.len(),
            record.candidates.len(),
            "a candidate listed twice"
        );
        Ok(())
    }

    /// R12-REASON-3003, "emit results, statistics". Where the data class is
    /// backed by two admitted sources the gate speaks, and each candidate's
    /// record then carries the deflation it read: the family's lifetime trial
    /// count, the Sharpe expected by chance, and the probability only when the
    /// observed Sharpe clears the selection threshold.
    ///
    /// Mutation: in `HoldoutStatistics::read`, replace `lifetime.unwrap_or(1)`
    /// by `1` — the deflation then uses one trial, not the lifetime count, and
    /// this fails on "the deflating count is the lifetime one" or the
    /// expected-maximum equality.
    #[test]
    fn a_gated_strategy_rounds_results_carry_the_deflated_statistics_the_gate_read() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 60) * 2;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
            back_with_two_admitted_sources(&mut platform, &subject, now)?;
        }
        let round = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        assert!(
            round.promoted + round.gate_refused >= 1,
            "premise: the gate judged a candidate: {round:?}"
        );
        let results = platform.campaign_results()?;
        assert_eq!(results.len(), 1, "premise: one results record");
        let gated = assert_statistics_are_the_gates(&platform, &results[0])?;
        assert_eq!(
            gated,
            round.promoted + round.gate_refused,
            "every candidate the gate judged carries its deflation"
        );
        Ok(())
    }

    /// R12-REASON-3003, the window binding. The backtest must consume the
    /// window the campaign read back out of its cache, not the engine's raw
    /// history beside it. On a stream that holds enough history the two are
    /// the same bytes, so a test there cannot tell them apart; here the
    /// subject's own stream holds a few minutes and §22.1's fallback series
    /// holds the window, so the campaign's window and the raw history
    /// differ, and the results record on the log says which one the
    /// backtest ran over.
    ///
    /// Mutation: pass `bars.clone()` (the raw history) to `self.turn` in
    /// `maybe_turn` instead of `window.bars` — the record's window is then
    /// the raw history's, and this fails on "the backtest consumed the
    /// campaign's window".
    #[test]
    fn a_strategy_round_over_the_fallback_series_backtests_the_campaigns_window_not_the_raw_history()
    -> Result<()> {
        use qip_market_ingestion::adapter::SensedRecord;

        // A long run, to take one subject's bars from.
        let (_long_platform, long_engine, _) = run_rounds(0)?;
        let (subject, long_bars) = long_engine
            .history
            .iter()
            .find(|(_, bars)| bars.len() >= long_engine.config.minimum_bars)
            .map(|(subject, bars)| (subject.clone(), bars.clone()))
            .ok_or_else(|| Error::not_found("a subject with a full history"))?;
        let count = long_engine.config.minimum_bars + 8;
        let long_bars = &long_bars[long_bars.len() - count..];
        // The same prices as daily bars ending before the short run starts:
        // what the fallback series retains.
        let daily: Vec<SensedRecord> = long_bars
            .iter()
            .enumerate()
            .map(|(index, bar)| {
                let mut bar = bar.clone();
                bar.interval = qip_market::bar::Interval::Day;
                bar.open_time = start().saturating_sub(Duration::from_days((count - index) as i64));
                SensedRecord::Bar(Box::new(bar))
            })
            .collect();

        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..5 {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        platform.observe(daily);
        let raw = engine
            .history
            .get(&subject)
            .cloned()
            .ok_or_else(|| Error::not_found("the subject in the short run's history"))?;
        let fallback = platform.fallback_bars(&subject).to_vec();
        // Premises: the raw history is short, the fallback holds the window,
        // and no other subject is searchable.
        assert!(!raw.is_empty() && raw.len() < engine.config.minimum_bars);
        assert_eq!(fallback.len(), count);
        assert!(
            engine
                .history
                .iter()
                .filter(|(other, _)| **other != subject)
                .all(|(_, bars)| bars.len() < engine.config.minimum_bars)
        );
        let object = ObjectId::from_string(&subject);
        let campaign_window = recorded_manifest(&object, &fallback)?;
        let raw_window = recorded_manifest(&object, &raw)?;
        assert_ne!(
            campaign_window, raw_window,
            "premise: the two windows differ"
        );

        let round = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round over the fallback window"))?;
        let campaign = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the round's campaign"))?;
        assert_eq!(round.subject, subject);
        assert!(
            campaign.fallback_used,
            "premise: the campaign read the fallback series"
        );

        let results = platform.campaign_results()?;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].campaign_id, campaign.id);
        assert_eq!(
            results[0].window, campaign_window,
            "the backtest consumed the campaign's window"
        );
        for candidate in &results[0].candidates {
            assert_eq!(candidate.window, campaign_window);
        }
        Ok(())
    }

    /// The turn's door arm: a stream the platform holds no admission for and
    /// did not generate is refused by `campaign::assemble` before a byte is
    /// read, and the turn reports a round refused at the door — counted,
    /// every count zero, nothing referenced, no manifest, no results —
    /// rather than `None`, which would read as a quiet cadence.
    ///
    /// Mutation: map `Assembly::RefusedAtDoor(reason)` in `maybe_turn` to
    /// `return Ok(None)` — fails on "a refused round, not a quiet cadence".
    #[test]
    fn a_strategy_round_over_an_unadmitted_stream_is_refused_at_the_door() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 1,
                minimum_bars: 64,
                ..EvolutionConfig::default()
            },
            Box::new(qip_market_ingestion::replay::ReplayAdapter::from_records(
                "replay",
                recorded_market(94)?,
            )),
            CardProvenance::Replayed,
            7,
            recorded_universe()?,
        )?;
        let now = start().saturating_add(Duration::from_hours(2));
        engine.sense(&mut platform, now)?;
        assert!(
            engine.history.values().any(|bars| bars.len() >= 64),
            "premise: a subject holds enough history to be searched"
        );
        assert!(platform.admitted_source("replay").is_none());

        let round = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::invalid("a refused round, not a quiet cadence"))?;
        assert!(round.refused_at_door.is_some(), "{round:?}");
        assert!(round.campaign.is_none());
        assert_eq!(
            (round.proposed, round.registered, round.trials),
            (0, 0, 0),
            "a refused round searched: {round:?}"
        );
        assert!(
            platform.reference_ledger().is_empty(),
            "the refused stream was referenced"
        );
        assert!(
            platform
                .event_log()
                .by_topic(qip_events::Topic::ResearchCampaignClosed)
                .is_empty()
        );
        assert!(platform.campaign_results()?.is_empty());
        assert_eq!(
            platform.telemetry().metrics.snapshot().counter(
                qip_observability::metrics::names::RESEARCH_CAMPAIGNS_REFUSED,
                &qip_observability::metrics::labels([("gate", crate::campaign::GATE_DOOR)]),
            ),
            1
        );
        Ok(())
    }

    /// The turn's gate arm: a standing admission whose licence has lapsed
    /// is refused by the gate the turn asks before a campaign opens. The
    /// round carries the gate's own refusal — not the door's, which is what
    /// a turn that skipped the gate would report once the lapsed admission
    /// had been withdrawn — the source is withdrawn from the platform, and
    /// nothing is referenced, manifested or searched.
    ///
    /// Mutation: delete the `if let Err(refusal) = gate { .. }` block in
    /// `maybe_turn` — the round is then refused by `assemble`'s door with a
    /// different reason, and this fails on the reason.
    #[test]
    fn a_strategy_round_whose_licence_has_lapsed_is_refused_by_the_standing_gate() -> Result<()> {
        use qip_contracts::governance::Usage;
        use qip_data_finder::admission::CatalogueEntry;
        use qip_data_finder::legal::{LicensingPosture, SourceLicense};
        use qip_data_finder::registration::RegistrationRegistry;
        let source = "coinbase-spot-ticker";
        let manifest = qip_market_ingestion::connector_feed::shipped_manifest(source)?;
        let expiry = start().saturating_add(Duration::from_days(1));
        let admission = || {
            StandingAdmission::over(
                vec![CatalogueEntry {
                    source_id: "coinbase-spot-ticker",
                    expected_class: manifest.licensing,
                    posture: LicensingPosture::declared(
                        SourceLicense::new(
                            "terms-with-an-end-date",
                            [Usage::Derive, Usage::Trade],
                        )?
                        .expiring_at(expiry),
                    ),
                }],
                RegistrationRegistry::shipped(),
                source,
                manifest.licensing,
                start(),
            )
            .map(|(admission, _)| admission)
        };
        // The gate's own answer at the expiry, from an identical admission.
        let expected = match admission()?.check(expiry) {
            Ok(_) => return Err(Error::invalid("premise: the licence lapses at its expiry")),
            Err(refusal) => refusal.message().to_string(),
        };

        let mut platform = platform()?;
        let mut engine =
            engine_over_replay_recorded_from(source, admission()?, recorded_ticks(4)?)?;
        engine.config.minimum_bars = 64;
        let (subject, bars) = recorded_bars_of_one_subject(94)?;
        assert!(bars.len() >= 64, "premise: the subject is searchable");
        engine.history.insert(subject.clone(), bars);

        let round = engine
            .maybe_turn(&mut platform, 1, expiry)?
            .ok_or_else(|| Error::invalid("a refused round, not a quiet cadence"))?;
        assert_eq!(round.subject, subject);
        assert_eq!(
            round.refused_at_door.as_deref(),
            Some(expected.as_str()),
            "the round was not refused by the standing gate"
        );
        assert!(round.campaign.is_none());
        assert_eq!((round.proposed, round.registered, round.trials), (0, 0, 0));
        assert!(
            platform.admitted_source(source).is_none(),
            "the lapsed source is still admitted"
        );
        assert!(platform.reference_ledger().is_empty());
        assert!(
            platform
                .event_log()
                .by_topic(qip_events::Topic::ResearchCampaignClosed)
                .is_empty()
        );
        assert!(platform.campaign_results()?.is_empty());
        assert_eq!(
            platform.telemetry().metrics.snapshot().counter(
                qip_observability::metrics::names::RESEARCH_CAMPAIGNS_REFUSED,
                &qip_observability::metrics::labels([("gate", crate::campaign::GATE_DOOR)]),
            ),
            1
        );
        Ok(())
    }

    /// R12-MODEL-9003. Every card a round registers — promoted or not, with
    /// its evaluations — is on the log, and a restarted deep brain, whose
    /// registry starts empty, gets it back from the log before its first
    /// round. Before this a registered-but-unpromoted version and its
    /// evaluation lived only in memory and a restart lost them, including
    /// the record that a fit failed the skill bar.
    ///
    /// Mutations: delete the `journal_model_registry` call in `maybe_learn`
    /// — the second process reads no card back; delete the
    /// `restore_registry` call — the second process's registry stays empty.
    #[test]
    fn a_restarted_node_rebuilds_every_registered_card_and_its_evaluations_from_the_log()
    -> Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "qip-deepbrain-registry-durability-{}-{}",
            std::process::id(),
            start().as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        let path = directory.join("events.jsonl");
        let file_platform = || -> Result<Platform> {
            let config = PlatformConfig::default().with_event_log_file(&path);
            let (context, _clock) = Context::deterministic(start(), config.seed);
            Platform::new(
                config,
                context,
                Telemetry::silent(),
                Universe::new(),
                LimitSet::conservative_default(),
            )
        };

        let mut now = start();
        let before: BTreeMap<String, qip_ai::registry::ModelCard>;
        let last_cycle;
        {
            let mut platform = file_platform()?;
            let mut engine = engine(1);
            for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
            let mut round = None;
            let mut cycle = 0u64;
            while round.is_none() && cycle < 16 {
                cycle += 1;
                round = engine.maybe_learn(&mut platform, cycle, now)?;
            }
            last_cycle = cycle;
            assert!(
                round.is_some_and(|r| r.registration.is_some()),
                "premise: a round registered a fit"
            );
            before = engine
                .learning
                .registry()
                .iter()
                .map(|card| (card.reference(), card.clone()))
                .collect();
            assert!(!before.is_empty(), "premise: the round registered a card");
            assert!(
                before
                    .values()
                    .any(|card| card.latest_evaluation().is_some()),
                "premise: the cards carry their evaluation"
            );
            assert!(
                before
                    .values()
                    .any(|card| card.stage != qip_ai::registry::ModelStage::Production),
                "premise: at least one card was never promoted"
            );
            // Nothing changed since, so a second journal writes nothing.
            assert_eq!(
                platform.journal_model_registry(engine.learning.registry(), now)?,
                0
            );
        }

        let mut platform = file_platform()?;
        let mut engine = engine(1);
        assert!(
            engine.learning.registry().is_empty(),
            "premise: a new process starts with an empty registry"
        );
        assert_eq!(
            platform.registered_model_cards().count(),
            before.len(),
            "the log does not hold every registered card"
        );
        // The next due round's first act is the restore; it runs whether or
        // not the round then fits anything.
        let mut cycle = last_cycle;
        while engine.learning.registry().is_empty() && cycle < last_cycle + 16 {
            cycle += 1;
            let _ = engine.maybe_learn(&mut platform, cycle, now)?;
        }
        for (reference, card) in &before {
            let restored = engine.learning.registry().get(reference).ok_or_else(|| {
                Error::not_found(format!("{reference} did not survive the restart"))
            })?;
            assert_eq!(
                restored.evaluations, card.evaluations,
                "{reference} came back without its evaluations"
            );
            assert_eq!(restored.version, card.version);
            assert_eq!(restored.training_datasets, card.training_datasets);
        }
        // The restarted desk fits on, and its next version continues past
        // the restored ones rather than reusing one and replacing that card.
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut fitted = None;
        while fitted.is_none() && cycle < last_cycle + 64 {
            cycle += 1;
            fitted = engine
                .maybe_learn(&mut platform, cycle, now)?
                .and_then(|round| round.registration);
        }
        let fitted = fitted.ok_or_else(|| Error::not_found("a round after the restart"))?;
        assert!(
            !before.contains_key(&fitted.reference),
            "the restarted desk reused {} and replaced the restored card",
            fitted.reference
        );
        for (reference, card) in &before {
            assert_eq!(
                engine
                    .learning
                    .registry()
                    .get(reference)
                    .map(|c| &c.evaluations),
                Some(&card.evaluations),
                "{reference} was overwritten after the restart"
            );
        }
        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    /// R12-EXPAND-6076. The card a production round registers names the
    /// campaign whose window it was fitted on and the build that fitted it.
    ///
    /// Mutation: delete the `note_provenance` call before `learn_window` —
    /// the card records neither and the first assertion fails.
    #[test]
    fn a_card_the_engine_registers_names_its_campaign_and_the_build_that_fitted_it() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut round = None;
        for cycle in 1..=16u64 {
            if let Some(produced) = engine.maybe_learn(&mut platform, cycle, now)? {
                round = Some(produced);
                break;
            }
        }
        let round = round.ok_or_else(|| Error::not_found("a learning round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        let campaign = round
            .campaign
            .as_ref()
            .ok_or_else(|| Error::not_found("the round's campaign"))?;
        let card = engine
            .learning
            .registry()
            .get(&reference)
            .ok_or_else(|| Error::not_found("the registered card"))?;
        assert_eq!(card.campaign_id.as_deref(), Some(campaign.id.as_str()));
        assert_eq!(
            card.code_version.as_deref(),
            Some(qip_kernel::decision_record::code_version().as_str())
        );
        assert!(card.provenance_gap().is_none());
        Ok(())
    }

    #[test]
    fn capital_is_sized_so_a_full_weight_order_clears_the_participation_limit() -> Result<()> {
        // Ten million against a one-minute bar is an order worth three
        // thousand times the volume traded in the window, and the impact model
        // refuses it -- so every order was rejected and the curve was flat.
        let (_platform, engine, _) = run_rounds(1)?;
        let bars = engine
            .history
            .values()
            .find(|bars| tradeable_capital(bars, engine.config.max_weight).is_ok())
            .ok_or_else(|| Error::not_found("a subject that traded"))?;
        let capital = tradeable_capital(bars, engine.config.max_weight)?;
        // The premise: the institutional default is the thing being replaced.
        let default = BacktestConfig::default().initial_capital;
        assert!(
            capital < default,
            "the sized capital {capital} is not below the {default} default, so nothing changed"
        );
        // A full-weight order must sit inside the impact model's own ceiling
        // on a bar of ordinary size.
        let mut notionals: Vec<f64> = bars
            .iter()
            .map(|bar| bar.volume.to_f64() * bar.close.to_f64())
            .filter(|notional| *notional > 0.0)
            .collect();
        notionals.sort_by(f64::total_cmp);
        let typical = notionals[notionals.len() / 2];
        let order = capital.to_f64() * engine.config.max_weight;
        assert!(
            order < typical * 0.20,
            "a full-weight order of {order} is above 20% of a typical bar's {typical}"
        );
        Ok(())
    }

    /// R12-TICK-2085: what the fusion engine believes about the subject sizes
    /// the round the engine runs on it. Mutation: ignore the prior in
    /// `maybe_turn` (always the neutral one) — the high and low rounds propose
    /// the same count and the first comparison fails.
    #[test]
    fn a_fused_posterior_handed_to_the_engine_sizes_the_round_it_runs() -> Result<()> {
        let proposed_under = |prior: Option<f64>| -> Result<usize> {
            let mut platform = platform()?;
            let mut engine = engine(1);
            let mut now = start();
            for _ in 0..(engine.config.minimum_bars as i64 + 30) * 2 {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
            if let Some(prior) = prior {
                let all = engine.history.keys().map(|s| (s.clone(), prior)).collect();
                engine.set_priors(all);
            }
            let summary = engine
                .maybe_turn(&mut platform, 1, now)?
                .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
            Ok(summary.proposed)
        };
        let neutral = proposed_under(None)?;
        assert!(neutral >= 2, "the premise: a round proposes something");
        assert!(proposed_under(Some(1.0))? > neutral);
        assert!(proposed_under(Some(0.0))? < neutral);
        Ok(())
    }

    #[test]
    fn a_turn_registers_scored_candidates_with_the_platform_factory() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);

        // The premise, in three parts: the factory holds nothing, the engine
        // has sensed nothing, and a turn before any history refuses to run
        // rather than searching on air.
        assert_eq!(platform.central().factory().candidates().count(), 0);
        assert!(engine.maybe_turn(&mut platform, 1, start())?.is_none());

        // Sense enough minutes that at least one subject crosses the
        // minimum-history bar. The adapter is the same synthetic exchange the
        // node runs, stepped on its own interval.
        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 30) * 2;
        let mut observed = 0usize;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            observed += engine.sense(&mut platform, now)?;
        }
        assert!(observed > 0, "the synthetic exchange fed nothing at all");
        assert!(
            engine
                .history
                .values()
                .any(|bars| bars.len() >= engine.config.minimum_bars),
            "no subject accumulated the {} bars a search needs; the premise fails before \
             the turn is even attempted",
            engine.config.minimum_bars
        );

        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;

        assert_eq!(summary.proposed, engine.config.candidates);
        assert_eq!(
            summary.registered + summary.discarded,
            summary.admitted,
            "candidates went missing between scoring and the ledger: {summary:?}"
        );
        assert!(
            summary.trials >= summary.admitted,
            "the trial count does not cover the round that just ran"
        );
        assert_eq!(
            platform.central().factory().candidates().count(),
            summary.registered,
            "the factory holds a different number of candidates than the round registered"
        );
        assert!(
            summary.registered >= 1,
            "every scored candidate was discarded ({summary:?}); if the grammar or seed \
             changed, pick a seed where at least one candidate survives, because a test \
             that always registers zero is not exercising registration"
        );

        // And none of them hold capital: an automated search must land on the
        // bottom rung, never above it.
        for candidate in platform.central().factory().candidates() {
            assert!(
                !platform
                    .central()
                    .factory()
                    .holds_capital(candidate.strategy()),
                "{} entered the ladder holding capital",
                candidate.strategy()
            );
        }
        Ok(())
    }

    #[test]
    fn every_candidate_the_round_registers_is_put_in_front_of_the_holdout_gate() -> Result<()> {
        // The defect this pins: the loop searched, scored and registered
        // candidates carrying real holdout evidence, and then never asked the
        // gate about any of them. `promote` had no caller outside tests, so
        // every candidate stayed a `Candidate`, no baseline was written, and
        // the retirement machinery that skips a strategy without a baseline
        // had nothing to observe in any deployment.
        //
        // The assertion is the accounting rather than a pass count, and that
        // is deliberate: whether this seed's candidates clear the holdout gate
        // depends on the grammar and the synthetic tape, and a test demanding
        // a pass would break for a reason that is not a defect. What must
        // never happen again is a registered candidate nobody asked about.
        //
        // The subject is backed by two admitted vendors first, because since
        // §22.3's concentration rule reached this loop a subject with fewer
        // than two is held back from the gate rather than put in front of
        // it — which is the rule working, and is pinned by its own test
        // below rather than allowed to make this one vacuous. The synthetic
        // stream itself counts for nothing: a generated stream is not a
        // vendor.
        let mut platform = platform()?;
        let mut engine = engine(1);

        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 30) * 2;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
            back_with_two_admitted_sources(&mut platform, &subject, now)?;
        }
        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;

        // Premise: something was registered. Without this the accounting below
        // is 0 == 0 + 0 and would hold over a loop that does nothing at all.
        assert!(
            summary.registered >= 1,
            "nothing was registered, so this test cannot show anything was judged: {summary:?}"
        );
        assert_eq!(
            summary.held_back, 0,
            "a two-source subject must not be held back: {summary:?}"
        );
        assert_eq!(
            summary.promoted + summary.gate_refused + summary.held_back,
            summary.registered,
            "{} candidate(s) were registered and {} were put in front of the gate or held; the \
             difference is evidence gathered and never judged: {summary:?}",
            summary.registered,
            summary.promoted + summary.gate_refused + summary.held_back
        );

        // Whatever the gate decided, the ladder agrees with the count: a
        // promotion that was counted and did not move the strategy would be a
        // number in a summary rather than a fact about the ledger.
        let moved = platform
            .central()
            .factory()
            .candidates()
            .filter(|candidate| {
                platform.central().factory().stage_of(candidate.strategy())
                    != qip_contracts::gate::GateStage::Candidate
            })
            .count();
        assert_eq!(
            moved, summary.promoted,
            "the summary counted {} promotion(s) and {moved} strategy(ies) left Candidate",
            summary.promoted
        );

        // And none of them reached a rung that holds capital: the two rungs
        // that do require a dual human approval, and this loop passes none.
        for candidate in platform.central().factory().candidates() {
            assert!(
                !platform
                    .central()
                    .factory()
                    .holds_capital(candidate.strategy()),
                "{} reached a capital-holding rung from an automated search",
                candidate.strategy()
            );
        }
        Ok(())
    }

    /// Admit to the platform, and record on its ledger a reference from,
    /// each of the two shipped connectors whose terms are read —
    /// Frankfurter and Coinbase, through the real catalogue and the real
    /// gate — naming `subject`: the premise "two independent vendors back
    /// this data class", stated the way the ledger states it. Two admitted
    /// sources and not a second generated one, because a generated stream
    /// is not a vendor and no longer counts; admitted as well as
    /// referenced, because a reference from a source this process holds no
    /// admission for is a fact about a previous process, not a vendor now.
    fn back_with_two_admitted_sources(
        platform: &mut Platform,
        subject: &str,
        now: Timestamp,
    ) -> Result<()> {
        use qip_data_finder::admission;
        use qip_data_finder::reference::{DataPeriod, DataReference};
        use qip_market_ingestion::connectors::{
            CoinbaseTickerConnector, FrankfurterRatesConnector,
        };
        for manifest in [
            FrankfurterRatesConnector::shipped_manifest()?,
            CoinbaseTickerConnector::shipped_manifest()?,
        ] {
            let decision = admission::admit(&manifest.source_id, manifest.licensing, now)?;
            let admitted = AdmittedSource::from_decision(&decision, &manifest)?;
            platform.admit_source(admitted.clone());
            let reference = DataReference::of_admitted(
                &admitted,
                format!("{}?subject={subject}", admitted.endpoint()),
                [subject.to_string()],
                DataPeriod::instant(now),
                b"{\"served\":true}",
                now,
                Decimal::ZERO,
                1.0,
            )?;
            platform.record_reference(reference, now)?;
        }
        Ok(())
    }

    #[test]
    fn a_universe_backed_by_one_source_is_held_back_from_promotion_past_validation() -> Result<()> {
        // §22.3's table and §56.3's rule 31, at the one seam where "promoted
        // past validation" is a thing this node does: the holdout gate's
        // promotion to the ladder's first rung. The shipped deep brain has
        // exactly one stream, so this is the state every deployment starts
        // in, and it must be visible as held back rather than read as a gate
        // that happens to have refused everything.
        //
        // Mutated by replacing `concentration.is_sufficient()` at the
        // promotion step with `true` — confirmed the held-back half then
        // fails because candidates reach the gate, then restored.
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 30) * 2;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        assert!(
            summary.registered >= 1,
            "nothing was registered, so nothing could be held back: {summary:?}"
        );
        let verdict = summary
            .concentration
            .as_ref()
            .ok_or_else(|| Error::not_found("a concentration verdict on the round"))?;
        assert!(
            !verdict.is_sufficient(),
            "one stream was read as sufficient backing: {}",
            verdict.describe()
        );
        assert_eq!(
            verdict.viable_sources(),
            0,
            "the synthetic exchange is a generated stream, not a vendor, and counts for nothing"
        );
        assert_eq!(verdict.generated(), 1);
        assert_eq!(
            summary.held_back, summary.registered,
            "every registered candidate on a single-source subject is held back: {summary:?}"
        );
        assert_eq!(summary.promoted, 0);
        assert_eq!(summary.gate_refused, 0, "a held-back candidate was judged");
        let moved = platform
            .central()
            .factory()
            .candidates()
            .filter(|candidate| {
                platform.central().factory().stage_of(candidate.strategy())
                    != qip_contracts::gate::GateStage::Candidate
            })
            .count();
        assert_eq!(moved, 0, "a held-back candidate left Candidate");
        assert!(
            summary.describe().contains("concentration risk"),
            "the round line does not say why: {}",
            summary.describe()
        );

        // With two admitted vendors on the ledger the same engine's next
        // round is not held back — the verdict is about the backing, not a
        // switch.
        for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
            back_with_two_admitted_sources(&mut platform, &subject, now)?;
        }
        let next = engine
            .maybe_turn(&mut platform, 2, now)?
            .ok_or_else(|| Error::not_found("a second round"))?;
        assert_eq!(next.held_back, 0, "{next:?}");
        assert!(
            next.concentration
                .as_ref()
                .is_some_and(ConcentrationVerdict::is_sufficient)
        );
        Ok(())
    }

    /// R12-RISK-4099 through the learning round itself (`maybe_learn`), the
    /// reader's ask after the step-level test: a production card on the
    /// round's subject, fitted and validated in `REGIME`, while the platform
    /// reads that subject in another regime. The round files its card offer
    /// — `card_forecasts` is set — and the offer withholds the card as
    /// `[regime_mismatch]`, judged on the round's own window.
    ///
    /// Premises first: the card is in production, and the platform holds a
    /// regime for the subject that is not the fit's.
    ///
    /// Mutations: delete the `round.card_forecasts = Some(..)` assignment
    /// (`card_forecasts` is `None`); pass a constant `REGIME` to
    /// `offer_round_card_forecasts` (the card is entered); pass the round's
    /// bars truncated to one (no live row, nothing offered or withheld).
    #[test]
    fn a_learning_round_files_the_card_offer_with_its_regime_and_bars() -> Result<()> {
        use crate::learning::tests::{
            REGIME, at, learning_desk, regime_platform, through_shadow_for,
        };
        use crate::learning::tests_support::learnable;
        let bbb = ObjectId::from_string("obj-BBB");
        let mut desk = learning_desk();
        let mut platform = regime_platform()?;
        let round = desk
            .maybe_learn(&bbb, &learnable(400), REGIME, 1, at())?
            .ok_or_else(|| Error::not_found("the fitting round"))?;
        let reference = round
            .registration
            .as_ref()
            .ok_or_else(|| Error::not_found("a registration"))?
            .reference
            .clone();
        through_shadow_for(
            &mut desk,
            &mut platform,
            &bbb,
            |step| learnable(400 + step)[step..].to_vec(),
            1,
            at(),
        )?;
        assert!(
            desk.registry()
                .iter()
                .any(|card| card.reference() == reference
                    && card.stage == qip_ai::registry::ModelStage::Production),
            "premise: the card is in production"
        );
        let read = platform.regime_context(bbb.as_str());
        assert_ne!(
            read, REGIME,
            "premise: the platform reads another regime than the fit's"
        );

        let mut engine = EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 0,
                learning: LearningConfig {
                    every_cycles: 1,
                    ..LearningConfig::default()
                },
                ..EvolutionConfig::default()
            },
            Box::new(SyntheticEnvironment::demo(
                at(),
                qip_market_ingestion::synthetic::EnvironmentConfig::default(),
            )),
            CardProvenance::Synthetic,
            7,
            Universe::new(),
        )?
        .with_learning_desk(desk);
        engine
            .history
            .insert(bbb.as_str().to_string(), learnable(460)[60..].to_vec());
        let round = engine
            .maybe_learn(&mut platform, 2, at())?
            .ok_or_else(|| Error::not_found("a learning round"))?;
        assert!(
            round.refused_by_door.is_none(),
            "{:?}",
            round.refused_by_door
        );
        let offers = round
            .card_forecasts
            .as_ref()
            .ok_or_else(|| Error::not_found("the round's card offer"))?;
        assert!(
            offers
                .withheld
                .iter()
                .any(|w| w.starts_with(&format!("{reference}: model risk [regime_mismatch]"))),
            "{:?}",
            offers.withheld
        );
        assert!(!offers.entered.iter().any(|f| f.reference == reference));
        Ok(())
    }

    /// One round of the default engine over a platform armed with `armed`,
    /// its subjects backed by two independent admitted sources the test
    /// injects (never a committed source), so concentration lets the sweep
    /// reach `promote`.
    fn round_armed(armed: qip_kernel::central::PromotionEligibility) -> Result<RoundSummary> {
        let config_platform =
            PlatformConfig::default().with_central(qip_kernel::central::CentralConfig {
                promotion_eligibility: Some(armed),
                ..qip_kernel::central::CentralConfig::default()
            });
        let (context, _clock) = Context::deterministic(start(), config_platform.seed);
        let mut platform = Platform::new(
            config_platform,
            context,
            Telemetry::silent(),
            Universe::new(),
            LimitSet::conservative_default(),
        )?;
        let mut engine = engine_with(EvolutionConfig {
            every_cycles: 1,
            ..EvolutionConfig::default()
        });
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
            back_with_two_admitted_sources(&mut platform, &subject, now)?;
        }
        engine
            .maybe_turn(&mut platform, 1, now)
            .and_then(|summary| summary.ok_or_else(|| Error::not_found("a round")))
    }

    /// R12-GOV-6116, decision 33.326: the positive case through the
    /// deployed root's arming. The register is armed as `main.rs` arms it —
    /// the committed seed for every venue and class the deployed universe
    /// holds (`reference::node_assembly` over the committed catalogue, on the
    /// synthetic arm), plus the foundry's venue
    /// (`assembly::with_foundry_venue`). With a second independent source
    /// injected by the test only, concentration lets the sweep reach
    /// `promote`, and the register admits every declared candidate: no
    /// refusal is the register's. Removing the XSIM record, or moving XCME's
    /// expiry into the past, turns every candidate into a register refusal
    /// naming that venue — which is what shows `promote` consulted the
    /// register rather than never reaching it. The committed-config half,
    /// that one generated source holds every sweep back, is
    /// `a_universe_backed_by_one_source_is_held_back_from_promotion_past_validation`.
    ///
    /// Mutations: drop `.with_alpha_family(..)` on the foundry (every
    /// refusal is the register's, for no declared family); remove the XSIM
    /// record from the committed seed (the positive half fails); force
    /// `concentration.is_sufficient()` true (the held-back test fails).
    #[test]
    fn the_deployed_arming_admits_a_declared_sweep_once_concentration_lets_it_reach_promote()
    -> Result<()> {
        let committed = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../data/datasets/paper-eligibility.json"
        ))?;
        // The grants are dated after this module's test clock (2025-10);
        // moved before it, every other field as committed.
        let seed = committed
            .replace("2026-10-19T00:00:00Z", "2025-01-01T00:00:00Z")
            .replace("2026-12-12T00:00:00Z", "2025-01-01T00:00:00Z");
        let catalogue = qip_financial::catalogue::load(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../../data/datasets/universe.json"
            ))?,
            // The catalogue is dated after this module's clock; it is read
            // as of a later instant, and only its instruments are used.
            Timestamp::from_secs(1_798_761_600),
        )?
        .universe;
        let (deployed, _) = crate::reference::node_assembly(
            catalogue,
            false,
            false,
            7,
            Duration::from_mins(1),
            start(),
        )?;
        // Armed through the function the root calls, so this round is the
        // register the deployed deep brain builds (round 49: a closure that
        // rebuilt it here let the root drop the foundry venue unnoticed).
        // The function reads a path, so each variant of the seed is written
        // to its own file under the temporary directory first.
        let variant = std::cell::Cell::new(0_u32);
        let arm = |text: &str| -> Result<qip_kernel::central::PromotionEligibility> {
            variant.set(variant.get() + 1);
            let path = std::env::temp_dir().join(format!(
                "qip-gov6116-{}-{}.json",
                std::process::id(),
                variant.get()
            ));
            std::fs::write(&path, text)?;
            let armed =
                crate::assembly::armed_promotion_register(&path.to_string_lossy(), &deployed);
            std::fs::remove_file(&path)?;
            armed
        };
        let armed = arm(&seed)?;
        for venue in ["XCME", "OTC", FOUNDRY_VENUE] {
            assert!(
                armed.venues.iter().any(|v| v == venue),
                "premise: the deployed arming asks about {venue}: {:?}",
                armed.venues
            );
        }

        let admitted = round_armed(armed)?;
        assert!(admitted.registered >= 1, "premise: {admitted:?}");
        assert_eq!(
            admitted.held_back, 0,
            "premise: concentration let the sweep through"
        );
        assert_eq!(
            admitted.promoted + admitted.gate_refused,
            admitted.registered,
            "{admitted:?}"
        );
        assert!(
            !admitted
                .gate_refusals
                .iter()
                .any(|r| r.contains("eligibility record") || r.contains("alpha family")),
            "the register refused a declared candidate: {:?}",
            admitted.gate_refusals
        );

        // Consulted, not bypassed: without XSIM's record, every candidate is
        // the register's refusal naming it.
        let raw: Vec<serde_json::Value> = serde_json::from_str(&seed)?;
        let without_xsim = serde_json::to_string(
            &raw.iter()
                .filter(|record| record["subject"]["id"] != FOUNDRY_VENUE)
                .collect::<Vec<_>>(),
        )?;
        let refused = round_armed(arm(&without_xsim)?)?;
        assert!(refused.registered >= 1, "premise: {refused:?}");
        assert_eq!(refused.gate_refused, refused.registered, "{refused:?}");
        assert!(
            refused.gate_refusals.iter().all(|r| r.contains(&format!(
                "venue `{FOUNDRY_VENUE}` has no eligibility record"
            ))),
            "{:?}",
            refused.gate_refusals
        );

        // And an expired record refuses as an absent one does.
        // Edited as JSON rather than as text, so no literal here carries a
        // brace that would unbalance a brace-counting scan of this file
        // (order_placement_paths read everything after such a literal as
        // production code on integration 12cce765a).
        assert_eq!(
            raw.iter()
                .filter(|record| record["subject"]["id"] == "XCME"
                    && record["expires_at"] == "2027-06-30T00:00:00Z")
                .count(),
            1,
            "premise: exactly one XCME record, expiring 2027-06-30"
        );
        let expired = serde_json::to_string(
            &raw.iter()
                .cloned()
                .map(|mut record| {
                    if record["subject"]["id"] == "XCME" {
                        record["expires_at"] = serde_json::Value::from("2025-06-30T00:00:00Z");
                    }
                    record
                })
                .collect::<Vec<_>>(),
        )?;
        assert!(
            expired.contains("2025-06-30T00:00:00Z"),
            "premise: XCME's expiry moved"
        );
        let lapsed = round_armed(arm(&expired)?)?;
        assert!(lapsed.registered >= 1, "premise: {lapsed:?}");
        assert_eq!(lapsed.gate_refused, lapsed.registered, "{lapsed:?}");
        assert!(
            lapsed.gate_refusals.iter().all(|r| r.contains("XCME")),
            "{:?}",
            lapsed.gate_refusals
        );
        Ok(())
    }

    /// R12-GOV-6116 (decision 33.308) on the engine the deployed deep brain
    /// builds (`EvolutionEngine::over_synthetic`, its default config): a
    /// sweep declaring its family promotes through a plane armed with the
    /// committed paper seed, by `StrategyFactory::promote`: the register
    /// admits each declared candidate and only the holdout gate judges it;
    /// the same sweep undeclared is refused by the register, naming the
    /// missing declaration. Promotion moves no autonomy level.
    ///
    /// The plane is armed for `XNYS` and `equity`, the seeded venue and class
    /// the deployed seed covers; the deployed root's arming over its whole
    /// synthetic universe is a separate question the lane record states.
    ///
    /// Mutations: drop the `.with_alpha_family(self.config.alpha_family)` on
    /// the foundry (the declared run is refused by the register); default
    /// `alpha_family` to `None` (the premise on the default fails); return
    /// the register's refusal as `Denied` rather than `Guard` in
    /// `StrategyFactory::promote` (the unseeded XNAS round aborts with an
    /// error).
    #[test]
    fn a_declared_sweep_promotes_through_the_seeded_register_and_an_undeclared_one_is_refused()
    -> Result<()> {
        // The committed seed, its grant instant moved before this module's
        // test clock (2025-10) so the records are in force when the engine
        // promotes; every other field — subjects, jurisdictions, expiry — is
        // the committed one.
        let seed = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../../data/datasets/paper-eligibility.json"
        ))?
        .replace("2026-10-19T00:00:00Z", "2025-01-01T00:00:00Z");
        assert!(
            seed.contains("2025-01-01T00:00:00Z"),
            "premise: the grant moved"
        );
        let armed = qip_kernel::central::PromotionEligibility::from_seed(
            &seed,
            "the committed seed",
            vec!["XNYS".to_string()],
            vec!["equity".to_string()],
        )?;
        let run_armed = |armed: qip_kernel::central::PromotionEligibility,
                         config: EvolutionConfig|
         -> Result<(RoundSummary, Platform)> {
            let config_platform =
                PlatformConfig::default().with_central(qip_kernel::central::CentralConfig {
                    promotion_eligibility: Some(armed),
                    ..qip_kernel::central::CentralConfig::default()
                });
            let (context, _clock) = Context::deterministic(start(), config_platform.seed);
            let mut platform = Platform::new(
                config_platform,
                context,
                Telemetry::silent(),
                Universe::new(),
                LimitSet::conservative_default(),
            )?;
            let mut engine = engine_with(EvolutionConfig {
                every_cycles: 1,
                ..config
            });
            let mut now = start();
            let minutes = (engine.config.minimum_bars as i64 + 30) * 2;
            for _ in 0..minutes {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
            for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
                back_with_two_admitted_sources(&mut platform, &subject, now)?;
            }
            let ceiling_before = platform.autonomy().ceiling();
            let summary = engine
                .maybe_turn(&mut platform, 1, now)?
                .ok_or_else(|| Error::not_found("a round"))?;
            assert_eq!(
                platform.autonomy().ceiling(),
                ceiling_before,
                "a promotion moved the autonomy ceiling"
            );
            Ok((summary, platform))
        };
        let run = |config: EvolutionConfig| run_armed(armed.clone(), config);

        let (declared, declared_platform) = run(EvolutionConfig::default())?;
        assert_eq!(
            EvolutionConfig::default().alpha_family,
            Some(BAR_SWEEP_ALPHA_FAMILY),
            "premise: the default config carries the committed declaration"
        );
        assert!(declared.registered >= 1, "premise: {declared:?}");
        // The register admitted every declared candidate: each one either
        // promoted or was judged by the holdout gate on its own evidence,
        // and no refusal is the register's. Whether a synthetic search finds
        // a strategy that also clears the holdout is the search's question,
        // not the register's; the kernel's
        // `a_sweep_that_declares_no_alpha_family_is_refused_even_under_a_seeded_name`
        // walks one through `promote` to Holdout under the committed seed.
        assert_eq!(
            declared.promoted + declared.gate_refused,
            declared.registered,
            "{declared:?}"
        );
        for refusal in &declared.gate_refusals {
            assert!(
                refusal.contains("holdout gate")
                    && !refusal.contains("not eligible")
                    && !refusal.contains("alpha family"),
                "the register refused a declared candidate: {refusal}"
            );
        }
        assert!(
            declared_platform
                .central()
                .factory()
                .candidates()
                .all(|c| c.alpha_family() == Some(BAR_SWEEP_ALPHA_FAMILY)),
            "a registered candidate does not carry the sweep's declaration"
        );

        let (undeclared, platform) = run(EvolutionConfig {
            alpha_family: None,
            ..EvolutionConfig::default()
        })?;
        assert!(undeclared.registered >= 1, "premise: {undeclared:?}");
        assert_eq!(undeclared.promoted, 0, "{undeclared:?}");
        assert!(
            platform.central().factory().candidates().all(|candidate| {
                platform.central().factory().stage_of(candidate.strategy())
                    == qip_contracts::gate::GateStage::Candidate
            }),
            "an undeclared candidate left Candidate"
        );
        assert_eq!(
            undeclared.gate_refused, undeclared.registered,
            "{undeclared:?}"
        );

        // A plane armed for a venue the seed does not record refuses every
        // declared candidate, and the round completes and counts them rather
        // than aborting on the register's answer. This was XCME until
        // decision 33.318 seeded the venues the deployed deep brain serves
        // only from its synthetic arm; XNAS is a real venue no deployed
        // binary arms, and the premise below holds it unseeded.
        assert!(
            !seed.contains("\"id\": \"XNAS\""),
            "premise: the committed seed records no XNAS"
        );
        let unseeded = qip_kernel::central::PromotionEligibility::from_seed(
            &seed,
            "the committed seed",
            vec!["XNAS".to_string()],
            vec!["equity".to_string()],
        )?;
        let (refused, _) = run_armed(unseeded, EvolutionConfig::default())?;
        assert!(refused.registered >= 1, "premise: {refused:?}");
        assert_eq!(refused.promoted, 0, "{refused:?}");
        assert_eq!(refused.gate_refused, refused.registered, "{refused:?}");
        assert!(
            refused
                .gate_refusals
                .iter()
                .all(|refusal| refusal.contains("venue `XNAS` has no eligibility record")),
            "{:?}",
            refused.gate_refusals
        );
        assert!(
            !undeclared.gate_refusals.is_empty()
                && undeclared
                    .gate_refusals
                    .iter()
                    .all(|refusal| refusal.contains("declares no alpha family")),
            "the refusal was not the register's: {:?}",
            undeclared.gate_refusals
        );
        Ok(())
    }

    /// R12-RISK-4094: the engine the deployed deep brain builds over the
    /// synthetic exchange registers the Risk Brain's principal-component card
    /// in its learning desk's registry at its first learning round, stamped
    /// synthetic, after starting empty.
    ///
    /// The card also reaches the log: the round's registry journal carries
    /// it, so a restarted node rebuilds it like any fitted card.
    ///
    /// Mutations: declare no `risk_card` in `over_synthetic`, or drop the
    /// `register_risk_brain_card` call in `maybe_learn` (no card is found);
    /// drop the round's `journal_model_registry` call (the card is not on
    /// the log).
    #[test]
    fn the_synthetic_engine_registers_the_risk_brains_card_stamped_synthetic() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        assert!(
            engine.learning.registry().iter().next().is_none(),
            "premise: a new engine starts with an empty registry"
        );
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 2) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut learned = false;
        for cycle in 1..=16u64 {
            if engine.maybe_learn(&mut platform, cycle, now)?.is_some() {
                learned = true;
                break;
            }
        }
        assert!(learned, "premise: a learning round ran");
        let card = engine
            .learning
            .registry()
            .iter()
            .find(|card| card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID)
            .expect("the Risk Brain's card is registered");
        assert_eq!(
            card.training_datasets,
            vec!["synthetic:synthetic-exchange".to_string()]
        );
        assert!(card.limitations.iter().any(|l| l.contains("simulated")));
        assert!(
            platform
                .registered_model_cards()
                .any(|card| card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID),
            "the round's journal does not carry the Risk Brain's card"
        );
        Ok(())
    }

    /// Runs learning rounds until `rounds` of them have returned, sensing a
    /// minute between attempts.
    fn learn_rounds(
        engine: &mut EvolutionEngine,
        platform: &mut Platform,
        rounds: usize,
        mut now: Timestamp,
    ) -> Result<Vec<LearningRound>> {
        let mut out = Vec::new();
        for cycle in 1..=128u64 {
            if let Some(round) = engine.maybe_learn(platform, cycle, now)? {
                out.push(round);
                if out.len() == rounds {
                    break;
                }
            }
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(platform, now)?;
        }
        Ok(out)
    }

    /// An engine over `adapter` declared `provenance`, learning every cycle.
    fn card_engine(
        adapter: Box<dyn DataAdapter>,
        provenance: CardProvenance,
    ) -> Result<EvolutionEngine> {
        EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 1,
                learning: LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..LearningConfig::default()
                },
                ..EvolutionConfig::default()
            },
            adapter,
            provenance,
            7,
            recorded_universe()?,
        )
    }

    /// The Risk Brain's card in `engine`'s registry, if one stands.
    fn principal_card(engine: &EvolutionEngine) -> Option<qip_ai::registry::ModelCard> {
        engine
            .learning
            .registry()
            .iter()
            .find(|card| card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID)
            .cloned()
    }

    /// Sense to `horizon` and run one learning round, whatever it finds.
    fn one_round(
        engine: &mut EvolutionEngine,
        platform: &mut Platform,
        horizon: Timestamp,
    ) -> Result<()> {
        engine.sense(platform, horizon)?;
        engine.maybe_learn(platform, 1, horizon)?;
        Ok(())
    }

    /// Decision 33.325, the replayed arm: an engine over a recording stamps
    /// the Risk Brain's card `replayed`, never market and never synthetic,
    /// with the limitation that the bytes are the recording's author's word
    /// (ADR 0057).
    ///
    /// Mutations: map `Replayed` to `"market"` in `CardProvenance::as_str`;
    /// stamp every engine's card `Synthetic` in `new` whatever was declared
    /// (a default provenance). Either reads the card as something else.
    #[test]
    fn a_replayed_stream_stamps_the_risk_brains_card_replayed() -> Result<()> {
        let records = recorded_market(200)?;
        let mut platform = platform()?;
        let mut engine = card_engine(
            Box::new(qip_market_ingestion::replay::ReplayAdapter::from_records(
                "replay", records,
            )),
            CardProvenance::Replayed,
        )?;
        one_round(
            &mut engine,
            &mut platform,
            start().saturating_add(Duration::from_mins(200)),
        )?;
        let card = principal_card(&engine).ok_or_else(|| Error::not_found("the card"))?;
        assert_eq!(card.training_datasets, vec!["replayed:replay".to_string()]);
        assert!(card.limitations.iter().any(|l| l.contains("recording")));
        assert!(!card.limitations.iter().any(|l| l.contains("simulated")));
        Ok(())
    }

    /// Decision 33.325, the market arm: a live stream declared market is
    /// stamped `market` only under the catalogue's admission. Without one
    /// its card is refused on the log, once, and nothing is registered; with
    /// one the card reads `market:` and carries no simulated limitation.
    ///
    /// Mutation: drop the admission requirement in `maybe_learn` (the
    /// unadmitted stream registers a market card).
    #[test]
    fn a_market_stream_stamps_the_card_market_only_under_the_catalogues_admission() -> Result<()> {
        use qip_data_finder::registration::RegistrationRegistry;
        let horizon = start().saturating_add(Duration::from_mins(200));
        let live = || {
            Box::new(SyntheticEnvironment::demo(start(), recorded_config())) as Box<dyn DataAdapter>
        };

        let mut first = platform()?;
        let mut unadmitted = card_engine(live(), CardProvenance::Market)?;
        one_round(&mut unadmitted, &mut first, horizon)?;
        assert!(
            principal_card(&unadmitted).is_none(),
            "a market card without an admission"
        );
        let refused = first.refused_model_registrations()?;
        assert!(
            refused.iter().any(|record| {
                record.refused == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID
                    && record.reason.contains("no catalogue admission")
            }),
            "{refused:?}"
        );

        let source = "coinbase-spot-ticker";
        let manifest = qip_market_ingestion::connector_feed::shipped_manifest(source)?;
        let (admission, _) = StandingAdmission::open(
            RegistrationRegistry::shipped(),
            source,
            manifest.licensing,
            start(),
        )?;
        let mut platform = platform()?;
        let mut admitted = card_engine(live(), CardProvenance::Market)?
            .with_standing_admission(admission, manifest);
        one_round(&mut admitted, &mut platform, horizon)?;
        let card = principal_card(&admitted).ok_or_else(|| Error::not_found("the market card"))?;
        assert_eq!(card.training_datasets.len(), 1);
        assert!(
            card.training_datasets[0].starts_with("market:"),
            "{:?}",
            card.training_datasets
        );
        assert!(card.limitations.is_empty(), "{:?}", card.limitations);
        Ok(())
    }

    /// Decision 33.325, the refusal: a declaration the adapter's own word
    /// contradicts is refused at construction — a live stream declared
    /// replayed, and a recording declared market or synthetic — so no card
    /// is ever stamped from a guess.
    ///
    /// Mutation: admit every pair in `new`'s provenance match (all three
    /// construct).
    #[test]
    fn a_stream_declared_against_its_adapters_own_word_is_refused_at_construction() -> Result<()> {
        let live = SyntheticEnvironment::demo(start(), recorded_config());
        let refused = card_engine(Box::new(live), CardProvenance::Replayed)
            .err()
            .ok_or_else(|| Error::invalid("a live stream was accepted as replayed"))?;
        assert!(
            refused.message().contains("declared replayed"),
            "{}",
            refused.message()
        );
        for declared in [CardProvenance::Market, CardProvenance::Synthetic] {
            let replay = qip_market_ingestion::replay::ReplayAdapter::from_records(
                "replay",
                recorded_market(10)?,
            );
            assert!(
                card_engine(Box::new(replay), declared).is_err(),
                "a recording was accepted as {declared:?}"
            );
        }
        Ok(())
    }

    /// R12-RISK-4094: a registry already at its cap when the first round
    /// runs refuses the Risk Brain's card on the log under its model id, as
    /// any card refused at the cap is, and does not register it.
    ///
    /// Mutation: drop the `registry_full` branch before
    /// `register_risk_brain_card` in `maybe_learn` (the registry refuses the
    /// card as an error and the round fails, or nothing is journalled).
    #[test]
    fn a_full_registry_refuses_the_risk_brains_card_on_the_log() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        for n in 0..qip_ai::registry::MAX_CARDS {
            engine
                .learning
                .registry_mut()
                .register(qip_ai::registry::ModelCard::new(
                    qip_core::ModelId::from_string(format!("m-full-{n}")),
                    "filler",
                    format!("9.{n}.0"),
                    "research",
                    start(),
                ))?;
        }
        assert!(
            engine.learning.registry_full(),
            "premise: the registry is full"
        );
        let rounds = learn_rounds(&mut engine, &mut platform, 1, now)?;
        assert_eq!(rounds.len(), 1, "premise: a learning round ran");
        let journaled = platform.refused_model_registrations()?;
        assert!(
            journaled.iter().any(|record| {
                record.refused == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID
                    && record.reason.contains("cap")
            }),
            "the Risk Brain's card was not refused on the log: {journaled:?}"
        );
        assert!(
            !engine
                .learning
                .registry()
                .iter()
                .any(|card| card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID),
            "the card was registered past the cap"
        );
        Ok(())
    }

    /// R12-RISK-4094: the card is registered once for the life of the
    /// registry, not once per round. The registry overwrites a card offered
    /// again under the same reference, so without the guard every round
    /// would replace the standing card with a fresh one stamped at that
    /// round, discarding whatever the card had accumulated since.
    ///
    /// Mutation: drop the `!registry().iter().any(..)` guard in `maybe_learn`
    /// (the second round re-registers the card, and the card standing after
    /// it is not the one the first round registered).
    #[test]
    fn the_risk_brains_card_registers_once_across_two_learning_rounds() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let principal = |engine: &EvolutionEngine| {
            engine
                .learning
                .registry()
                .iter()
                .filter(|card| {
                    card.model_id.as_str() == qip_kernel::risk_pca::PRINCIPAL_RISK_MODEL_ID
                })
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut first = None;
        let mut rounds = 0;
        for cycle in 1..=128u64 {
            if engine.maybe_learn(&mut platform, cycle, now)?.is_some() {
                rounds += 1;
                if rounds == 1 {
                    first = Some(principal(&engine));
                } else {
                    break;
                }
            }
            now = now.saturating_add(Duration::from_mins(7));
            engine.sense(&mut platform, now)?;
        }
        assert_eq!(rounds, 2, "premise: two learning rounds ran");
        let first = first.ok_or_else(|| Error::not_found("the first round"))?;
        assert_eq!(
            first.len(),
            1,
            "premise: the first round registered the card"
        );
        assert_eq!(
            principal(&engine),
            first,
            "the second round replaced the card the first registered"
        );
        Ok(())
    }

    /// The synthetic exchange's records, as a replay would replay them:
    /// polled minute by minute for `minutes` and collected, so two replays
    /// built from the same list are two recordings of one market.
    fn recorded_market(minutes: i64) -> Result<Vec<SensedRecord>> {
        let mut environment = SyntheticEnvironment::demo(start(), recorded_config());
        let mut records = Vec::new();
        let mut now = start();
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            records.extend(environment.poll(now)?);
        }
        Ok(records)
    }

    fn recorded_config() -> EnvironmentConfig {
        EnvironmentConfig {
            seed: 7,
            step: Duration::from_mins(1),
            ..EnvironmentConfig::default()
        }
    }

    /// The universe the recorded exchange's instruments make, for the
    /// backtests — derived afresh per engine, as `Universe` is not cloned.
    fn recorded_universe() -> Result<Universe> {
        crate::reference::synthetic_universe(
            &SyntheticEnvironment::demo(start(), recorded_config()),
            start(),
        )
    }

    /// The synthetic exchange's ticks, as a replay recorded from the ticker
    /// connector would replay them: the one kind of record that connector
    /// ships, so the file passes the adapter's topic check. No bars, because
    /// the Coinbase ticker has never emitted one — which is also why the
    /// learning desk has nothing to fit on from such a replay.
    fn recorded_ticks(minutes: i64) -> Result<Vec<SensedRecord>> {
        Ok(recorded_market(minutes)?
            .into_iter()
            .filter(|record| matches!(record, SensedRecord::Tick(_)))
            .collect())
    }

    /// The synthetic exchange's bars for one subject — the first it barred
    /// — as a history a test can hand an engine whose own stream carries
    /// none.
    fn recorded_bars_of_one_subject(minutes: i64) -> Result<(String, Vec<Bar>)> {
        let market = recorded_market(minutes)?;
        let subject = market
            .iter()
            .find_map(|record| match record {
                SensedRecord::Bar(bar) => Some(bar.object_id.as_str().to_string()),
                _ => None,
            })
            .ok_or_else(|| Error::not_found("a bar in the recorded market"))?;
        let bars: Vec<Bar> = market
            .into_iter()
            .filter_map(|record| match record {
                SensedRecord::Bar(bar) if bar.object_id.as_str() == subject => Some(*bar),
                _ => None,
            })
            .collect();
        assert!(!bars.is_empty(), "premise: the subject barred");
        Ok((subject, bars))
    }

    /// An engine over a replay that says it was recorded from `source`,
    /// admitted through `admission` — the shape the composition root builds
    /// for a replay with a `# recorded-from:` header — with the search and
    /// the learning desk on every cycle at a small minimum.
    fn engine_over_replay_recorded_from(
        source: &str,
        admission: StandingAdmission,
        records: Vec<SensedRecord>,
    ) -> Result<EvolutionEngine> {
        use qip_market_ingestion::connector_feed::shipped_manifest;
        use qip_market_ingestion::replay::ReplayAdapter;
        let manifest = shipped_manifest(source)?;
        let replay = ReplayAdapter::from_records("replay", records)
            .as_recorded_from(source, manifest.licensing)?;
        Ok(EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 1,
                learning: LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..LearningConfig::default()
                },
                ..EvolutionConfig::default()
            },
            Box::new(replay),
            CardProvenance::Replayed,
            7,
            recorded_universe()?,
        )?
        .with_standing_admission(admission, manifest))
    }

    /// The same, through the real catalogue.
    fn engine_over_replay_admitted_by_the_catalogue(
        source: &str,
        records: Vec<SensedRecord>,
    ) -> Result<EvolutionEngine> {
        use qip_data_finder::registration::RegistrationRegistry;
        let manifest = qip_market_ingestion::connector_feed::shipped_manifest(source)?;
        let (admission, _decision) = StandingAdmission::open(
            RegistrationRegistry::shipped(),
            source,
            manifest.licensing,
            start(),
        )?;
        engine_over_replay_recorded_from(source, admission, records)
    }

    /// Replays under a connector's admission never lift rule 31's hold,
    /// however many vendors' names they carry. Two replays headed with the
    /// two shipped connectors whose terms are read, each admitted through
    /// its own gate, are sensed into one platform; neither references
    /// anything — no shipped connector ships a bar, so a file honestly
    /// recorded from one holds no window the desk can fit — and the
    /// platform ends the round with an empty ledger and nothing backing any
    /// subject. What lifts the hold is two *live* admitted connectors, in
    /// `two_live_admitted_connectors_over_one_subject_lift_the_hold_and_one_does_not`.
    /// Until 2026-09-12 this test asserted the opposite: two replays of the
    /// synthetic exchange's bars, headed Coinbase and Frankfurter, put two
    /// vendors on the ledger and opened the hold on zero vendor bytes.
    ///
    /// The two admissions are asserted as the gate's decisions — the
    /// licence each catalogue entry names — rather than as two string
    /// literals that would match whatever the test wrote.
    ///
    /// Until later the same day the closing check was vacuous: it looped
    /// over `history`, and a tick replay has none, so it ran zero times
    /// while this test was cited as the proof. Now the premise is asserted
    /// and `sources_backing` is asked directly over a subject given bars by
    /// hand, with a second vendor's reference on the ledger through the
    /// replayed door: both doors read `ReplayedAdmitted`, the verdict
    /// counts zero vendors, and the hold stands.
    ///
    /// Mutated three ways. `recorded_ticks` made to return the whole market,
    /// bars included — confirmed `as_recorded_from` then refuses the file at
    /// the topic check and this fails before the premise, which is the
    /// adapter half of the same finding, then restored. `is_independent_vendor`
    /// widened to `ReplayedAdmitted` — confirmed the verdict then counts two
    /// vendors and the hold lifts, failing this, then restored. The
    /// `StreamProvenance::Replayed` arm of `sources_backing` deleted (both
    /// arms mapped to `CatalogueAdmitted`) — confirmed the own stream then
    /// reads `CatalogueAdmitted` and this fails, then restored. At the
    /// campaign level,
    /// `a_replay_under_admission_is_referenced_through_the_replayed_door_and_backs_no_vendor`
    /// holds the door itself.
    #[test]
    fn replays_under_two_vendors_admissions_back_no_vendor_and_never_lift_the_hold() -> Result<()> {
        use qip_data_finder::registration::RegistrationRegistry;
        let records = recorded_ticks(64)?;
        assert!(!records.is_empty(), "premise: the exchange ticked");
        let horizon = records
            .last()
            .map(SensedRecord::occurred_at)
            .ok_or_else(|| Error::not_found("a recorded market"))?;
        let coinbase = "coinbase-spot-ticker";
        let frankfurter = "frankfurter-ecb-reference-rates";

        // Premise: two different vendors, each admitted by the real gate,
        // as the gate's own decisions.
        let mut decisions = Vec::new();
        for source in [coinbase, frankfurter] {
            let manifest = qip_market_ingestion::connector_feed::shipped_manifest(source)?;
            let (_, decision) = StandingAdmission::open(
                RegistrationRegistry::shipped(),
                source,
                manifest.licensing,
                start(),
            )?;
            decisions.push(decision);
        }
        assert_eq!(decisions[0].source_id, coinbase);
        assert_eq!(decisions[1].source_id, frankfurter);
        assert_ne!(
            decisions[0].licence, decisions[1].licence,
            "premise: two vendors under two licences"
        );

        let mut both = platform()?;
        let mut first = engine_over_replay_admitted_by_the_catalogue(coinbase, records.clone())?;
        // The ECB connector ships macro observations; a tick file under its
        // name is refused by the adapter, which is the point of the check.
        assert!(
            engine_over_replay_admitted_by_the_catalogue(frankfurter, records.clone()).is_err(),
            "a tick file was given the ECB rates connector's name"
        );
        first.sense(&mut both, horizon)?;
        assert!(
            first.maybe_learn(&mut both, 1, horizon)?.is_none(),
            "a replay of ticks carries no window to fit on"
        );
        assert!(
            first.maybe_turn(&mut both, 1, horizon)?.is_none(),
            "a replay of ticks carries no history to search on"
        );
        assert!(
            both.reference_ledger().is_empty(),
            "a replay under admission referenced something with no window to reference"
        );
        assert!(
            both.admitted_source(coinbase).is_some(),
            "premise: the gate admitted the replay's source to the platform"
        );
        // A tick replay holds no bar history, so a loop over `history` here
        // ran zero times — which is what this test did until 2026-09-12,
        // while being cited as the proof that replays never lift the hold.
        // The premise is asserted, and the door is then asked directly over
        // a subject given history by hand.
        assert!(
            first.history.is_empty(),
            "premise: a tick replay carries no bars, so nothing below may depend on iterating \
             its history"
        );
        let (subject, bars) = recorded_bars_of_one_subject(64)?;
        first.history.insert(subject.clone(), bars);
        // A second vendor's admission, and a reference through the *replayed*
        // door under it, on the ledger — the two-header restart, stated at
        // the ledger: two replays under two vendors' admissions.
        {
            use qip_data_finder::admission;
            use qip_data_finder::reference::{DataPeriod, DataReference};
            let manifest = qip_market_ingestion::connector_feed::shipped_manifest(frankfurter)?;
            let decision = admission::admit(frankfurter, manifest.licensing, horizon)?;
            let admitted = AdmittedSource::from_decision(&decision, &manifest)?;
            both.admit_source(admitted.clone());
            both.record_reference(
                DataReference::of_admitted_replayed(
                    &admitted,
                    format!("bars://{frankfurter}/{subject}?interval=1m"),
                    [subject.clone()],
                    DataPeriod::instant(horizon),
                    b"[{\"close\":\"100\"}]",
                    horizon,
                    Decimal::ZERO,
                    1.0,
                )?,
                horizon,
            )?;
        }
        let backing: BTreeMap<String, SourceOrigin> =
            first.sources_backing(&both, &subject).into_iter().collect();
        assert_eq!(
            backing.get(coinbase),
            Some(&SourceOrigin::ReplayedAdmitted),
            "the own stream is a replay under an admission and must come through the replayed \
             door: {backing:?}"
        );
        assert_eq!(
            backing.get(frankfurter),
            Some(&SourceOrigin::ReplayedAdmitted),
            "premise: the second vendor's reference is on the ledger through the replayed door"
        );
        assert_eq!(backing.len(), 2, "premise: two sources, two vendors' names");
        let verdict =
            assess_concentration(backing.iter().map(|(id, origin)| (id.as_str(), *origin)));
        assert!(
            !verdict.is_sufficient(),
            "two replays under two vendors' admissions lifted the hold: {}",
            verdict.describe()
        );
        assert_eq!(
            verdict.viable_sources(),
            0,
            "a replayed door counts for no vendor: {}",
            verdict.describe()
        );

        // A replay that names no source: refused at the door, per subject,
        // and it backs nothing.
        let mut undeclared = platform()?;
        let mut anonymous = EvolutionEngine::new(
            EvolutionConfig {
                every_cycles: 0,
                learning: LearningConfig {
                    every_cycles: 1,
                    minimum_bars: 64,
                    ..LearningConfig::default()
                },
                ..EvolutionConfig::default()
            },
            Box::new(qip_market_ingestion::replay::ReplayAdapter::from_records(
                "replay",
                recorded_market(94)?,
            )),
            CardProvenance::Replayed,
            7,
            recorded_universe()?,
        )?;
        anonymous.sense(
            &mut undeclared,
            horizon.saturating_add(Duration::from_hours(2)),
        )?;
        let refused = anonymous
            .maybe_learn(
                &mut undeclared,
                1,
                horizon.saturating_add(Duration::from_hours(2)),
            )?
            .ok_or_else(|| Error::not_found("a learning round"))?;
        let reason = refused
            .refused_by_door
            .as_deref()
            .ok_or_else(|| Error::invalid("an undeclared replay was researched over"))?;
        assert!(
            reason.contains("holds no admission for it"),
            "the refusal is not the door's: {reason}"
        );
        assert!(
            undeclared.reference_ledger().is_empty(),
            "an undeclared replay must reference nothing"
        );
        assert_eq!(anonymous.learning_stats().refused_at_door, 1);
        Ok(())
    }

    /// A standing admission that stops granting withdraws the source from
    /// the platform on the round it lapsed. The gate is asked on every due
    /// round before a subject is chosen, so the withdrawal happens whether
    /// or not there is a window to fit; until 2026-09-12 a refusal left the
    /// previous `AdmittedSource` in the platform, where the ledger went on
    /// counting the source as live backing.
    ///
    /// Mutated by deleting the `platform.withdraw_source(...)` call in
    /// `maybe_learn`'s refusal arm — confirmed the platform then still holds
    /// the admission after the lapse and this fails, then restored.
    #[test]
    fn a_lapsed_standing_admission_withdraws_the_source_from_the_platform() -> Result<()> {
        use qip_contracts::governance::Usage;
        use qip_data_finder::admission::CatalogueEntry;
        use qip_data_finder::legal::{LicensingPosture, SourceLicense};
        use qip_data_finder::registration::RegistrationRegistry;
        let source = "coinbase-spot-ticker";
        let manifest = qip_market_ingestion::connector_feed::shipped_manifest(source)?;
        let expiry = start().saturating_add(Duration::from_days(1));
        // A licence with an end date, in a catalogue this test owns: no
        // entry in the shipped catalogue expires, and putting an expiry into
        // a real vendor's evaluation to make a test pass is the opposite of
        // what that file is for.
        let (admission, _decision) = StandingAdmission::over(
            vec![CatalogueEntry {
                source_id: "coinbase-spot-ticker",
                expected_class: manifest.licensing,
                posture: LicensingPosture::declared(
                    SourceLicense::new("terms-with-an-end-date", [Usage::Derive, Usage::Trade])?
                        .expiring_at(expiry),
                ),
            }],
            RegistrationRegistry::shipped(),
            source,
            manifest.licensing,
            start(),
        )?;
        let mut platform = platform()?;
        let mut engine = engine_over_replay_recorded_from(source, admission, recorded_ticks(4)?)?;

        let granted_at = start().saturating_add(Duration::from_hours(1));
        assert!(engine.maybe_learn(&mut platform, 1, granted_at)?.is_none());
        assert!(
            platform.admitted_source(source).is_some(),
            "premise: while the licence runs, the round admits the source to the platform"
        );

        assert!(engine.maybe_learn(&mut platform, 2, expiry)?.is_none());
        assert!(
            platform.admitted_source(source).is_none(),
            "the licence lapsed and the platform still holds the admission"
        );
        Ok(())
    }

    /// A connector that maps whatever its manifest's source serves onto one
    /// subject of this test's choosing, so two admitted vendors can be put
    /// behind one subject on the ledger. The shipped Frankfurter connector
    /// maps the ECB table to currency series and the Coinbase ticker to one
    /// product, so no two shipped connectors share a subject — the honest
    /// cost ADR 0057 states — and the premise rule 31 is about has to be
    /// stated by a stand-in. The manifest, the transport, the runtime and
    /// the gate are the real ones; only the mapping is this test's.
    #[derive(Debug)]
    struct SubjectStandIn {
        manifest: SourceManifest,
        subject: ObjectId,
        at: Timestamp,
    }

    impl qip_market_ingestion::connector::SourceConnector for SubjectStandIn {
        fn manifest(&self) -> &SourceManifest {
            &self.manifest
        }

        fn decode(
            &self,
            payload: &serde_json::Value,
            _cursor: &qip_market_ingestion::connector::Cursor,
        ) -> Result<Vec<qip_market_ingestion::connector::RawEvent>> {
            Ok(vec![qip_market_ingestion::connector::RawEvent::new(
                "stand-in",
                self.at,
                payload.clone(),
            )])
        }

        fn map(
            &self,
            _event: &qip_market_ingestion::connector::RawEvent,
            ingest_time: Timestamp,
        ) -> Result<SensedRecord> {
            Ok(SensedRecord::Tick(qip_market::quote::Tick {
                object_id: self.subject.clone(),
                venue: "STANDIN".to_string(),
                at: self.at,
                capture_time: ingest_time,
                sequence: None,
                price: Decimal::from_int(100),
                volume: Decimal::from_int(1),
                quality: qip_financial::quality::DataQuality::clean(),
            }))
        }
    }

    /// The Coinbase ticker, real connector over the emulator, mapped to
    /// `subject` — the connector takes the `ObjectId` its product stands
    /// for as a parameter — serving one print at `at`.
    fn coinbase_arm(subject: &ObjectId, at: Timestamp) -> Result<ConnectorArm> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            subject.clone(),
            CoinbaseTickerConnector::VENUE,
        )?;
        let body = format!(
            r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
            at.to_rfc3339()
        );
        ConnectorArm::over_transport(
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::serving(
                manifest.endpoint.path.clone(),
                body,
            )),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )
    }

    /// R12-DATA-1031, through the arm `main.rs` builds for every catalogued
    /// connector: a source that sends a version tag has that tag, and the
    /// instant it was retrieved, on the reference the platform journals.
    /// Until this test the only assertion anywhere on a reference's etag was
    /// `is_none()` — the kernel's reference test builds its digest outside a
    /// runtime — so a poll path that dropped the header between the
    /// transport and the ledger would have passed everything.
    ///
    /// Mutated by making `DataReference::from_digest` set `etag: None`:
    /// this fails on the journaled reference's etag, then restored.
    #[test]
    fn a_polled_sources_etag_and_retrieval_instant_reach_the_journaled_reference() -> Result<()> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_events::Topic;
        use qip_kernel::references::DataReferenceRecorded;
        use qip_market_ingestion::connector::emulator::{
            RecordedAnswer, RecordedExchange, SourceEmulator,
        };
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        use qip_streaming::envelope::StreamEnvelope;
        const ETAG: &str = "\"rev-1031\"";

        let mut platform = platform()?;
        let at = start().saturating_add(Duration::from_mins(1));
        let subject = ObjectId::from_string("BTC-USD");
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            subject,
            CoinbaseTickerConnector::VENUE,
        )?;
        let body = format!(
            r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
            at.to_rfc3339()
        );
        let mut arm = ConnectorArm::over_transport(
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::new(vec![RecordedExchange::always(
                manifest.endpoint.path.clone(),
                RecordedAnswer::json(200, body).with_etag(ETAG),
            )])),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )?;
        let delivered = arm.poll(&mut platform, at)?;
        assert!(!delivered.is_empty(), "premise: the arm delivered records");

        let references: Vec<DataReferenceRecorded> = platform
            .event_log()
            .by_topic(Topic::DataReferenceRecorded)
            .into_iter()
            .map(|frame| {
                Ok(StreamEnvelope::from_frame(frame)?
                    .decode::<DataReferenceRecorded>()?
                    .body)
            })
            .collect::<Result<_>>()?;
        assert_eq!(references.len(), 1, "premise: one fetch, one reference");
        let reference = &references[0].reference;
        assert_eq!(reference.source_id(), "coinbase-spot-ticker");
        assert_eq!(
            reference.etag(),
            Some(ETAG),
            "the source's version tag did not survive to the journaled reference"
        );
        assert_eq!(reference.retrieved_at(), at);
        assert!(
            reference
                .re_fetch_instructions()
                .is_some_and(|text| text.contains(ETAG)),
            "the re-fetch instruction does not name the version to compare against"
        );
        Ok(())
    }

    /// A Coinbase arm whose source answers `answers` in turn: the health
    /// check at connect, then the poll, then whatever is asked after.
    fn scripted_coinbase_arm(
        at: Timestamp,
        answers: Vec<qip_market_ingestion::connector::emulator::RecordedAnswer>,
    ) -> Result<ConnectorArm> {
        scripted_coinbase_arm_on(&ObjectId::from_string("BTC-USD"), at, answers)
    }

    fn scripted_coinbase_arm_on(
        subject: &ObjectId,
        at: Timestamp,
        answers: Vec<qip_market_ingestion::connector::emulator::RecordedAnswer>,
    ) -> Result<ConnectorArm> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::{RecordedExchange, SourceEmulator};
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            subject.clone(),
            CoinbaseTickerConnector::VENUE,
        )?;
        ConnectorArm::over_transport(
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::new(vec![RecordedExchange::new(
                manifest.endpoint.path.clone(),
                answers,
            )])),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )
    }

    fn ticker_body(at: Timestamp) -> String {
        format!(
            r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
            at.to_rfc3339()
        )
    }

    /// R12-DATA-8018: a replay of a past document is what triggers the
    /// re-fetch, not the cadence (`with_refetch` is never set here). The
    /// source is asked again for the extent the replay touches and the hash
    /// is compared with the one first read; a replay naming a subject no
    /// reference covers, or a period none overlaps, re-fetches nothing; and
    /// an empty subject set is refused. Mutation: drop the
    /// `symbols().iter().any(..)` clause in `refetch_for_replay` — the
    /// non-matching-subject assertion fails.
    #[test]
    fn a_replay_of_a_past_document_refetches_it_by_its_manifest_and_compares_the_hash() -> Result<()>
    {
        use qip_data_finder::reference::RevisionCheck;
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        let now = start().saturating_add(Duration::from_mins(1));
        let ok = || RecordedAnswer::json(200, ticker_body(now));
        let mut platform = platform()?;
        let mut engine =
            engine(0).with_connector(scripted_coinbase_arm(now, vec![ok(), ok(), ok()])?);
        engine.sense(&mut platform, now)?;
        let reference = platform
            .reference_ledger()
            .references()
            .next()
            .cloned()
            .ok_or_else(|| Error::not_found("premise: the poll was referenced"))?;
        let subjects: std::collections::BTreeSet<String> = reference.symbols().clone();
        let period = reference.range();

        let other: std::collections::BTreeSet<String> =
            std::iter::once("not-a-subject".to_string()).collect();
        assert!(
            engine
                .refetch_for_replay(&mut platform, &other, period, now)?
                .is_empty(),
            "a replay touching another subject re-fetches nothing"
        );
        assert!(
            engine
                .refetch_for_replay(
                    &mut platform,
                    &std::collections::BTreeSet::new(),
                    period,
                    now
                )
                .is_err(),
            "an empty subject set is refused"
        );
        let findings = engine.refetch_for_replay(&mut platform, &subjects, period, now)?;
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].check, Some(RevisionCheck::Unchanged));

        // The provider has revised the document since: the same replay now
        // reads a different hash, and says so.
        let later = now.saturating_add(Duration::from_mins(5));
        let mut platform = self::platform()?;
        let mut engine = engine_with_every(0).with_connector(scripted_coinbase_arm(
            now,
            vec![ok(), ok(), RecordedAnswer::json(200, ticker_body(later))],
        )?);
        engine.sense(&mut platform, now)?;
        let findings = engine.refetch_for_replay(&mut platform, &subjects, period, now)?;
        assert!(
            matches!(findings[0].check, Some(RevisionCheck::Revised { .. })),
            "{findings:?}"
        );
        Ok(())
    }

    /// R12-DATA-8112: a scout execution polls an arm with no platform, writes
    /// the fetch as an immutable record, and the deep brain's reader returns
    /// exactly it; a second execution serving the same fetch writes nothing
    /// new. Mutation: make `scout_poll` return `Ok(None)` — nothing is
    /// written and the first assertion fails.
    #[test]
    fn a_scout_execution_writes_one_immutable_record_and_the_reader_returns_it() -> Result<()> {
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        use qip_storage::{BlobStore, MemoryBlobStore};
        let now = start().saturating_add(Duration::from_mins(1));
        let ok = || RecordedAnswer::json(200, ticker_body(now));
        let mut arms = vec![scripted_coinbase_arm(now, vec![ok(), ok(), ok()])?];
        let store = MemoryBlobStore::new();
        let first = crate::scout::run_once(&mut arms, &store, now);
        assert_eq!(first.written.len(), 1, "{first:?}");
        assert!(first.failed.is_empty(), "{first:?}");
        let source = first.written[0].clone();
        let read = crate::scout::read_scout_records(&store, &source)?;
        assert_eq!(read.valid.len(), 1, "{read:?}");
        assert!(read.rejected.is_empty());
        assert!(!read.valid[0].records().is_empty());
        // The same fetch served again is a duplicate the connector's own dedup
        // window drops, so the second execution has nothing to write and the
        // bucket still holds exactly the first record.
        let second = crate::scout::run_once(&mut arms, &store, now);
        assert_eq!(second.empty, vec![source.clone()], "{second:?}");
        assert_eq!(store.list(&format!("{source}/"))?.len(), 1);
        Ok(())
    }

    /// R12-DATA-1037, through the engine `main.rs` builds and the cadence
    /// the node loop drives: an extent the platform referenced is asked for
    /// again through the connector's own transport and the manifest's
    /// locator; one the source still serves byte-for-byte reads unchanged,
    /// and one it has since withdrawn is marked on the platform's ledger as
    /// no longer re-fetchable. `ReFetchDriver` had no caller in any binary,
    /// so a backtest resting on a withdrawn extent read exactly like one
    /// resting on a served one.
    ///
    /// Mutated by making `ConnectorArm::refetch` skip
    /// `platform.mark_unretrievable`: the ledger marker assertion fails;
    /// and by making `maybe_refetch` return `Ok(None)` always: the on-cadence
    /// assertion fails. Both restored.
    #[test]
    fn a_referenced_extent_is_refetched_on_cadence_and_a_withdrawn_one_is_marked_unretrievable()
    -> Result<()> {
        use qip_data_finder::reference::RevisionCheck;
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        let now = start().saturating_add(Duration::from_mins(1));
        let ok = || RecordedAnswer::json(200, ticker_body(now));

        // Served unchanged.
        let mut platform = platform()?;
        let mut engine =
            engine(0).with_connector(scripted_coinbase_arm(now, vec![ok(), ok(), ok()])?);
        engine = engine.with_refetch(2);
        engine.sense(&mut platform, now)?;
        assert_eq!(
            platform.reference_ledger().len(),
            1,
            "premise: one reference"
        );
        assert!(engine.maybe_refetch(&mut platform, 1, now)?.is_none());
        let unchanged = engine
            .maybe_refetch(&mut platform, 2, now)?
            .ok_or_else(|| Error::not_found("no pass on the cadence"))?;
        assert_eq!(unchanged.len(), 1, "{unchanged:?}");
        assert_eq!(unchanged[0].check, Some(RevisionCheck::Unchanged));
        let health = |platform: &Platform| {
            platform.telemetry().metrics.snapshot().gauge(
                qip_observability::metrics::names::DATA_REFETCH_HEALTH,
                &qip_observability::metrics::labels([("source", unchanged[0].source_id.as_str())]),
            )
        };
        assert_eq!(
            health(&platform),
            Some(1.0),
            "a pass that found every extent served reports full health"
        );
        assert!(
            platform
                .reference_ledger()
                .unretrievable_extents()
                .next()
                .is_none()
        );

        // Withdrawn since.
        let mut platform = self::platform()?;
        let withdrawn = RecordedAnswer::json(404, r#"{"message":"NotFound"}"#);
        let mut engine = engine_with_every(0)
            .with_connector(scripted_coinbase_arm(now, vec![ok(), ok(), withdrawn])?)
            .with_refetch(1);
        engine.sense(&mut platform, now)?;
        let reference = platform
            .reference_ledger()
            .references()
            .next()
            .cloned()
            .ok_or_else(|| Error::not_found("premise: the poll was referenced"))?;
        assert!(
            platform
                .reference_ledger()
                .unretrievable(&reference)
                .is_none()
        );
        let findings = engine
            .maybe_refetch(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("no pass on the cadence"))?;
        assert_eq!(findings[0].check, Some(RevisionCheck::Unretrievable));
        assert_eq!(
            platform.telemetry().metrics.snapshot().gauge(
                qip_observability::metrics::names::DATA_REFETCH_HEALTH,
                &qip_observability::metrics::labels([("source", findings[0].source_id.as_str())]),
            ),
            Some(0.0),
            "a pass that found its only extent withdrawn reports no health"
        );
        assert!(
            platform
                .reference_ledger()
                .unretrievable(&reference)
                .is_some(),
            "the withdrawn extent is not marked on the platform's ledger"
        );
        Ok(())
    }

    /// R12-DATA-1037, the revised half: an extent the source has rewritten
    /// since it was referenced is recorded the moment a re-fetch finds it —
    /// on the log, on the metric and on the ledger, where the newer
    /// reference replaces the old — and not at whatever later poll happens
    /// to cover the same extent. Until this was driven through the arm, a
    /// `Revised` finding was returned to the caller and nothing else moved,
    /// so a research campaign that had read the old bytes stayed unflagged.
    ///
    /// The unchanged re-fetch in the same test is the premise that keeps the
    /// assertions from passing on a recorder that records everything.
    ///
    /// Mutated by deleting the `platform.record_reference(revised, at)?`
    /// call in `ConnectorArm::refetch`: the revision-detected log count stays
    /// 0 and the first assertion after the revised pass fails; restored.
    #[test]
    fn a_re_fetch_that_finds_a_revised_extent_records_the_revision_at_once() -> Result<()> {
        use qip_data_finder::reference::RevisionCheck;
        use qip_events::Topic;
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        let now = start().saturating_add(Duration::from_mins(1));
        let ok = || RecordedAnswer::json(200, ticker_body(now));
        let rewritten = RecordedAnswer::json(200, ticker_body(now).replace("64230.99", "64999.99"))
            .with_etag("v2");
        assert_ne!(
            ticker_body(now),
            ticker_body(now).replace("64230.99", "64999.99"),
            "premise: the rewritten body differs"
        );
        let mut platform = platform()?;
        let mut engine = engine(0)
            .with_connector(scripted_coinbase_arm(
                now,
                vec![ok(), ok(), ok(), rewritten],
            )?)
            .with_refetch(1);
        engine.sense(&mut platform, now)?;
        let original = platform
            .reference_ledger()
            .references()
            .next()
            .cloned()
            .ok_or_else(|| Error::not_found("premise: the poll was referenced"))?;
        let revisions = |platform: &Platform| {
            platform
                .event_log()
                .by_topic(Topic::SourceRevisionDetected)
                .len()
        };
        assert_eq!(revisions(&platform), 0, "premise: nothing revised yet");

        let later = now.saturating_add(Duration::from_hours(1));
        let same = engine
            .maybe_refetch(&mut platform, 1, later)?
            .ok_or_else(|| Error::not_found("no pass on the cadence"))?;
        assert_eq!(same[0].check, Some(RevisionCheck::Unchanged));
        assert_eq!(
            revisions(&platform),
            0,
            "an unchanged re-fetch recorded a revision"
        );

        let latest = later.saturating_add(Duration::from_hours(1));
        let found = engine
            .maybe_refetch(&mut platform, 1, latest)?
            .ok_or_else(|| Error::not_found("no pass on the cadence"))?;
        assert!(
            matches!(&found[0].check, Some(RevisionCheck::Revised { .. })),
            "premise: the re-fetch saw the rewrite: {found:?}"
        );
        assert_eq!(
            revisions(&platform),
            1,
            "a revised extent found by a re-fetch was not recorded on the log"
        );
        assert_eq!(
            platform.telemetry().metrics.snapshot().counter(
                qip_observability::metrics::names::DATA_REVISIONS_DETECTED,
                &qip_observability::metrics::labels([("origin", original.origin().as_str())]),
            ),
            1,
            "the revision is not counted"
        );
        let held = platform
            .reference_ledger()
            .references()
            .find(|reference| reference.locator() == original.locator())
            .ok_or_else(|| Error::not_found("the extent left the ledger"))?;
        assert_ne!(held.content_hash(), original.content_hash());
        assert_eq!(held.retrieved_at(), latest);
        assert_eq!(held.etag(), Some("v2"));
        Ok(())
    }

    /// R12-EVID-8108: with nothing set, the engine `main.rs` builds scores
    /// every connector on the desk's default cadence, and the round is on
    /// the log, so a replay reads back exactly the scores it produced.
    ///
    /// The failure prevented: the desk waited on a variable no environment
    /// sets, so no deployed node ever scored a source, and a round it did
    /// score lived only in a bounded in-memory history that a restart lost.
    ///
    /// Mutation: make `source_alpha_every` return `0` when the variable is
    /// unset — no desk attaches, no round runs and the cadence assertion
    /// fails. Mutation: drop the
    /// `journal_source_alpha_round` call in `maybe_score_sources` — the log
    /// holds no round and the replay assertion fails. Mutation: drop the
    /// empty-round filter in `maybe_score_sources` — the arm-less round is
    /// journaled and the empty-log assertion fails.
    #[test]
    fn the_deep_brain_scores_every_connector_on_its_cadence_and_a_replay_of_the_log_reproduces_the_round()
    -> Result<()> {
        use crate::source_alpha::{DEFAULT_SOURCE_ALPHA_EVERY, source_alpha_every};
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        let mut platform = platform()?;
        let mut warm = engine(0);
        let mut now = start();
        for _ in 0..5 {
            now = now.saturating_add(Duration::from_mins(1));
            warm.sense(&mut platform, now)?;
        }
        let subject = warm
            .history
            .keys()
            .next()
            .map(ObjectId::from_string)
            .ok_or_else(|| Error::not_found("premise: the own stream printed a subject"))?;
        let senses = 16usize;
        let mut answers = vec![RecordedAnswer::json(200, ticker_body(now))];
        let mut level = 64_000.0_f64;
        for index in 0..senses {
            let at = now.saturating_add(Duration::from_mins(index as i64 + 1));
            level += [7.5, -3.25, 11.0, -9.5, 2.75][index % 5] * (1.0 + index as f64 / 10.0);
            answers.push(RecordedAnswer::json(
                200,
                format!(
                    r#"{{"ask":"{a:.2}","bid":"{b:.2}","volume":"9184.4","trade_id":{id},"price":"{p:.2}","size":"0.0018","time":"{t}"}}"#,
                    a = level + 0.5,
                    b = level - 0.5,
                    id = 712_553_481 + index,
                    p = level,
                    t = at.to_rfc3339()
                ),
            ));
        }
        // The cadence `main.rs` reads when the variable is unset.
        let every = source_alpha_every(&|_| None)?;
        // With no connector arm a round scores nothing and is not journaled.
        let mut bare = engine(0).with_source_alpha(every);
        bare.sense(&mut platform, now)?;
        let (empty, journaled) = bare.maybe_score_sources(&mut platform, every, now);
        journaled?;
        assert!(
            empty.is_some_and(|round| round.scores.is_empty()),
            "premise: an arm-less desk runs a round that scores nothing"
        );
        assert!(
            platform.source_alpha_rounds()?.is_empty(),
            "a round that scored nothing was journaled"
        );
        let mut engine = warm
            .with_connector(scripted_coinbase_arm_on(&subject, now, answers)?)
            .with_source_alpha(every);
        for _ in 0..senses {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let due = DEFAULT_SOURCE_ALPHA_EVERY * senses as u64;
        let (round, journaled) = engine.maybe_score_sources(&mut platform, due, now);
        journaled?;
        let round = round.ok_or_else(|| {
            Error::not_found("with nothing set, no round ran on the default cadence")
        })?;
        assert!(
            round
                .scores
                .iter()
                .any(|score| score.source == "coinbase-spot-ticker" && score.outcome.is_ok()),
            "premise: the connector was scored: {round:?}"
        );
        assert_eq!(
            platform.source_alpha_rounds()?,
            vec![round.record(due, now)],
            "the log does not hold the round the desk scored"
        );
        Ok(())
    }

    /// A restarted deep brain reads the scores back off the log instead of
    /// beginning with none (R12-EVID-8108): a source promoted or retired on
    /// its score had nothing behind it after a restart. Computed scores come
    /// back in order and a refused pair comes back as nothing; a second
    /// restore is refused; a desk with no scores in the log restores zero.
    /// Mutation: make `SourceAlphaDesk::restore` skip the
    /// `if let Ok(alpha)` push — the history stays empty and the first
    /// assertion fails.
    #[test]
    fn a_restarted_deep_brain_rebuilds_the_source_scores_from_the_log() -> Result<()> {
        use crate::source_alpha::DEFAULT_SOURCE_ALPHA_EVERY;
        use qip_data_finder::source_alpha::SourceAlpha;
        use qip_kernel::source_alpha_record::{ScoredSource, SourceAlphaScored};
        let mut platform = platform()?;
        let at = start();
        let scored = |gain: f64| ScoredSource {
            source: "coinbase-spot-ticker".to_string(),
            subject: "BTC-USD".to_string(),
            samples: 16,
            outcome: Ok(SourceAlpha {
                at,
                incremental_gain: gain,
                realised_contribution: 0.25,
            }),
        };
        let refused = ScoredSource {
            source: "coinbase-spot-ticker".to_string(),
            subject: "ETH-USD".to_string(),
            samples: 2,
            outcome: Err("2 aligned sample(s); a score needs 10".to_string()),
        };
        for (cycle, gain) in [(1_u64, 0.5), (2, 0.75)] {
            let round = SourceAlphaScored {
                cycle,
                at: at.saturating_add(Duration::from_mins(cycle as i64)),
                scores: vec![scored(gain), refused.clone()],
                attributed: BTreeMap::new(),
            };
            assert!(platform.journal_source_alpha_round(round)?);
        }
        let mut cold = engine(0).with_source_alpha(DEFAULT_SOURCE_ALPHA_EVERY);
        assert_eq!(
            cold.source_alpha()
                .map_or(usize::MAX, |d| d.history("coinbase-spot-ticker").count()),
            0,
            "premise: a fresh desk holds no score"
        );

        let restored = cold.restore_source_alpha(&platform)?;

        assert_eq!(restored, 2, "the refused pair carries no score");
        let gains: Vec<f64> = cold
            .source_alpha()
            .ok_or_else(|| Error::not_found("desk attached"))?
            .history("coinbase-spot-ticker")
            .map(|alpha| alpha.incremental_gain)
            .collect();
        assert_eq!(gains, vec![0.5, 0.75], "log order");
        assert!(
            cold.restore_source_alpha(&platform).is_err(),
            "restoring onto a desk that holds scores would count each twice"
        );
        let mut bare = engine(0);
        assert_eq!(bare.restore_source_alpha(&platform)?, 0, "no desk attached");
        Ok(())
    }

    /// R12-DATA-2022, R12-DATA-2025 and R12-DATA-1105, through the engine
    /// `main.rs` builds: a connector polled beside the own stream is scored
    /// on its incremental information gain over that stream and on its
    /// realised contribution to the move that followed, and the score is
    /// kept. `incremental_information_gain` and `realised_contribution` had
    /// no caller outside qip-data-finder, so no source this node polled was
    /// ever priced on evidence.
    ///
    /// Mutated by deleting the `desk.observe_source(..)` call in
    /// `EvolutionEngine::sense`: no pair is ever aligned, the round holds no
    /// score and the first assertion fails. Restored.
    #[test]
    fn a_polled_connector_is_scored_against_the_own_stream_and_the_score_is_kept() -> Result<()> {
        use qip_market_ingestion::connector::emulator::RecordedAnswer;
        let mut platform = platform()?;
        let mut warm = engine(0);
        let mut now = start();
        for _ in 0..5 {
            now = now.saturating_add(Duration::from_mins(1));
            warm.sense(&mut platform, now)?;
        }
        let subject = warm
            .history
            .keys()
            .next()
            .map(ObjectId::from_string)
            .ok_or_else(|| Error::not_found("premise: the own stream printed a subject"))?;

        // One answer for the health check, then one distinct print per
        // sense: its own trade id, its own instant, a price that wanders.
        let senses = 16usize;
        let mut answers = vec![RecordedAnswer::json(200, ticker_body(now))];
        let mut level = 64_000.0_f64;
        for index in 0..senses {
            let at = now.saturating_add(Duration::from_mins(index as i64 + 1));
            level += [7.5, -3.25, 11.0, -9.5, 2.75][index % 5] * (1.0 + index as f64 / 10.0);
            answers.push(RecordedAnswer::json(
                200,
                format!(
                    r#"{{"ask":"{a:.2}","bid":"{b:.2}","volume":"9184.4","trade_id":{id},"price":"{p:.2}","size":"0.0018","time":"{t}"}}"#,
                    a = level + 0.5,
                    b = level - 0.5,
                    id = 712_553_481 + index,
                    p = level,
                    t = at.to_rfc3339()
                ),
            ));
        }
        let mut engine = warm
            .with_connector(scripted_coinbase_arm_on(&subject, now, answers)?)
            .with_source_alpha(senses as u64);
        for _ in 0..senses {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        assert!(
            engine
                .maybe_score_sources(&mut platform, senses as u64 - 1, now)
                .0
                .is_none()
        );
        let (round, journaled) = engine.maybe_score_sources(&mut platform, senses as u64, now);
        journaled?;
        let round = round.ok_or_else(|| Error::not_found("no round on the cadence"))?;
        let score = round
            .scores
            .iter()
            .find(|score| score.source == "coinbase-spot-ticker")
            .ok_or_else(|| Error::not_found(format!("the connector was not scored: {round:?}")))?;
        assert_eq!(score.subject, subject.as_str());
        let alpha = score.outcome.clone().map_err(Error::invalid)?;
        assert!(
            (0.0..=1.0).contains(&alpha.incremental_gain)
                && (-1.0..=1.0).contains(&alpha.realised_contribution),
            "{alpha:?}"
        );
        let kept = engine
            .source_alpha()
            .ok_or_else(|| Error::not_found("the desk"))?
            .history("coinbase-spot-ticker")
            .count();
        assert_eq!(kept, 1, "the score was not kept");
        Ok(())
    }

    /// The ECB rates source — its shipped manifest, its schema-valid table,
    /// its real gate — mapped onto `subject` by the stand-in, with the
    /// table's date a day back so the manifest's sixteen-hour publication
    /// delay has passed.
    fn frankfurter_arm(subject: &ObjectId, at: Timestamp) -> Result<ConnectorArm> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::FrankfurterRatesConnector;
        let mut manifest = FrankfurterRatesConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = SubjectStandIn {
            manifest: manifest.clone(),
            subject: subject.clone(),
            at: at.saturating_sub(Duration::from_days(1)),
        };
        ConnectorArm::over_transport(
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::serving(
                manifest.endpoint.path.clone(),
                r#"{"amount":1.0,"base":"EUR","date":"2026-08-26","rates":{"USD":1.1622}}"#,
            )),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )
    }

    /// Rule 31's gate opens for two *live* admitted connectors over one
    /// subject, and not for one. The engine's own stream is the synthetic
    /// exchange — generated, a vendor for nothing — and two catalogued
    /// connectors are polled beside it through the real gate and the real
    /// runtime over scripted transports: the Coinbase ticker mapped to the
    /// subject the search will pick, and the ECB rates source mapped there
    /// by a stand-in. Each fetch is digested where its bytes existed and
    /// referenced on the platform's ledger under a live admission, so the
    /// next search round counts two vendors and is not held back. One arm
    /// alone is one vendor, held back. Replays, however headed, never do
    /// (`replays_under_two_vendors_admissions_back_no_vendor_and_never_lift_the_hold`).
    ///
    /// Mutated by making `ConnectorArm::poll` pass a hook that accepts
    /// without calling `Platform::reference_fetch` — confirmed the ledger
    /// then holds nothing, the round is held back and this fails, then
    /// restored.
    #[test]
    fn two_live_admitted_connectors_over_one_subject_lift_the_hold_and_one_does_not() -> Result<()>
    {
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 60) * 2;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        // The subject the search will pick: the deepest, exactly as `turn`
        // picks it.
        let subject = engine
            .history
            .iter()
            .filter_map(|(subject, bars)| depth(bars).map(|depth| (subject, depth)))
            .max_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(subject, _)| ObjectId::from_string(subject))
            .ok_or_else(|| Error::not_found("a subject with history"))?;
        assert!(
            platform.sources_backing(subject.as_str()).is_empty(),
            "premise: nothing backs the subject before a connector is polled"
        );

        // Two arms, two vendors, one subject; a minute of polling references
        // both fetches.
        let mut engine = engine
            .with_connector(coinbase_arm(&subject, now)?)
            .with_connector(frankfurter_arm(&subject, now)?);
        now = now.saturating_add(Duration::from_mins(1));
        let observed = engine.sense(&mut platform, now)?;
        assert!(observed > 0, "premise: the arms delivered");
        let backing = platform.sources_backing(subject.as_str());
        assert_eq!(
            backing.get("coinbase-spot-ticker"),
            Some(&SourceOrigin::CatalogueAdmitted),
            "the Coinbase fetch was not referenced under a live admission: {backing:?}"
        );
        assert_eq!(
            backing.get("frankfurter-ecb-reference-rates"),
            Some(&SourceOrigin::CatalogueAdmitted),
            "the ECB fetch was not referenced under a live admission: {backing:?}"
        );
        assert!(
            platform
                .reference_ledger()
                .sources_backing(subject.as_str())
                .keys()
                .all(|source| !source.starts_with("replay://")),
            "a live fetch was referenced under a replay locator"
        );

        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a search round on a cadence of every cycle"))?;
        assert_eq!(
            summary.subject,
            subject.as_str(),
            "premise: the search picked the subject"
        );
        assert!(
            summary.registered >= 1,
            "nothing was registered, so nothing could be held or promoted: {summary:?}"
        );
        let verdict = summary
            .concentration
            .as_ref()
            .ok_or_else(|| Error::not_found("a concentration verdict"))?;
        assert!(
            verdict.is_sufficient(),
            "two live admitted vendors were read as insufficient: {}",
            verdict.describe()
        );
        assert_eq!(verdict.viable_sources(), 2);
        assert_eq!(
            verdict.generated(),
            1,
            "the own stream is a generated one and is reported as excluded"
        );
        assert_eq!(summary.held_back, 0, "{summary:?}");

        // One arm alone: one vendor, held back.
        let mut alone = self::platform()?;
        let mut only = self::engine(1);
        let mut now = start();
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            only.sense(&mut alone, now)?;
        }
        let mut only = only.with_connector(coinbase_arm(&subject, now)?);
        now = now.saturating_add(Duration::from_mins(1));
        only.sense(&mut alone, now)?;
        let held = only
            .maybe_turn(&mut alone, 1, now)?
            .ok_or_else(|| Error::not_found("a search round"))?;
        assert!(held.registered >= 1, "{held:?}");
        let verdict = held
            .concentration
            .as_ref()
            .ok_or_else(|| Error::not_found("a concentration verdict"))?;
        assert!(!verdict.is_sufficient(), "{}", verdict.describe());
        assert_eq!(verdict.viable_sources(), 1);
        assert_eq!(held.held_back, held.registered, "{held:?}");
        Ok(())
    }

    /// A connector arm whose licence lapses withdraws its source from the
    /// platform and refuses the poll, which stops the node as it stops the
    /// fast brain: an empty batch and a source this platform is no longer
    /// licensed to read must not be indistinguishable downstream. The
    /// catalogue is this test's, with an expiry the shipped one never
    /// carries.
    ///
    /// Mutated by deleting `platform.withdraw_source(...)` in
    /// `ConnectorArm::poll`'s refusal arm — confirmed the platform then
    /// still holds the admission after the lapse and this fails, then
    /// restored.
    #[test]
    fn a_connector_arm_whose_licence_lapses_withdraws_its_source_and_refuses_the_poll() -> Result<()>
    {
        use qip_contracts::governance::Usage;
        use qip_data_finder::admission::CatalogueEntry;
        use qip_data_finder::legal::{LicensingPosture, SourceLicense};
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        let subject = ObjectId::from_string("OBJ0000000000000000BTCUSD");
        let opened = start();
        let expiry = opened.saturating_add(Duration::from_days(1));
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            subject.clone(),
            CoinbaseTickerConnector::VENUE,
        )?;
        let body = format!(
            r#"{{"ask":"1","bid":"1","volume":"1","trade_id":1,"price":"1","size":"1","time":"{}"}}"#,
            opened.to_rfc3339()
        );
        let mut arm = ConnectorArm::over_transport_admitted_by(
            &[CatalogueEntry {
                source_id: "coinbase-spot-ticker",
                expected_class: manifest.licensing,
                posture: LicensingPosture::declared(
                    SourceLicense::new("terms-with-an-end-date", [Usage::Derive, Usage::Trade])?
                        .expiring_at(expiry),
                ),
            }],
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::serving(
                manifest.endpoint.path.clone(),
                body,
            )),
            &RegistrationRegistry::shipped(),
            7,
            opened,
        )?;
        let mut platform = platform()?;

        let granted_at = opened.saturating_add(Duration::from_hours(1));
        let records = arm.poll(&mut platform, granted_at)?;
        assert_eq!(
            records.len(),
            1,
            "premise: while the licence runs, the arm delivers"
        );
        assert!(
            platform.admitted_source("coinbase-spot-ticker").is_some(),
            "premise: the poll admitted the source to the platform"
        );
        assert!(
            platform
                .sources_backing(subject.as_str())
                .contains_key("coinbase-spot-ticker"),
            "premise: the fetch was referenced"
        );

        let refusal = arm
            .poll(&mut platform, expiry)
            .expect_err("an expired licence kept the arm polling");
        assert!(
            refusal.message().contains("expired"),
            "the refusal is not the gate's: {refusal}"
        );
        assert!(
            platform.admitted_source("coinbase-spot-ticker").is_none(),
            "the licence lapsed and the platform still holds the admission"
        );
        assert!(
            !platform
                .sources_backing(subject.as_str())
                .contains_key("coinbase-spot-ticker"),
            "a lapsed licence still backs the subject"
        );
        Ok(())
    }

    /// Provenance is the adapter's answer, not an inference from the
    /// configuration: a replay-backed engine reports `Replayed` whether or
    /// not a standing admission is attached, and the synthetic exchange
    /// reports `Live`. Until 2026-09-12 the engine read `Replayed` off the
    /// presence of an admission, so an undeclared replay read as live and
    /// nothing at this level pinned the answer — both engine-level replay
    /// tests fed ticks, so no window ever reached `assemble` as replayed.
    ///
    /// Mutated by making `EvolutionEngine::provenance` return `Live`
    /// unconditionally — confirmed both replay halves then fail, then
    /// restored.
    #[test]
    fn a_replay_backed_engine_reports_replayed_provenance_with_and_without_an_admission()
    -> Result<()> {
        use qip_market_ingestion::replay::ReplayAdapter;
        let ticks = recorded_ticks(4)?;
        assert!(!ticks.is_empty(), "premise: the exchange ticked");

        // No admission attached: an undeclared replay.
        let undeclared = EvolutionEngine::new(
            EvolutionConfig::default(),
            Box::new(ReplayAdapter::from_records("replay", ticks.clone())),
            CardProvenance::Replayed,
            7,
            recorded_universe()?,
        )?;
        assert!(undeclared.admission.is_none(), "premise: no admission");
        assert_eq!(
            undeclared.provenance(),
            StreamProvenance::Replayed,
            "a replay with no admission is still a recording"
        );

        // The same file under a connector's admission.
        let admitted = engine_over_replay_admitted_by_the_catalogue("coinbase-spot-ticker", ticks)?;
        assert!(
            admitted.admission.is_some(),
            "premise: an admission is attached"
        );
        assert_eq!(admitted.provenance(), StreamProvenance::Replayed);

        // And the other side, or the two assertions above would hold of
        // every engine.
        assert_eq!(
            engine(1).provenance(),
            StreamProvenance::Live,
            "the synthetic exchange produces its bytes in this process"
        );
        Ok(())
    }

    /// An arm whose poll refuses does not lose what an earlier arm already
    /// delivered in the same pass. The first arm — the ECB source mapped
    /// onto the subject by the stand-in — polls, references, journals and
    /// commits; the second arm's licence has lapsed and its poll refuses,
    /// which stops the pass with an error as it should. The first arm's
    /// records must already be in the platform: until 2026-09-12 `sense`
    /// collected every arm's records into one batch and observed it at the
    /// end, so the `?` on the second arm exited before `Platform::observe`
    /// and the first arm's batch — cursor committed past it — was neither
    /// delivered nor re-fetchable. The same loss the bridge closes inside
    /// one poll, one seam up.
    ///
    /// The proof is the feature store: the subject is not in the synthetic
    /// universe, so the only `close` it can hold is the stand-in's print.
    /// Mutated by restoring the accumulate-then-observe body of `sense` —
    /// confirmed the subject then holds no `close` after the refused pass
    /// and this fails, then restored.
    #[test]
    fn an_arm_that_refuses_does_not_lose_the_records_an_earlier_arm_delivered() -> Result<()> {
        use qip_contracts::governance::Usage;
        use qip_data_finder::admission::CatalogueEntry;
        use qip_data_finder::legal::{LicensingPosture, SourceLicense};
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        let subject = ObjectId::from_string("OBJ0000000000000000BTCUSD");
        let opened = start();
        let expiry = opened.saturating_add(Duration::from_days(1));

        // The second arm: the Coinbase ticker under a licence that ends at
        // `expiry`, so a pass at `expiry` is refused at its gate before any
        // socket.
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let connector = CoinbaseTickerConnector::new(
            manifest.clone(),
            "BTC-USD",
            subject.clone(),
            CoinbaseTickerConnector::VENUE,
        )?;
        let body = format!(
            r#"{{"ask":"1","bid":"1","volume":"1","trade_id":1,"price":"1","size":"1","time":"{}"}}"#,
            opened.to_rfc3339()
        );
        let lapsing = ConnectorArm::over_transport_admitted_by(
            &[CatalogueEntry {
                source_id: "coinbase-spot-ticker",
                expected_class: manifest.licensing,
                posture: LicensingPosture::declared(
                    SourceLicense::new("terms-with-an-end-date", [Usage::Derive, Usage::Trade])?
                        .expiring_at(expiry),
                ),
            }],
            Box::new(connector),
            manifest.clone(),
            Box::new(SourceEmulator::serving(
                manifest.endpoint.path.clone(),
                body,
            )),
            &RegistrationRegistry::shipped(),
            7,
            opened,
        )?;

        let mut platform = platform()?;
        let mut engine = engine(1)
            .with_connector(frankfurter_arm(&subject, opened)?)
            .with_connector(lapsing);
        assert!(
            platform
                .world()
                .features()
                .current("close", subject.as_str(), expiry)
                .is_none(),
            "premise: the subject is outside the synthetic universe and holds nothing yet"
        );

        let refusal = engine
            .sense(&mut platform, expiry)
            .expect_err("a pass with a lapsed arm completed");
        assert!(
            refusal.message().contains("expired"),
            "the refusal is not the second arm's gate: {refusal}"
        );
        assert!(
            platform
                .sources_backing(subject.as_str())
                .contains_key("frankfurter-ecb-reference-rates"),
            "premise: the first arm's fetch was referenced before the second refused"
        );
        let close = platform
            .world()
            .features()
            .current("close", subject.as_str(), expiry)
            .map(|value| value.value)
            .ok_or_else(|| {
                Error::not_found(
                    "the first arm's print never reached the platform: its records were lost \
                     behind the second arm's refusal",
                )
            })?;
        assert!(
            (close - 100.0).abs() < f64::EPSILON,
            "the stand-in prints 100, not {close}"
        );
        Ok(())
    }

    #[test]
    fn a_search_never_runs_on_less_history_than_its_gate_will_accept() {
        // The defect: the engine searched from about 188 bars, which holds out
        // 47 against the holdout gate's minimum of 250, so every round before
        // roughly a thousand bars registered candidates the gate could not
        // admit whatever they contained. That was not merely wasted work —
        // each one is charged to the family's cumulative trial count, and the
        // count deflates the Sharpe every later candidate is judged against.
        // The futile rounds were raising the bar for the rounds that could
        // have succeeded.
        let policy = qip_lifecycle::gates::HoldoutPolicy::default();
        let fraction = EvolutionConfig::default().holdout_fraction;
        let minimum = EvolutionConfig::default().minimum_bars;
        let held_out = (minimum as f64 * fraction).floor() as usize;
        assert!(
            held_out >= policy.minimum_observations,
            "a search may start at {minimum} bars, which holds out {held_out} against the \
             gate's minimum of {}; every candidate from such a round is refused on sample \
             adequacy alone and still charged as a trial",
            policy.minimum_observations
        );
        // Derived, not written down twice: raising the gate's minimum must
        // raise this with it, so the premise is that the helper tracks the
        // policy rather than that some constant happens to be large enough.
        assert!(
            minimum_bars_for_the_holdout_gate(fraction) >= minimum_bars_for_the_holdout_gate(0.5),
            "a smaller holdout fraction needs more bars, not fewer; the derivation is inverted"
        );
    }

    #[test]
    fn the_folds_a_round_reports_are_the_ones_the_gate_rebuilds() -> Result<()> {
        // The evaluation used to build its folds by hand and count the purge
        // itself, and its arithmetic disagreed with `PurgedSplit` — it charged
        // a fold's trailing label horizon as purged on top of the leading
        // purge, reporting four where the splitter found two. The gate
        // rebuilds the folds from the run's own description and compares, so
        // every candidate was refused on `purging_and_embargo_applied`
        // regardless of merit. The gate was right; there were two
        // implementations of one split.
        //
        // This asserts the outcome an operator would see: whatever the gate
        // decides about a candidate's *performance*, it no longer decides
        // against it because the folds cannot be rebuilt.
        let mut platform = platform()?;
        let mut engine = engine(1);
        let mut now = start();
        let minutes = (engine.config.minimum_bars as i64 + 60) * 2;
        for _ in 0..minutes {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        // Two admitted vendors, so the concentration rule lets the gate speak
        // at all — see `every_candidate_the_round_registers_is_put_in_front_of_the_holdout_gate`.
        for subject in engine.history.keys().cloned().collect::<Vec<_>>() {
            back_with_two_admitted_sources(&mut platform, &subject, now)?;
        }
        let summary = engine
            .maybe_turn(&mut platform, 1, now)?
            .ok_or_else(|| Error::not_found("a round on a cadence of every cycle"))?;
        assert!(
            summary.registered >= 1,
            "nothing was registered, so no candidate reached the gate: {summary:?}"
        );
        // Premise: the gate did speak. Without a refusal to read, a test that
        // looks for a phrase in the refusals passes over an empty list.
        assert!(
            !summary.gate_refusals.is_empty() || summary.promoted > 0,
            "the gate neither admitted nor refused anything: {summary:?}"
        );
        for refusal in &summary.gate_refusals {
            assert!(
                !refusal.contains("purging_and_embargo_applied"),
                "a candidate was refused because its folds could not be rebuilt from its own \
                 description: {refusal}"
            );
            assert!(
                !refusal.contains("holdout_sample_adequate"),
                "a candidate was refused for too small a sample, which means the search ran \
                 before it had the history its gate requires: {refusal}"
            );
        }
        Ok(())
    }

    /// A default platform over one listed name, with the kernel's founding
    /// tape observed — noise with a jump two thirds of the way in — so REASON
    /// forms a hypothesis on the first cycle.
    fn platform_with_a_formed_hypothesis() -> Result<(Platform, String)> {
        use qip_financial::asset_class::{InstrumentType, Sector};
        use qip_financial::object::FinancialObject;
        use qip_financial::quality::Provenance;

        let config = PlatformConfig::default();
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut universe = Universe::new();
        universe.insert(
            FinancialObject::builder(
                qip_core::ObjectId::from_string("obj-AAA"),
                "AAA",
                InstrumentType::CommonStock,
                qip_financial::costs::LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(Decimal::from_int(100))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())?,
        )?;
        let mut platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            universe,
            LimitSet::conservative_default(),
        )?;
        // The book trades in the tests that use this fixture, so it first
        // holds the two returns the shipped tail limits need: three real
        // cycles, each recording the book's own equity (R12-RISK-4095, owner
        // decision 33.286). They run before the tape is observed, so no
        // hypothesis exists yet for them to act on, and the cycle below is
        // still the one that forms it.
        for _ in 0..3 {
            platform.run_cycle(start());
        }
        let mut price = 100.0_f64;
        let tape: Vec<SensedRecord> = (0..120_usize)
            .map(|i| {
                let noise = ((i as f64 * 0.754_877_666_2) % 1.0 - 0.5) * 0.008;
                let jump = if i == 80 { 0.09 } else { 0.0 };
                let open = price;
                price *= 1.0 + noise + jump;
                daily_bar(
                    start().saturating_sub(Duration::from_days((120 - i) as i64)),
                    open,
                    price,
                )
            })
            .collect::<Result<_>>()?;
        platform.observe(tape);
        let first = platform.run_cycle(start());
        let hypothesis = platform
            .model_tournament()
            .open_questions()
            .next()
            .and_then(|question| question.spec().id.strip_prefix("q-").map(str::to_string))
            .ok_or_else(|| {
                Error::not_found(format!(
                    "premise: the first cycle formed no hypothesis:\n{}",
                    first.summarise()
                ))
            })?;
        Ok((platform, hypothesis))
    }

    fn daily_bar(at: Timestamp, open: f64, close: f64) -> Result<SensedRecord> {
        let price = |value: f64| {
            Decimal::from_f64(value).ok_or_else(|| Error::numeric("a fixture price is not finite"))
        };
        Ok(SensedRecord::Bar(Box::new(Bar {
            object_id: qip_core::ObjectId::from_string("obj-AAA"),
            venue: "XNYS".to_string(),
            interval: qip_market::bar::Interval::Day,
            open_time: at,
            open: price(open)?,
            high: price(open.max(close) * 1.002)?,
            low: price(open.min(close) * 0.998)?,
            close: price(close)?,
            volume: Decimal::from_int(1_000_000),
            trade_count: 5_000,
            vwap: Decimal::from_f64((open + close) / 2.0),
            quality: Default::default(),
        })))
    }

    /// One decision that consumed the hypothesis's evidence, marked to
    /// `marked` afterwards and attributed by LEARN, then one scoring round on
    /// a deep brain with **no connector arm**. Returns the rounds the log
    /// holds, the sources the decision's evidence named and the position's
    /// attributed P&L.
    fn rounds_after_a_decision_marked_to(
        marked: f64,
    ) -> Result<(
        Vec<qip_kernel::source_alpha_record::SourceAlphaScored>,
        Vec<String>,
        Decimal,
    )> {
        use qip_learning_engine::keyed_attribution::{Dimension, UNATTRIBUTED};

        let (mut platform, hypothesis) = platform_with_a_formed_hypothesis()?;
        let mut engine =
            engine(0).with_source_alpha(crate::source_alpha::DEFAULT_SOURCE_ALPHA_EVERY);
        assert!(
            engine.connectors.is_empty(),
            "premise: this deep brain polls no connector arm"
        );

        // Before any decision used a source: the round scores nothing and
        // the log takes nothing.
        let (round, journaled) = engine.maybe_score_sources(&mut platform, 1, start());
        journaled?;
        assert!(
            round.is_some_and(|round| round.scores.is_empty() && round.attributed.is_empty()),
            "premise: a round ran and held nothing"
        );
        assert!(
            platform.source_alpha_rounds()?.is_empty(),
            "a source no decision used was journaled"
        );

        let order = platform.order_from(
            qip_core::ObjectId::from_string("obj-AAA"),
            qip_execution_engine::order::Side::Buy,
            Decimal::from_int(10),
            Decimal::from_int(100),
            "prop-formed",
            vec![hypothesis],
            start(),
        );
        let order_id = order.order_id.to_string();
        platform.submit_order(order, start())?;
        platform.observe(
            (1..=3)
                .map(|day| {
                    daily_bar(
                        start().saturating_add(Duration::from_days(day)),
                        marked,
                        marked,
                    )
                })
                .collect::<Result<Vec<_>>>()?,
        );
        let later = start().saturating_add(Duration::from_days(5));
        platform.run_cycle(later);

        let pass = platform
            .last_attribution()
            .ok_or_else(|| Error::not_found("premise: LEARN attributed nothing"))?;
        let position = pass
            .keyed
            .positions
            .iter()
            .find(|position| position.object_id == order_id)
            .ok_or_else(|| Error::not_found("premise: the fill was not attributed"))?;
        let sources: Vec<String> = position
            .keys
            .values(Dimension::EvidenceSource)
            .into_iter()
            .map(str::to_string)
            .collect();
        assert!(
            !sources.is_empty() && sources.iter().all(|source| source != UNATTRIBUTED),
            "premise: the decision's evidence names its sources: {sources:?}"
        );
        let total = position.total;

        let (round, journaled) = engine.maybe_score_sources(&mut platform, 2, later);
        journaled?;
        assert!(
            round.is_some_and(|round| round.scores.is_empty()),
            "premise: no connector pair was scored"
        );
        // The same figures a cycle later are not written again.
        let (_, journaled) = engine.maybe_score_sources(
            &mut platform,
            3,
            later.saturating_add(Duration::from_mins(1)),
        );
        journaled?;
        Ok((platform.source_alpha_rounds()?, sources, total))
    }

    /// R12-DATA-2025: a source is scored on what the decisions that used it
    /// earned, and the score reaches the log on a deep brain with no
    /// connector arm — which is every committed environment. The desk
    /// computed the figure each cycle and the journal gate asked only
    /// whether a connector pair had been scored, so it was dropped; and the
    /// record had no field for it even when a pair was. Here one decision
    /// cites a hypothesis REASON formed; marked up, every source its
    /// evidence named is journaled with a positive figure whose shares sum
    /// to the position's P&L exactly; marked down, the same sources are
    /// journaled negative. A source no decision used is in no record, and
    /// unchanged figures are journaled once, not once a cycle.
    ///
    /// Mutations: restore the scores-only gate in `maybe_score_sources`
    /// (`due` filters on `!round.scores.is_empty()` alone) — no round is
    /// journaled and the count assertion fails; drop `attributed` from
    /// `SourceAlphaRound::record` — the journaled round names no source;
    /// have `attribution_unjournaled` ignore the figures last journaled —
    /// two rounds are written.
    #[test]
    fn a_source_a_decision_used_is_journaled_with_what_that_decision_earned_on_a_node_with_no_connector()
    -> Result<()> {
        let (won, won_sources, won_total) = rounds_after_a_decision_marked_to(110.0)?;
        let (lost, lost_sources, lost_total) = rounds_after_a_decision_marked_to(90.0)?;
        assert!(
            won_total.is_positive() && lost_total.is_negative(),
            "premise: one decision made money ({won_total}) and one lost it ({lost_total})"
        );
        assert_eq!(won_sources, lost_sources, "premise: the same sources");

        for (rounds, sources, total) in [
            (&won, &won_sources, won_total),
            (&lost, &lost_sources, lost_total),
        ] {
            assert_eq!(
                rounds.len(),
                1,
                "one round per change in the attributed figures: {rounds:?}"
            );
            let attributed = &rounds[0].attributed;
            assert_eq!(
                attributed.keys().collect::<Vec<_>>(),
                sources.iter().collect::<Vec<_>>(),
                "exactly the sources the decision consumed"
            );
            let mut sum = Decimal::ZERO;
            for source in sources {
                let figure = attributed[source];
                assert_eq!(figure.positions, 1, "{source}");
                assert_eq!(
                    figure.pnl.is_positive(),
                    total.is_positive(),
                    "{source} is scored {} on a decision that earned {total}",
                    figure.pnl
                );
                assert!(!figure.pnl.is_zero(), "{source} was credited nothing");
                sum += figure.pnl;
            }
            assert_eq!(sum, total, "the shares close to the decision's P&L");
        }
        Ok(())
    }

    #[test]
    fn a_disabled_engine_never_turns_and_a_cadence_skips_off_cycles() -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine(0);
        let mut now = start();
        for _ in 0..8 {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        assert!(engine.maybe_turn(&mut platform, 4, now)?.is_none());

        let mut engine = engine_with_every(3);
        assert!(engine.maybe_turn(&mut platform, 1, now)?.is_none());
        assert!(engine.maybe_turn(&mut platform, 2, now)?.is_none());
        Ok(())
    }

    fn engine_with_every(every: u64) -> EvolutionEngine {
        engine(every)
    }

    /// A vendor's print reaches the world model's evidence fabric through the
    /// node's own poll (R12-EVID-2031, 2039). The audit's finding was that
    /// `drain_evidence` had no caller, so the fabric the poisoning detector
    /// reads was empty in every binary; the premise below is that finding.
    ///
    /// Mutated by deleting the `platform.absorb_evidence(..)` line in
    /// `ConnectorArm::poll` — `evidence_held` stays 0 and the arm's
    /// `last_evidence` reports nothing admitted, so both assertions fail.
    #[test]
    fn a_connector_poll_forwards_its_checked_evidence_into_the_world_fabric() -> Result<()> {
        let mut platform = platform()?;
        assert_eq!(
            platform.evidence_held(),
            0,
            "premise: the world fabric holds nothing before a connector is polled"
        );
        let subject = ObjectId::from_string("BTC-USD");
        let now = start().saturating_add(Duration::from_mins(1));
        let mut engine = engine(1).with_connector(coinbase_arm(&subject, now)?);

        engine.sense(&mut platform, now)?;

        assert!(
            platform.evidence_held() >= 1,
            "the poll's evidence never reached the world fabric"
        );
        let arm = engine
            .connectors()
            .first()
            .ok_or_else(|| Error::not_found("the arm"))?;
        assert!(
            arm.last_evidence().admitted >= 1,
            "{:?}",
            arm.last_evidence()
        );
        Ok(())
    }

    /// Counts the requests a source would have seen.
    #[derive(Debug)]
    struct Counted {
        source: qip_market_ingestion::connector::emulator::SourceEmulator,
        requests: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl qip_market_ingestion::connector::transport::SourceTransport for Counted {
        fn describe(&self) -> String {
            self.source.describe()
        }

        fn request(
            &mut self,
            request: &qip_market_ingestion::connector::transport::SourceRequest,
            at: Timestamp,
        ) -> Result<qip_market_ingestion::connector::transport::SourceResponse> {
            self.requests
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.source.request(request, at)
        }
    }

    /// The refusal has to come before the request: a publisher who opted out
    /// and still sees this platform in their access log has not been removed.
    #[test]
    fn an_opted_out_source_is_refused_before_any_request_is_sent() -> Result<()> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_kernel::evidence_removal::{RemovalKind, RemovalRequest};
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::CoinbaseTickerConnector;
        let now = start().saturating_add(Duration::from_mins(1));
        let mut manifest = CoinbaseTickerConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = || requests.load(std::sync::atomic::Ordering::SeqCst);
        let body = format!(
            r#"{{"ask":"64231.55","bid":"64230.11","volume":"9184.4","trade_id":712553481,"price":"64230.99","size":"0.0018","time":"{}"}}"#,
            now.to_rfc3339()
        );
        let mut arm = ConnectorArm::over_transport(
            Box::new(CoinbaseTickerConnector::new(
                manifest.clone(),
                "BTC-USD",
                ObjectId::from_string("BTC-USD"),
                CoinbaseTickerConnector::VENUE,
            )?),
            manifest.clone(),
            Box::new(Counted {
                source: SourceEmulator::serving(manifest.endpoint.path.clone(), body),
                requests: requests.clone(),
            }),
            &RegistrationRegistry::shipped(),
            7,
            now,
        )?;
        let mut platform = platform()?;
        let opened = seen();
        arm.poll(&mut platform, now)?;
        let polled = seen();
        assert!(polled > opened, "premise: a poll reaches the source");

        platform.remove_source_evidence(
            RemovalRequest {
                id: "r1".to_string(),
                kind: RemovalKind::OptOut,
                source_id: manifest.source_id,
                reason: "The publisher asked not to be used.".to_string(),
                operator: "research-desk".to_string(),
                received_at: start(),
            },
            now,
        )?;
        assert_eq!(platform.evidence_held(), 0);
        let later = now.saturating_add(Duration::from_mins(5));
        assert!(arm.poll(&mut platform, later).is_err());
        assert!(arm.refetch(&mut platform, 1, later).is_err());
        assert_eq!(seen(), polled, "the source was contacted after opting out");
        Ok(())
    }

    /// The station-observations arm over its recorded fixture: a document-
    /// sized GeoJSON body, the shape knowledge packs exist for.
    fn nws_arm(at: Timestamp) -> Result<ConnectorArm> {
        use qip_data_finder::registration::RegistrationRegistry;
        use qip_market_ingestion::connector::emulator::SourceEmulator;
        use qip_market_ingestion::connectors::NwsStationObservationsConnector;
        use qip_market_ingestion::connectors::nws_station_observations::FIXTURE;
        let mut manifest = NwsStationObservationsConnector::shipped_manifest()?;
        manifest.endpoint.base_url = Some("http://127.0.0.1:1".to_string());
        ConnectorArm::over_transport(
            Box::new(NwsStationObservationsConnector::new(manifest.clone())?),
            manifest,
            Box::new(SourceEmulator::from_json(FIXTURE)?),
            &RegistrationRegistry::shipped(),
            7,
            at,
        )
    }

    /// R12-DATA-1041 and the knowledge-delta half of R12-DATA-2012: the pack
    /// a poll derives from what it changed in the fabric reaches a durable
    /// store through the node's own arm, smaller than the body it came from,
    /// and decodes as a world-model delta rather than any of the source's
    /// text. Before this the pack was built and measured on every poll and
    /// dropped with the report, so the durable knowledge layer held nothing
    /// in any binary.
    ///
    /// A ticker's pack is *larger* than its 143-byte body (248 bytes on the
    /// Coinbase fixture), and the store refuses it and counts the refusal:
    /// a "knowledge" record bigger than the print it describes is not the
    /// compact layer the requirement asks for, and ticks are kept by the
    /// tick lake (Tier T), not here. The second half asserts that refusal.
    ///
    /// Mutated by deleting the `self.persist_packs()` call in
    /// `ConnectorArm::poll`: the store stays empty and `written` reads 0, so
    /// the first assertion fails.
    #[test]
    fn a_connector_polls_knowledge_pack_reaches_the_store_smaller_than_its_source() -> Result<()> {
        use qip_contracts::knowledge_pack::{KnowledgePack, PackBody};
        use qip_storage::{BlobStore, MemoryBlobStore};
        // 2026-09-19T05:55:00Z: eleven of the recording's twelve
        // observations have cleared the manifest's dissemination delay.
        let horizon = Timestamp::from_secs(1_789_797_300);
        let store = std::sync::Arc::new(MemoryBlobStore::new());
        let mut arm = nws_arm(horizon)?.with_knowledge_packs(store.clone());
        let mut platform = platform()?;
        let released = arm.poll(&mut platform, horizon)?;
        assert!(!released.is_empty(), "premise: the arm released readings");

        let stats = arm.knowledge_packs().clone();
        let keys = store.list("nws-station-observations/")?;
        assert_eq!(stats.written, 1, "{stats:?}");
        assert_eq!(keys.len(), 1, "{keys:?}");
        assert_eq!((stats.failures, stats.refused_not_smaller), (0, 0));
        assert!(
            stats.pack_bytes > 0 && stats.pack_bytes < stats.source_bytes,
            "the kept layer is not smaller than its source: {stats:?}"
        );
        let bytes = store
            .get(&keys[0])?
            .ok_or_else(|| Error::not_found("the written pack"))?;
        assert_eq!(bytes.len() as u64, stats.pack_bytes);
        let pack = KnowledgePack::decode(&bytes)?;
        assert!(
            matches!(
                pack.body,
                PackBody::WorldModelDelta { from_version, to_version, .. }
                    if to_version > from_version
            ),
            "{pack:?}"
        );
        assert!(
            !String::from_utf8_lossy(&bytes).contains("geojson"),
            "the source's document was copied into the pack"
        );

        // A ticker's pack outweighs its print: refused, counted, not kept.
        let subject = ObjectId::from_string("BTC-USD");
        let now = start().saturating_add(Duration::from_mins(1));
        let ticks = std::sync::Arc::new(MemoryBlobStore::new());
        let mut ticker = coinbase_arm(&subject, now)?.with_knowledge_packs(ticks.clone());
        let mut platform = self::platform()?;
        ticker.poll(&mut platform, now)?;
        assert_eq!(ticker.knowledge_packs().refused_not_smaller, 1);
        assert_eq!(ticker.knowledge_packs().written, 0);
        assert!(ticks.list("")?.is_empty());
        Ok(())
    }

    /// A released print is sealed into the tick lake at shutdown when the
    /// operator has granted its licensing class a retention right, and the
    /// lake receives nothing when no right was granted — the second half is
    /// what distinguishes a policy from a writer that keeps everything.
    ///
    /// Mutated by deleting the `flush_tick_lake` call from
    /// `ConnectorArm::shutdown` — the batch of 512 is never reached by one
    /// print, nothing is sealed, and the first assertion fails.
    #[test]
    fn an_arm_with_a_tick_lake_seals_what_it_released_only_under_a_granted_right() -> Result<()> {
        use crate::connectors::TickLakeSettings;
        use qip_storage::{BlobStore, MemoryBlobStore};
        let subject = ObjectId::from_string("BTC-USD");
        let now = start().saturating_add(Duration::from_mins(1));
        let entitlement = format!(
            "{:?}",
            qip_market_ingestion::connectors::CoinbaseTickerConnector::shipped_manifest()?
                .licensing
        )
        .to_ascii_lowercase();

        let sealed = |granted: &str| -> Result<usize> {
            let lookup = |name: &str| {
                (name == crate::connectors::TICK_LAKE_RETENTION_VARIABLE)
                    .then(|| format!("{granted}=canonical"))
            };
            let settings = TickLakeSettings::from_lookup(&lookup)?
                .ok_or_else(|| Error::not_found("settings"))?;
            let store = std::sync::Arc::new(MemoryBlobStore::new());
            let mut platform = platform()?;
            let mut arm =
                coinbase_arm(&subject, now)?.with_tick_lake(settings.writer(store.clone())?);
            let delivered = arm.poll(&mut platform, now)?;
            assert!(!delivered.is_empty(), "premise: the arm released a print");
            arm.shutdown(now)?;
            Ok(store.list("")?.len())
        };

        assert!(
            sealed(&entitlement)? >= 1,
            "a granted class sealed nothing into the lake"
        );
        let other = if entitlement == "restricted" {
            "public"
        } else {
            "restricted"
        };
        assert_eq!(
            sealed(other)?,
            0,
            "a class with no granted right was kept anyway"
        );
        Ok(())
    }
    /// R12-MODEL-4005: the deep brain's default cycle evaluates each
    /// distilled student against the teacher's measured holdout error and
    /// journals the gap and verdict on the Learn group of the log.
    ///
    /// Mutation: delete the `platform.journal_distillation_evaluation` call
    /// in `maybe_learn` — no record is read back and the record assertions
    /// fail.
    #[test]
    fn a_default_cycle_learning_round_journals_the_students_teacher_error_evaluation() -> Result<()>
    {
        let mut platform = platform()?;
        let mut engine = engine_with(EvolutionConfig::default());
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut found = None;
        for cycle in 1..=24u64 {
            if let Some(round) = engine.maybe_learn(&mut platform, cycle, now)?
                && round.distillation.is_some()
            {
                found = Some(round);
                break;
            }
            for _ in 0..30 {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
        }
        let round =
            found.ok_or_else(|| Error::not_found("a learning round that distilled a student"))?;
        let distillation = round
            .distillation
            .as_ref()
            .ok_or_else(|| Error::not_found("the round's student"))?;
        let evaluation = round
            .distillation_evaluation
            .as_ref()
            .ok_or_else(|| Error::not_found("the round's distillation evaluation"))?;
        assert!(
            evaluation.maximum_mean_gap.is_finite(),
            "the mean-gap bar is infinite: {evaluation:?}"
        );
        assert_eq!(
            evaluation.maximum_mean_gap.to_bits(),
            evaluation.teacher_mean_absolute_error.to_bits(),
            "the bar recorded for the student is not the teacher's holdout error"
        );
        let records = platform.distillation_evaluations()?;
        let record = records
            .last()
            .ok_or_else(|| Error::not_found("a journalled distillation evaluation"))?;
        assert_eq!(record.at, now);
        assert_eq!(record.reference, distillation.teacher_reference());
        assert_eq!(record.student, distillation.student().digest());
        assert_eq!(record.form, distillation.form().as_str());
        assert_eq!(record.probe_dataset, distillation.probe_dataset());
        assert_eq!(record.probe_samples, distillation.fidelity().probe_samples);
        assert_eq!(
            record.teacher_mean_absolute_error.to_bits(),
            evaluation.teacher_mean_absolute_error.to_bits()
        );
        assert_eq!(
            record.maximum_mean_gap.to_bits(),
            evaluation.maximum_mean_gap.to_bits()
        );
        assert_eq!(
            record.mean_absolute_gap.to_bits(),
            distillation.fidelity().mean_absolute_gap.to_bits()
        );
        assert_eq!(record.approved, evaluation.approved);
        assert_eq!(record.shortfalls, evaluation.shortfalls);
        assert_eq!(record.refusal, evaluation.refusal);
        Ok(())
    }

    /// R12-MODEL-4021, on the arm `main.rs` ships. The committed deep brain
    /// builds this engine through `EvolutionEngine::over_synthetic` with
    /// `EvolutionConfig::default()` (and so `LearningConfig::default()`), and
    /// every learning round it runs hands its candidate to the promote stage.
    /// On the synthetic exchange's default walk no fit clears the skill bar,
    /// so the stage refuses each candidate before the adversarial attack and
    /// the promotion clearance are reached, and nothing enters production.
    /// This pins the half that holds on committed configuration — the stage
    /// runs every round and promotes nothing unattacked — and says plainly
    /// that the attack itself is not reached on this arm.
    ///
    /// Mutation: drop `round.promotion = self.learning.promote_candidate(..)`
    /// from `maybe_learn` — every round's promotion is `None` and the
    /// stage assertion fires.
    #[test]
    fn the_shipped_synthetic_arm_hands_every_round_to_the_promote_stage_and_promotes_nothing()
    -> Result<()> {
        let mut platform = platform()?;
        let mut engine = engine_with(EvolutionConfig::default());
        let mut now = start();
        for _ in 0..((engine.config.minimum_bars as i64 + 30) * 6) {
            now = now.saturating_add(Duration::from_mins(1));
            engine.sense(&mut platform, now)?;
        }
        let mut rounds = Vec::new();
        for cycle in 1..=24u64 {
            if let Some(round) = engine.maybe_learn(&mut platform, cycle, now)? {
                rounds.push(round);
            }
            for _ in 0..30 {
                now = now.saturating_add(Duration::from_mins(1));
                engine.sense(&mut platform, now)?;
            }
        }
        // Premise: the default cadence ran rounds that fitted something.
        assert_eq!(rounds.len(), 3, "every eighth of 24 cycles is a round");
        for round in &rounds {
            assert!(
                round.refused_by_door.is_none(),
                "premise: the synthetic stream was admitted: {:?}",
                round.refused_by_door
            );
            assert!(
                round.registration.is_some(),
                "premise: the round fitted and registered a candidate"
            );
            assert!(
                matches!(
                    round.promotion,
                    Some(crate::learning::PromotionOutcome::NotPromoted { .. })
                ),
                "the round's candidate did not reach the promote stage, or it promoted: {:?}",
                round.promotion
            );
        }
        assert!(
            platform.model_promotions().is_empty(),
            "a model reached production on the shipped synthetic arm: {:?}",
            platform.model_promotions().keys().collect::<Vec<_>>()
        );
        assert_eq!(engine.learning_stats().promoted, 0);
        Ok(())
    }
}
