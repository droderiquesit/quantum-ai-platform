# 38 — Backtesting

The historical tests a strategy must pass, and what they must charge it
for. This document owns the backtest record and the list of costs and
biases. The ladder the results feed is in [37](37-Strategy-Factory.md); the
statistics are in [35](35-Mathematical-Intelligence.md); simulated trading
after the backtest is in [39](39-Paper-Trading.md).

## 1. Verdict

- **The engine is better than most of what it will be used for.** It reads
  through a point-in-time guard and counts the reads, refuses an instrument
  that was not listed on the day, fills at the next executable instant,
  reports the orders it could not fill, and takes every cost from one model
  [V]. Class `KEEP`, priority `P1`.
- **A backtest is a search result until proven otherwise**, and the
  repository already knows it: deflation for the number of trials, purged
  and embargoed folds, and walk-forward windows are in `qip-numerics` [V].
  What is missing is not technique. It is a strategy that survived it.
- **Two costs the brief lists are not charged today: the infrastructure and
  the model spend of the research itself.** A family that earns a simulated
  2% and cost more than that to find has lost money. Class `ADD`: the
  family's research cost is netted from its result ([93](93-FinOps.md)).
- **The cost model's parameters are assumptions.** Its own correction loop
  compares the simulator with the simulator. Only quoted prices in shadow
  evaluation, and later the owner's reported fills, can correct it
  (`F04`).
- **One engine produces evidence.** Exploration may happen in the research
  sandbox (`OD-17`); a result counts toward a gate only when this engine
  reproduces it.
- **Do not build**: a second cost model, a tick-level backtest for the
  first three families, or a result page that shows a return without its
  trial count.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Point-in-time backtest | `qip-simulation-engine`, `backtest.rs` | TESTED | Walks a simulation clock; the result carries its configuration, rejected orders, missing prices and the count of guarded reads |
| A universe that is true on the day | the same file | TESTED | An instrument delisted earlier or not yet listed is refused at the rebalance |
| One transaction cost model | `TransactionCostModel` in `qip-financial` | TESTED | Commission, fixed fee, half-spread, impact, tax, short borrow. A second model once lived in the simulator and had drifted; `the_simulations_default_costs_are_the_platforms_own` now holds them together |
| A participation cap | `qip-simulation-engine`, `execution.rs` | IMPLEMENTED | The impact law is not extrapolated past modest participation |
| Stressed market conditions | `qip-simulation-engine`, `conditions.rs` | IMPLEMENTED | Outages, stale prices, a slippage regime many times the normal one |
| Crowding | `qip-simulation-engine`, `crowding.rs` | IMPLEMENTED | Whether an edge survives other participants taking the same side (ADR 0059) |
| Deflated ratio, purged folds, walk-forward windows | `qip-numerics`, `validation.rs` | TESTED | |
| A baseline arm | `qip-simulation-engine`, `baseline.rs` | TESTED | Regime-conditional against unconditional allocation, on data neither was fitted on |
| Monte Carlo with a standard error on every estimate | `qip-simulation-engine`, `montecarlo.rs` | IMPLEMENTED | |
| Research cost charged to a result | — | Absent | |
| A licensed history for the first families | — | Absent | `Q-73` in [37](37-Strategy-Factory.md) |

## 3. Design

### 3.1 What one run records

```mermaid
flowchart TB
    HYP["Registered hypothesis and baseline"] --> RUN["Backtest run"]
    DATA["Licensed history, as known on each day"] --> RUN
    COST["The one cost model, by digest"] --> RUN
    RUN --> RES["Result: returns, costs by kind, rejected orders, guarded reads"]
    RUN --> CHARGE["Family charged one trial"]
    RES --> CHECKS{"Bias checks"}
    CHECKS -->|"any fails"| REFUSED["Not evidence. Recorded with the reason"]
    CHECKS -->|"all pass"| NET["Net of the family's research cost"]
    NET --> GATE["Offered to the holdout gate"]
    BASE["The same run for the baseline"] --> GATE
```

Five properties, each a test:

1. **Every run is a trial.** Running a backtest charges the family, whether
   or not anyone looks at the result. The count is `res.trial`.
2. **The inputs are named by digest**: data cutoff, universe rule, cost
   model, configuration. Two runs with the same digests give the same
   bytes, or the engine has a defect.
3. **The baseline runs in the same call** on the same data and costs.
4. **A failed bias check makes the run evidence of nothing.** It is stored,
   because a run that vanishes is an uncounted trial.
5. **The result is reported net**: after transaction costs, then after the
   family's share of research cost.

### 3.2 The bias checks

| Check | What it refuses |
|---|---|
| Guarded reads | A run in which any price or feature was read around the point-in-time view |
| Knowable instant | A feature whose knowable instant is after the decision that used it |
| Universe on the day | A universe built from today's members |
| Fold overlap | A test fold that overlaps a training label, without purge and embargo |
| Trial count known | A result whose family's lifetime trials are unknown |
| Baseline present | A result with no baseline computed on the same inputs |
| Capacity | A result whose trades exceed the participation cap in more than a stated share of periods |

### 3.3 Versions

| Version | Backtesting |
|---|---|
| A | Daily bars, three families, nightly runs by `svc.sim.backtest` on the single host. Minutes of compute a night [A] |
| B | Larger universes and stressed-condition sweeps on batch compute, when a family's record justifies the data |
| C | Tick replay for execution research. `tick_replay.rs` exists; nothing is planned on it |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.sim.backtest-completed.v1` | `svc.sim.backtest` | run_id, strategy_id, family, input_digests, result_digest, net_return, baseline_return, trials_lifetime | `svc.fin.strategies`, `svc.ai.evals` |
| `evt.sim.bias-check-failed.v1` | `svc.sim.backtest` | run_id, check, detail | `svc.fin.strategies`, `svc.risk.challenge` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/sim/backtests` | Run a backtest and its baseline | L2 | strategy_id, data_cutoff, universe_rule, configuration; returns run_id |
| `GET /v1/sim/backtests/{id}` | One run with its checks and costs | L1 | returns inputs, result, checks, costs by kind |
| `GET /v1/sim/backtests` | Runs by strategy or family | L1 | strategy_id, family, from, to |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `sim.backtest_run` | id, strategy_id, family, data_cutoff, universe_rule, cost_model_digest, config_digest, started_at, finished_at | `svc.sim.backtest` | internal |
| `sim.backtest_result` | run_id, result_digest, gross_return, cost_commission, cost_spread, cost_impact, cost_borrow, cost_tax, research_cost, net_return, baseline_return, rejected_orders, guarded_reads | `svc.sim.backtest` | internal |
| `sim.bias_check` | run_id, check, passed, detail | `svc.sim.backtest` | internal |

## 5. Brief coverage

The brief's list of what a strategy test must account for.

| The brief's item | Today | Decision |
|---|---|---|
| Transaction expenses | Commission and a fixed fee per order, in the one cost model | KEEP |
| Slippage | Half-spread per side plus impact; stressed regimes exist | KEEP. Parameters are assumptions until shadow evaluation corrects them |
| Liquidity | A participation cap; orders beyond it are reported as rejected | KEEP. The rejected share is shown beside every return |
| Market impact | A square-root law quoted at a stated daily volatility | KEEP. Not extrapolated past the cap |
| Execution delays | Fills at the next executable instant, never the deciding bar | KEEP. Add a stated extra delay for the advisory route, where a person places the trade hours later |
| Borrowing costs | An annual short-borrow rate in the cost model | KEEP. Financing cost on leverage is added; the first families use none |
| Infrastructure expenses | Not charged | ADD. The family's metered compute is netted from its result |
| AI costs | Metered by the router; not charged to a result | ADD. The family's model spend is netted from its result |
| Taxes where applicable | A transaction levy in basis points | KEEP, and ADD an after-tax estimate for the advisory route as a labelled estimate; the owner's accountant owns the real figure ([44](44-Financial-Accounting.md)) |
| Survivorship bias | The universe is rebuilt for each day; a delisted name is refused | KEEP |
| Look-ahead bias | The point-in-time view; reads are counted | KEEP. Add the knowable-instant check for features |
| Overfitting | Purged and embargoed folds; a holdout no fit has seen | KEEP |
| Multiple hypothesis testing | The deflated ratio against the family's lifetime trial count | KEEP. Every run is charged |
| Market regime changes | A regime detector with a comparison arm; a regime-drift demotion trigger | KEEP. A result is reported by regime, and a strategy tested in one regime says so |
| Strategy capacity | The participation cap and the crowding model | KEEP. Capacity is stated as the size at which the net result reaches the baseline |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Run a backtest | `L2` | Inside the family's research budget; a run over budget is refused before it starts |
| Read a run | `L1` | |
| Change the cost model's parameters | `L4` | A change to how every strategy is judged; needs a challenge and a stated reason |
| Delete a run | Not offered | A deleted run is an uncounted trial |
| Use a data source | Refused unless its licence covers research use | [24](24-Data-Governance.md) |

Data class is internal. A backtest moves no money and creates no order
object outside the simulator; the paper boundary is not involved.

## 7. Cost and value

- **Cost**: compute per run and model spend per family, both in
  `acct.cost_entry`. For daily bars and three families this is small [A];
  the dominant cost is the licensed history (`Q-73`), which is unknown [U].
- **Value**: a refused strategy is the product. Each family that fails
  here costs a run, not a quarter of simulated trading.
- **Stop condition**: a family whose research cost exceeds the research
  budget for two quarters with no candidate past holdout is closed.

## 8. Validation

- Existing and kept: `the_simulations_default_costs_are_the_platforms_own`
  in `qip-simulation-engine`'s `tests/simulation.rs`. Located by name; not
  run in this review.
- New: `a_run_whose_features_were_read_around_the_guard_is_not_evidence`,
  `every_run_charges_its_family_one_trial_even_when_it_fails`,
  `two_runs_with_the_same_input_digests_return_the_same_bytes`,
  `a_result_is_reported_net_of_the_familys_research_cost`.
- **A second, small program checks the first.** It is written apart, runs the
  same strategy on the same data, and produces no evidence of its own. A
  difference is a defect in one of them.
- **Every run that passes is repeated with its costs doubled.** A result that
  lives only on cheap trading is not a result.
- Measure: forward error, the difference between a strategy's simulated
  result and its shadow result over the same days. A persistent bias in one
  direction is a cost-model defect, and the model is corrected at `L4`.
- Mutation: charge no trial on a failed run, and the second test must fail.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Look-ahead leakage (`F07`) | A pass that is an artefact | Guarded reads, knowable instants, both as refusals |
| Simulator optimism (`F04`) | Paper results that real fills would not match | Forward error as a standing measure |
| Bad data reaches a test (`F05`) | A result about a market that did not exist | Quality gates before a run; missing prices reported, never filled in |
| Trials go uncounted | Significance is overstated | Runs cannot be deleted; a failed run is charged |
| The result page shows a return alone | The owner believes it | Every figure is shown with trials, baseline and net cost |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-75 | What delay should the advisory route assume between a signal and the owner's trade: next open, or a day? | Owner | Phase 12 |
| Q-76 | Is research cost netted per family, as proposed, or shown beside the result? | Owner | Phase 12 |
