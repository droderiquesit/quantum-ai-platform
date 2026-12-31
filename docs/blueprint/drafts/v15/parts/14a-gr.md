## Part 14. Growth (GR)

The growth plane is how the system gets better at the other nine: it keeps a scored record of its
own skill, decides whom to believe, notices when that record has stopped applying, chooses what to
learn next, and changes itself through the judge. Without it the system repeats its mistakes at
full weight, trusts a model that was right about a market that no longer exists, and counts a
lucky quarter as learning. Everything this plane produces may lower a weight or propose a change.
None of it widens a limit, raises an autonomy level or opens a door (I8, I14).

### 14.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| GR1 | Self-model | Keeps the scored record of where each component of the system is reliable, thin or blind | L2 | partial |
| GR2 | Trust weighting and meta-learning | Sets the weight of each model and source by scored skill, and learns which learner to trust where | L2, L3 | partial |
| GR3 | Drift watch | Detects change in inputs, in the input-outcome link and in performance, and narrows trust | L2, L3 | partial |
| GR4 | Curriculum and active learning | Turns gaps into ranked, budgeted things to learn and checks that each one closed | L3 | see entry |
| GR5 | Continuous learning and evaluation | Trains on point-in-time data and promotes only what beats the current and frozen systems out of sample | L3, L5 | see entry |
| GR6 | Intelligence expansion engine | Builds missing capabilities from recorded gaps, inside budgets and permits | L3, L5 | see entry |
| GR7 | Own weights and distillation | Compiles slow, rented answers into small fast models the system owns | L3 | see entry |
| GR8 | The factory: building itself | Writes changes to the system and submits them to the judge | L5 | see entry |
| GR9 | Healing itself | Finds its own faults and repairs them within bounds | L2, L5 | see entry |
| GR10 | The self-advancement loop | Finds the weakest layer, proposes an improvement, and scores its own estimate of what would help | L5 | see entry |

### 14.2 How they connect

```
CO6 scored outcomes, MN4 attribution, DE1 and RK refusals         PE10 features
                     |                                                 |
                     v                                                 v
                GR1 self-model ------> GR2 trust weights <------- GR3 drift watch
                     |                        |                        |
                     |                        v                        v
                     |              CO3 belief, CO4 blend     RK4, RK5, DE2 (narrow only)
                     v                                                 |
                GR4 curriculum <---------------------------------------+
                     |  CurriculumItem
                     v
                     GR5 training, GR7 distillation --> VS5 packs --> KN3 judge --> VS4 ladder
                     GR6 expansion, GR8 factory, GR9 healing -------> KN3 judge
                     GR10 loop: reads every layer's proof, picks the weakest, scores the pick
```

### 14.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-AMBIENT | 48 | 31 | 17 | 0 | 0 | 40 | 9 |
| R12-EXPAND | 68 | 32 | 35 | 1 | 0 | 55 | 3 |
| R12-MODEL | 81 | 37 | 41 | 2 | 1 | 61 | 0 |
| R13-MODEL | 6 | 6 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 203 rows, 106 are complete as code and 156 are wired into a binary, but
12 are proven end to end, none of them in the model domains. The plane has much of its
machinery and little evidence that the machinery has made anything better.

### 14.4 Done when

- Every forecast is recorded before its outcome is known and scored after. A replay from the event
  log alone rebuilds every trust weight and every competence figure in force at any instant.
- The current system beats the frozen copy from ninety days earlier on new events, two quarters in
  a row.
- A test proves that no output of GR1 to GR10 can raise a limit, a ceiling or an autonomy level.
- Planted data, concept and performance changes are each detected, and size is cut before the
  planted loss in at least half of them.
- With every rented model switched off for 72 hours, routine work keeps at least 80% of its score.
- Ten changes in a row that the plane chose are promoted or removed with their predictions scored.

### GR1 · Self-model

| | |
|---|---|
| Lane | L2: the LEARN stage charges outcomes and REASON reads the factors. L0 sees none of it |
| Takes | Scored outcomes (`Evaluation`) and resolved forecasts from CO6 and CO4; data freshness from PE8; halt state from RK8; drift readings from GR3 |
| Gives | Evidence factors and withheld origins to CO8; a freshness row that narrows DE2; competence and thin cells to GR2 and GR4; the record shown by PL11 |
| Waits on | Nothing. It behaves the same in shadow and with real money |
| Sources | v10.1 §13; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-learning-engine/src/self_model.rs` (`SelfModel`, `CapabilityEstimate`, `withheld_origins`), fed by `Platform::learn_from` in `backend/crates/runtime/qip-kernel/src/platform.rs` and served by `backend/crates/apps/qip-api/src/self_model_views.rs`. No coverage of predicted ranges, no map by market, task and horizon |
| Register | R12-MODEL, R12-WORLD |

**Why it exists.** Before the module existed, a component that had been wrong sixty times in a row
contributed to the sixty-first thesis at full weight, because nothing kept a record. The record is
built only from graded outcomes. What a model says about its own confidence is an input to be
scored, never a statement about its skill.

**How it works.**
1. Before an outcome is knowable, the forecast is logged with its component, domain cell, horizon,
   probability and, for a quantity, its 90% range. On resolution each contributor is charged
   once. An inconclusive verdict, or a forecast of exactly 0.5, charges nothing.
2. Each component keeps its last 128 graded outcomes. Under 10 there is only a refusal naming the
   count. From 10, `accuracy = (hits + 2) / (n + 4)`, shrunk toward one half.
3. Once each half of the window holds 10, a newer-half mean Brier score worse by more than 0.05
   lowers the weight to the lower of window and newer-half accuracy.
4. Competence is mapped by (component, sector, horizon, regime). A component graded elsewhere but
   never in this sector is blind there and keeps at most half the weight grading would give.
5. Each cell keeps ten probability bins, `ECE = Σ (n_b / n) |hit_b - p_b|`, and coverage, the
   share of results inside the predicted 90% range, healthy from 87% to 93%.
6. A halt, a stale or drifted input and a stopped feed are part of the record. Evidence from a
   stale or drifted input is withheld, weight zero, with the reason.
7. No record means no capital. Unmeasured evidence may stay in the shadow book to earn a record,
   but a claim with only unmeasured support is sized at zero by DE2.

**Contract.**
```rust
// exists: qip_learning_engine::self_model
impl SelfModel {
    pub fn estimate(&self, key: &ComponentKey) -> Result<Capability>;
    pub fn factor(&self, key: &ComponentKey) -> Option<f64>; // None: no record
}
pub struct CompetenceCell { key: ComponentKey, sector: String, horizon: Duration,
    graded: usize, brier: f64, covered_90: Option<f64> } // new
```
- A thin record is an error or `None`, never 0.5. "Measured at chance" and "not measured" differ.
- Every factor is in (0, 1] or zero with a reason. Nothing here can lift a weight above one.
- A worsening applies at once. An improvement waits for the window to catch up.

**State and bounds.** At most 512 components of 128 outcomes each, the least recently updated
evicted, ties by key. The cycle journal holds changes to sample counts and prior share
(`SelfModelJournal::replay`). It does not yet hold enough to rebuild accuracy after a restart, and
the model is constructed empty at assembly.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Newest graded outcome older than 7 days | The self-model row reads stale and sizing narrows | DE2 |
| A production model is past its drift threshold | The row reads no better than stale, however fresh the outcomes | DE2, GR3 |
| A restart empties the record | Every component reads unmeasured and, by step 7, takes no capital | PL8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Thin means silent | Nine outcomes give no estimate; ten give one; moving the minimum fails the test | Now |
| Drift only lowers | A worse newer half lowers the weight; an improved one leaves it | Now |
| Replay rebuilds it | A restart from the log gives the same factors, cell for cell | Now |
| Ranges mean what they say | Coverage of 90% ranges lies between 87% and 93% | 400 resolved ranges per cell pool |
| The record predicts | Cells rated in the top third score better on their next outcomes than the bottom third | 300 later outcomes |

**Build steps.**
- [x] Bounded graded windows, shrunk estimate, Brier-halves discount, blind spots by sector
- [x] Stale, drifted and stopped-feed withholding; journal of readings; read-only API view
- [ ] Journal graded outcomes, rebuild the model from the log at start, prove equality
- [ ] Predicted range on each quantity forecast and coverage per cell
- [ ] `CompetenceCell` by sector, horizon and regime, with the ten-bin calibration table
- [ ] Zero size in DE2 for a claim with no measured support

### GR2 · Trust weighting and meta-learning

| | |
|---|---|
| Lane | L2 weighs each question and settles each outcome. L3 learns which model class works where |
| Takes | Independent forecasts from CO4 and CO8; outcomes from CO6; `EffectAttribution` from CO11; competence from GR1; drift from GR3; market prices from PE8; cost from MN3 |
| Gives | Weights to CO3 and CO4; compute shares to VS6; class choice to GR5; promotion findings to KN3; scorecards to PL11 |
| Waits on | KN3 before a weight that nothing reads today reaches a decision |
| Sources | v10.1 §15; v12.0 §22; v13.0 §37; v14.0 §52, §65 |
| In the tree | partial. `backend/crates/services/qip-learning-engine/src/tournament.rs` (`Tournament::influence`) and `forecast_market.rs` (`ForecastMarket::settle`), run by `backend/crates/runtime/qip-kernel/src/model_tournament.rs` as advisory records; class choice in `backend/crates/apps/qip-deepbrain/src/learning.rs` |
| Register | R12-MODEL, R13-MODEL |

**Why it exists.** An equal vote lets a useless model dilute a good one, and a hand-set weight
keeps trusting a model after it has stopped working. Ten copies of one model are also one
opinion, not ten. Weight has to be earned, lost, and specific to the conditions.

**How it works.**
1. Forecasters answer the same question independently, filed under the regime at opening. The
   market price or calibrated base rate is the anchor the blend leaves only on earned skill (I17).
2. Each holds synthetic credits, never money. On each question it stakes 5% and gains
   `stake x ln(p / p_agg)`, losing at most the stake: a multiplicative weights update.
3. Influence is a product of factors in (0, 1]: credit share, `1 - ECE`, information added with it
   left out, cost, latency and predicted survival in this regime. It is normalised to one.
4. Identical stated distributions count as one cluster, so a clone earns nothing extra.
5. Small samples shrink to equal weight: `w = (1 - λ) w_equal + λ w_earned`, `λ = n / (n + 30)`,
   `n` being resolved questions in this regime. No record at all means equal weight.
6. A new forecaster is on probation until 10 resolved questions with mean Brier under 0.5. A
   verifier's refutation blocks it.
7. Meta-learning scores each (model class, regime). A challenger class replaces the baseline only
   on an established record with a higher shrunk score. A new venue starts from shrunk priors of
   similar ones, which its own outcomes replace.
8. Weighted and equal blends are scored side by side. If weighting is not better over the stated
   sample, the equal blend is used.

**Contract.**
```rust
// exists: qip_learning_engine::tournament and ::forecast_market
impl Tournament {
    pub fn influence(&self, regime: &str) -> BTreeMap<String, InfluenceWeight>;
    pub fn aggregate_weights(&self, question: &str, regime: &str)
        -> Result<(BTreeMap<String, f64>, bool)>; // false: equal, nothing earned
}
pub fn shrink_to_equal(earned: &BTreeMap<String, f64>, graded: usize)
    -> Result<BTreeMap<String, f64>>; // new
```
- Weights are non-negative and sum to one. A weight changes a blend, never a size or a limit.
- Credits have no conversion to any money type.
- Every factor can only reduce a forecaster relative to its credit share.

**State and bounds.** At most 4,096 forecasters, 1,024 open questions, 128 scores per forecaster
per regime, 32 regimes and 256 research tasks. Expired forecasters are evicted first.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Nobody has earned influence on a question | Equal weights, and the record says nothing was earned | CO3 |
| Every specialist has been wrong in this regime | No attention is allocated, and it says so | GR4 |
| The weighted blend trails the equal blend | Falls back to equal weights and raises a gap | GR4, KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A clone gains nothing | Two identical forecasters each lose influence for adding no information | Now |
| Small samples stay near equal | At 3 resolved questions no weight differs from equal by more than 10% of equal | Now |
| Weighting pays | The weighted panel beats the equal blend and the best single model on Brier score, 95% confidence | 300 resolved questions |
| Regime choice pays | Class picked by regime beats the baseline class on later outcomes | 100 outcomes per regime |
| No authority leaks | No path from a weight to a limit, a size or an order; a mutation adding one fails a test | Now |

**Build steps.**
- [x] Tournament, credit market, information and cost factors, probation and blocking
- [x] Weighted and equal Brier scored side by side; class choice by regime in the deep brain
- [ ] `shrink_to_equal` with `λ`, replacing the all-or-nothing switch to earned weights
- [ ] The market price entered as the anchor forecaster on every priced question
- [ ] Fall back to equal weights when the measurement turns against weighting
- [ ] Warm-start priors for a new venue, tested against a cold start
- [ ] Feed the blend to CO3 as one scored input, through KN3

### GR3 · Drift watch

| | |
|---|---|
| Lane | L2 measures inputs each cycle and narrows at once. L3 compares models, retires and refits. L0 only applies the number it was shipped |
| Takes | Feature windows from PE10; per-outcome losses from CO6; records from GR1; regime from RK5; data faults from PE5 |
| Gives | Drift readings to GR1, GR2, RK4 and RK5; narrowing multipliers to DE2; rollbacks to VS5; lasting drift to GR4, as a gap |
| Waits on | Nothing. A tighter protection may act first and be judged after (I14) |
| Sources | v10.1 §21; v13.0 §37; v14.0 §51, §65 |
| In the tree | partial. `backend/crates/libs/qip-ai/src/evaluation.rs` (`DriftReport::compare`), `backend/crates/services/qip-training/src/estimators.rs` (`drift_against`, `degraded_models`), `roll_back_degraded` in `backend/crates/apps/qip-deepbrain/src/learning.rs`, `observe_model_drift` in the kernel. CUSUM exists only in discovery: `StructuralBreakDetector` in `backend/crates/services/qip-opportunity-engine/src/detector.rs`. No test of the input-outcome link |
| Register | R12-MODEL, R12-RISK |

**Why it exists.** A model is right about the period it was fitted on. When inputs move, or the
link from inputs to outcomes changes, it goes on answering with the same confidence. Waiting for
the profit and loss to show it means paying for the discovery in full.

**How it works.**
1. Data drift: bin on the reference quantiles, ten bins, and compute
   `PSI = Σ (c_i - r_i) ln(c_i / r_i)`. Under 0.1 is stable; above 0.25 is material. A mean
   shift over one reference standard deviation also counts.
2. Under 500 observations in either window the reading is "unmeasured". With ten bins, sampling
   noise alone averages about `9 (1/n_r + 1/n_c)`, which at 200 each is already 0.09.
3. Performance drift: a Page-Hinkley test on each model's loss `x_t`,
   `m_t = Σ (x_t - mean_t - δ)`, alarm when `m_t - min m > h`. The Brier-halves test of GR1 runs
   beside it.
4. Concept drift: two-sided CUSUM on standardised residuals, winsorised at 2, slack 0.5,
   alarm at 8, split by input cell. Residuals that move while inputs do not mean the link changed.
5. The reference window moves only after a successful refit, never because a reading was taken.
6. A detection acts in this order: widen uncertainty and shrink size; withhold the drifted input;
   weight recent data more; refit; switch to the model kept for this kind of period; retire.
7. A production model past its threshold is refused a decision, then rolled back to the model it
   displaced. With no predecessor it stays refused.
8. `δ` and `h` are set for one false alarm per model per quarter, on a replay of history. With
   many series, alarms are controlled for false discovery rate before anything is retired.
9. Every alarm records the edge it expected to forgo. CO6 scores it, and thresholds move only
   through KN3.

**Contract.**
```rust
// exists: qip_ai::evaluation::DriftReport { population_stability_index, .. }
pub enum DriftKind { Data, Concept, Performance } // new
pub struct DriftFinding { subject: String, kind: DriftKind, statistic: f64,
    multiplier: f64, forgone_edge: (Decimal, Decimal) } // new
pub fn page_hinkley(losses: &[f64], delta: f64, threshold: f64)
    -> Result<Option<usize>>; // new: index of the alarm
```
- Every multiplier is in (0, 1]. A second reading may raise the measured drift, never lower it.
- Too little data is a stated reading, never "stable".
- A release needs a refit or a dwell of consecutive calm readings. A tightening needs neither.

**State and bounds.** One reference sketch per feature and subject (a t-digest, not raw history),
two running sums per model, and the last alarm with its time. Findings are on the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Too few observations | Reads unmeasured. Today `compare` returns 0 under two points, which reads as stable | GR1 |
| A rollback cannot run | The model stays refused and the self-model row stays narrowed | RK4 |
| A false alarm | Size returns after the dwell; the forgone edge is charged to the detector | GR2 |
| Many features alarm at once | Treated as a feed or regime fault first, not as many dead models | PE5, RK5 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Planted data shift | A mean shift of one standard deviation is detected within one window | Now |
| Planted link change | Flipping the sign of one input's effect, inputs unchanged, alarms within 100 outcomes | Now |
| Size falls first | Size is cut before the planted loss in at least half of planted changes | 40 planted changes |
| Quiet when nothing changed | At most one false alarm per model per quarter on unchanged data | One quarter of shadow |

**Build steps.**
- [x] PSI for batch and streaming features; drifted inputs withheld from evidence
- [x] Model drift recorded, decisions refused, rollback to the displaced model, sizing narrowed
- [ ] Minimum window in `DriftReport::compare`; a thin sample returns unmeasured
- [ ] `page_hinkley` on per-model loss, with a planted-change test
- [ ] Residual CUSUM for the input-outcome link
- [ ] `DriftFinding` on the event log, with forgone edge scored by CO6
