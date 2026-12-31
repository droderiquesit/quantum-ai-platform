## Part 7. Cognition (CO)

The cognition plane turns records into statements about the world that can turn out wrong: what
is probably true now, what comes next, what causes what, and what would have happened under
another choice. Every statement carries a range, the evidence it rests on, an expiry and, once
reality answers, a score. Without the plane the system sizes a coin flip like a measurement,
takes correlation for cause, meets the same situation twice as if it were new, and learns only
from what it did. Nothing here can place an order, set a size or widen a limit. A cognition
output reaches the decision plane as a scored input, or as a narrowing.

### 7.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| CO1 | World-model federation | Holds several scoped, scored, expiring models of the world side by side and records where they disagree | L2, L3 | built and tested |
| CO2 | Memory | Keeps what happened, what is true, how to do things and what the system is good at, all bounded | L2, L3 | partial |
| CO3 | Belief state and uncertainty | States every proposition as a probability with evidence, range and expiry, and measures whether the ranges hold | L0, L2 | partial |
| CO4 | Forecasting | Forecasts from base rates and scored ensembles, written down before the outcome | L2, L3 | partial |
| CO5 | Causal inference | Claims a cause only with a mechanism, a test that could refute it and named confounders | L2, L3 | partial |
| CO6 | Counterfactual learning | Scores the paths not taken, against the same costs as the paths taken | L2, L3 | partial |
| CO7 | Hypothesis generation | Turns surprises into typed, falsifiable claims and counts every trial | L2, L3 | partial |
| CO8 | Reasoning and the specialist panel | Puts scored specialists, critics and symbolic rules to work on a claim, under a deterministic veto | L2, L3 | partial |
| CO9 | Simulation, twins and adversaries | Simulates markets, its own effect on them and hostile behaviour, and measures the simulator's error | L3 | partial |
| CO10 | Ambient model mesh | Runs small background models that raise signals and wake deeper work | L2, L3 | partial |
| CO11 | Causal agency and intervention planning | Plans an action by its expected effect and measures the effect afterwards | L3 | partial |
| CO12 | The cognitive loop and planning | Runs the eight stages of a cycle inside time and cost budgets and hands envelopes to fast lanes | L2, L3 | partial |

### 7.2 How they connect

```
PE4 records, PE7 evidence, PE10 features            EX fills and refusals, MN4 attribution
        |                                                          |
        v                                                          v
  CO1 world models ----disagreement----> CO7 hypotheses      CO6 counterfactuals
        |      ^                              |   ^                |
        |      +------ CO5 causal edges <-----+   |                |
        v                    |                    |                |
  CO3 beliefs <--- CO4 forecasts <--- CO2 memory <-+---- outcomes -+
        |                |            CO9 twins --> CO6       CO10 signals --> PE11
        v                v            CO8 panel reviews theses from CO7
  CO12 loop (CO11 plans) ----> VS8 opportunities, DE2 sizing, DE3 construction
        |                                        |
        +--> signed priors and digests --> EX1   +--> RK0 keeps the veto over everything
```

### 7.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-AGENCY | 69 | 49 | 13 | 0 | 7 | 52 | 0 |
| R12-AMBIENT | 48 | 31 | 17 | 0 | 0 | 40 | 9 |
| R12-REASON | 41 | 20 | 21 | 0 | 0 | 36 | 0 |
| R12-WORLD | 69 | 38 | 29 | 2 | 0 | 56 | 1 |
| R13-REASON | 1 | 1 | 0 | 0 | 0 | 0 | 0 |
| R13-WORLD | 1 | 1 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 229 rows, 140 are complete as code and 184 are wired into a binary, but
10 are proven end to end, 9 of them in the ambient domain. Most of the machinery exists. What is
missing is the proof that any of it forecasts better than the price does.

### 7.4 Done when

- Every forecast and belief is in the event log before its outcome is knowable, and is scored
  after. The count of unscored resolved claims is zero.
- Over at least 400 independent resolved claims, 90% ranges hold between 87% and 93% of the time.
- A forecaster moves a size only after it beats the market's own price after costs (I17).
- Removing all of cognition's optional inputs leaves a running system that trades the same or
  smaller, never larger. A test switches each off and asserts it.
- A frozen copy from 90 days earlier, run in shadow on the same stream, scores worse than the
  current system on new events.
- With every outside model vendor switched off for 72 hours, routine work keeps at least 80% of
  its normal score.

### CO1 · World-model federation

| | |
|---|---|
| Lane | L2 feeds, scores and arbitrates the members each cycle. L3 spawns branches and researches disagreements. Nothing in L0 reads a world model |
| Takes | `MarketEvent` and two-time records from PE4; venue state from PE8; identities from PE6; evidence from PE7; causal edges from CO5; `EffectAttribution` from CO11 |
| Gives | `WorldModelState` to CO3, CO7, CO9, CO10, CO12 and PE11; `ModelDisagreement` to CO7, CO10 and RK4; both to the log; a narrowing multiplier in (0, 1) to DE2; information requests to PE11 |
| Waits on | Nothing |
| Sources | v10.1 §8; v12.0 §9; v14.0 §52, §65 |
| In the tree | built and tested. `backend/crates/services/qip-world-model/src/federation.rs` (`Federation`, `WorldModelSpec`, `Arbitration`); `backend/crates/services/qip-world-model/src/now.rs` (`NowBrain`); `backend/crates/runtime/qip-kernel/src/federation_stage.rs` (`FederationStage`, `NARROWING_SCHEDULE`) |
| Register | R12-WORLD, R13-WORLD |

**Why it exists.** One shared model cannot say "the models disagree", because there is no second
one, and an average hides that the system does not know. The tree records a near miss: the
federation was built and tested while nothing constructed it, so the cycle read one model.

**How it works.**
1. Members cover entity and causal graphs, hidden-state filters, market, microstructure and event
   models and a model of the system itself. A member joins only with a declared scope, evidence
   lineage, claimed Brier ceiling, cadence and expiry. A missing field is a refusal naming it.
2. Each cycle a member states a probability for a shared proposition with evidence fit, causal
   coherence and uncertainty. Predictive performance is computed: `1 - mean Brier`.
3. Under two views, or with any view unscored, arbitration asks for information. At a mean
   uncertainty of 0.8 or more it abstains.
4. A composite is the mean of the four, uncertainty counted as `1 - u`. A spread of 0.05 or
   less, or a leader 0.1 ahead, merges by composite weight. Otherwise branches stay live.
5. A spread of 0.2 raises one research task per open proposition and multiplies the
   instrument's cap by 0.75, and 0.4 by 0.5. No arm exceeds one.
6. A branch records parent and trigger. One on the wrong side of an outcome is closed and kept.
7. A member whose input stops expires, and its scope is reported uncovered. A new kind of
   member enters the same way, is scored in shadow and narrows nothing until KN3 passes it.

**Contract.**
```rust
// exists: qip_world_model::federation
pub fn register(&mut self, spec: WorldModelSpec, at: Timestamp) -> Result<()>; // on Federation
pub fn arbitrate(&mut self, proposition: &str, now: Timestamp) -> Result<Arbitration>;
pub struct Disagreement { pub views: Vec<ScoredView>, pub spread: f64 }
pub enum Decision { Branch, Merge, Abstain, RequestMoreInformation(InformationRequest) }
// exists: qip_contracts::world_model
pub type WorldModelState = Validated<WorldModelStateFields>;
pub type ModelDisagreement = Validated<ModelDisagreementFields>;
```
- A merged probability is never returned without its disagreement. An unscored model has no
  default weight.
- Absence of a view is not disagreement and narrows nothing.
- A model's own conclusion is marked derived and never counts as independent evidence for itself.

**State and bounds.** 32 instruments per pass, 8 live branches, 7-day member leases, and a
forecast unanswered after 8 passes is abandoned on the record. The journal is drained into the
event log each cycle. The NOW Brain holds at most 4,096 variables and 128 particles per filter.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Members share one source and agree falsely | Counts views over one evidence lineage as one view | PE7, GR2 |
| Stale world model | Belief ages past its horizon and sizes are halved, never raised | CO3, DE2 |
| A quantum result is cited as causal evidence | The causal graph refuses the citation and counts it | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Disagreement survives | Two opposed members yield both views and a spread; returning only the average fails the test | Now |
| Narrowing cannot widen | Every spread from 0 to 1 yields a multiplier of at most 1 | Now |
| Shared lineage is one view | Two members over one source count as one | Once built |
| The population beats one model | Weighted Brier over resolved propositions is below the best single member's, at 95% confidence | 500 resolved propositions per scope |

**Build steps.**
- [x] Declaration, scoring, arbitration, lineage and the journal
- [x] Kernel stage with simple statistical members and the narrowing schedule
- [x] NOW Brain filters emitting `WorldModelState` and `ModelDisagreement`
- [ ] Count views that share evidence lineage as one in the spread and in the merge
- [ ] A market-twin member from CO9 and a microstructure member, each scored in shadow
- [ ] A report of each member's leave-one-out contribution, and retirement after two poor periods

### CO2 · Memory

| | |
|---|---|
| Lane | L2 writes and recalls inside the cycle. L3 consolidates. L0 never retrieves |
| Takes | Hypotheses, market state and decisions from CO12 and CO8; fills from EX4; outcomes from CO6; causal context from CO5; `KnowledgeDelta` from GR6 |
| Gives | `Episode` and precedents to CO3, CO4, CO8 and GR5; lessons and procedures to CO8 and GR4; `EpisodicDigest` to EX1 |
| Waits on | Nothing |
| Sources | v10.1 §10; v12.0 §9; v14.0 §51, §52 |
| In the tree | partial. `backend/crates/libs/qip-ai/src/memory/store.rs` (`EpisodicMemory`), `backend/crates/libs/qip-agents/src/memory.rs` (`ResearchMemory`, `Procedure`), `backend/crates/services/qip-learning-engine/src/self_model.rs` (`SelfModel`), `backend/crates/runtime/qip-kernel/src/central/episodic.rs`. I found no path that rebuilds episodic memory from the log at start-up |
| Register | R12-WORLD, R12-REASON |

**Why it exists.** Streaming estimators forget by construction. A weighted covariance cannot
answer "have we seen this before, and what happened?". A lesson that is not stored is paid for
again, and a store with no bound ends the process that holds it.

**How it works.**
1. Four memories, each with one job. What happened is the event log. What is true is the world
   model. How to do things is skills as code with tests. What it is good at is the self-model.
2. An `Episode` holds instrument, regime, measured market state, causal edges, findings,
   analyst stances, claim, decision, outcome, and two times: true at, and knowable at.
3. An episode is written for every material action, veto, surprise and regime change, with a
   sparse sample of calm. Surprise is computed from claim and outcome, never typed in.
4. Retrieval is locality-sensitive hashing over a fixed 40-number encoding: 4 tables of 6 bits,
   at most 256 candidates, exact ranking among them. It returns only episodes knowable strictly
   before the caller's instant, and two builds of the same data recall in the same order.
5. At capacity the sampler gives up one episode per insert. Surprise of 100 basis points or more
   is held for its information, up to half the store. Evicted near-duplicates fold into a count.
6. Consolidation promotes a lesson only with support from independent episodes by more than
   one contributor. A procedure needs 3 correct episodes, and is versioned.
7. The fourth memory decides how far the system trusts itself. With fewer than 10 graded
   outcomes a component has no estimate, and where there is no record it bets nothing.
8. On restart the working memories are rebuilt from the log, in order. A rebuilt store recalls
   the same neighbours as the one that stopped.

**Contract.**
```rust
// exists: qip_ai::memory
pub fn remember(&mut self, episode: Episode) -> Result<()>; // on EpisodicMemory
pub fn recall(&self, query: &EpisodeQuery, now: Timestamp, k: usize) -> Recall;
// new
pub fn rebuild_memory(records: &[LogRecord], capacity: usize) -> Result<EpisodicMemory>;
```
- Memory is a working set over the log, never a second source of truth. Where they differ the
  log is right and the memory is rebuilt.
- There is no read path that ignores `known_at`.
- A conclusion the system produced is marked as its own and is not evidence for itself.
- A recalled precedent informs a belief. It does not rewrite a confidence by itself.

**State and bounds.** 4,096 episodes, 32 retained members per abstraction, 256 procedures with
16 versions each, 128 outcomes per self-model component and 512 components. The log keeps what
memory drops.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A process restarts and memory is empty | Reports no precedent, ships no digest, and cells pause recognition-dependent strategies | RK8 |
| An outcome leaks before it was knowable | The record is refused, not re-dated | PE4, KN3 |
| Nothing has resolved for longer than the digest's life | The digest reads stale and the pause returns | EX1 |
| A memory of bad days crowds out normal ones | The half-store cap on surprising episodes holds | GR2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| No look-ahead | Recall one nanosecond before `known_at` returns nothing; removing the filter fails | Now |
| Deterministic recall | Two stores built from one sequence return identical neighbours | Now |
| Restart changes nothing | A store rebuilt from the log answers 100 queries identically | Once built |
| Recall earns its keep | Forecasts with precedents have a lower Brier score than without, at 95% confidence | 500 resolved claims |

**Build steps.**
- [x] Bounded episodic store, surprise sampling, leak-proof recall and the digest producer
- [x] Lessons, versioned procedures and the self-model with a minimum sample
- [ ] Journal each resolved episode and rebuild the store from the log at start-up
- [ ] A test that a risk-gate veto and a regime change each write an episode
- [ ] With and without precedent: score both forecasts on the same claims and publish the gap

### CO3 · Belief state and uncertainty

| | |
|---|---|
| Lane | L2 forms, scores and ships beliefs. L0 applies only what a signed pack says, including the fall-back when it is stale |
| Takes | Evidence from PE7; views from CO1; forecasts from CO4; precedents from CO2; edges from CO5; derivations from CO8; `MarketStatePack` from PE10; data quality from PE5 |
| Gives | `BeliefState` to CO4, CO8, DE2, DE3, RK5, VS8 and, as priors with a time to live, EX1; reliability tables to GR2 and KN3 |
| Waits on | Nothing. Full weight in sizing waits on KN3 accepting a calibration record |
| Sources | v10.1 §11; v12.0 §9; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-contracts/src/policy.rs` (`BeliefState`, `UncertaintyType`); `backend/crates/services/qip-reasoning-engine/src/bayes.rs` (`update`, `attenuate`); `backend/crates/services/qip-learning-engine/src/feedback.rs` (`CalibrationReport`); `backend/crates/runtime/qip-kernel/src/central/belief.rs`. I found no sizing path that applies the report's `confidence_adjustment`, and no cell reads a prior's value |
| Register | R12-WORLD, R12-REASON |

**Why it exists.** A point estimate cannot tell a measurement from a coin flip, so both get the
same size. "No evidence" and "conflicting evidence" also look alike, yet one asks to abstain.

**How it works.**
1. A belief is a falsifiable proposition with a distribution, evidence, causal path,
   confidence, kind of uncertainty and expiry.
2. From the prior, add each item's `atanh(weight)` in log-odds, at most 2 per item, discounted by
   `sqrt(distinct origins / items)`. A weak mechanism pulls back toward the prior, not zero.
3. Split the uncertainty. Aleatoric noise asks for a smaller bet. Epistemic ignorance asks for
   evidence, priced by PE11. Model uncertainty asks for a rival model (CO1).
4. Write the predicted 90% range to the log before the outcome is knowable. Score it after with
   Brier, log score and coverage, by claim class, source, horizon and regime.
5. A reliability table buckets stated probability against what came true. Its correction only
   lowers size, past 50 resolved claims and a gap over 10%.
6. A belief decays by expiry, not drift. One day without a new one reads stale and a cell
   halves its size. Never formed reads unavailable.
7. No evidence gives the prior and abstention. Conflict gives a wide distribution, a smaller
   size and a task for CO7.

**Contract.**
```rust
// exists: qip_contracts::policy
pub struct BeliefState { /* proposition, evidence_set, causal_path, confidence,
    uncertainty_type, expires_at */ }
pub enum UncertaintyType { Aleatoric, Epistemic, Model }
// exists: qip_reasoning_engine::bayes
pub fn update(prior: f64, evidence: &[EvidenceStrength]) -> BeliefUpdate;
// new
pub struct ReliabilityRow { pub claimed_bp: u32, pub resolved: u64, pub came_true: u64 }
```
- Confidence is arithmetic over evidence and record (ADR 0005). Nobody types it in.
- A belief with no evidence, no path or a past expiry is refused.
- A stale belief narrows. A producer with no belief ships none, not a neutral default.

**State and bounds.** Open beliefs are the unresolved drafts, capped by the prediction history.
Shipped priors live for the slot's time to live, five minutes. Scores are windowed per
component and recomputable from the log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Overconfidence: claimed 80%, true 60% | Shrinks size through the reliability table and names the class | GR2, KN3 |
| Beliefs stop forming | Sizes are halved by the degradation table | RK8, DE2 |
| An input weight or base rate is out of range | Refuses it, naming the field (the tree clamps today) | PE5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Stale cannot enlarge | For every belief age the multiplier is at most 1 | Now |
| Copies are discounted | Ten items of one origin move the posterior less than ten origins | Now |
| Ranges hold | 90% ranges cover 87% to 93% of outcomes; 400 gives about 3 points either side at 95% | 400 independent resolved claims |
| Correction helps | Corrected confidences beat raw ones on Brier score on later claims | 200 claims after fitting |

**Build steps.**
- [x] The contract, log-odds update, origin discount and calibration report
- [x] Priors produced and stamped with their oldest member; stale beliefs halve size
- [ ] Refuse an out-of-range weight or rate in `update` and `BaseRate::new`, not clamp it
- [ ] Reliability table per claim class, on the log and the owner's page
- [ ] Apply the correction in DE2's sizing, narrowing only, behind the 50-claim bar
- [ ] Coverage scoring of every written range, by horizon and regime

