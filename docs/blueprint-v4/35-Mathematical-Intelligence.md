# 35 — Mathematical Intelligence

The eighteen methods and thirteen libraries of brief section 15: what the tree
already implements, what is worth adding, and what waits. Forecasts are in
[11](11-World-Models.md), causal claims in [09](09-Causal-Intelligence.md),
simulation in [34](34-Digital-Twins.md), the sandbox contract in
[33](33-Scientific-Discovery.md), quantum methods in [36](36-Quantum-Architecture.md).

## 1. Verdict

- **Honest finding: the tree implements more of this list than the platform
  uses.** Regression with a Granger test, a hidden Markov model, a simplex and
  a quadratic solver, annealing, Monte Carlo with standard errors, a
  constraint solver, a level-shift detector and online estimators all exist
  in-tree, deterministic and with no outside dependency. The online
  estimators are named by no other crate. The gap is use and scoring, not the
  number of methods. **IMPROVE, P1.**
- **Four are worth doing first, and all four have code:** Bayesian inference
  for small samples, Monte Carlo simulation with stated assumptions,
  change-point detection pointed at forecast errors, and operations research
  on the in-tree solvers for allocation and debt schedules. **IMPROVE, P1.**
- **Seven methods have no code by name**: copulas, extreme value theory,
  stochastic, robust and multi-objective optimization, optimal control and
  game theory. Two earn a trial on the solvers that exist (stochastic and
  robust optimization); the rest are ASSESS or HOLD. **DEFER, PX.**
- **All thirteen libraries live in the sandbox or nowhere.** None enters the
  Rust workspace, and the sandbox waits on `OD-17`. Five are TRIAL, six
  ASSESS, two HOLD in [100](100-Technology-Selection.md). **RESEARCH, P2.**
- **Do not build** a sampler in Rust, a general solver framework, a second
  backtester or a copula library. A method on a decision path is in-tree and
  tested against published vectors, or it is not on a decision path.

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Regression and tests | `backend/crates/libs/qip-numerics/src/stats.rs` | TESTED | `ols`, `granger_causality`, `granger_causality_controlling_for`, `shrink_covariance`, `autocorrelation`, robust scores |
| Online estimators | `backend/crates/libs/qip-numerics/src/online.rs` | TESTED | Weighted covariance, recursive least squares, streaming principal components. No file outside the crate names them [V] |
| Bounded-memory estimators | `backend/crates/libs/qip-numerics/src/streaming.rs` | TESTED | Quantile, cardinality and sampling sketches, each built from a declared error bound |
| Hidden Markov model | `backend/crates/libs/qip-numerics/src/hmm.rs` | TESTED | Two Gaussian states by design; Baum-Welch, Viterbi and a forward filter |
| Linear programming | `backend/crates/libs/qip-numerics/src/lp.rs` | TESTED | Two-phase simplex with an anti-cycling rule; carries the tail-loss formulation |
| Quadratic programming | `backend/crates/libs/qip-numerics/src/qp.rs` | TESTED | An operator-splitting solver for portfolio construction |
| Annealing | `backend/crates/libs/qip-numerics/src/anneal.rs` | TESTED | Binary quadratic problems; the classical baseline of [36](36-Quantum-Architecture.md) |
| Monte Carlo | `backend/crates/services/qip-simulation-engine/src/montecarlo.rs` | TESTED | Block bootstrap, Student-t and antithetic generators; a standard error on every result |
| Bayesian update | `backend/crates/services/qip-reasoning-engine/src/bayes.rs` | TESTED | Belief update over an evidence set |
| Constraint solver | `backend/crates/services/qip-reasoning-engine/src/constraint.rs` | TESTED | Finite domains, a minimal conflict set, refusal beyond 2^20 assignments [V] |
| Level-shift detector | `backend/crates/libs/qip-observability/src/aiops.rs` | TESTED | `detect_level_shift`, used by the kernel on its own telemetry |
| Present-state filters | `backend/crates/services/qip-world-model/src/now.rs` | TESTED | Names a local-level filter, a particle filter and a robust median filter; which are complete was not examined |
| Tail measures | `backend/crates/libs/qip-risk/src/metrics.rs` | TESTED | Expected shortfall |
| Overfitting corrections | `backend/crates/libs/qip-numerics/src/validation.rs` | TESTED | See [33](33-Scientific-Discovery.md) |

Searched and not found [V], each a `grep -rliE` over `backend/crates` that
printed nothing: copulas; generalized Pareto, peaks over threshold or other
extreme value estimators; stochastic, robust or multi-objective optimization;
optimal control; game theory; Fourier, wavelet or spectral code; autoregressive
moving-average, conditional-variance or cointegration models; conjugate or
beta-binomial updates. The last matters: [100](100-Technology-Selection.md)
names conjugate updates as what is used instead of a sampler, and no such
code exists yet (`Q-190`). `qip-numerics` holds 7,377 lines of source [V].

## 3. Design

```mermaid
flowchart TD
    Q["A question that needs a method"] --> A{"Does the tree hold the method?"}
    A -->|"yes"| U["Use it: deterministic and replayable"]
    A -->|"no"| S{"Small enough to write and test against published vectors?"}
    S -->|"yes"| W["Write it in-tree, behind an experiment"]
    S -->|"no"| O{"Is the sandbox accepted?"}
    O -->|"no"| X["Not used; the simpler baseline stands"]
    O -->|"yes"| P["Run in the sandbox; the result is evidence"]
    P --> D{"Needed on a decision path?"}
    D -->|"no"| E["Stays evidence"]
    D -->|"yes"| W
    U --> R["Reported with an interval and its baseline"]
    W --> R
```

**Three rules of numerical honesty.**

| Rule | What it prevents | Where it holds today |
|---|---|---|
| Every estimate carries an interval or a standard error | Simulation noise read as signal | The Monte Carlo module; conformal intervals ([30](30-Advanced-AI.md)) |
| Every optimizer reports feasibility and the baseline it was compared with | An optimum of estimation error | The compute router ([36](36-Quantum-Architecture.md)); not yet general |
| Statistics are `f64`, money is `Decimal`, and the crossing is stated where it happens | A rounded statistic posted as a balance | The core rules of the repository |

**The first four.**

| Method | Why first | First use |
|---|---|---|
| Bayesian inference | Deals and owned companies give a handful of outcomes; a prior with a stated source is the honest tool | Deal outcome rates, valuation ranges, calibration ([08](08-Metacognition.md)) |
| Monte Carlo simulation | The generators and their standard errors exist | Deal and financing scenarios ([34](34-Digital-Twins.md)) |
| Change-point detection | A detector exists and watches only telemetry | Forecast errors and company metrics, as a drift signal ([32](32-Continuous-Learning.md)) |
| Operations research | A simplex, a quadratic solver and a constraint solver exist | Allocation across deals ([72](72-Enterprise-Capital-Allocation.md)) and debt schedules ([55](55-Acquisition-Financing.md)) |

| Version | What runs |
|---|---|
| A | In-tree methods only, each result with its interval and baseline. Closed-form Bayesian updates are written and tested. Sandbox libraries only if `OD-17` is accepted |
| B | Structural models for an owned company's monthly series; integer programming for scheduling; scenario programs for allocation |
| C | Methods shared across companies; hierarchical models where several companies give grouped data |

## 4. Contracts

This document owns no event, path or table. Estimates are recorded as
forecasts ([11](11-World-Models.md)), experiments
([33](33-Scientific-Discovery.md)) and simulation runs ([34](34-Digital-Twins.md)).

## 5. Brief coverage

[100](100-Technology-Selection.md) has no row for a method, so the decisions
in the first table are this document's.

| Method (brief section 15) | In the tree | Decision | What measurement would change it |
|---|---|---|---|
| Econometrics | Least squares, a Granger test with controls, covariance shrinkage | KEEP; add no time-series family by default | A target where an autoregressive model beats the seasonal naive forecast beyond noise: add that one model |
| Bayesian inference | A belief update over evidence | ADOPT; write the closed-form updates | Not dropped; a result that moves with the prior is reported as prior-driven |
| Hidden Markov models | Two Gaussian states | KEEP at two states | Regime-conditional sizing fails against the same sizing without the regime term on a declared holdout: retire its use |
| Structural time-series models | Filters named in the present-state estimator | ASSESS, for an owned company's monthly series | Beats the seasonal naive forecast on at least 36 months [A] |
| Change-point detection | A level-shift detector on telemetry | IMPROVE: point it at forecast errors | Alarms that do not precede a fall in the forward score: retune or drop |
| Copula models | None | HOLD | A book with enough history where shocked-correlation scenarios understate joint losses measured forward |
| Extreme value theory | None; empirical expected shortfall and Student-t sampling | ASSESS | Tail exceedances outside their binomial bounds on the empirical measure |
| Monte Carlo simulation | Three generators with standard errors | KEEP | Not dropped; a result without a standard error is refused |
| Stochastic optimization | None by name; the simplex carries the tail-loss form | TRIAL, as scenario programs on the in-tree solver | The scenario answer does not beat a ranked list on realized outcomes |
| Robust optimization | None; covariance shrinkage | TRIAL, as interval bounds on inputs to the in-tree solvers | The nominal optimum survives the sensitivity runs of [34](34-Digital-Twins.md): the robust form is not needed |
| Multi-objective optimization | None | HOLD: a weighted score with the weights stated | A decision where the owner cannot state weights and needs to see the frontier |
| Optimal control | None | HOLD | Execution cost measured on real fills, which paper trading cannot produce |
| Operations research | Simplex, quadratic solver, bounded constraint solver | KEEP; integer programming is a Version B trial | An instance beyond the in-tree limits |
| Game theory | None | ASSESS: small explicit games; the record belongs to [12](12-Strategic-Intelligence.md) | A negotiation where the explicit game changed the offer made |
| Information theory | Entropy of a posterior; the population stability index | KEEP as measures | None; they are instruments |
| Signal processing | None; weighted online estimators | HOLD | A source sampled faster than the decision it serves, needing a filter |
| Causal inference | Causal modules and a Granger test with controls | TRIAL, by the routine of [09](09-Causal-Intelligence.md) | A claim that survives refutation and changes a decision |
| Constraint programming | Finite-domain search with a minimal conflict set | KEEP, bounded; accepted ADR 0150 keeps satisfiability and integer solver crates out of the platform | A posed problem beyond 2^20 assignments goes to the sandbox, never to the platform |

The verdict column below quotes [100](100-Technology-Selection.md) unchanged.
Every library runs in the sandbox, so every row also waits on `OD-17`.

| Library (brief section 15) | Verdict | Why, and what is used instead | What would change it |
|---|---|---|---|
| PyMC | TRIAL | Hierarchical Bayesian models for small samples. Instead: conjugate updates in-tree | No grouped-data question in two quarters: HOLD |
| Stan | ASSESS | The reference sampler, with a heavier toolchain. Instead: PyMC | PyMC fails its diagnostics on a model that is needed |
| NumPyro | ASSESS | Faster sampling at the price of another array stack. Instead: PyMC | Sampling time measured as the bottleneck |
| DoWhy | TRIAL | Identification and refutation as a routine. Instead: hand-written comparisons | Refutation changes no conclusion in two quarters: HOLD |
| EconML | ASSESS | Heterogeneous effects, when the data volume supports them. Instead: stratified comparisons | Thousands of units with a recorded treatment [A] |
| Optuna | TRIAL | Search with a fixed, recorded trial budget. Instead: grid search | Grid search at the same budget does as well: HOLD |
| OR-Tools | TRIAL | Version B: integer scheduling and assignment in an owned business; allocation with indivisible deals. Instead: a ranked list | The ranked list is within noise of the integer optimum |
| CVXPY | TRIAL | Convex prototypes for portfolios and capital stacks. Instead: `qip-numerics` | Prototypes never differ from the in-tree answers: HOLD |
| DEAP | HOLD | The workspace has its own evolution engine: `qip-evolution` | None foreseen |
| pymoo | ASSESS | Only when a real decision needs a frontier of trade-offs. Instead: a weighted score, weights stated | The multi-objective row above |
| QuantLib | ASSESS | Needed only if rate or option instruments enter the book. Instead: amortization arithmetic in-tree | Such an instrument is proposed for the book |
| LEAN | HOLD | A second backtesting engine beside the in-tree simulator: `qip-simulation-engine` | None foreseen |
| vectorbt | ASSESS | Fast screening of ideas before the in-tree backtester. Instead: a spreadsheet-sized test | Screening shown to save trials, with each screened variant still charged ([33](33-Scientific-Discovery.md)) |

"Require measured comparisons against optimized classical approaches" is
covered in [36](36-Quantum-Architecture.md), with the rest of the section.

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read estimates, intervals and baselines | L1 | None |
| Run a method in-tree or in the sandbox | L2 | Inside the trial and processor budgets; a registered experiment |
| Change the method behind a forecast target | L3 | An evaluation against the baseline and the frozen copy ([32](32-Continuous-Learning.md)) |
| Put a new numerical routine on a decision path; add a numerical crate | L4 | Published vectors; an allow-list line and its ADR (ADR 0109) |
| Change a risk measure's definition or a limit computed from one | L5 | The owner, every time |

- **Protected:** risk measures and the limits computed from them. A method
  may inform a limit; it cannot move one.
- **Financial control:** balances, accounting and risk checks are exact
  deterministic code ([31](31-Model-Routing.md)). No estimate here is posted
  as a figure in the books.
- **Data:** an estimate takes the class of its inputs.
- **Failure handling:** a solver that does not converge returns a refusal,
  not its last iterate. An estimate below the minimum sample of
  [08](08-Metacognition.md) is not issued. A sandbox result that does not
  reproduce is inconclusive ([33](33-Scientific-Discovery.md)).

## 7. Cost and value

- **Drivers:** developer hours to write, test and keep in-tree numerics; the
  sandbox toolchain if accepted; trials spent choosing between methods.
- **Unit of cost:** developer hours per method on a decision path, and trials
  per method adopted.
- **Value hypothesis [A]:** using four existing methods with intervals and
  baselines is worth more than adding eight new ones. The comparison is
  measurable in forecast scores ([11](11-World-Models.md)).
- **Stop condition:** a TRIAL that has changed no decision in two quarters
  returns to HOLD. An in-tree routine that no crate names for two quarters is
  a candidate for removal; the online estimators are the standing example.

## 8. Validation

Existing tests are in section 2. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `an_estimate_without_an_interval_or_a_standard_error_is_refused` | Making the error field optional |
| `an_optimizer_result_names_the_baseline_it_was_compared_with` | Returning the optimum alone |
| `a_closed_form_update_matches_its_published_worked_example` | Swapping the two shape parameters |
| `a_level_shift_in_forecast_errors_raises_a_drift_signal` | Leaving the detector on telemetry only |
| `a_solver_that_does_not_converge_returns_a_refusal_and_no_weights` | Returning the last iterate |

| Measure | Threshold | Why |
|---|---|---|
| In-tree numerical modules with a caller outside their crate | 100%, or a removal note | Code nobody calls is cost without value |
| Interval coverage of issued estimates | The band of [08](08-Metacognition.md) | Honest uncertainty |
| Tail exceedances of the shortfall measure | Inside binomial bounds for the sample | The test that would promote extreme value methods |
| Methods adopted with a recorded baseline comparison | 100% | The door of [30](30-Advanced-AI.md) |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Method shopping | The best of many tries reported as a finding | Every variant is a trial ([33](33-Scientific-Discovery.md)) |
| An optimizer maximizes estimation error | Confident, wrong allocations | Shrinkage, constraints, the ranked-list baseline, robust bounds |
| A subtle error in in-tree numerics | Wrong figures, reproducibly | Published vectors; determinism makes the error findable |
| The sandbox is refused | Thirteen libraries unavailable | `Q-191`; the first four methods need none of them |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-189 | Which forecast targets get a structural or autoregressive model beyond the seasonal naive baseline first? | The engineer, by an experiment | Two method rows; Phase 24 |
| Q-190 | Where are the closed-form Bayesian updates written, and against which published examples are they tested? | The engineer | Small-sample estimates for deals; Phase 4 |
| Q-191 | If `OD-17` is refused, which functions of the five TRIAL libraries are written in-tree and which are dropped? | The owner, on the engineer's list | The library trials; Phase 9 |
