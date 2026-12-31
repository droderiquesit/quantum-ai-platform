### GR4 · Curriculum and active learning

| | |
|---|---|
| Lane | L3 raises, ranks, budgets and closes. L2 holds back the probe budget each cycle. L0 never waits on any of it |
| Takes | Gaps and weak spots from GR1, GR3, GR5, CO3, CO6 and RK4; refusals from DE1; residuals from EX4 and EX8; `AmbientSignal` from CO10 |
| Gives | `GapSignal` to GR6, PE1 and PE6; `CurriculumItem` to GR5 and GR6; acquisition work to PE11 and PE1; training work to GR5; tool and specialist work to GR6 and GR8; closure verdicts to GR1 and GR2 |
| Waits on | Nothing to rank and research. A probe that needs an order waits on Door 3, and until then is held capital and a recorded question |
| Sources | v10.1 §13; v12.0 §22, §23, §27; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/services/qip-expansion` (`raise`, `classify`, `Criteria::score`, `ResearchQueue`, `ExpansionDesk`, `MetaIntelligence`) runs in `backend/crates/apps/qip-deepbrain/src/research.rs`; probes in `backend/crates/runtime/qip-kernel/src/exploration.rs` and `backend/crates/services/qip-capital/src/exploration.rs`. No check shows that a closed item closed its gap, the queue has no saved form, and nothing takes a probe up |
| Register | R12-EXPAND, R12-AMBIENT |

**Why it exists.** A system that learns only from trades it happened to take learns from a biased
sample. The opposite failure is busy research: items closed because the complaint went quiet.

**How it works.**
1. Detectors read measured state (hit rate by class, refusal clusters, unexplained residuals,
   drift, coverage, contradictions). Each emits one observation naming what is lacking.
2. `classify` gives it one of nine gap classes. Evidence naming two lacks is split into two
   signals; evidence naming none is refused. There is no default class.
3. Before it is ranked, each gap is priced: the change in ln(W) it is expected to buy, as a 90%
   predicted range, against its cost. A gap nobody can price says so and ranks on information
   gain alone, in a separate, capped share of the budget.
4. Rank: `feasibility x (value / cost) x (information gain + uncertainty removed) x boosts`.
   Novelty only multiplies, so novelty alone is worth nothing. An unlicensed source, an
   ineligible jurisdiction or a question already found null is refused, not ranked low.
5. A compute market grants units by marginal value per cost, dividing by `k + 1` for the `k`-th
   unit; a quantum unit needs its classical baseline funded (ADR 0006). One grant in ten goes
   to an item drawn by a seeded, logged random choice: the control for the ranking.
6. Probes are the active half. The book picks the unknown with the highest upper confidence bound
   on value of resolving it, holds the money out of sizing, and expires it unless taken up.
7. Every item states at admission its metric, baseline and predicted range. Fresh records then
   score it `closed`, `not closed` or `unmeasured`; a gap that only stopped being raised is
   `unmeasured`. `not closed` twice records a null until new evidence is cited.

**Contract.**
```rust
// exists: qip_contracts::expansion (GapSignal, CurriculumItem, GapClass)
// exists: qip_expansion::curriculum
pub fn admit(&mut self, candidate: Candidate, bounds: &Bounds<'_>) -> Result<State>;
pub fn schedule(&mut self, budget: Budget) -> Result<Round>;
pub struct ClosureCheck { pub metric: String, pub baseline: f64,
    pub predicted: (f64, f64), pub min_samples: u32 } // new
pub enum ClosureVerdict { Closed, NotClosed, Unmeasured } // new
```
- A missing ranking input is refused by name, never read as zero.
- A started item permits research spend and nothing else: no order, size or limit (I3, I8).
- No trading crate depends on the expansion crate: a stalled queue cannot stall a cycle.

**State and bounds.** 1,024 queued items (full refuses); 64 closed ones kept; 512 bids a round of
64 units each; 24 sweeps for a started item. The event log is the record.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Detectors state no money, so priorities tie at zero | Ties break by question text, which replays; step 3 counts the unpriced share and reports it | GR1 |
| The process restarts | Rebuilds the queue from the journal (to be built) | PL8 |
| A tool is missing, or work stops paying | Blocks the item and queues the tool build; retires unpaying work and scales its later bids | GR8, GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Budget and quiet | Over-budget items defer by name; a quiet gap with no fresh sample reads `unmeasured` | Now |
| Ranking beats chance | Ranked items close more gaps than random ones, at 95% confidence; gains land in their predicted ranges | 100 closed items of each |

**Build steps.**
- [x] One classified signal per observation; eleven-input ranking; budgeted queue; compute market
- [x] Detectors and desk run in the deep brain; probe budget held out of deployable capital
- [ ] Price every detector's gap, and report the unpriced share
- [ ] `ClosureCheck` at admission and the three-way verdict at close
- [ ] The random-control grant, journaled with its seed
- [ ] Journal the queue and rebuild it on start; feed probe re-measurements to GR1

### GR5 · Continuous learning and evaluation

| | |
|---|---|
| Lane | L0 adapts weights inside an approved structure; L2 updates calibration and scores; L3 fits and compares; L5 runs the frozen copy and the outage test |
| Takes | Point-in-time records from PE4 and PE9; `Episode` and `LedgerEvent` outcomes, declined paths from CO6; drift from GR3; `CurriculumItem` from GR4 |
| Gives | Candidate models with their evidence to VS5 (which packs `ModelPack`) and KN3; scores to GR1 and GR2; rollbacks to VS6; misses to GR4 |
| Waits on | KN3 for a sealed holdout and its signed verdict. Nothing to train, score or shadow |
| Sources | v10.1 §21; v12.0 §22; v13.0 §37; v14.0 §51, §52, §68 |
| In the tree | partial. `LearningDesk` in `backend/crates/apps/qip-deepbrain/src/learning.rs` fits, shadows, promotes and rolls back with `backend/crates/services/qip-training` (`split_at_fraction`, `SkillPolicy`); `backend/crates/runtime/qip-kernel/src/model_serving.rs` (`promote_model`); LEARN scores claims in `backend/crates/runtime/qip-kernel/src/platform.rs` (`calibrate_resolved`, `learn_from`). `champion_challenger` in `backend/crates/services/qip-frontier-ai/src/evaluation.rs` is linked by no binary. No sealed holdout, frozen copy or outage test; models are not scored walk-forward |
| Register | R12-MODEL, R13-MODEL |

**Why it exists.** A model judged by its own trainer looks better while the system gets worse.
This tree once had a drift check that could not fire, because nothing running fitted a model.

**How it works.**
1. Test, then train: each new event is forecast and recorded, scored when it resolves, and only
   then learned from. This prequential score is the daily measure of skill.
2. Training rows are point-in-time. A feature reads only what was knowable at its instant, the
   label lies strictly after it, and a model is fitted only on rights that permit training.
3. Folds are walk-forward, purged by the label horizon and embargoed. A random split of a time
   series is refused.
4. Each retraining replays old cases by kind of period. Better on new and worse on old joins
   the GR2 blend. KN3 counts every candidate tried and deflates the winning margin by it.
5. Promotion needs, in order: held-out skill (R^2 at least 0.05 on 30 or more rows); four tests
   the kernel runs itself (replay, calibration, classical baseline, risk envelope); a recorded
   trial, or 3 shadow rounds won on fresh rows; then KN3's verdict on rows nobody else read.
6. A promoted model runs beside the one it displaced. Drift past its threshold, a score outside
   its predicted range or a refuted regime check restores the predecessor at once. A second
   demotion retires it. Protection moves first and is judged after (I14).
7. Each quarter the judge freezes a full copy of the system. It runs in shadow on the same
   stream. Today's system must beat it on events after the freeze: paired loss difference, 90%
   block-bootstrap interval above zero.
8. Each quarter every outside model vendor is switched off for 72 hours. Routine work must keep
   at least 80% of its normal score. A failure sends the gap to GR4 and GR7.

**Contract.**
```rust
// exists: qip_kernel::model_serving::Platform::promote_model; qip_ai::registry::PromotionTests
// exists: qip_ai::registry::MIN_SHADOW_ROUNDS = 3
pub struct FrozenCopy { pub digest: String, pub frozen_at: Timestamp } // new
pub struct PairedScore { pub events: u64, pub diff_90: (f64, f64) }    // new
pub fn beats(score: &PairedScore, min_events: u64) -> Result<bool>;    // new
```
- The trainer never states its own pass: the runner computes every verdict from the artifact.
- The holdout's rows never reach a trainer; only the verdict returns, and each look is counted.
- A promoted model changes outputs only. It cannot change a limit or a check (I3, I8).

**State and bounds.** The current window; a capped replay sample per regime; each card's lineage
and reference sample; two quarters of frozen copies; licensed inputs of 12 months of runs (PL5).
A run whose inputs would not fit does not start.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too few held-out rows | Registers the fit as unproven; it informs no decision | GR1 |
| Trainer or outside provider down | Installed models serve on; training work queues, bounded | PL8 |
| A degraded model has no predecessor | Refuses it decisions and uses the classical baseline | RK4 |
| The frozen copy wins | Reports "has not learned", whatever profit says, and stops loosening | GR10, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No look ahead | A planted feature that reads one bar late is refused; removing the purge fails the test | Now |
| Gate holds | A candidate missing any of the four tests is refused; dropping one check fails the test | Now |
| Learning, not luck | Today's system beats the 90-day copy two quarters running | 2 quarters |
| Own capability | The 72-hour score is 80% or better, twice, a quarter apart | 2 quarters |

**Build steps.**
- [x] Time-ordered holdout, skill policy, campaign record, shadow period, drift rollback
- [x] Four kernel-run promotion tests; LEARN calibration of resolved claims
- [ ] Walk-forward, purged evaluation in `LearningDesk`, using `WalkForward` in `qip-numerics`
- [ ] The regime-kept replay sample and the old-case regression check
- [ ] Sealed holdout and look counter in the judge (with KN3)
- [ ] Frozen-copy manifest, shadow run and paired score; then the outage drill
