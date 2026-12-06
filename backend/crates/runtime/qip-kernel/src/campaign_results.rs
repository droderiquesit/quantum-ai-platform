//! The event-log record of what a research campaign's strategy backtest
//! produced (R12-REASON-3003, §22.4's "emit results, statistics, manifest").
//!
//! A campaign's manifest — what was fetched, verified and sketched — is
//! journaled as a `ResearchCampaignClosed` record the instant the campaign
//! closes, before a single candidate is scored on its window. That ordering
//! is deliberate and is kept: a round that fails mid-search still leaves on
//! the log what its window was. But it meant the *results* were nowhere the
//! log could see. The campaign id reached only the deep brain's in-memory
//! round summary and its cycle line; the factory journals no registration;
//! and `Topic::StrategyCreated` had no production writer. So a regulator's
//! question — "which strategies did this campaign's backtest produce, and on
//! exactly which bars were they scored?" — could be answered about the
//! learning desk (its model card carries the campaign id) and not about the
//! strategy search at all.
//!
//! This record is the other half of the arrow. It is written once per round
//! after the backtest, under the campaign id the round's window came
//! through, and it carries:
//!
//! * the [`DatasetManifest`] of the bars the backtest *consumed* — taken
//!   from the slice the search scored, not from the campaign's account of
//!   what it fetched, so a backtest that ran on anything other than the
//!   campaign's window is a record whose hash disagrees with the manifest
//!   entry's extent rather than one that silently agrees;
//! * every registered candidate's strategy id, the dataset manifest its own
//!   holdout evidence carries, and what the gate made of it;
//! * the round's counts and the trial count every holdout was deflated by.
//!
//! It is filed under `Topic::StrategyCreated` — the strategies a search
//! created, with their per-strategy evidence, which is that topic's
//! compact-derived retention row — and is keyed on the campaign id, so one
//! campaign has one results record however often the journal is retried.

use crate::platform::Platform;
use qip_core::Timestamp;
use qip_core::error::Result;
use qip_events::{EventBody, EventFilter, Topic};
use qip_lifecycle::evidence::DatasetManifest;
use serde::{Deserialize, Serialize};

/// What the holdout gate made of one registered candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CandidateVerdict {
    /// The gate admitted it to the first rung of the ladder.
    Promoted,
    /// The gate read its evidence and refused it.
    GateRefused,
    /// Registered and deliberately not judged, because the subject's data
    /// class is backed by fewer independent sources than §22.3 requires.
    HeldBack,
}

/// The statistics the holdout gate read to reach a verdict (§22.4's "emit
/// results, statistics", R12-REASON-3003).
///
/// A verdict with no figure behind it is a claim a reader must take on trust:
/// "refused" does not say whether the holdout was thin, flat or merely one of
/// many trials. Every figure here is the one `HoldoutGate::deflated` computes
/// for the verdict, read from the registered evidence, so the record cannot
/// disagree with the gate about what it saw.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoldoutStatistics {
    /// How many held-out periods the returns cover.
    pub observations: usize,
    /// Compounded return over the held-out periods. `f64`: it is a statistic
    /// of a return series, not money.
    pub cumulative_return: f64,
    /// The annualised Sharpe ratio as observed.
    pub observed_sharpe: f64,
    /// The correction for selection. Absent when the gate was never asked,
    /// because no trial was charged and a count of zero is not a count.
    pub deflation: Option<Deflation>,
}

/// The selection correction the holdout gate applies to the observed Sharpe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deflation {
    /// The Sharpe the best of `trials` random strategies would show by chance.
    pub expected_maximum: f64,
    /// The family's lifetime trial count the Sharpe was deflated by, not this
    /// round's count.
    pub trials: usize,
    /// The deflated probability, present only when the observed Sharpe clears
    /// the selection threshold. Below it the probability rises with
    /// uncertainty and is not a confidence, so it is withheld rather than
    /// quoted (`DeflatedSharpe::clears_selection_threshold`).
    pub probability: Option<f64>,
}

impl HoldoutStatistics {
    /// Read the statistics behind `strategy`'s verdict. `gate_asked` says
    /// whether `promote` charged this strategy's trials: only then is the
    /// family's lifetime count known and the deflation present.
    ///
    /// The gate deflates against the lifetime count, which `promote` charges
    /// on a copy of the evidence and does not keep on the registered
    /// candidate, so the count is read back from the ledger's trial book,
    /// where the charge was recorded, and the deflation is the same function
    /// the gate calls over the same series. A candidate held back before the
    /// gate keeps its observed figures and no deflation. `None` when the
    /// strategy is unregistered or the figures cannot be computed.
    pub fn read(
        factory: &crate::central::factory::StrategyFactory,
        strategy: &qip_contracts::signal::StrategyId,
        gate_asked: bool,
    ) -> Option<Self> {
        let candidate = factory.candidate(strategy)?;
        let holdout = candidate.evidence().holdout.as_ref()?;
        let lifetime = if gate_asked {
            let count = factory
                .ledger()
                .trial_book()?
                .lifetime_trials(candidate.family())?;
            Some(usize::try_from(count).ok()?)
        } else {
            None
        };
        // The observed Sharpe does not depend on the trial count, so a
        // candidate the gate never saw is read with one trial and reports
        // none of the deflation.
        let deflated = qip_simulation_engine::validation::deflated_sharpe(
            &holdout.holdout_returns,
            lifetime.unwrap_or(1),
            holdout.periods_per_year,
        )
        .ok()?;
        Some(Self {
            observations: holdout.holdout_returns.len(),
            cumulative_return: holdout
                .holdout_returns
                .iter()
                .fold(1.0, |growth, r| growth * (1.0 + r))
                - 1.0,
            observed_sharpe: deflated.observed,
            deflation: lifetime.map(|trials| Deflation {
                expected_maximum: deflated.expected_maximum,
                trials,
                probability: deflated
                    .clears_selection_threshold()
                    .then_some(deflated.probability),
            }),
        })
    }
}

/// One candidate the round registered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CandidateResult {
    pub strategy_id: String,
    /// The bars this candidate's holdout evidence was simulated over, as the
    /// evidence itself records them.
    pub window: DatasetManifest,
    pub verdict: CandidateVerdict,
    /// What the gate read; absent on a record written before this field.
    #[serde(default)]
    pub statistics: Option<HoldoutStatistics>,
}

/// One strategy round's results, under the campaign its window came through.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResearchCampaignResults {
    /// The `ResearchCampaignClosed` record this round's window came through.
    pub campaign_id: String,
    pub subject: String,
    pub at: Timestamp,
    /// The bars the backtest consumed.
    pub window: DatasetManifest,
    pub proposed: usize,
    pub registered: usize,
    pub discarded: usize,
    pub promoted: usize,
    pub gate_refused: usize,
    pub held_back: usize,
    /// The search's cumulative trial count after the round.
    pub trials: usize,
    /// Every registered candidate, in the order the round scored them.
    pub candidates: Vec<CandidateResult>,
}

impl EventBody for ResearchCampaignResults {
    const TOPIC: Topic = Topic::StrategyCreated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("campaign-results:{}", self.campaign_id))
    }
}

impl Platform {
    /// Journal one round's results. Returns whether a record was written:
    /// `false` means the log already holds results under this campaign id.
    pub fn journal_campaign_results(&mut self, results: ResearchCampaignResults) -> Result<bool> {
        let at = results.at;
        self.journal_once(results, "kernel/campaign-results", at)
    }

    /// Every results record the log holds, in log order.
    pub fn campaign_results(&self) -> Result<Vec<ResearchCampaignResults>> {
        self.replay_journal(&EventFilter::new().topic(Topic::StrategyCreated))?
            .iter()
            .map(|envelope| Ok(envelope.decode::<ResearchCampaignResults>()?.body))
            .collect()
    }
}
