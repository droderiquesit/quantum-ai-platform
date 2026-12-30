## Part 11. Risk (RK)

The risk plane answers what could go wrong, and stops it. It is a stack with one rule: RK0 to
RK3 decide and are deterministic, RK4 to RK6 advise and can only tighten a limit and never loosen
one, RK7 watches the others, and RK8 stops everything. Risk is measured on the whole book after
the proposed trade, never on the trade alone, and when the stack stops reporting, new risk stops.
Without this plane one good forecast is sized into a loss the book cannot repair (Lock 2), and
without the rule a model's opinion becomes a limit (I2, I8). The repository has already shipped
limits that read as protection and could not fire. Each entry below names the ones it knows, and
the test that now proves the opposite.

### 11.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| RK0 | Hard limits and the unified risk gate | Refuses an order that would break a limit, before the order exists. Never asks a model | L0 in the cell, L2 at the centre | built and tested |
| RK1 | Exposure and hierarchical aggregation | Keeps running exposure counters from one position up to the whole book, so a check costs the same at any strategy count | L0 for each fill, L2 for shared causes | built and tested |
| RK2 | Tail risk | Computes value at risk and expected shortfall by more than one method, each keyed by its limit's own confidence, and backtests the numbers themselves | L2, backtests in L3 | partial |
| RK3 | Stress and scenarios | Replays past crises, applies invented and generated shocks, solves for the move that reaches a halt, and withholds capital for the worst world | L2 each cycle, search in L3 | partial |
| RK4 | Model and data risk | Keeps an inventory of every model and shrinks size as calibration, drift or data health worsens. Advises; tightens only | L2, L3 | partial |
| RK5 | Regime | Recognises calm, stressed and broken markets and tightens limits for each. Advises; tightens only | L2, L3 | see entry |
| RK6 | Outside risk | Watches venue failure, frozen withdrawals, counterparty, legal and tax exposure and credential health. A failed venue halts that venue only | L2 | see entry |
| RK7 | Watching the risk stack | Tests a limit that has refused nothing for a long time, and makes a second, simpler calculation agree with the first | L3, L5 | see entry |
| RK8 | Halts, the kill switch and degradation | Stops new risk by scope, by venue or everywhere. Anything may trip it; only the owner restarts | L0 to L2 | see entry |

### 11.2 How they connect

```
DE2 size, DE5 grant -> net intent (EX3) -> DE1 feasible? -> RK0 gate -> EX4 order -> EX8 fill
                                                             |  a refusal names one limit
  every fill (EX8) -> RK1 counters -> RiskState ------------>|  -> MN1 record, CO6, RK7
  equity returns (MN1) -> RK2 tail figures, by confidence -->|
  RK3 worst world -> reserve -> survival ceiling (DE5) ----->|        RK0 to RK3 decide
  - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -
  RK4 model and data (GR3, PE5) --+
  RK5 regime (CO3) ---------------+-> factors in (0, 1] -> DE2, DE5, RK0 bounds: tighten only
  RK6 outside (EX7, MN7, MN9) ----+
  RK7 watches RK0 to RK6: idle limits, second calculation, planted faults -> KN3, PL8
  RK8 halts: any layer trips, only the owner clears (KN6) -> EX1 cells, EX4 cancels
```

### 11.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-RES | 61 | 25 | 32 | 4 | 0 | 29 | 0 |
| R12-RISK | 49 | 42 | 7 | 0 | 0 | 47 | 0 |
| R13-RES | 3 | 3 | 0 | 0 | 0 | 0 | 0 |
| R13-RISK | 3 | 3 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. The risk rows are mostly built and linked into a binary (47 of 49 in
R12-RISK), the resilience rows are more than half partial, and the six newer rows are tested but
linked by nothing. No row in any of the four domains is proven end to end, because nothing is
deployed.

### 11.4 Done when

- Every limit in every shipped set has fired in a test, and the test fails when the limit is
  removed or the producer of its figure is unplugged.
- No crate that evaluates a limit can reach a model: the dependency test passes, and the monitor
  has exactly one caller, which holds the cost router's deterministic witness.
- RK2 has 250 daily observations with the count of exceptions inside its expected range, and the
  worst real day of each quarter was inside a scenario RK3 had already tested.
- Every schedule RK4 to RK6 can apply is a table of constants no larger than one, proven by a
  test that lists them, and a planted model fault lowers size before it costs money.
- RK7 catches planted faults in the risk code at 95% or better.
- The weekly drill trips and clears the stop, and the record shows both.

### RK0 · Hard limits and the unified risk gate

| | |
|---|---|
| Lane | L0 in the cell: the same checker before every placement, on what the cell itself holds. L2 at the centre: every order, and the standing book once a cycle |
| Takes | A net intent from EX3 that DE1 found feasible, sized by DE2 inside a `CapitalGrant` from DE5; the `RiskState` from RK1 with RK2's tail figures and RK3's ceiling; the limit set, narrowed by the `RiskEnvelope` |
| Gives | Silence, or a refusal naming each limit that binds, to EX4 and EX1; every verdict, silence included, to MN1 as a `LedgerEvent`, to CO6 for scoring and to RK7; a halt request to RK8 |
| Waits on | Nothing in paper and shadow. A looser bound waits on the owner, told 72 hours ahead (KN6); a limit named in a door's acceptance changes only by the owner's hand |
| Sources | v10.1 §25, §33; v12.0 §14; v13.0 §43; v14.0 §48, §62, §66 |
| In the tree | built and tested. `backend/crates/libs/qip-risk/src/limits.rs` (`LimitKind`, `LimitSet`), `backend/crates/services/qip-risk-engine/src/pretrade.rs` (`PreTradeChecker`), `backend/crates/edge/qip-edge/src/risk_gate.rs` (`CellRiskGate`). Shipped bounds differ from steps 4 and 5: daily loss caps at 4% and halts at 5%, drawdown caps at 15% and halts at 20%, and nothing halves sizes |
| Register | R12-RISK, R13-RISK |

**Why it exists.** A limit that cannot fire reads as protection and is not. One shipped in
every default limit set: `MaxExpectedShortfall` read a map that was always empty and could never
trigger. The value-at-risk, daily-loss, counterparty and venue caps failed the same way.

**How it works.**
1. A strategy's own budget is checked before netting; a contribution over it is dropped whole.
   Today only tests call that check (RK1).
2. EX3 nets the rest, DE1 finds it feasible, and the gate projects the whole book after the
   trade. The unfilled part of every resting order is charged and never netted across sides.
3. Each limit answers within, binds or uncomparable. A figure that is not finite, or that its
   producer could not compute, refuses at any size. The verdict is silence or a refusal.
4. Loss rules are limits. A loss of 3% of capital in a day halts, and the owner restarts (RK8).
5. At 10% below the peak every size halves; at 20% everything halts and returns to shadow.

**Contract.**
```rust
// exists: qip_risk::limits::LimitKind. 24 arms on 2026-12-29 (count the arms of LimitKind::label): MaxOrderNotional MaxPositionNotional
// MaxPositionWeight MaxLeverage MaxNetExposure MaxConcentration MaxAxisWeight MaxBucketExposure MaxVolatility MaxValueAtRisk MaxExpectedShortfall
// MaxDrawdown MaxDailyLoss MinLiquidity MaxDaysToLiquidate MaxCounterpartyExposure MinCashBuffer MaxVenueExposure MaxVenueNotionalRate MaxSurvivalGross MaxMarginUtilisation MinFundingBuffer MaxBookGamma MaxBookVega
pub fn check(&self, order: &ProposedOrder, current: &RiskState, at: Timestamp) -> Result<PreTradeResult>; // exists: qip_risk_engine::pretrade
```
- No model is on this path (I2): only the cost router mints the `DeterministicGate` it demands.
- The gate never approves and never trims. Yes comes from the grant; the gate only says no.
- A start-up file may move a bound, never remove a control (I12); RK4 to RK6 only narrow (I8).

**State and bounds.** Limits are fixed at start-up: 22 ship, and the kernel adds the survival
ceiling. The gate keeps no history. The monitor's observation list has no cap today.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| A figure is missing or not finite | Refuses, and never trims: no size makes an uncomputed figure computable | RK7, RK8 |
| A limits file drops a control or changes a kind; a cell is handed a limit whose figure it does not keep | The process stops at start-up and does not fall back to the shipped set; the cell's gate refuses the whole set at installation | KN6, EX1 |
| A breach lasts 3 observations in a row, or 4 hours | The scope goes reduce-only, then halts; a hard stop halts everything | RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Every limit can pass, can veto, and fires on a real book | `every_limit_kind_has_both_fixtures` passes and a new arm with no fixture pair fails to compile; `the_expected_shortfall_limit_can_actually_fire` fails when shortfall is swapped for value at risk | Now |
| No model can reach a limit | `no_safety_critical_engine_can_reach_a_language_model` and `only_the_cost_router_mints_a_deterministic_gate` pass; `RiskMonitor::observe` has one production caller | Now |

**Build steps.**
- [x] 24 limit kinds with fixtures, the three-way answer, the cell's gate, the routing witness
- [ ] A writer for the venue exposure map, and a shipped venue limit in the same change
- [ ] Every shipped limit breaches through the kernel's own `risk_state`, as shortfall does
- [ ] The loss rules of steps 4 and 5 as shipped bounds; a cap on the monitor's observations
### RK1 · Exposure and hierarchical aggregation

| | |
|---|---|
| Lane | L0: a fixed number of counter updates for each fill, in the cell and at the centre. L2: shared-cause buckets, clusters and a full recount, once a cycle |
| Takes | Fills from EX8, with each instrument's axes (sector, country, counterparty, custodian) from PE4; prices from PE8 for marks; returns from PE10 for factor loadings and correlations; the causal graph from CO5, where a driver's loading is its edge strength times its confidence; equity and cash from MN1 |
| Gives | The `RiskState` RK0 checks, to RK0, RK2 and RK3; bucket and cluster weights to DE3 and DE6; each strategy's own gross to MN4; a recount difference to EX8 and RK8 |
| Waits on | Nothing |
| Sources | v10.1 §25, §28; v12.0 §14; v14.0 §48, §66 |
| In the tree | partial. `backend/crates/libs/qip-risk/src/aggregate.rs` (`RiskAggregates`, `AggregateFigures`), `backend/crates/libs/qip-risk/src/shared_cause.rs` (`SharedCauseExposure`), fed by `backend/crates/runtime/qip-kernel/src/shared_cause.rs`. The counters are fed from fills. Only tests call the budget gate before netting (`admit_contribution`), the kernel books a fill under its cell and not its strategy, and nothing recounts each cycle. The book is carried at cost with no marks, so an open loss is invisible until a fill realises it. No way level, no family producer, no correlation clusters |
| Register | R12-RISK |

**Why it exists.** A sum of limits below is not a limit above. Two hundred strategies can each
sit inside their own limit while holding the same bet, and the book then carries it two hundred
times. A check that walks every strategy to find out is slowest when the book is busiest.

**How it works.**
1. A fill moves a fixed set of counters: signed position, gross (by the change in absolute
   position), net, cash, one bucket for each declared axis, and the strategy's own gross.
2. Long and short net inside one instrument. Inside a bucket, absolute positions add. A shared
   cause never nets: a position adds `|notional| x |loading|` to every bucket it loads on.
3. Levels run position, strategy, way, venue, region, book. Only a strategy's budget is checked
   before netting. Every other level is checked once, on the net, against its own cap.
4. Holdings that lose together are one bet. Positions whose 60-day return correlation is 0.7 or
   more are joined (union-find) and capped as one position. Under 20 shared days: `unmeasured`.
5. (new) Each cycle a full recount from MN1 must equal the counters exactly, or the scope halts.
   Today one test compares the two and no cycle does.

**Contract.**
```rust
pub fn apply_fill(&mut self, strategy: &str, instrument: &str, axes: &BTreeMap<String, String>, signed_notional: Decimal) -> Result<()>; // exists: qip_risk::aggregate
pub fn admit_contribution(&self, strategy: &str, additional_notional: Decimal, budget: Decimal) -> Result<()>; // exists: qip_risk::aggregate
pub fn clusters(returns: &BTreeMap<String, Vec<f64>>, threshold: f64, min_overlap: usize) -> Result<BTreeMap<String, String>>; // new
```
- Every cap is a share of equity, so the order under check cannot move its own denominator.
- A level whose source could not be read refuses. Empty is not absent, and absent is not zero.

**State and bounds.** One counter for each instrument held, axis bucket and strategy. Starting
caps: 4,096 instruments, 64 buckets an axis, 1,024 strategies; the tree sets none today.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The causal graph or a loading cannot be read | Files that level as unevaluated, and RK0 refuses; it never reads as a clean book | RK0, RK7 |
| A fill names a blank strategy or instrument, or a mark is not finite | Refuses the update and keeps the old figure; the difference shows at the recount | EX8 |
| The counters and the recount differ | A reconciliation break: the scope stops taking new risk until the difference is explained | EX8, RK8 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Constant cost, exact counters, no netting of a shared driver | `the_aggregate_check_reads_the_same_fixed_figures_at_eight_strategies_and_at_five_hundred_and_twelve`, `the_incremental_counters_agree_with_a_full_recount` and `a_long_and_a_short_that_share_one_driver_do_not_net_each_other_away` pass | Now |
| Clusters catch joint losses | On days the book loses over 1%, the largest cluster carries the largest share of the loss more often than chance, at 95% confidence | 250 trading days |

**Build steps.**
- [x] Counters, axis caps on equity, factor and driver buckets; the budget gate as tested code
- [ ] Call the budget gate before netting; book fills under the strategy; recount each cycle
- [ ] Marks: carry open positions at the last price, so drawdown and daily loss see an open loss
- [ ] Way and venue levels; a family bucket once fills carry the strategy that asked for them
- [ ] `clusters` and a cluster cap; then shared-cause caps on the book after the order
### RK2 · Tail risk

| | |
|---|---|
| Lane | L2: figures each cycle and for each order. L3: the daily comparison of realised loss with the figure, and the tests on it |
| Takes | Daily book returns from MN1; each held instrument's daily returns from PE10; weights after the proposed trade from RK1; the confidence each limit names, from RK0's set |
| Gives | Value at risk, expected shortfall and volatility, keyed by confidence, into the `RiskState` RK0 checks; the gap between methods to RK4 and RK7; exception counts and test results to RK7 and the owner (KN6) |
| Waits on | Nothing to compute. The backtests wait on samples (see Proof); until a test is measurable it reports and changes nothing |
| Sources | v14.0 §66 |
| In the tree | partial. `backend/crates/libs/qip-risk/src/metrics.rs` (`historical_var`, `parametric_var`, `expected_shortfall`) and `RiskState::with_tail_risk` in `backend/crates/libs/qip-risk/src/limits.rs`. The gate reads the historical figure only, over 256 points of realised equity sampled once a cycle (`record_equity` in the kernel); the figure does not move with the order under check; no coverage or independence test |
| Register | R12-RISK |

**Why it exists.** Exposure says how much is held, not how much a bad day takes. Value at risk
says how far a bad day reaches; expected shortfall says how bad the days beyond it are, which
decides whether a position can be survived. A risk number that nobody scores is a guess.

**How it works.**
1. Two daily series: the book's own return from MN1, and the return today's holdings plus the
   proposed order would have earned on each of the last 250 days, `sum(w_i x r_i,t)`.
2. Two methods on each. Historical: with `q` the `1 - c` quantile, VaR is `-q` and shortfall is
   minus the mean of returns at or below `q`. Normal: VaR is `-(mean + z x sd)`.
3. A limit reads the largest of the four at its own confidence `c`, stored under `c`'s own key.
4. Each day the realised return meets yesterday's figure. A loss beyond VaR is an exception.
5. Too many exceptions multiply the tail bounds by 0.75 until coverage passes. Too few change
   nothing: only the owner loosens (I8).

**Contract.**
```rust
pub fn with_tail_risk(mut self, limits: &LimitSet, returns: &[f64]) -> Self; // exists: qip_risk::limits::RiskState; keys each figure by format!("{confidence:.2}")
pub struct CoverageBacktest { confidence: f64, days: u32, exceptions: u32, lr_coverage: f64, lr_independence: Option<f64> } // new
pub fn backtest(realised: &[f64], predicted_var: &[f64], confidence: f64) -> Result<CoverageBacktest>; // new
```
- Tail figures are statistics, `f64`. Equity crosses from `Decimal` once, where the series is
  recorded, and nothing crosses back. A set whose confidences share a key is refused.

**State and bounds.** 250 daily returns for each instrument held, and 1,000 days of predicted
and realised book figures. Older points are dropped; the ledger stays the record.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| Fewer than two returns, or one that is not finite | Files value at risk, shortfall and volatility as unevaluated, and RK0 refuses; a book that cannot be measured is not a book with no risk | RK0 |
| An instrument has under 60 days of history | Charges it the worst one-day move RK3's library holds for its factor, never zero | RK3 |
| Historical value at risk is over 1.2 times the normal figure | Reads the larger and reports a fat tail | RK4, RK7 |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| Figures exist, are keyed right, and refuse when thin | `value_at_risk_is_keyed_and_bound_the_same_way`, `expected_shortfall_always_exceeds_value_at_risk` and `a_series_too_short_to_measure_files_every_tail_figure_unevaluated` pass | Now |
| Coverage (Kupiec) | With `p = 1 - c`, `T` days and `x` exceptions, `-2 ln[(1-p)^(T-x) p^x / ((1-x/T)^(T-x) (x/T)^x)]` is at most 3.84. At 99% that is 1 to 6 exceptions in 250 days, 2 to 9 in 500, 5 to 16 in 1,000 | 250 trading days; at 99%, zero exceptions cannot fail before day 192 |
| Independence (Christoffersen), and shortfall | Exceptions do not cluster: from day-pair counts `n00, n01, n10, n11`, with `pi01 = n01/(n00+n01)`, `pi11 = n11/(n10+n11)` and `pi` the pooled rate, `-2 ln(L(pi) / L(pi01, pi11))` is at most 3.84. Mean exception loss over predicted shortfall is between 0.8 and 1.2 | 10 exceptions: 200 days at 95%, 1,000 at 99%. Shortfall: 25 exceptions, 1,000 days at 97.5% |

**Build steps.**
- [x] Historical and normal figures; the cold-start refusal; a key for each limit's confidence
- [ ] Daily returns on the UTC day, and the gate reading the larger of the two methods
- [ ] The holdings series, so a tail figure moves with the order under check
- [ ] `backtest` with both tests, run on a planted series whose exceptions cluster
