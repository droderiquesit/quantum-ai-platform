# 40 — Portfolio Management

How approved ideas become a sized set of positions, and how the result is
judged. Which strategies may contribute is in
[37](37-Strategy-Factory.md); the pools the positions belong to are in
[72](72-Enterprise-Capital-Allocation.md); the limits that veto a proposal
are in [42](42-Financial-Risk.md); placing a trade by hand is in
[43](43-Financial-Execution.md).

## 1. Verdict

- **Construction is sound and should not grow.** One problem type, four
  objectives, five solvers behind one router, and a proposal that is
  explicitly not an order [V]. It refuses to size an unreviewed idea, and
  when a cap makes a target unreachable the cap wins and the proposal says
  so. Class `KEEP`, priority `P1`.
- **Sizing needs return forecasts, and none here has earned belief.** No
  strategy has a scored record on real prices, and the published record of
  such attempts is poor (`R-32`). Until one does, the honest
  portfolio is the simple one: equal weight inside each family, capped,
  with everything else in bills. Class `ADD`: a sizing rule that starts
  simple and is earned up (section 3.2).
- **A clever optimizer must beat a dull one.** Equal weight and minimum
  variance are computed every time and stored beside the chosen answer. An
  optimizer that does not beat them after costs over a stated horizon is
  switched off for that family.
- **This is a book of simulated positions.** The owner's real holdings are
  outside it. If the owner wants advice that accounts for them, they are
  entered by hand as totals by asset class and nothing finer.
- **Do not build**: a growth-optimal sizing rule on estimated edges, a
  covariance model per regime, daily rebalancing, or leverage.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Construction from approved convictions | `qip-portfolio-engine`, `construction.rs` | TESTED | Mandate holds gross, position cap, long-only, maximum holdings, minimum position, turnover cost, risk aversion [V] |
| A proposal, not an order | `qip-portfolio-engine`, `proposal.rs` | TESTED | Legs with reference price, current and target weight, cost; rationale; compromises; checks passed |
| One problem, four objectives | `qip-optimization-engine`, `problem.rs` | TESTED | Mean-variance, minimum variance, risk parity, track a target [V] |
| Five solvers behind a router | `qip-optimization-engine`, `router.rs` | TESTED | Quadratic program, annealing, exact enumeration, quantum, quantum-inspired [V]; the classical baseline is always solved and wins ties (ADR 0006) |
| Allocation between families before strategies | `qip-optimization-engine`, `families.rs` | TESTED | Diversification is won between families, not inside them |
| Exact accounting of positions | `qip-portfolio` | TESTED | Equity equals cash plus position value, to the last unit |
| Attribution that must add up | `qip-learning-engine`, `attribution.rs` | TESTED | A residual is a defect and not an "other" bucket (ADR 0007) |
| A record comparing the chosen weights with a simple rule over time | — | Absent | |
| A sizing rule tied to a strategy's proof | — | Absent | |

## 3. Design

### 3.1 From idea to proposal

```mermaid
flowchart LR
    STAGE["Strategies at Paper, Shadow or Advisory"] --> VIEW["Convictions with a forecast and a horizon"]
    VIEW --> FAM["Budget per family"]
    FAM --> SIZE["Size inside the family by the proof tier"]
    SIZE --> SOLVE["Router: the classical answer always, others if configured"]
    SOLVE --> DULL["Equal weight and minimum variance, same inputs"]
    DULL --> PROP["Proposal: weights, cost, compromises"]
    PROP --> RISK{"Every limit in 42 passes?"}
    RISK -->|"no"| REF["Refused, with the limit named"]
    RISK -->|"yes"| SIM["Simulated orders, in 39"]
    SIM --> ATT["Attribution with a zero residual"]
    ATT --> CMP["Chosen against dull, scored"]
    CMP --> FAM
```

### 3.2 Size follows proof

| Proof tier | A strategy is here when | Sizing rule |
|---|---|---|
| Unproven | At `Paper` | Equal weight inside the family; the family capped at an equal share of the risk budget |
| Shadow-tested | A quarter of shadow signals scored better than the baseline | Weighted by inverse volatility, still capped |
| Advisory | The owner has accepted it (`OD-08`) | The optimizer may size it, at a stated fraction of what it asks for |

The brief asks for sophistication. The evidence supports starting with the
rule that has nothing to estimate, because an optimizer fed a poor forecast
concentrates the book in the forecast's largest error.

### 3.3 Rules

1. **The cash position is a decision.** What is not invested earns the bill
   rate (`R-33`), and the proposal states it as a position and not as a
   remainder.
2. **Trade only when it pays.** A rebalance happens when the expected
   benefit exceeds its cost by a stated margin, checked monthly, never by
   the calendar alone.
3. **One bet is counted once.** Two strategies holding the same risk are
   one position for every limit. The axis limits in `qip-risk` do this
   today; the axes are declared per instrument.
4. **The proposal carries its rejected alternatives**: the two simple
   rules, and doing nothing.
5. **No leverage and no short selling in Version A.** The mandate's
   long-only flag is set, and the leverage limit is one.

### 3.4 Versions

| Version | Portfolio |
|---|---|
| A | One simulated book, up to three families, monthly rebalance check |
| B | A second book for the owner's advisory tickets, once Door 2 gives real books; the two are never netted |
| C | Books per entity, if a holding company exists ([67](67-Holding-Company-Management.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.fin.portfolio-proposed.v1` | `svc.fin.portfolio` | proposal_id, book, as_of, legs, cash_weight, turnover, cost, compromises, dull_alternatives | `svc.risk.market`, `svc.fin.paper` |
| `evt.fin.portfolio-refused.v1` | `svc.fin.portfolio` | proposal_id, limit, observed, threshold | `svc.ctl.command` |
| `evt.fin.attribution-computed.v1` | `svc.fin.portfolio` | book, period, total, components, residual | `svc.ai.evals`, `svc.fin.strategies` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/fin/books/{book}` | Positions, cash and equity of one book | L1 | returns positions, each with its money kind |
| `GET /v1/fin/proposals/{id}` | A proposal with its alternatives and its checks | L1 | returns legs, compromises, dull alternatives, limits checked |
| `POST /v1/fin/proposals` | Build a proposal for a simulated book | L2 | book, as_of; returns proposal_id or a refusal naming the limit |
| `GET /v1/fin/books/{book}/attribution` | Where the result came from | L1 | from, to |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `fin.book` | id, name, money_kind, mandate_digest, opened_at | `svc.fin.portfolio` | internal; confidential when it holds the owner's tickets |
| `fin.proposal` | id, book, as_of, target_gross, turnover, cost_bps, compromises, state | `svc.fin.portfolio` | internal |
| `fin.proposal_leg` | proposal_id, instrument, current_weight, target_weight, quantity, reference_price, strategy_ids | `svc.fin.portfolio` | internal |
| `fin.sizing_comparison` | proposal_id, rule, weights_digest, horizon_end, realised_result | `svc.fin.portfolio` | internal |
| `fin.attribution` | book, period, component, amount, residual | `svc.fin.portfolio` | internal |

## 5. Brief coverage

The brief gives no separate list for portfolio management. These of its
styles and requirements are owned here.

| The brief's words | Where it is met |
|---|---|
| Income generation | The bill ladder is a position the constructor may choose; its rate is the hurdle |
| Capital preservation | Cash and bills are the default destination of anything not earned by a strategy |
| Sector rotation | A family that sizes by axis; held until a first family passes |
| Cross-asset relationships | The axis limits, so that one economic bet is counted once |
| Benchmark comparison | The two simple rules are stored beside every proposal |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Build or read a proposal | `L2`, `L1` | Simulated book |
| Turn a proposal into simulated orders | `L2` | Only through [39](39-Paper-Trading.md), after every limit passes |
| Raise a cap, allow leverage or short positions | `L5` | A change to the mandate |
| Lower a cap | `L3` | Tightening |
| Act on a proposal with real money | The owner, outside the platform | A ticket ([43](43-Financial-Execution.md)); never an order |

On failure of a data input the proposal is refused and the book stays as it
is. No model sizes a position: the sizing rule and the limits are code
(`BP4-D07`).

## 7. Cost and value

- **Cost**: seconds of compute a month [A]. The cost that matters is
  turnover, which the proposal states before it is accepted.
- **Value**: avoiding the largest avoidable loss, which is concentration in
  a wrong forecast. A better optimizer is worth nothing until a forecast is
  worth something.
- **Stop condition**: an optimizer that loses to equal weight after costs
  over four quarters for a family is retired for that family.

## 8. Validation

- `a_proposal_without_its_two_simple_alternatives_is_not_stored`
- `an_unproven_strategy_is_sized_equally_whatever_its_forecast_says`
- `two_strategies_holding_the_same_risk_count_once_against_a_limit`
- `a_rebalance_whose_cost_exceeds_its_benefit_is_not_proposed`
- `attribution_with_a_residual_is_refused`: the existing property, kept.
- Measure: the difference between the chosen weights and equal weight, after
  cost, per family per quarter, with its interval.
- Mutation: let an unproven strategy use the optimizer, and the second test
  must fail.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Concentration in one idea under several names (`F11`) | A loss larger than any limit seemed to allow | Axis limits; one bet counted once |
| Correlations rise together in a fall (`F03`) | Diversification disappears when needed | Stress scenarios in [42](42-Financial-Risk.md), sized for correlations at one |
| The optimizer is trusted for being complex | Cost with no gain | The dull comparison, every time |
| The simulated book is read as wealth (`F79`) | Wrong decisions about real money | The kind on every figure; two books never netted |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-80 | What share of the risk budget may one family hold while nothing is proven? The proposal is an equal share among active families | Owner | Phase 12 |
| Q-81 | Does the owner want outside holdings, as totals by asset class, to count in the advisory book's limits? | Owner | Phase 17 |
