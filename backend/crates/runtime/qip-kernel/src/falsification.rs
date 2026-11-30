//! Blueprint §14.3's `Testing` gate, wired into the LEARN stage.
//!
//! The gap this closes is narrow and total: `Platform::record_prediction`
//! writes a thesis's falsifiers down at formation, `ThesisOutcome` carries a
//! `falsifiers_triggered` field for them, and every construction site of that
//! field in the kernel builds it as `Vec::new()`. Nothing has ever evaluated a
//! falsifier against anything. A falsifier nothing evaluates is
//! indistinguishable from one that passed, so every hypothesis this platform
//! has formed has read, to everything downstream of it, as though it cleared a
//! gate that was never run.
//!
//! [`Book::review`] runs it, once per cycle, from `Platform::stage_learn`.
//!
//! # What "held out" means here, and why it is the knowable instant
//!
//! The held-out sample for a claim is the part of the world model's `close`
//! series that **became knowable after the claim was formed**. That is a
//! statement about [`qip_world_model::features::FeatureValue::available_at`]
//! and not about `valid_at`, and the difference is the whole point: a daily
//! bar whose bucket opened the morning a claim was written and closed that
//! evening is held-out data, because its close could not be read until the
//! bucket shut; a restatement describing last March but published this morning
//! is *not* held-out data for a claim formed last week, because it is knowable
//! now and was not then. A store with one timestamp cannot tell those apart,
//! which is why this reads the store that has two.
//!
//! The admissibility rules, the refusal on a leaked record and the count of
//! what a partition withheld all live in
//! [`qip_world_model::falsification`]; this module is the wiring, and it
//! deliberately holds no second copy of the rule.
//!
//! # Where the falsifier comes from
//!
//! A hypothesis states its falsifiers as prose, which no evaluation can read.
//! What *is* machine-readable is the claim the same hypothesis already
//! recorded: `Platform::record_prediction` writes a
//! [`ResolutionCriteria::Threshold`] naming the series, the direction and the
//! reference level, beside a `ThesisClaim` stating the magnitude in basis
//! points. The falsifier is that claim's own mirror — the same magnitude, the
//! same reference, the other side — and the magnitude is therefore one the
//! platform chose rather than one this module invented. A claim that the close
//! rises fifty basis points from 100 is contradicted by the close reaching
//! 99.5; nothing here picks the fifty.
//!
//! The prose falsifiers are carried into the record as the statement the
//! threshold stands for, so the refutation register names the sentence a
//! person wrote and not only the arithmetic.
//!
//! # What this does not do
//!
//! It does not promote a surviving hypothesis, size anything, or move capital.
//! §14.3's rows after `Testing` — a supported hypothesis becoming a candidate
//! causal edge, a strategy expressing it, a canary — are not built, and a
//! module that quietly did half of one of them would be worse than the gap.
//! What changes is that a falsifier is now evaluated, that the evaluation is
//! charged against its family's cumulative trial budget, and that a refutation
//! is recorded where the next proposal of the same idea can find it.

use crate::cycle::StageOutcome;
use crate::platform::RecordedPrediction;
use qip_core::time::Timestamp;
use qip_prediction::resolution::{Comparison, ResolutionCriteria};
use qip_world_model::falsification::{
    Breach, FalsificationPass, Falsifier, HeldOut, HypothesisSource, SourceCensus, TrialLedger,
    Verdict, rolling_statistic,
};
use qip_world_model::features::FeatureValue;
use qip_world_model::world::WorldModel;
use std::cell::OnceCell;
use std::collections::BTreeMap;

/// Held-out observations a falsifier needs before it may report survival.
///
/// Five, because the series this reads is built from bars: fewer than five new
/// closes is under a trading week, and a falsifier that reported survival on
/// one newly knowable close would clear the `Testing` gate on a single tick.
/// Below this the verdict is `Undetermined`, which is a different claim from
/// `Survived` and is reported as one.
pub const FALSIFIER_MIN_OBSERVATIONS: usize = 5;

/// How a claim's observable is read out of the bitemporal store.
///
/// `spread` has no arm, deliberately: the platform publishes a spread
/// observation from its own single-timestamped `spread_history` and records no
/// spread feature in the world model, so a spread claim has no bitemporal
/// series to be held out of. Such a claim is counted and named in the summary
/// rather than settled against a series that cannot say when it was knowable.
enum Observable {
    /// Read the `close` series directly.
    Close,
    /// Derive realised volatility from held-out closes, one window at a time.
    ///
    /// **Not the world model's own `realised_volatility_20d`.** That feature
    /// has no production writer — `WorldModel::recompute_volatility` is called
    /// from nothing in the kernel — so a gate that read it would evaluate an
    /// always-empty series and report `Undetermined` forever. A control that
    /// cannot fire reads as protection and is not, and this platform's
    /// detectors raise a volatility-shift claim far more often than a price
    /// one, so that arm is the *common* case rather than an edge.
    VolatilityFromCloses,
}

impl Observable {
    fn parse(observable: &str) -> Option<Self> {
        match observable {
            "close" => Some(Self::Close),
            "volatility" => Some(Self::VolatilityFromCloses),
            _ => None,
        }
    }

    /// The name the falsifier records for the series it read, so a refusal
    /// names what was actually read rather than what a claim asked for.
    const fn series(&self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::VolatilityFromCloses => "volatility_from_close",
        }
    }
}

/// Closes needed for one realised-volatility observation.
///
/// [`crate::platform::VOLATILITY_CLAIM_WINDOW`] log returns, and *n* returns
/// need *n + 1* closes. By reference rather than restated, because a claim
/// settled over a different window from the one the detector measured is
/// settled against a number nobody claimed anything about.
const VOLATILITY_WINDOW_CLOSES: usize = crate::platform::VOLATILITY_CLAIM_WINDOW + 1;

/// Realised volatility over one window of closes.
///
/// The standard deviation of the window's log returns, unannualised — the
/// same arithmetic `Platform::published_observations` settles a volatility
/// claim with, deliberately, so that the falsifier and the settlement are
/// about one quantity rather than two that happen to share a name. An
/// annualised falsifier against an unannualised claim would be out by a
/// factor of nearly sixteen and would refute almost everything.
fn realised_volatility(closes: &[f64]) -> f64 {
    let returns = qip_numerics::stats::log_returns(closes);
    qip_numerics::stats::stddev(&returns)
}

/// How one claim's sample was obtained.
///
/// Reported to [`Book::review_traced`]'s trace and read by nothing that
/// decides. It exists so a test can prove which path each claim took, rather
/// than inferring it from a comparison that would pass just as well if the
/// reuse below never fired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Derivation {
    /// The `close` arm: the held-out closes are the sample.
    Closes,
    /// Volatility windows taken from the subject's shared computation.
    Reused,
    /// Volatility computed from the claim's own closes, because they are not
    /// a tail of the subject's shared list.
    NotATail,
    /// Volatility computed from the claim's own closes, because the shared
    /// computation was refused.
    SharedRefused,
}

/// What one [`Book::review`] call has read for one subject.
///
/// Lives for one call and no longer. The store cannot change while the call
/// holds `&WorldModel`, so the history read once here is the history every
/// claim on the subject would have read for itself at the same `now`; held
/// across calls it would be a second copy of the store that drifts from the
/// first.
#[derive(Debug)]
struct SubjectReads<'w> {
    /// `history("close", subject, now)`, read once.
    closes: Vec<&'w FeatureValue>,
    /// Filled by the first volatility claim on the subject that reaches the
    /// derivation; `None` inside where there was nothing to share.
    shared: OnceCell<Option<SharedWindows<'w>>>,
}

/// Realised-volatility windows computed once over the longest held-out list a
/// subject's volatility claims can have, for the claims whose own list is a
/// tail of it.
///
/// # Why reuse is exact, not approximate
///
/// [`rolling_statistic`] computes each output from that window's records
/// alone: the order check looks at adjacent pairs, and each window's value,
/// `valid_at`, `available_at`, confidence and `imputed` flag are functions of
/// the window's slice and nothing carried between windows. So if a claim's
/// held-out list `H` is element-for-element the same records — the same
/// `&FeatureValue`, compared with [`std::ptr::eq`], not values that compare
/// equal — as the last `|H|` records of the shared list `L`:
///
/// * every adjacent pair of `H` is an adjacent pair of `L`, so `L` passing
///   the order check means `H` passes it;
/// * `H`'s window `i` is `L`'s window `|L| - |H| + i`, over the same records
///   in the same order, so the statistic is the same arithmetic on the same
///   bits and the derived record is the same record;
/// * no window of `L` came out non-finite, so none of `H`'s did;
/// * `H` shorter than the window gives `Ok` and nothing, as
///   `rolling_statistic` does.
///
/// Hence `rolling_statistic(H)` is `Ok(L's derived[|L| - |H|..])`, bit for
/// bit. Anything else falls back to computing `H` directly, exactly as before:
/// a list that is not such a tail (a late arrival makes a later claim's list
/// skip records the earlier one holds), and any list on a subject whose shared
/// computation was refused — that refusal could sit in a window `H` does not
/// contain, so only `H`'s own computation can say whether `H` succeeds, and
/// with which message it fails.
///
/// Which list is shared changes only how often the tail matches, never a
/// value: the claim with the earliest formation holds the longest list,
/// because every later claim's held-out records are knowable after a later
/// instant and so are a subset of it, and they are a contiguous tail whenever
/// availability is monotone in valid time.
#[derive(Debug)]
struct SharedWindows<'w> {
    /// The held-out closes of the subject's earliest-formed volatility claim.
    held_out: Vec<&'w FeatureValue>,
    /// `rolling_statistic` over `held_out`; `None` where it refused.
    derived: Option<Vec<FeatureValue>>,
}

impl<'w> SharedWindows<'w> {
    /// The shared computation for claims formed no earlier than `formed_at`.
    ///
    /// The partition's tally is dropped on purpose: this list belongs to no
    /// claim, and each claim still absorbs the tally of its own partition, so
    /// counting this one would report records withheld twice.
    fn derive(closes: &[&'w FeatureValue], formed_at: Timestamp, now: Timestamp) -> Option<Self> {
        let boundary = HeldOut::between(formed_at, now).ok()?;
        let (held_out, _) = boundary.partition(closes);
        let derived =
            rolling_statistic(&held_out, VOLATILITY_WINDOW_CLOSES, realised_volatility).ok();
        Some(Self { held_out, derived })
    }

    /// What `rolling_statistic(held_out, ..)` returns, where it can be read off
    /// the shared computation; `None` where it has to be computed.
    fn tail_of(&self, held_out: &[&FeatureValue]) -> Option<&[FeatureValue]> {
        let derived = self.derived.as_ref()?;
        let offset = self.held_out.len().checked_sub(held_out.len())?;
        let same_records = self.held_out[offset..]
            .iter()
            .zip(held_out)
            .all(|(shared, own)| std::ptr::eq(*shared, *own));
        if !same_records {
            return None;
        }
        if held_out.len() < VOLATILITY_WINDOW_CLOSES {
            return Some(&[]);
        }
        // Window `i` of the tail is window `offset + i` of the shared list.
        derived.get(offset..)
    }
}

/// The earliest formation, per subject, of the open claims that may reach the
/// volatility derivation in a review at `now`.
///
/// Only chooses which list [`SharedWindows`] is computed over, so a claim
/// counted here that the review then finds unevaluable costs a longer shared
/// list and nothing else.
fn earliest_volatility_formation<'p>(
    open: &[&'p RecordedPrediction],
    now: Timestamp,
) -> BTreeMap<&'p str, Timestamp> {
    let mut earliest: BTreeMap<&'p str, Timestamp> = BTreeMap::new();
    for prediction in open {
        let Some(claim) = prediction.claim.as_ref() else {
            continue;
        };
        let Some((Observable::VolatilityFromCloses, subject, _, _)) =
            threshold_metric(&prediction.proposition.criteria)
        else {
            continue;
        };
        if claim.formed_at >= now {
            continue;
        }
        earliest
            .entry(subject)
            .and_modify(|formed_at| {
                if claim.formed_at < *formed_at {
                    *formed_at = claim.formed_at;
                }
            })
            .or_insert(claim.formed_at);
    }
    earliest
}

/// The trial book the §14.3 `Testing` gate keeps across cycles.
///
/// Held by [`crate::platform::Platform`] rather than rebuilt per cycle,
/// because a *cumulative* trial budget that reset every cycle would be a
/// budget of one and a control that cannot fire. The census is rebuilt every
/// cycle: it describes what proposed this cycle, not since assembly.
#[derive(Debug)]
pub struct Book {
    ledger: TrialLedger,
    last: Option<FalsificationPass>,
    /// Relative-value hypotheses a world/market mismatch proposed
    /// (R12-TICK-2084). Held as proposed: no falsifier has been evaluated
    /// against them and nothing here sizes from one.
    proposed: Vec<crate::mismatch::ProposedHypothesis>,
    proposed_capacity: usize,
    evicted: u64,
    refused_on_budget: u64,
}

impl Default for Book {
    fn default() -> Self {
        Self::new()
    }
}

impl Book {
    pub fn new() -> Self {
        Self {
            ledger: TrialLedger::new(),
            last: None,
            proposed: Vec::new(),
            proposed_capacity: crate::mismatch::PROPOSED_CAPACITY,
            evicted: 0,
            refused_on_budget: 0,
        }
    }

    /// Take a relative-value hypothesis a mismatch proposed, charging it to
    /// [`crate::mismatch::PROPOSAL_FAMILY`]'s trial budget (R12-TICK-2084,
    /// ADR 0609).
    ///
    /// Idempotent on the event and instrument, checked **before** the charge,
    /// so a round that re-fuses an event neither counts one idea twice nor
    /// spends the family's budget on it. A family at its budget refuses the
    /// proposal and counts it ([`Self::proposals_refused_on_budget`]); a full
    /// working set evicts the oldest and counts that
    /// ([`Self::proposals_evicted`]), returning the evicted record so the
    /// caller can journal it. Nothing is dropped silently.
    pub fn propose(
        &mut self,
        hypothesis: crate::mismatch::ProposedHypothesis,
    ) -> Result<crate::mismatch::ProposalOutcome, qip_core::error::Error> {
        use crate::mismatch::ProposalOutcome;
        use qip_world_model::falsification::ProposalCharge;
        if self
            .proposed
            .iter()
            .any(|p| p.event == hypothesis.event && p.instrument == hypothesis.instrument)
        {
            return Ok(ProposalOutcome::Duplicate);
        }
        let (spent, budget) = match self
            .ledger
            .charge_proposal(crate::mismatch::PROPOSAL_FAMILY)?
        {
            ProposalCharge::Charged { spent, budget } => (spent, budget),
            ProposalCharge::BudgetExhausted { spent, budget } => {
                self.refused_on_budget += 1;
                return Ok(ProposalOutcome::BudgetExhausted { spent, budget });
            }
        };
        let evicted = if self.proposed.len() >= self.proposed_capacity {
            self.evicted += 1;
            Some(self.proposed.remove(0))
        } else {
            None
        };
        self.proposed.push(hypothesis);
        Ok(ProposalOutcome::Admitted {
            spent,
            budget,
            evicted,
        })
    }

    /// A book with the proposal working set the log holds
    /// ([`crate::mismatch::resume`]): the proposals, the trials spent on the
    /// proposal family, and the eviction and budget-refusal counts. The log,
    /// not memory, is the record, so a restart does not hand the family a
    /// fresh budget.
    pub fn restored(
        proposed: Vec<crate::mismatch::ProposedHypothesis>,
        spent: usize,
        evicted: u64,
        refused_on_budget: u64,
    ) -> Result<Self, qip_core::error::Error> {
        let mut book = Self::new();
        book.ledger
            .restore_spent(crate::mismatch::PROPOSAL_FAMILY, spent)?;
        book.proposed = proposed;
        book.evicted = evicted;
        book.refused_on_budget = refused_on_budget;
        Ok(book)
    }

    /// The most proposals the working set holds before it evicts the oldest.
    pub const fn proposed_capacity(&self) -> usize {
        self.proposed_capacity
    }

    /// Proposals the working set evicted to stay within its capacity.
    pub const fn proposals_evicted(&self) -> u64 {
        self.evicted
    }

    /// Proposals refused because the family had no trial budget left.
    pub const fn proposals_refused_on_budget(&self) -> u64 {
        self.refused_on_budget
    }

    /// The hypotheses proposed so far, oldest first.
    pub fn proposed(&self) -> &[crate::mismatch::ProposedHypothesis] {
        &self.proposed
    }

    /// Cumulative trials and recorded refutations, for an operator and for a
    /// test. Nothing in the loop reads it to decide anything.
    pub const fn ledger(&self) -> &TrialLedger {
        &self.ledger
    }

    /// What the most recent pass found. `None` before the first LEARN stage.
    pub const fn last_pass(&self) -> Option<&FalsificationPass> {
        self.last.as_ref()
    }

    /// The falsifier a settling claim named in advance, where held-out data
    /// has already contradicted it.
    ///
    /// `Platform::calibrate_resolved` reads this to fill
    /// `ThesisOutcome::falsifiers_triggered`, which every production site in
    /// the kernel built as `Vec::new()`. That made
    /// `qip_learning_engine::evaluation::Verdict::Falsified` — the grader's
    /// strongest refutation, and the only one that says the platform named in
    /// advance what would make it wrong — a verdict that could not fire. A
    /// thesis whose own falsifier fired mid-horizon and whose price then
    /// recovered by the settlement graded `Vindicated`, and the calibration
    /// counted it correct, which is worse than not grading it: the platform
    /// was learning that its reasoning had worked from the one case that
    /// proves it did not.
    ///
    /// This reads [`TrialLedger`]'s own register and holds no copy of it, so
    /// a refutation still has exactly one record. Keying on the family and
    /// the statement rather than on a hypothesis id is the register's stated
    /// purpose rather than an approximation of it: §14.3 keeps a refutation
    /// so that the *same idea* re-proposed is recognisable, and two claims of
    /// one family whose subject, stated magnitude and prose falsifier all
    /// match are that same idea, contradicted by the same observation at the
    /// same level.
    ///
    /// The family is trimmed because [`TrialLedger`] records under the
    /// trimmed key; asking under the untrimmed one would miss its own
    /// writer's entry.
    pub fn refutation_of(
        &self,
        claim: &qip_learning_engine::evaluation::ThesisClaim,
        criteria: &ResolutionCriteria,
    ) -> Option<String> {
        let (_, _, falsifier) = evaluable(claim, criteria)?;
        self.ledger
            .already_refuted(claim.class.trim(), falsifier.statement())
            .then(|| falsifier.statement().to_string())
    }

    /// Evaluate every open claim's falsifier against held-out data and say
    /// what happened.
    ///
    /// **Always appends a line, including when it tested nothing.** A platform
    /// whose claims have not yet reached a second cycle is the only state a
    /// fresh deployment is ever in, and a gate that went silent there would be
    /// indistinguishable from a gate nobody wired — which is precisely the
    /// defect this module exists to end, so reproducing it in the reporting
    /// would be the same bug one layer out.
    ///
    /// A refusal from the ledger is a stage problem rather than a stage
    /// failure, for the reason every other LEARN step gives: the cycle has
    /// happened, and an evaluation that could not run is a fact about this
    /// cycle rather than a reason to lose the rest of the stage's account.
    ///
    /// # What one call reads once
    ///
    /// This runs every cycle of the fast brain over up to every open claim,
    /// and many claims share a subject. Two things are therefore read once
    /// per subject per call rather than once per claim, and both are exact
    /// rather than approximate: the subject's `close` history, which cannot
    /// change while the call borrows the world, and the realised-volatility
    /// windows, which `SharedWindows` reuses only where a claim's own
    /// held-out closes are literally the same records as a tail of the shared
    /// list. Every claim is still partitioned, still counted, and still
    /// tested, in the same order, against the same sample bits.
    pub fn review(
        &mut self,
        world: &WorldModel,
        predictions: &[RecordedPrediction],
        now: Timestamp,
        outcome: StageOutcome,
    ) -> StageOutcome {
        self.review_traced(world, predictions, now, outcome, &mut |_, _, _, _| {})
    }

    /// [`Self::review`], telling `trace` what each evaluated claim handed the
    /// ledger and what came back.
    ///
    /// `trace` decides nothing. It is called after each `TrialLedger::test`
    /// with the claim's hypothesis id, how its sample was derived, the sample
    /// and the result, so that a test can hold this implementation to the
    /// per-claim one it replaced, bit for bit, and prove which path each claim
    /// took. [`Self::review`] passes a closure that does nothing.
    fn review_traced(
        &mut self,
        world: &WorldModel,
        predictions: &[RecordedPrediction],
        now: Timestamp,
        outcome: StageOutcome,
        trace: &mut impl FnMut(&str, Derivation, &[&FeatureValue], &qip_core::error::Result<Verdict>),
    ) -> StageOutcome {
        let mut pass = FalsificationPass::default();
        let mut census = SourceCensus::new();
        let mut problems: Vec<String> = Vec::new();

        let open: Vec<&RecordedPrediction> = predictions
            .iter()
            .filter(|prediction| prediction.is_open())
            .collect();
        pass.open_claims = open.len();

        let earliest = earliest_volatility_formation(&open, now);
        let mut subjects: BTreeMap<&str, SubjectReads<'_>> = BTreeMap::new();

        for prediction in open {
            // Every hypothesis that reaches a recorded prediction was
            // synthesised from a DISCOVER-stage anomaly — `Platform::synthesise`
            // returns `Ok(None)` without one — so the provenance is structural
            // rather than guessed. A second producer of hypotheses would have
            // to record its own source here; until one exists, claiming any
            // other source would put a number against a path that does not run.
            census.record(HypothesisSource::DetectedAnomaly);

            let Some(claim) = prediction.claim.as_ref() else {
                pass.unevaluable += 1;
                continue;
            };
            let Some((observable, subject, falsifier)) =
                evaluable(claim, &prediction.proposition.criteria)
            else {
                pass.unevaluable += 1;
                continue;
            };
            // A claim formed this cycle has no window yet: nothing has become
            // knowable since it was written. Not a problem — it is what the
            // first cycle of every claim looks like — and counted so the
            // summary says how many are waiting rather than falling silent.
            let Ok(boundary) = HeldOut::between(claim.formed_at, now) else {
                pass.unevaluable += 1;
                continue;
            };

            // The store answers with everything knowable by `now`; the
            // boundary then withholds everything the claim could already see
            // when it was formed. Two filters, because they are two different
            // questions, and the second is the one no single-timestamp store
            // can ask. The first is read once per subject for the whole call.
            let reads = &*subjects.entry(subject).or_insert_with(|| SubjectReads {
                closes: world.features().history("close", subject, now),
                // `default()`, not `new()`: `order_placement_paths` reads any
                // `Cell::new(` in production as an edge cell being built, and
                // this is a `std::cell::OnceCell`, not one.
                shared: OnceCell::default(),
            });
            let (held_out_closes, leakage) = boundary.partition(&reads.closes);
            pass.leakage.absorb(leakage);

            // Kept alive across the match so the borrowed sample below can
            // point into it. Empty and unread on the `Close` arm and wherever
            // the shared windows answered.
            let derived: Vec<FeatureValue>;
            let (derivation, sample): (Derivation, Vec<&FeatureValue>) = match observable {
                Observable::Close => (Derivation::Closes, held_out_closes),
                Observable::VolatilityFromCloses => {
                    // Every close in every window is already held out, so
                    // every statistic derived from them is too — which is the
                    // property `rolling_statistic` exists to keep and a
                    // per-record filter applied after the window would not.
                    let shared = reads
                        .shared
                        .get_or_init(|| {
                            earliest.get(subject).and_then(|formed_at| {
                                SharedWindows::derive(&reads.closes, *formed_at, now)
                            })
                        })
                        .as_ref();
                    if let Some(windows) =
                        shared.and_then(|shared| shared.tail_of(&held_out_closes))
                    {
                        (Derivation::Reused, windows.iter().collect())
                    } else {
                        let derivation = if shared.is_some_and(|shared| shared.derived.is_none()) {
                            Derivation::SharedRefused
                        } else {
                            Derivation::NotATail
                        };
                        match rolling_statistic(
                            &held_out_closes,
                            VOLATILITY_WINDOW_CLOSES,
                            realised_volatility,
                        ) {
                            Ok(values) => {
                                derived = values;
                                (derivation, derived.iter().collect())
                            }
                            Err(error) => {
                                problems.push(format!(
                                    "the held-out volatility for {} could not be derived: {}",
                                    claim.hypothesis_id,
                                    error.message()
                                ));
                                continue;
                            }
                        }
                    }
                }
            };

            let tested = self
                .ledger
                .test(&claim.class, &falsifier, &boundary, &sample);
            trace(&claim.hypothesis_id, derivation, &sample, &tested);
            match tested {
                Ok(verdict) => pass.observe(&verdict),
                Err(error) => problems.push(format!(
                    "the falsifier for {} was not evaluated: {}",
                    claim.hypothesis_id,
                    error.message()
                )),
            }
        }

        let detail = format!(
            "{}; {}; {}",
            outcome.detail,
            pass.describe(),
            census.describe()
        );
        self.last = Some(pass);
        let mut outcome = StageOutcome { detail, ..outcome };
        for problem in problems {
            outcome = outcome.with_problem(problem);
        }
        outcome
    }
}

/// The claim's falsifier, the series it is read from, and the subject — or
/// nothing, where the claim states no threshold this module can evaluate.
///
/// One derivation rather than two, and that is the whole reason it is a
/// function. [`Book::review`] records a refutation under the statement this
/// returns and [`Book::refutation_of`] looks one up under the same statement.
/// Two copies that drifted apart would have the settlement ask the register
/// for a sentence the review never wrote; the lookup would answer "never
/// refuted" for ever and nothing would fail, which is the shape of a control
/// that reads as protection and is not.
fn evaluable<'a>(
    claim: &qip_learning_engine::evaluation::ThesisClaim,
    criteria: &'a ResolutionCriteria,
) -> Option<(Observable, &'a str, Falsifier)> {
    let (observable, subject, comparison, value) = threshold_metric(criteria)?;
    let falsifier = mirror_falsifier(claim, observable.series(), comparison, value)?;
    Some((observable, subject, falsifier))
}

/// The series, subject, comparison and reference a threshold claim names, or
/// nothing for any other criteria.
///
/// Split out of [`evaluable`] so that [`earliest_volatility_formation`] reads
/// a metric the same way the review does, without building a falsifier it
/// would throw away. One parse, so the two cannot disagree about which claims
/// are volatility claims on which subject.
fn threshold_metric(
    criteria: &ResolutionCriteria,
) -> Option<(Observable, &str, Comparison, &qip_core::Decimal)> {
    let ResolutionCriteria::Threshold {
        metric,
        comparison,
        value,
    } = criteria
    else {
        return None;
    };
    let (observable, subject) = metric.split_once(':')?;
    let observable = Observable::parse(observable)?;
    Some((observable, subject, *comparison, value))
}

/// The claim's own mirror, as something evaluable.
///
/// The claim says the series reaches `reference × (1 ± m)`; the falsifier says
/// it reached `reference × (1 ∓ m)` instead. The magnitude `m` is the claim's
/// own `expected_move_bps`, so the level is derived from what the platform
/// stated and not from a tolerance chosen here.
///
/// `None` for a comparison with no direction and for a zero reference. A claim
/// against a series standing at zero has no magnitude to mirror — every move
/// is infinitely many basis points of it — and inventing a level would make
/// the platform refutable on a question it never asked.
///
/// **Money to statistic.** `reference` is a [`qip_core::Decimal`] because it is
/// a price. The world model's feature store holds `close` as `f64`
/// (`WorldModel::absorb_bars` converts it on the way in), so the comparison
/// has to happen in `f64` and this is the line where the exact figure becomes
/// a statistic. Nothing downstream of here is money, and nothing here is
/// arithmetic on a position, a cost or a P&L.
fn mirror_falsifier(
    claim: &qip_learning_engine::evaluation::ThesisClaim,
    feature: &str,
    comparison: Comparison,
    reference: &qip_core::Decimal,
) -> Option<Falsifier> {
    let breach = match comparison {
        // The claim expects a rise; it is contradicted by a fall of the same
        // size.
        Comparison::GreaterThan | Comparison::AtLeast => Breach::FallsTo,
        Comparison::LessThan | Comparison::AtMost => Breach::RisesTo,
        // Listed rather than wildcarded so that an equality claim added to
        // `record_prediction`'s table has to say which way its mirror points.
        Comparison::EqualTo => return None,
    };
    let reference = reference.to_f64();
    if !reference.is_finite() || reference.abs() <= f64::EPSILON {
        return None;
    }
    let magnitude = claim.expected_move_bps.abs() / 10_000.0;
    if !magnitude.is_finite() || magnitude <= 0.0 {
        return None;
    }
    let level = match breach {
        Breach::FallsTo => reference * (1.0 - magnitude),
        Breach::RisesTo => reference * (1.0 + magnitude),
    };
    // The prose the hypothesis's author wrote, where there is any, so the
    // refutation register names a sentence and not only a number. The
    // arithmetic is appended rather than substituted: a register holding only
    // prose could not tell two differently-sized versions of the same idea
    // apart.
    let statement = match claim.falsifiers.first() {
        Some(stated) => format!("{stated} ({} {level:.6})", breach.as_str()),
        None => format!("{} {} {level:.6}", claim.subject, breach.as_str()),
    };
    // The series named on the falsifier is the one the sample was read from,
    // so a refusal from the ledger names the series that was actually read
    // rather than the one this function assumed.
    Falsifier::new(
        statement,
        feature,
        &claim.subject,
        breach,
        level,
        FALSIFIER_MIN_OBSERVATIONS,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cycle::Stage;
    use qip_core::Decimal;
    use qip_core::time::Duration;
    use qip_learning_engine::evaluation::ThesisClaim;
    use qip_prediction::resolution::{
        Proposition, ResolutionSource, SettlementRule, SourceKind, UndeterminedRule,
    };
    use std::collections::BTreeSet;

    /// `Book::review` as it stood before one call read anything once: every
    /// claim reads the store and derives its own windows.
    ///
    /// Verbatim apart from `self` becoming `book` and the trace call after
    /// `TrialLedger::test`, so the comparison below is against the
    /// implementation the reuse replaced and not against a second copy of the
    /// new one. Do not "tidy" this into a call to the production path: a
    /// reference that shares the code under test agrees with it by
    /// construction and proves nothing.
    fn reference_review(
        book: &mut Book,
        world: &WorldModel,
        predictions: &[RecordedPrediction],
        now: Timestamp,
        outcome: StageOutcome,
        trace: &mut impl FnMut(&str, &[&FeatureValue], &qip_core::error::Result<Verdict>),
    ) -> StageOutcome {
        let mut pass = FalsificationPass::default();
        let mut census = SourceCensus::new();
        let mut problems: Vec<String> = Vec::new();

        let open: Vec<&RecordedPrediction> = predictions
            .iter()
            .filter(|prediction| prediction.is_open())
            .collect();
        pass.open_claims = open.len();

        for prediction in open {
            census.record(HypothesisSource::DetectedAnomaly);

            let Some(claim) = prediction.claim.as_ref() else {
                pass.unevaluable += 1;
                continue;
            };
            let Some((observable, subject, falsifier)) =
                evaluable(claim, &prediction.proposition.criteria)
            else {
                pass.unevaluable += 1;
                continue;
            };
            let Ok(boundary) = HeldOut::between(claim.formed_at, now) else {
                pass.unevaluable += 1;
                continue;
            };

            let closes = world.features().history("close", subject, now);
            let (held_out_closes, leakage) = boundary.partition(&closes);
            pass.leakage.absorb(leakage);

            let derived: Vec<qip_world_model::features::FeatureValue>;
            let sample: Vec<&qip_world_model::features::FeatureValue> = match observable {
                Observable::Close => held_out_closes,
                Observable::VolatilityFromCloses => {
                    match rolling_statistic(
                        &held_out_closes,
                        VOLATILITY_WINDOW_CLOSES,
                        realised_volatility,
                    ) {
                        Ok(values) => {
                            derived = values;
                            derived.iter().collect()
                        }
                        Err(error) => {
                            problems.push(format!(
                                "the held-out volatility for {} could not be derived: {}",
                                claim.hypothesis_id,
                                error.message()
                            ));
                            continue;
                        }
                    }
                }
            };

            let tested = book
                .ledger
                .test(&claim.class, &falsifier, &boundary, &sample);
            trace(&claim.hypothesis_id, &sample, &tested);
            match tested {
                Ok(verdict) => pass.observe(&verdict),
                Err(error) => problems.push(format!(
                    "the falsifier for {} was not evaluated: {}",
                    claim.hypothesis_id,
                    error.message()
                )),
            }
        }

        let detail = format!(
            "{}; {}; {}",
            outcome.detail,
            pass.describe(),
            census.describe()
        );
        book.last = Some(pass);
        let mut outcome = StageOutcome { detail, ..outcome };
        for problem in problems {
            outcome = outcome.with_problem(problem);
        }
        outcome
    }

    /// Every field of a sample record, as bits. A verdict reads three of them;
    /// all of them are compared, so a reuse that got any field wrong fails
    /// here even where the verdict happened to agree.
    #[derive(Debug, PartialEq)]
    struct Bits {
        value: u64,
        valid_at: i64,
        available_at: i64,
        confidence: u64,
        imputed: bool,
        sources: Vec<String>,
    }

    fn bits(value: &FeatureValue) -> Bits {
        Bits {
            value: value.value.to_bits(),
            valid_at: value.valid_at.as_nanos(),
            available_at: value.available_at.as_nanos(),
            confidence: value.confidence.to_bits(),
            imputed: value.imputed,
            sources: value.sources.clone(),
        }
    }

    /// One `TrialLedger::test` call: whose, on what, and what it answered.
    #[derive(Debug, PartialEq)]
    struct Call {
        hypothesis: String,
        sample: Vec<Bits>,
        result: String,
    }

    fn call(
        hypothesis: &str,
        sample: &[&FeatureValue],
        result: &qip_core::error::Result<Verdict>,
    ) -> Call {
        let result = match result {
            Ok(Verdict::Refuted {
                observed,
                valid_at,
                knowable_at,
            }) => format!(
                "refuted {} {} {}",
                observed.to_bits(),
                valid_at.as_nanos(),
                knowable_at.as_nanos()
            ),
            Ok(other) => format!("{other:?}"),
            Err(error) => format!("refused: {}", error.message()),
        };
        Call {
            hypothesis: hypothesis.to_string(),
            sample: sample.iter().map(|value| bits(value)).collect(),
            result,
        }
    }

    const T0: i64 = 1_760_000_000;
    const HOUR: i64 = 3_600;

    fn at(hours: i64, seconds: i64) -> Timestamp {
        Timestamp::from_secs(T0 + hours * HOUR + seconds)
    }

    /// A fixed walk, so the world is the same on every run and needs no
    /// dependency to make it.
    struct Walk(u64);

    impl Walk {
        /// Uniform on `[-0.5, 0.5)`.
        fn step(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 11) as f64 / (1_u64 << 53) as f64 - 0.5
        }
    }

    /// Hourly closes from `first` to `last` inclusive, knowable a minute after
    /// the bar, with `close` overriding the walk and `late` overriding the
    /// knowable instant for the hours it names.
    fn record_series(
        world: &mut WorldModel,
        subject: &str,
        seed: u64,
        hours: std::ops::RangeInclusive<i64>,
        close: impl Fn(i64) -> Option<f64>,
        late: impl Fn(i64) -> Option<i64>,
    ) {
        let mut walk = Walk(seed);
        let mut price = 100.0_f64;
        for hour in hours {
            // Three volatility regimes, so a volatility falsifier near the
            // middle one is breached in some windows and not in others.
            let amplitude = match hour {
                ..120 => 0.02,
                120..240 => 0.04,
                _ => 0.03,
            };
            price *= 1.0 + amplitude * walk.step();
            let value = close(hour).unwrap_or(price);
            let available = late(hour).map_or(at(hour, 60), |delay| at(hour + delay, 60));
            // Confidence, imputation and sources vary, so that a reuse which
            // handed the ledger the right value from the wrong record, or
            // the window's weakest confidence from the wrong window, shows
            // in the bits compared rather than hiding behind constants.
            let mut record = FeatureValue::new(value, at(hour, 0), available);
            record.confidence = 0.5 + f64::from(u8::try_from(hour % 7).expect("small")) / 14.0;
            record.imputed = hour % 13 == 0;
            if hour % 5 == 0 {
                record.sources = vec![format!("tick_stream:{subject}")];
            }
            world.features_mut().record("close", subject, record);
        }
    }

    /// The world the comparison runs on. Each subject exists for one reason:
    ///
    /// * `AAA` is the plain case — knowable a minute after the bar, so every
    ///   later claim's held-out closes are a tail of an earlier claim's — with
    ///   a non-finite close and a lifted quarantine;
    /// * `BBB` has three late arrivals, which put a record in a later claim's
    ///   list that sits before records it lacks, so its list is not a tail;
    ///   and a NaN, and a quarantine still open;
    /// * `CCC` has a close so small that the step after it overflows, so the
    ///   earliest claim's computation is refused while later claims, formed
    ///   after the overflow became knowable, succeed on their own;
    /// * `DDD` has fewer closes than one window ever needs;
    /// * `EEE` is flat — every close is 100.0 — with one late arrival, so a
    ///   later claim's list differs from the shared tail by which record it
    ///   holds and by nothing else. A tail check that compared values rather
    ///   than records would reuse a window holding an in-sample close and
    ///   stamp it knowable before its late record was: the leak
    ///   `rolling_statistic` exists to refuse. The independent review of
    ///   this change found exactly that mutant passing before `EEE` existed;
    /// * `ZZZ` has no history at all.
    fn world() -> WorldModel {
        let mut world = WorldModel::new();
        record_series(
            &mut world,
            "AAA",
            7,
            0..=360,
            |hour| (hour == 150).then_some(f64::NAN),
            |_| None,
        );
        world.features_mut().quarantine_subject("AAA", at(200, 0));
        world
            .features_mut()
            .lift_quarantine("AAA", at(210, 0))
            .expect("a quarantine lifted after it began");
        record_series(
            &mut world,
            "BBB",
            11,
            0..=360,
            |hour| (hour == 300).then_some(f64::NAN),
            |hour| match hour {
                100 => Some(60),
                150 => Some(25),
                240 => Some(40),
                _ => None,
            },
        );
        world.features_mut().quarantine_subject("BBB", at(340, 0));
        record_series(
            &mut world,
            "CCC",
            13,
            0..=360,
            |hour| (hour == 40).then_some(f64::from_bits(1)),
            |_| None,
        );
        record_series(&mut world, "DDD", 17, 330..=344, |_| None, |_| None);
        record_series(
            &mut world,
            "EEE",
            19,
            0..=360,
            |_| Some(100.0),
            |hour| (hour == 100).then_some(60),
        );
        world
    }

    fn prediction(
        id: &str,
        class: &str,
        metric: &str,
        comparison: Comparison,
        reference: f64,
        expected_move_bps: f64,
        formed_at: Timestamp,
        falsifiers: Vec<String>,
    ) -> RecordedPrediction {
        let subject = metric
            .split_once(':')
            .map_or(metric, |(_, subject)| subject);
        let resolves_at = formed_at.saturating_add(Duration::from_days(400));
        let proposition = Proposition::new(
            format!("{metric} {comparison:?} {reference}"),
            ResolutionCriteria::Threshold {
                metric: metric.to_string(),
                comparison,
                value: Decimal::from_f64(reference).expect("a finite reference"),
            },
            ResolutionSource::new("test", SourceKind::Official, vec![metric.to_string()]),
            resolves_at,
            SettlementRule::unit(UndeterminedRule::VoidAndRefund),
            Duration::from_hours(1),
        )
        .expect("the source publishes the metric");
        RecordedPrediction {
            hypothesis: id.to_string(),
            cycle: 1,
            proposition,
            recorded_at: formed_at,
            verdict: None,
            scored_at: None,
            claim: Some(ThesisClaim {
                hypothesis_id: id.to_string(),
                class: class.to_string(),
                subject: subject.to_string(),
                formed_at,
                resolves_at,
                direction: 1.0,
                expected_move_bps,
                confidence: 0.6,
                falsifiers,
                contributors: Vec::new(),
            }),
            sources: BTreeSet::new(),
            withdrawn: None,
        }
    }

    /// Close and volatility claims on every subject, formed every seven hours
    /// across the whole history — so some are formed after a given `now` —
    /// with a second volatility claim sharing the formation of every third,
    /// and the cases `review` must count rather than test.
    fn predictions() -> Vec<RecordedPrediction> {
        let comparisons = [
            Comparison::GreaterThan,
            Comparison::LessThan,
            Comparison::AtLeast,
            Comparison::AtMost,
        ];
        let mut predictions = Vec::new();
        for subject in ["AAA", "BBB", "CCC", "DDD", "EEE", "ZZZ"] {
            for (index, hour) in (0..=360_i64).step_by(7).enumerate() {
                let formed_at = at(hour, 1_800);
                let comparison = comparisons[index % comparisons.len()];
                let family = format!("family-{}", index % 11);
                let prose = if index % 2 == 0 {
                    vec![format!("{subject} does the opposite")]
                } else {
                    Vec::new()
                };
                let shift = i32::try_from(hour).expect("a small hour");
                predictions.push(prediction(
                    &format!("{subject}-close-{hour}"),
                    &family,
                    &format!("close:{subject}"),
                    comparison,
                    100.0,
                    30.0 + f64::from((shift * 37) % 400),
                    formed_at,
                    prose.clone(),
                ));
                predictions.push(prediction(
                    &format!("{subject}-volatility-{hour}"),
                    &family,
                    &format!("volatility:{subject}"),
                    comparisons[(index + 1) % comparisons.len()],
                    0.008,
                    500.0 + f64::from((shift * 53) % 5_000),
                    formed_at,
                    prose,
                ));
                if index % 3 == 0 {
                    predictions.push(prediction(
                        &format!("{subject}-volatility-{hour}-twin"),
                        " volatility_shift ",
                        &format!("volatility:{subject}"),
                        comparison,
                        0.008,
                        2_500.0,
                        formed_at,
                        Vec::new(),
                    ));
                }
            }
        }

        // Counted, never tested: no claim, a series with no arm, a
        // comparison with no mirror, a zero reference, and a claim the
        // ledger refuses for want of a family name.
        let mut unclaimed = prediction(
            "AAA-unclaimed",
            "family-0",
            "close:AAA",
            Comparison::GreaterThan,
            100.0,
            50.0,
            at(30, 1_800),
            Vec::new(),
        );
        unclaimed.claim = None;
        predictions.push(unclaimed);
        predictions.push(prediction(
            "AAA-spread",
            "family-0",
            "spread:AAA",
            Comparison::GreaterThan,
            1.0,
            50.0,
            at(30, 1_800),
            Vec::new(),
        ));
        predictions.push(prediction(
            "AAA-equal",
            "family-0",
            "volatility:AAA",
            Comparison::EqualTo,
            0.008,
            50.0,
            at(3, 1_800),
            Vec::new(),
        ));
        predictions.push(prediction(
            "BBB-zero",
            "family-0",
            "volatility:BBB",
            Comparison::GreaterThan,
            0.0,
            50.0,
            at(3, 1_800),
            Vec::new(),
        ));
        predictions.push(prediction(
            "CCC-unnamed",
            "   ",
            "volatility:CCC",
            Comparison::GreaterThan,
            0.008,
            900.0,
            at(60, 1_800),
            Vec::new(),
        ));
        // Settled, so not open, so not counted at all.
        let mut settled = prediction(
            "AAA-settled",
            "family-1",
            "volatility:AAA",
            Comparison::GreaterThan,
            0.008,
            900.0,
            at(1, 1_800),
            Vec::new(),
        );
        settled.verdict = Some(qip_prediction::resolution::Verdict::Holds);
        predictions.push(settled);
        predictions
    }

    /// Two calls' traces, compared call by call so a failure names the first
    /// claim that differs rather than printing two thousand records.
    fn assert_same_calls(new: &[Call], reference: &[Call], context: &str) {
        assert_eq!(
            new.len(),
            reference.len(),
            "{context}: the ledger was asked a different number of times"
        );
        for (index, (new, reference)) in new.iter().zip(reference).enumerate() {
            assert_eq!(
                new.hypothesis, reference.hypothesis,
                "{context}: call {index} tested a different claim"
            );
            assert_eq!(
                new.sample.len(),
                reference.sample.len(),
                "{context}: call {index} ({}) handed the ledger a sample of a different length",
                new.hypothesis
            );
            for (position, (new_bits, reference_bits)) in
                new.sample.iter().zip(&reference.sample).enumerate()
            {
                assert_eq!(
                    new_bits, reference_bits,
                    "{context}: call {index} ({}) differs at sample record {position}",
                    new.hypothesis
                );
            }
            assert_eq!(
                new.result, reference.result,
                "{context}: call {index} ({}) got a different answer",
                new.hypothesis
            );
        }
    }

    /// A fresh ledger for each of the two books one configuration compares.
    type LedgerFactory = fn() -> TrialLedger;

    /// How many claims took each path, across every comparison run.
    #[derive(Debug, Default)]
    struct Paths {
        closes: usize,
        reused_windows: usize,
        /// Reused claims whose sample was shorter than another reused
        /// claim's on the same subject in the same run: a strict tail, at an
        /// offset past zero, rather than the shared list itself.
        reused_strict_tail: usize,
        reused_short_tail: usize,
        not_a_tail: usize,
        shared_refused: usize,
    }

    /// The review that reads once per subject is indistinguishable from the
    /// one that read per claim: the same ledger calls in the same order on
    /// the same sample bits with the same answers, the same trial spend and
    /// refutation register, the same pass, census and detail line, and the
    /// same problems in the same order — on worlds built to break the reuse.
    ///
    /// The falsifier gate is a capital-protection control. A reuse that was
    /// almost right would refute a claim that survived, or pass one that was
    /// refuted, on every cycle of the fast brain, and nothing downstream could
    /// tell. So this asserts its own premise as well: that the reuse fired for
    /// some claims, that each fallback fired for others, and that the worlds
    /// produced every verdict and both kinds of problem. A comparison over
    /// worlds where the reuse never ran would pass with the reuse deleted.
    #[test]
    fn reading_once_per_subject_changes_no_verdict_spend_count_or_problem() {
        let world = world();
        let predictions = predictions();
        let nows = [at(120, 2_400), at(200, 2_400), at(275, 2_400), at(362, 0)];
        let ledgers: [(&str, LedgerFactory); 3] = [
            ("an unbounded budget", || {
                TrialLedger::with_bounds(1_000_000, 256).expect("valid bounds")
            }),
            ("the default budget", TrialLedger::new),
            ("four families", || {
                TrialLedger::with_bounds(64, 4).expect("valid bounds")
            }),
        ];

        let mut paths = Paths::default();
        let mut derivation_problems = 0;
        let mut ledger_problems = 0;
        let mut not_finite = 0;
        let mut verdicts: BTreeSet<&'static str> = BTreeSet::new();

        for (label, ledger) in ledgers {
            let mut reference_book = Book {
                ledger: ledger(),
                ..Book::new()
            };
            let mut new_book = Book {
                ledger: ledger(),
                ..Book::new()
            };
            for now in nows {
                let context = format!("{label}, now {}", now.to_rfc3339());
                let outcome = StageOutcome::ran(Stage::Learn, 7, "seven things learned")
                    .with_problem("an earlier LEARN step's problem");

                let mut reference_calls = Vec::new();
                let reference_outcome = reference_review(
                    &mut reference_book,
                    &world,
                    &predictions,
                    now,
                    outcome.clone(),
                    &mut |hypothesis, sample, result| {
                        reference_calls.push(call(hypothesis, sample, result));
                    },
                );
                let mut new_calls = Vec::new();
                let mut reused_lengths: BTreeMap<String, Vec<usize>> = BTreeMap::new();
                let new_outcome = new_book.review_traced(
                    &world,
                    &predictions,
                    now,
                    outcome,
                    &mut |hypothesis, derivation, sample, result| {
                        match derivation {
                            Derivation::Closes => paths.closes += 1,
                            Derivation::Reused if sample.is_empty() => {
                                paths.reused_short_tail += 1;
                            }
                            Derivation::Reused => {
                                paths.reused_windows += 1;
                                let subject =
                                    hypothesis.split('-').next().unwrap_or("").to_string();
                                reused_lengths
                                    .entry(subject)
                                    .or_default()
                                    .push(sample.len());
                            }
                            Derivation::NotATail => paths.not_a_tail += 1,
                            Derivation::SharedRefused => paths.shared_refused += 1,
                        }
                        if let Ok(verdict) = result {
                            verdicts.insert(verdict.as_str());
                        }
                        new_calls.push(call(hypothesis, sample, result));
                    },
                );

                for lengths in reused_lengths.values() {
                    let longest = lengths.iter().copied().max().unwrap_or(0);
                    paths.reused_strict_tail +=
                        lengths.iter().filter(|len| **len < longest).count();
                }
                assert_same_calls(&new_calls, &reference_calls, &context);
                assert_eq!(
                    new_outcome, reference_outcome,
                    "{context}: the stage outcome differs"
                );
                assert_eq!(
                    format!("{:?}", new_book.ledger()),
                    format!("{:?}", reference_book.ledger()),
                    "{context}: the trial spend or refutation register differs"
                );
                assert_eq!(
                    format!("{:?}", new_book.last_pass()),
                    format!("{:?}", reference_book.last_pass()),
                    "{context}: the pass differs"
                );
                assert_eq!(
                    format!("{new_book:?}"),
                    format!("{reference_book:?}"),
                    "{context}: something else in the book differs"
                );

                derivation_problems += reference_outcome
                    .problems
                    .iter()
                    .filter(|problem| problem.contains("could not be derived"))
                    .count();
                ledger_problems += reference_outcome
                    .problems
                    .iter()
                    .filter(|problem| problem.contains("was not evaluated"))
                    .count();
                not_finite += reference_book
                    .last_pass()
                    .map_or(0, |pass| pass.leakage.not_finite);
            }
        }

        // The premise. Each of these is a path the comparison above has to
        // have crossed for its agreement to mean anything.
        assert!(paths.closes > 0, "no close claim was tested: {paths:?}");
        assert!(
            paths.reused_windows > 0,
            "the shared windows never answered a claim: {paths:?}"
        );
        assert!(
            paths.reused_strict_tail > 0,
            "no reused claim took a strict tail, so the offset was never past zero: {paths:?}"
        );
        assert!(
            paths.reused_short_tail > 0,
            "no reused tail was shorter than a window: {paths:?}"
        );
        assert!(
            paths.not_a_tail > 0,
            "no late arrival broke a tail, so the pointer check was never needed: {paths:?}"
        );
        assert!(
            paths.shared_refused > 0,
            "no claim fell back after a refused shared computation: {paths:?}"
        );
        assert!(
            derivation_problems > 0,
            "no claim's own volatility was refused, so no derivation problem was compared"
        );
        assert!(
            ledger_problems > 0,
            "the ledger refused nothing, so no ledger problem was compared"
        );
        assert!(
            not_finite > 0,
            "no non-finite close was withheld, so the tally was never compared"
        );
        for verdict in ["refuted", "survived", "undetermined", "budget_exhausted"] {
            assert!(
                verdicts.contains(verdict),
                "no claim was {verdict}, so that verdict was never compared: {verdicts:?}"
            );
        }
    }
}
