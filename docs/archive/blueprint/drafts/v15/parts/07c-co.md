### CO4 · Forecasting

| | |
|---|---|
| Lane | L3 fits, scores and re-weights. L2 forecasts and blends each cycle. L0 reads only a shipped number with an expiry. L4 is one advisory input |
| Takes | Features from PE10; evidence from PE7; `BeliefState` and calibration from CO3; precedents from CO2; causal edges from CO5; the market's own price from PE8; the reasoning committee's forecast from CO8, as one scored input |
| Gives | `Forecast` and a blended probability to CO3, VS1, VS8 and DE2; scored records to GR2 and GR5; missed predicted ranges to CO7 |
| Waits on | Nothing to forecast and score. Door 3 (Trade) before any forecast prices a real order |
| Sources | v12.0 §9; v14.0 §44, §48, §51 |
| In the tree | partial. `Forecast`, `OutcomeDistribution`, `UncertaintyDecomposition` in `backend/crates/libs/qip-contracts/src/forecast.rs`. `Tournament` (`aggregate`, `equal_weight_aggregate`, `influence`, `resolve`) in `backend/crates/services/qip-learning-engine/src/tournament.rs`, run by `backend/crates/runtime/qip-kernel/src/model_tournament.rs`; horizon forecasts in `backend/crates/services/qip-world-model/src/lattice.rs` and `lattice_stage.rs`. `compare` and `BrierComparison` in `backend/crates/services/qip-prediction/src/scoring.rs` have no caller outside their crate. Base rates and a market-price blend are missing |
| Register | R12-MODEL, R12-WORLD |

**Why it exists.** A forecast nobody scores cannot be told from luck. This layer scores every
distribution stated in advance and guards against leaving a market price that was right.

**How it works.**
1. A question comes first: target, outcomes, horizon, resolution source, resolve-after instant.
2. Base rate next. A reference class is a predicate over past cases, fixed before its count is
   read: `p0 = (k + 1) / (n + 2)` for `k` hits in `n` cases. Every model must beat it.
3. Members answer independently: base rate, statistical models by horizon, analogues from CO2,
   the panel from CO8, at most one language-model forecast, any L4 output.
4. They pool linearly by earned weight, identical distributions counting as one cluster. With
   no earned weight all count equally, and the record says so.
5. The market's price is the starting forecast (I17): `used = m + w (own - m)` per category.
   `w` starts at 0 and rises only when `used` beats `m`, paired on the same resolved contracts,
   by more than 2 standard errors. A quote known after `own` was formed is refused as leakage.
6. Resolution scores every member and the blend: Brier `(p - y)^2`, log loss `-ln p(y)` with
   `p` floored at 0.000001, calibration error, pinball loss for quantiles, filed under the
   regime at opening.
7. Influence is a product of factors in (0, 1] (market share, calibration, information, cost,
   latency, predicted survival), so a factor only lowers a weight.
8. A language model's forecast is one scored input. It never sees or sets a size, a limit or a
   payment (I3). The blend is an input to DE2, not an order.

**Contract.**
```rust
// exists: qip_contracts::forecast
pub type Forecast = Validated<ForecastFields>;
pub struct UncertaintyDecomposition { pub epistemic: Decimal, pub aleatoric: Decimal }
pub struct ReferenceClass { pub id: String, pub hits: u64, pub cases: u64 } // new
pub struct BlendWeight { pub category: String, pub w: Decimal, pub resolved: u64 } // new
/// Refuses values outside [0, 1]; `w == 0` returns `market`, a case its test pins.
pub fn blend(market: Decimal, own: Decimal, w: &BlendWeight) -> Result<Decimal>; // new
```
- Recorded before the outcome is knowable, scored exactly once.
- A score that cannot be computed is unmeasured with a reason, never zero.
- `w` changes only through a trial charged to KN3.

**State and bounds.** 4,096 forecasters, 1,024 open questions, 128 scores per forecaster per
regime, 32 regimes, 256 research tasks, 256 blend categories. History lives in the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Resolution source silent or disputed | Question stays open, unscored; past its limit it is abandoned with a reason | RK6 |
| Members disagree past the bar, or a forecast expires | Raises a research task citing each; an expired forecast leaves the price alone | CO7 |
| The blend stops beating the price | `w` returns to 0 in that category; bets there stop | GR2, DE2 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Duplicates buy nothing | `the_equal_weight_baseline_counts_a_duplicated_distribution_once` passes; summing a cluster instead fails it | Now |
| No later quote | A market quote known after the forecast is refused; removing the check fails the test | Now |
| Skill, not luck | On even-money questions an edge of 10 cents shows in about 100 independent bets, 5 cents in about 400, 3 cents in about 1,100 | Those counts |
| Ranges are honest | 90% ranges hold between 87% and 93% of the time | 500 resolved forecasts |
| Weights earn their place | Weighted pool beats the equal-weight pool on log loss | 400 resolved questions |

**Build steps.**
- [x] `Forecast` contract, tournament with scorecards and earned influence, run by the kernel
- [x] Paired Brier comparison with leakage refusal, in `qip-prediction`
- [ ] Promotion against the market's price: today `review_promotions` needs only 10 resolved
  forecasts and a mean Brier below 0.5, which does not show a member beats the price
- [ ] `ReferenceClass` as a member, with its class fixed before counting
- [ ] `blend` and `BlendWeight`, fed by `compare`, with `w` at 0 until it is earned

### CO5 · Causal inference

| | |
|---|---|
| Lane | L3 proposes, tests and retires edges. L2 reads the graph for concentration and stress. L0 gets only a signed digest |
| Takes | Bars and fills from PE8 and EX4; events from PE7; entities from PE6; hypotheses from CO7; experiment results from CO11 |
| Gives | `CausalEdge` with standing and conditions to CO1, CO7 and CO9; shared drivers to RK1; propagation paths to RK3; effect estimates with their intervals to CO11 |
| Waits on | Nothing to test and narrow. Door 1 (Earn) before the system runs an intervention on the outside world; until then it uses observation and simulation |
| Sources | v10.1 §9; v12.0 §9, §24 |
| In the tree | partial. `CausalGraph` (`reestimate`, `record_condition_failure`, `propagate`) in `backend/crates/services/qip-world-model/src/causal.rs`; controlled lead-lag in `granger.rs` beside it; `StructuralModel`, `backdoor_adjusted`, `staged_experiment` and `matched_control` in `backend/crates/services/qip-agency/src`; `discover_temporal_precedence` and `issue_causal_digest` in `backend/crates/runtime/qip-kernel/src/platform.rs`. Instruments, natural experiments and refutation tests are missing |
| Register | R12-WORLD, R12-AGENCY |

**Why it exists.** Models that learned one false link break together when the regime turns. The
repository met a small form: its precedence scan first ran without controls, so one shared
driver could manufacture many edges. This layer records why a link is believed and when not.

**How it works.**
1. An edge is a claim: cause, effect, mechanism, lag, signed strength, evidence, regimes where
   it holds and fails, confounders adjusted for and suspected.
2. Accounting identities and arbitrage relations go in first, as fixed points.
3. Lead-lag with controls proposes: a partial F-test at one lag, `p < 0.01` and partial R² of
   at least 0.02, confidence at most 0.5, half that with an unobserved confounder.
4. Identification, before any effect has a number: a back-door adjustment set that the graph
   accepts, or an instrument (two-stage least squares, first-stage F above 10), or a natural
   experiment (difference in differences around a release, expiry or index change), or a
   staged experiment with a drawn control. None of these: abstain.
5. Refutation, all three, on every identified effect. Placebo: shuffle the treatment or move
   the event date, and the effect must vanish. Random common cause: add a random covariate,
   and the estimate moves by less than 10%. Subset: refit on 100 draws of 80%, and the sign
   holds in at least 95.
6. Every test is a trial charged to KN3, so scanning many pairs raises the bar.
7. Three failures running in one regime retire an edge. It stays on record; a re-established
   link is a new edge.
8. Uses: a shared driver counts two positions as one (RK1); a failing edge narrows what
   depends on it; a feature with no causal path has its weight capped.

**Contract.**
```rust
// exists: qip_world_model::causal::CausalGraph, qip_agency::estimate
pub fn record_condition_failure(/* cause, effect, regime, known_at */) -> Result<ConditionFailures>;
pub fn backdoor_adjusted(/* model, treatment, outcome, data, prior */) -> Result<Estimate, Error>;
pub enum Refutation { Placebo, RandomCommonCause, Subset } // new
pub struct RefutationReport { pub passed: BTreeSet<Refutation>, pub draws: u32 } // new
```
- A correlation, or a forecast that came true, is never labelled an effect.
- An edge narrows a size and explains a choice. It never raises a size or makes a trade.
- A quantum result is not admissible as evidence for an edge.
- A query at an earlier instant sees the graph as it stood then.

**State and bounds.** At most 64 evidence ids an edge and 64 refused edges remembered. New: a
cap on live edges (start at 100,000), evicting retired edges to the event log first. A digest
older than 90 days is stale.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A back-door path stays open | Refuses the estimate and names the path; no number | CO7 |
| An edge names no cause or effect | Refused and counted. Once admitted, such an edge could reject every order downstream | RK7 |
| A refutation fails | Edge stays suggestive: it may direct research, never sizing | CO7 |
| The digest is stale at a cell | Causal support reads as absent | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Adjustment blocks the back door | A confounded design abstains; the identifying set yields a number; skipping the check fails | Now |
| Retirement counts | An edge retires on the third failure and not on the second | Now |
| Refutations bite | On synthetic data with no true effect, at least 95 of 100 runs are refused | Now |
| Edges hold out of sample | Sign holds on later data more often than for correlation-picked pairs, at 95% confidence | 100 edge tests over 60 days |

**Build steps.**
- [x] Causal graph with conditions, confounders, retirement and bounded propagation
- [x] Controlled lead-lag writing edges from the kernel; back-door estimator in `qip-agency`
- [ ] `RefutationReport`, and no edge above suggestive without all three
- [ ] Trial charging for the pair scan
- [ ] Event-study estimator, and an instrumental one that refuses a weak instrument

### CO6 · Counterfactual learning

| | |
|---|---|
| Lane | L2 queues declined and filled paths and scores those now due. L3 runs off-policy estimates and reviews rules |
| Takes | Refusals from DE1, RK0, EX2 and EX6; fills from EX4; scored results from MN4; recorded choices and their propensities from DE2 and DE7; bars and book state from PE9 |
| Gives | Scored declines and regret to CO7, GR2 and DE1's gate review; venue fill error to CO9; sizing caps to DE2; the counterfactuals of an `Episode` to CO2 |
| Waits on | Nothing in shadow. Door 3 (Trade) before the fill model can be checked against real fills |
| Sources | v10.1 §12; v12.0 §8, §9; v14.0 §48 |
| In the tree | partial. `evaluate_alternatives`, `score_declined` and `score_filled` in `backend/crates/runtime/qip-kernel/src/platform.rs`; `CounterfactualEngine` and `Alternative` in `backend/crates/services/qip-twin/src/counterfactual.rs`; the corrected bar in `backend/crates/runtime/qip-kernel/src/counterfactual_trial.rs` (`verdict`, `corrected_alpha`); narrow-only sizing review in `sizing_review.rs`. No off-policy estimator, and no recorded propensities |
| Register | R12-EXPAND, R12-MODEL |

**Why it exists.** A system that learns only from what it did learns from a sample its own rules
chose, and the bias compounds. This layer prices the path not taken, so each rule can be
defended or questioned with a number.

**How it works.**
1. Every decline is queued with the rule that made it: risk veto, profitability filter,
   feasibility gate, optimiser omission, strategy that did not fire. Fills are queued too.
2. A path is due when its horizon has passed and a bar has closed after it. No bar, it waits.
3. The alternative is planned from what was knowable at the decision, fixed, and only then
   settled against what happened. Nine kinds: trade, do not trade, larger, smaller, other
   venue, other region, later entry, other hedge, no hedge.
4. It uses the simulator's fill and cost model, with size capped at observed depth and impact
   charged. Outcomes are stored as simulated, with their method, apart from observed ones.
5. Results accumulate per rule, venue, regime and model. Regret is alternative minus action,
   as a mean per kind of alternative. Picking the best of nine after the fact flatters every
   one of them.
6. A finding needs a sample and a one-sided test against a coin flip, at
   `alpha = 0.05 / looks`, where `looks` counts this quarter's trials in the family.
7. Where the logging policy randomised (exploration, CO11 experiments), a new policy is scored
   off-line: weights `w = p_new / p_logged`, capped at 20, self-normalised and doubly robust,
   with effective sample size `(sum w)^2 / sum w^2`. A deterministic choice has no overlap,
   so the estimator abstains.
8. A result may narrow a size or open a question. Loosening a rule takes the full change path
   through KN3, and a hard limit is never loosened from this evidence (I8).

**Contract.**
```rust
// exists: qip_kernel::platform (DeclinedScore also names the gate, venue, rules and method)
pub struct DeclinedScore { pub gate: String, pub would_have_earned: Simulated<Decimal>,
    pub regret: bool, .. }
// exists: qip_kernel::counterfactual_trial
pub fn verdict(subject: &str, sample: usize, supporting: usize,
    account: &TrialAccount) -> Result<CounterfactualTrial>;
pub struct LoggedChoice { pub context: String, pub action: String, pub propensity: f64 } // new
pub struct PolicyValue { pub mean: f64, pub interval: (f64, f64), pub effective_n: f64 } // new
```
- A simulated amount cannot be read as bare money.
- No counterfactual result raises a size, removes a gate or widens a limit.
- A propensity of zero is refused, not clipped.

**State and bounds.** At most 256 paths waiting and 256 scores held per queue, 8 evaluations a
cycle shared by declines and fills. What the cap defers is counted and priced later.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The fill model flatters reality | Fill error in basis points is charted per venue; it decides nothing by itself | CO9, RK4 |
| Queue full, path refused, or scoring behind | Counted as unscored or deferred; never scored on a guess | PL8 |
| Many near-copy findings | Each charges a trial, so the bar rises | KN3 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| A bad twin cannot act | Fills mispriced by 1,000 basis points withdraw no venue | Now |
| The control alternative matches | The `trade` alternative is within the venue's predicted fill error of the real fill, 90% of the time | 100 real fills, after Door 3 |
| Off-policy is honest | On a simulator with a known policy value, the 90% interval holds it in 87% to 93% of runs | Now |
| A rule is judged, not guessed | Its refused orders are compared with accepted ones after costs; an edge of 5 cents on even money needs about 400 independent ones | 400 refusals |

**Build steps.**
- [x] Declined and filled paths queued, priced by the twin, capped and counted
- [x] Trial-charged finding with a corrected bar; sizing review that can only narrow
- [ ] `LoggedChoice` with its propensity at every randomised choice
- [ ] Self-normalised and doubly robust estimators that abstain without overlap
- [ ] A per-rule report: sample, mean difference, interval, and what the rule saved
