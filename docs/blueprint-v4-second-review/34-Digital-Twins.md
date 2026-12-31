# 34 — Digital Twins

Models of things the platform cannot experiment on directly: what is twinned,
which scenarios are run, by which method, and how assumptions and uncertainty
are stated. The option not taken is in [10](10-Counterfactual-Intelligence.md),
forecasts in [11](11-World-Models.md), scenario plans in
[12](12-Strategic-Intelligence.md), methods in [35](35-Mathematical-Intelligence.md).

## 1. Verdict

- **Honest finding: the tree twins one thing well, the platform's own trading
  decisions in a market, and nothing else on the brief's list.** `qip-twin`
  prices what the platform declined and types every simulated value so that it
  cannot enter a real total. `qip-simulation-engine` backtests and simulates a
  market whose counterparty agents carry one calibration label, not
  calibrated, because no real fill exists. No model of a deal, a capital
  stack, an owned company's statements, the platform's infrastructure or its
  agent organization exists, and the acceptance suite named for the twin
  cannot fail. **KEEP the types, P0; ADD two twins, P1.**
- **Build two twins first: the business being evaluated and its financing.**
  Both are deterministic cash models with a scenario grid, a sensitivity
  ranking and Monte Carlo over stated ranges. They are arithmetic with
  discipline, not a simulation platform. **ADD, P1.**
- **The assumption register is the product.** "Clearly quantify assumptions
  and uncertainty." A run with an unsourced assumption is refused, and every
  output is a range with the assumptions that move it most. **ADD, P1.**
- **Do not build** a model of global economies, an agent-based market model
  used as a predictor, a system dynamics or discrete event engine, or a live
  mirror of the infrastructure. Each waits on a question that needs it.
  **DEFER, PX.**

## 2. What exists today

TESTED means a test exists; none was run here. Nothing is verified in production.

| Thing | Path | State | Note |
|---|---|---|---|
| Counterfactual twin | `backend/crates/services/qip-twin/src/counterfactual.rs` | TESTED | Planning sees only the decision instant; settling receives the plan already fixed |
| Simulated value type | `backend/crates/services/qip-twin/src/value.rs` | TESTED | No accessor returns the value; the crate's documentation holds three examples that must fail to compile [V] |
| Capture and regret | `backend/crates/services/qip-twin/src/`, `capture.rs` and `regret.rs` | TESTED | Orders, fills, rejections and missed opportunities; which kind of alternative would have done better, with its sample size |
| Future trees | `backend/crates/services/qip-twin/src/futures.rs` | TESTED | Worlds not in history: a larger shock, a stronger propagation, scored against what then happened |
| Company and macro twin | `backend/crates/services/qip-twin/src/business.rs` | TESTED | Supply links and macro links, each naming its source; linear propagation capped at 8 hops [V]. Fractions of output only; no money and no statements |
| Execution twin calibration | `backend/crates/services/qip-twin/src/calibration.rs` | IMPLEMENTED | Recalibrated from the platform's own paper fills |
| Backtest clock | `backend/crates/services/qip-simulation-engine/src/clock.rs` | TESTED | A strategy has no method that reads a later price |
| Monte Carlo | `backend/crates/services/qip-simulation-engine/src/montecarlo.rs` | TESTED | Block bootstrap, Student-t and antithetic generators; a standard error on every result |
| Market simulator | `backend/crates/services/qip-simulation-engine/src/market.rs` | TESTED | Injected flash event, depth collapse, delayed feed, venue outage; never more generous than reality |
| Counterparty agents | `backend/crates/services/qip-simulation-engine/src/agents.rs` | TESTED | Five typed agents; `FlowCalibration` has one variant, `NotCalibrated` [V] |
| Scenario library | `backend/crates/libs/qip-contracts/src/scenario.rs` | TESTED | Historical and hypothetical scenarios; factor shocks; correlations are shocked too |
| Twin acceptance suite | `backend/crates/tests/qip-acceptance/tests/arch_042_twin_simulation.rs` | TESTED | Four tests that cannot fail; see below |

Read in the source [V]: of the four tests in `arch_042_twin_simulation.rs`,
one is an empty body marked as a placeholder, two read
`crates/libs/qip-twin/src/lib.rs`, a path that does not exist (the crate is
under `services/`), inside a guard that skips the assertion, and the fourth
passes for any non-empty file. The crate's own `tests/` directory holds the
real tests. Searched by `grep -rliE` over `backend/crates` [V]: system
dynamics or stock-and-flow code, nothing; discrete event simulation, nothing;
sensitivity analysis, one comment about privacy noise, and otherwise the word
names an instrument's exposure to a driver. No ranking routine exists.

## 3. Design

```mermaid
flowchart TB
    D["Documents and data, each with a class and a source"] --> A["Assumption register: value, range, source, evidence class"]
    A --> T["Twin: a deterministic model of the target"]
    S["Scenario set"] --> R["Run: grid, sensitivity ranking, Monte Carlo"]
    T --> R
    R --> O["Output: a range, its standard error, the assumptions that move it most"]
    O --> M["Typed as simulated, cited in a memo for the owner"]
    X["What then happened"] --> C["Reconcile and score"]
    O --> C
    C --> A
```

**Five rules of a twin.**

| Rule | What it prevents | Held by |
|---|---|---|
| Every assumption has a value, a range, a source and an evidence class | A confident output from a guess nobody can find | The register; a run with an unsourced assumption is refused |
| Every output is a range with a standard error and its three most sensitive assumptions | A single number read as a fact | The run record |
| A simulated value is a different type from a real one | A hypothetical in the books (`BP4-D14`) | The existing `Simulated` type |
| Never more generous than reality | Simulator optimism (`F04`) | Where the model cannot tell, it takes the reading that costs money |
| The same twin version, scenarios and seed give the same run | An answer that cannot be reproduced | Seeded streams; a digest per run |

**The two first twins.**

| Twin | Model form | Calibrated on | Output read |
|---|---|---|---|
| A business being evaluated | Monthly cash model: revenue by customer group, costs by line, working capital, tax | The seller's statements; the check is that the twin reproduces them within a tolerance (`Q-185`) | Cash available for debt service under each scenario; which assumptions decide it |
| Its financing | The capital stack and each debt schedule, in exact arithmetic | The term sheet or lender quote ([55](55-Acquisition-Financing.md)) | Coverage ratio and covenant headroom as a range; the rate at which coverage fails |

A deal twin will never have enough outcomes to be scored statistically.
Its check is reconciliation to history and comparison of its downside case
with the lender's own underwriting, and the document says so on every run.

**Sensitivity before sampling.** One assumption is moved across its range
while the others stay fixed, and the assumptions are ranked by their effect
on the decision measure. Only then are the top few sampled together. The
ranking tells the owner which three facts to verify in diligence, which is
worth more than the distribution. Arithmetic [E]: 10,000 paths of 120 months
are 1.2 million month-steps of a few dozen lines each, seconds on one
processor; compute is not the cost.

| Version | What runs |
|---|---|
| A | The deal twin and the financing twin, in the one process, on `qip-twin` and `qip-simulation-engine`. Market and portfolio twins as they exist. Tables are designed and wait on `OD-19` |
| B | A company twin calibrated monthly on real statements, with plan against actual; a product twin once a product sells; the staging environment as the release twin |
| C | A merger twin from two company twins; system dynamics or discrete event simulation where an operational question needs one |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.sim.twin-calibrated.v1` | `svc.sim.twin` | twin id, target kind, subject ref, data digests, reconciliation error, assumptions version, checked by | `svc.acq.valuation`, `svc.obs.audit` |
| `evt.sim.run-completed.v1` | `svc.sim.twin` | run id, twin id and version, scenario ids, method, seed, paths, measure with interval and standard error, top assumptions by sensitivity | `svc.acq.valuation`, `svc.acq.financing`, `svc.risk.enterprise`, `svc.ai.evals` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/sim/twins` | List twins and their calibration state | L1 | target kind, subject; rows |
| `POST /v1/sim/twins` | Create a twin for a subject | L2 | target kind, subject ref, model form; id |
| `PUT /v1/sim/twins/{id}/assumptions` | Set or change assumptions; a change makes a new version | L2 | name, value, range, source ref, evidence class; the version |
| `GET /v1/sim/scenarios` | List scenario definitions | L1 | kind; rows |
| `POST /v1/sim/runs` | Run scenarios on a twin version | L2 | twin id, scenario ids, method, seed, paths; run id |
| `GET /v1/sim/runs/{id}` | Read a run | L1 | none; range, standard error, sensitivity ranking, assumptions used |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `sim.twin` | id, target_kind, subject_ref, model_form, version, calibrated_at, reconciliation_error, state | `svc.sim.twin` | confidential |
| `sim.assumption` | twin_id, version, name, value, low, high, distribution, source_ref, evidence_class, set_by, set_at | `svc.sim.twin` | confidential |
| `sim.scenario` | id, kind, drivers, magnitudes, duration, source_ref, version | `svc.sim.twin` | internal |
| `sim.run` | id, twin_id, twin_version, scenario_ids, method, seed, paths, measure, interval_low, interval_high, standard_error, sensitivity_rank, ran_at | `svc.sim.twin` | confidential |

Not redeclared: counterfactual scores ([10](10-Counterfactual-Intelligence.md)),
scenario plans ([12](12-Strategic-Intelligence.md)), forecasts
([11](11-World-Models.md)). Backtest records belong to [38](38-Backtesting.md).

## 5. Brief coverage

| Twin target (brief section 14) | Decision | Version | Model, and what would change the decision |
|---|---|---|---|
| Global economies | HOLD as a twin | None | A few published scenarios applied as shocks; no economy is modelled. Nothing foreseen changes this for one developer |
| Financial markets | KEEP | A | The market simulator and tick replay, labelled not calibrated; used to stress a strategy, never to predict. Calibration needs real fills (`Q-188`) |
| Investment portfolios | KEEP | A | Stress with shocked correlations, Monte Carlo, the counterfactual twin; paper positions only |
| Businesses being evaluated for acquisition | ADD first | A | The deal twin of section 3 |
| Existing portfolio companies | DEFER | B | Needs an owned company; calibrated on monthly actuals |
| Acquisition financing structures | ADD first | A | The financing twin of section 3 |
| Potential mergers | DEFER | C | Two company twins with integration assumptions; nothing before two companies are owned |
| Commercial products | DEFER | B | Unit economics: price, volume, churn; once a product sells |
| The platform's own infrastructure | IMPROVE, not as a model | B | Drills on a test environment against the scenarios of [97](97-Failure-Scenarios.md); a capacity model when one host is no longer enough |
| The platform's AI agent organization | ASSESS | B | A replay of recorded runs under a changed roster or budget, from call records ([31](31-Model-Routing.md)); a replay, not a simulation |

| Simulate (brief section 14) | Twin | Driver varied, and the source of its range |
|---|---|---|
| Economic downturns | Deal, company, portfolio | A revenue and margin path and tighter credit; historical scenarios in the library; sector history where licensed (`Q-186`) |
| Interest rate changes | Financing, portfolio | The base rate path against the debt's reset terms; the range is stated by the owner |
| Revenue growth | Deal, company, product | Growth by customer group; the seller's history and a reference class |
| Customer losses | Deal, company | Loss of the largest one, two and three customers; the customer concentration found in diligence |
| Operating expense changes | Deal, company | Wages, rent and input costs by line |
| Debt repayments | Financing | Amortization, prepayment and a balloon; the term sheet |
| Financing terms | Financing | Rate, tenor, guarantee and covenant sets; lender quotes |
| Technology transformations | Company | Cost and duration of a system change with an overrun range [U] |
| Business expansion | Company, product | A new site or line: capacity, ramp and fixed cost |
| Mergers | Merger | Synergy and its opposite, as ranges; Version C |
| Acquisitions | Deal with financing | Price, structure and closing costs, run together |
| Integration delays | Company, merger | Months of delay times the monthly cost of delay |
| Management changes | Company | Loss of a key person as a stated revenue and replacement-cost shock; not modelled further [A] |
| Software releases | Infrastructure | The acceptance suite and a staged rollout in a test environment |
| Infrastructure failures | Infrastructure | The failure scenarios of [97](97-Failure-Scenarios.md) run as drills ([83](83-Self-Healing.md)) |

[100](100-Technology-Selection.md) has no row for a simulation method; the
decisions below are this document's.

| Method (brief section 14) | In the tree | Decision | What measurement would change it |
|---|---|---|---|
| Monte Carlo simulation | Three generators with standard errors | KEEP | Not dropped; a result without a standard error is refused |
| Agent-based simulation | Five counterparty agents, not calibrated | KEEP for stress; HOLD as a predictor | Calibration against real fills, which paper trading cannot produce |
| System dynamics | None | HOLD | A question about feedback over time (receivables, stock, hiring lag) that a monthly cash model cannot answer |
| Discrete event simulation | None | HOLD | A capacity decision in an owned business where waiting time matters |
| Probabilistic forecasting | Intervals and the forecast ledger ([11](11-World-Models.md)) | ADOPT | Coverage outside the band of [08](08-Metacognition.md): recalibrate |
| Sensitivity analysis | None as a routine | ADD first | Not dropped; it is the cheapest method and ranks what diligence should check |

## 6. Controls and authorization

| Action | Level | Control |
|---|---|---|
| Read twins, runs and assumptions | L1 | The reader's class; deal twins are confidential |
| Build a twin, set an assumption, run scenarios | L2 | Every assumption sourced; inside the processor budget |
| Mark a twin calibrated; cite a run in a memo | L3 | Reconciliation checked by a party other than the builder ([85](85-Independent-Challenge.md)) |
| Change a tolerance or the rule that refuses unsourced assumptions | L5 | A change to an independent evaluation control |
| Act on a run: an offer, a loan application, a hire, a price | L5 | The owner, every time. A twin recommends; it does nothing |

- **Protected:** the simulated type, the refusal of unsourced assumptions and
  the reconciliation tolerance.
- **Financial control:** no simulated value is posted to a ledger or summed
  with a real one. The platform stays paper trading; a twin has no path to an
  order, a payment or an outside act.
- **Data:** a deal twin is built from documents under an agreement and is
  confidential; which model tiers may read them is `OD-12`. Personal data is
  kept out: a customer list enters as concentration figures, not names.
- **Failure handling:** a missing assumption refuses the run. A twin that no
  longer reconciles is marked stale and cannot be cited. An optimistic result
  (`F04`) is met by the pessimistic-reading rule and by scoring against what
  then happened.

## 7. Cost and value

- **Drivers:** the hours to build and source a twin per deal; document
  extraction calls ([31](31-Model-Routing.md)); the owner's time to state
  ranges. Compute is negligible for a cash model [E].
- **Unit of cost:** hours and dollars per calibrated twin; per run it is
  close to nothing.
- **Value hypothesis [A]:** the sensitivity ranking changes what diligence
  examines and what price is offered. It is checkable per deal: did the top
  three assumptions get verified, and did any change the offer?
- **Stop condition:** if across the first three deals the ranking changed
  neither diligence nor price, the twin is reduced to a base and a downside
  case. A twin outside its tolerance for two periods is not cited.

## 8. Validation

The crate's own tests are in section 2. The design adds:

| Test | A mutation that must fail it |
|---|---|
| `a_run_with_an_assumption_that_has_no_source_is_refused` | Defaulting the source to a blank |
| `a_run_reports_its_standard_error_and_its_three_most_sensitive_assumptions` | Returning the mean alone |
| `a_twin_reproduces_the_statements_it_was_calibrated_on_within_its_tolerance` | Comparing the twin with its own output |
| `a_twin_cannot_be_marked_calibrated_by_the_party_that_built_it` | Dropping the identity comparison |
| `the_same_twin_version_scenarios_and_seed_give_the_same_run_digest` | Drawing from an unseeded stream |
| `the_twin_acceptance_suite_fails_when_the_counterfactual_engine_is_removed` | Today's suite would still pass; it is strengthened, not deleted |

| Measure | Threshold | Why |
|---|---|---|
| Runs whose assumptions all carry a source and a class | 100% | The register is the product |
| Reconciliation error of a calibrated twin | Inside the tolerance of `Q-185` | Otherwise it models something else |
| Memos citing a run that include its sensitivity ranking | 100% | A range without its drivers cannot be acted on |
| Twin forecasts later scored | All that resolve | A twin is a forecaster ([11](11-World-Models.md)) |

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| False precision | A range from guessed inputs read as knowledge | Evidence class on every assumption; unsourced refused |
| The seller's statements are wrong | A twin calibrated to fiction | Reconciliation is not verification; diligence by an accountant (`OD-13`) |
| The uncalibrated market model is believed | Strategies tuned to a synthetic market (`F04`) | The label on every run; stress use only |
| Twin building crowds out deal work | Hours spent modelling, not deciding | The stop condition; two twins only in Version A |

| Id | Question | Who answers | Blocks |
|---|---|---|---|
| Q-185 | What reconciliation tolerance makes a deal twin calibrated, and who checks it? | The owner, with the accountant of `OD-13` | The calibrated state; Phase 23 |
| Q-186 | Which published downturn and rate scenarios may be used as shocks under their licences? | The owner, on [16](16-Data-Procurement.md)'s process | The scenario set; Phase 23 |
| Q-187 | Does the financing model of Phase 5 use this assumption register from the start? | The engineer, with the owner | The financing twin; Phase 5 |
| Q-188 | Is the counterparty flow ever calibrated, given that no real fill exists? | The owner, under `OD-08` | Use of the market twin beyond stress; Phase 12 |
