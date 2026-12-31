# 37 — Strategy Factory

How an investment idea becomes a strategy that is trusted, and how it stops
being one. This document owns the strategy record and its ladder. The tests a
strategy must pass are in [38](38-Backtesting.md), simulated trading in
[39](39-Paper-Trading.md), sizing in [40](40-Portfolio-Management.md), and
what "deployment" may mean in [43](43-Financial-Execution.md).

## 1. Verdict

- **The strongest research discipline in the repository is here, and it
  should be kept as it is.** A strategy walks a ladder of seven stages that
  refuses to skip a rung; each gate recomputes its evidence instead of
  reading a submitted figure; trials are counted per strategy family over
  its whole life; seven triggers demote a strategy with nobody's permission
  [V]. Class `KEEP`.
- **No strategy has passed it, and the evidence on file says the odds are
  poor** (`R-32`). The factory is a research activity with a budget. Its
  planned contribution to income is zero until one strategy has held
  through simulated trading and shadow evaluation against a baseline chosen
  in advance. Never assume profitability.
- **Run few, keep all.** The brief names twenty-three styles, and all stay
  in scope. Version A runs three families at a time, chosen by what data is licensed and what is
  cheap to test (section 3.3). Priority `P1`, built in Phase 12.
- **The ladder's two top rungs describe something this platform does not
  do.** The pilot gate's default allows up to 1,000,000 in gross exposure
  [V]. No path reaches it, because the composition roots refuse a live
  ceiling, but the figure has no owner and reads as a plan. Class `PX`.
- **"Limited approved deployment" means a ticket the owner places by
  hand**, after `OD-08` and after real books exist. It never means an order
  from the platform.
- **Do not build**: intraday strategies, cross-venue arbitrage, learned
  trading policies, or a fourth family before one of the first three has
  passed.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The ladder: candidate, holdout, paper, shadow, pilot, scaled, retired | `GateStage` in `qip-contracts` | TESTED | One step at a time, by construction |
| One gate per rung, each failing on a single failed check | `qip-lifecycle`, `gates.rs` | TESTED | No weighted score: a leakage finding cannot be outvoted by a strong return |
| Gates that recompute | `HoldoutGate` | TESTED | Takes the holdout returns and the fold parameters, and derives the deflated ratio itself; needs 250 observations by default [V] |
| Lifetime trial counting per family | `qip-lifecycle`, `trials.rs` | TESTED | A sweep split into fifty runs is still charged as one family |
| Automatic demotion | `qip-lifecycle`, `demotion.rs` | TESTED | Seven triggers: performance decay, regime drift, a kill condition breached, model review overdue, capital envelope expired, outside the holdout band, sustained underperformance |
| Kill conditions declared in advance | `KillCondition` | TESTED | Realised loss, drawdown, consecutive losing days, cost overrun |
| The record of every promotion and demotion | `qip-lifecycle`, `ledger.rs` | TESTED | A promotion to pilot needs two approvers; a demotion needs none |
| Strategy generation and comparison | `qip-evolution` | IMPLEMENTED | A grammar over declared features; a challenger is compared with the champion on the same unseen window |
| Opportunity discovery and reasoning | `qip-opportunity-engine`, `qip-reasoning-engine` | IMPLEMENTED | The DISCOVER and REASON stages |
| A strategy that has passed the ladder | — | Absent | |
| A cap on how many families run at once | — | Absent | Breadth is unbounded today |

## 3. Design

### 3.1 The lifecycle

The brief's seventeen steps, on the ladder that exists.

```mermaid
stateDiagram-v2
    [*] --> Candidate: hypothesis registered, features declared
    Candidate --> Holdout: historical simulation after costs
    Holdout --> Paper: unseen data, deflated for every trial
    Paper --> Shadow: simulated orders, scored against the baseline
    Shadow --> OwnerDecision: challenge on file
    OwnerDecision --> Advisory: the owner accepts, after OD-08
    Advisory --> Shadow: a trigger fires
    Paper --> Candidate: a trigger fires
    Shadow --> Paper: a trigger fires
    Candidate --> Retired
    Holdout --> Retired
    Paper --> Retired
    Shadow --> Retired
    Advisory --> Retired
    Retired --> [*]
```

`Advisory` is the top of the ladder in every version of this design. It
maps to the existing `Shadow` stage plus a ticket
([43](43-Financial-Execution.md)): the strategy's signals are recorded, the
owner may act on them in the owner's own account, and the platform places
nothing.

### 3.2 Three rules

1. **A hypothesis before a test.** A strategy starts as a registered
   hypothesis with a mechanism and a falsifier
   ([33](33-Scientific-Discovery.md)). A result found by searching is
   labelled as a search result, and the family is charged for every trial.
2. **A baseline every time.** Each strategy names, before its first test,
   the thing it must beat after costs: the bill rate for a preservation
   strategy (`R-33`), a buy-and-hold index holding for an equity strategy,
   the unconditional allocation for a regime strategy. Beating nothing is
   not a result. This is ADR 0006's rule for the quantum path applied to
   every strategy.
3. **Demotion is automatic and promotion is not.** Software moves a
   strategy down. Only a gate, a challenge and, above shadow, the owner
   move it up.

### 3.3 Breadth

At most three families are active. A family is admitted when its data is
licensed for the use ([24](24-Data-Governance.md)), its baseline is named,
and its cost to test fits the research budget. The first three proposed:

| Family | Why first | Baseline |
|---|---|---|
| Capital preservation | It is the hurdle every other use of money must beat | Cash at zero |
| Trend following and momentum on liquid funds, daily | Low turnover, daily data, a long published record to test against | Buy and hold |
| Regime-conditional allocation | The comparison arm already exists in `qip-simulation-engine` | The unconditional allocation |

A fourth family waits until one of these reaches `Shadow` or all three are
retired.

### 3.4 Versions

| Version | Factory |
|---|---|
| A | Three families, daily data, run as a nightly job by `svc.fin.strategies`; results scored by `svc.ai.evals` |
| B | Up to six families, if one has reached `Advisory` and its record has held for two quarters |
| C | Breadth by measured research return per dollar ([73](73-Opportunity-Cost.md)); nothing here is planned |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.fin.strategy-registered.v1` | `svc.fin.strategies` | strategy_id, family, style, hypothesis_id, baseline, kill_conditions | `svc.ai.evals`, `svc.res.lab` |
| `evt.fin.strategy-stage-changed.v1` | `svc.fin.strategies` | strategy_id, from, to, gate_outcome_digest, trials_lifetime, approvers | `svc.fin.portfolio`, `svc.risk.challenge`, `svc.ctl.command` |
| `evt.fin.strategy-demoted.v1` | `svc.fin.strategies` | strategy_id, from, to, trigger, observed, threshold | `svc.fin.portfolio`, `svc.ctl.command` |
| `evt.fin.strategy-retired.v1` | `svc.fin.strategies` | strategy_id, reason, lifetime_trials, lesson_id | `svc.know.memory` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/fin/strategies` | Strategies by family and stage | L1 | family, stage; returns id, stage, stage_since, baseline, record |
| `GET /v1/fin/strategies/{id}` | One strategy with its evidence at each rung | L1 | returns hypothesis, gate outcomes, trials, demotions |
| `POST /v1/fin/strategies` | Register a candidate | L2 | hypothesis_id, family, style, features, baseline, kill_conditions |
| `POST /v1/fin/strategies/{id}/promotions` | Ask the next gate | L2 up to shadow; L5 beyond | evidence reference; returns the gate outcome |
| `POST /v1/fin/strategies/{id}/retirement` | Retire, with the lesson | L3 | reason, lesson |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `fin.strategy` | id, family, style, horizon, hypothesis_id, baseline, stage, stage_since, money_kind | `svc.fin.strategies` | internal |
| `fin.strategy_family` | name, admitted_at, data_licence_ref, active, trials_lifetime | `svc.fin.strategies` | internal |
| `fin.gate_outcome` | id, strategy_id, stage, checks, passed, evidence_digest, decided_at, approvers | `svc.fin.strategies` | internal |
| `fin.kill_condition` | strategy_id, kind, threshold, declared_at | `svc.fin.strategies` | internal |

The trial count itself is `res.trial` in
[33](33-Scientific-Discovery.md); it is not repeated here.

## 5. Brief coverage

"Design a continuously operating financial research engine." It is the loop of
section 3, run nightly and not by the second: hypotheses enter, the ladder
advances or retires them, and every forecast is scored. It operates
continuously in the sense that matters, which is that no night's evidence is
thrown away.

### 5.1 Styles to support

`Mentions` counts source files in the strategy, prediction, evolution,
opportunity, reasoning, optimization and ingestion crates that name the
style [V]. A mention is not an implementation.

| The brief's item | Mentions | Version A | Note |
|---|---|---|---|
| Intraday research | 9 | Not pursued | The cited evidence is worst here (`R-32`), and data and latency cost most |
| Daily investing | — | Yes | The cadence of all three first families |
| Short-term investing | — | Held | Days to weeks; costs dominate; after a daily family passes |
| Long-term investing | — | Yes | The preservation and allocation families |
| Multi-year investments | — | Design only | Fund commitments are in [66](66-Private-Equity-Fund-Investing.md) |
| Value investing | 0 | Held | Needs licensed fundamentals ([14](14-Global-Data-Intelligence.md)) |
| Growth investing | 12 | Held | As above |
| Dividend investing | 2 | Held | As above |
| Momentum | 14 | Yes | Second family |
| Mean reversion | 5 | Held | Turnover is high; test after trend |
| Trend following | 8 | Yes | Second family |
| Statistical arbitrage | 10 | Not pursued | Needs intraday data, borrow and several venues |
| Factor investing | 16 | Held | Needs a licensed cross-section |
| Event-driven strategies | 3 | Held | Filings are free (`R-23`); the event study comes first |
| Fundamental analysis | 21 | As an input | Feeds valuation in [49](49-Business-Valuation.md) before it feeds a strategy |
| Technical analysis | 1 | As features only | A declared feature, never a rule trusted on its own |
| Sentiment analysis | 11 | Held | A paid source needs a value-of-information case ([22](22-Value-of-Information.md)) |
| Macroeconomic investing | 28 | Yes | Third family |
| Sector rotation | 0 | Held | A variant of the third family |
| Cross-asset relationships | 4 | Yes | Third family |
| Volatility analysis | 30 | As risk input | Used by limits ([42](42-Financial-Risk.md)); not traded |
| Income generation | 1 | Yes | The preservation family's bill ladder |
| Capital preservation | 1 | Yes | First family |

### 5.2 The strategy lifecycle

| The brief's step | Mechanism | Stage |
|---|---|---|
| Opportunity discovery | `qip-opportunity-engine`; anomalies from [33](33-Scientific-Discovery.md) | before `Candidate` |
| Hypothesis development | A registered hypothesis with a mechanism and a falsifier | before `Candidate` |
| Historical data validation | Point-in-time reads; licence posture; quality gates ([23](23-Data-Architecture.md)) | `Candidate` |
| Feature engineering | Declared features only, each with a knowable instant | `Candidate` |
| Candidate strategy development | The grammar and compiler in `qip-evolution` | `Candidate` |
| Historical simulation | The engine of [38](38-Backtesting.md), costs applied | `Candidate` |
| Walk-forward validation | Purged and embargoed folds, rolled forward | `Holdout` |
| Out-of-sample evaluation | `HoldoutGate`, on data no fit has seen | `Holdout` |
| Stress testing | Scenarios from [42](42-Financial-Risk.md) | `Holdout` |
| Benchmark comparison | The baseline named at registration | every stage |
| Independent review | The challenge of [85](85-Independent-Challenge.md) | before `Paper` and before `Advisory` |
| Paper trading | Simulated orders ([39](39-Paper-Trading.md)) | `Paper` |
| Shadow evaluation | Signals recorded against live prices, no orders | `Shadow` |
| Authorization | The owner, `L5`, after `OD-08` | `Advisory` |
| Limited approved deployment | A ticket the owner places by hand ([43](43-Financial-Execution.md)) | `Advisory` |
| Performance monitoring | The seven triggers and the declared kill conditions | every stage |
| Strategy retirement | `Retired`, with a lesson stored ([26](26-Institutional-Memory.md)) | `Retired` |

The costs and biases the brief lists for this section are handled, item by
item, in [38](38-Backtesting.md).

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read a strategy and its evidence | `L1` | |
| Register, simulate, ask a gate up to `Shadow` | `L2` | Inside the research budget; simulated money only |
| Demote | `L1`, automatic | Needs no approver, by design of the existing ledger |
| Retire with a lesson | `L3` | Reversible: a retired strategy can be re-registered as a new candidate, charged for its history |
| Admit a family, or raise the cap of three | `L4` | With a challenge on file |
| Move a strategy to `Advisory` | `L5` | The owner; needs `OD-08` and real books |
| Change a gate's thresholds | `L5` to relax, `L3` to tighten | |

The existing ledger asks for two approvers at the pilot rung, which assumes
a desk of people. With one owner, the second principal below `Advisory` is
the independent challenger; at `Advisory` there is one approver and it is
the owner. The pilot and scaled gates stay in the code unreached.

## 7. Cost and value

- **Cost**: model spend for generation and review, and compute for
  simulation, both metered to the family
  ([93](93-FinOps.md)). Data is the cost that decides breadth.
- **Value hypothesis**: one strategy that beats its baseline after costs
  through paper and shadow is worth more than thirty that pass a backtest.
  The planning value of the factory is zero until then.
- **Stop condition**: if no family reaches `Shadow` within twelve months of
  Phase 12's start, the factory stops generating and keeps only the
  preservation family, and the owner decides whether to continue (`Q-72`).

## 8. Validation

- Existing, in `qip-lifecycle`'s `tests/lifecycle.rs`, and kept:
  `a_promotion_that_skips_a_rung_cannot_be_constructed`,
  `a_promotion_whose_lifetime_trial_count_is_unknown_is_refused_naming_what_to_do`
  and `a_new_quarter_resets_the_running_count_and_not_the_lifetime`. They
  were located by name and not run in this review.
- New: `a_fourth_family_is_refused_while_three_are_active`,
  `a_strategy_without_a_named_baseline_is_not_registered`,
  `no_request_can_move_a_strategy_above_shadow_without_the_owner`.
- Measures ([98](98-Performance-Metrics.md)): trials per family, share of
  candidates that pass holdout, forward error of simulated against shadow
  results. A holdout pass rate above one in five means the gate is too
  loose or the trials are under-counted.
- Mutation: removing the cap check must fail the first new test; removing
  the baseline requirement must fail the second.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| A strategy passes by search (`F07`, `F02`) | Capital follows noise | Lifetime trial counts; deflation; a pre-registered hypothesis |
| Simulated results flatter (`F04`) | A pass that would not hold | Shadow evaluation, and forward error as a measure |
| All families fail together (`F03`) | The factory reports nothing for a year | The stop condition; the preservation family as floor |
| The owner trades on research that has not passed (`F09`) | A real loss the platform recorded as advice | Tickets only from `Advisory`; every ticket carries its stage |
| More families run than can be tested honestly (`F88`) | Cost with no result, and more luck to correct for | The cap is a test, not a guideline |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-72 | If no family reaches shadow in twelve months, does the factory continue, shrink to the preservation family, or stop? | Owner | Phase 12 |
| Q-73 | Which licensed source of daily prices is used for the first three families, and at what cost? | Owner, with [16](16-Data-Procurement.md) | Phase 12 |
| Q-74 | Are the pilot and scaled gates removed from the code, or kept unreached and marked? | Engineering, by ADR | Phase 12 |
