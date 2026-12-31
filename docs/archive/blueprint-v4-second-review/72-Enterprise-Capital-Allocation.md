# 72 — Enterprise Capital Allocation

One engine that decides where the next dollar goes, across every use the
platform has, against the alternative of keeping it. The hurdle and the cost
of doing nothing are in [73](73-Opportunity-Cost.md); the books the engine
reads are in [44](44-Financial-Accounting.md); the limits it obeys are in
[42](42-Financial-Risk.md); treasury operations are in
[41](41-Capital-Management.md).

## 1. Verdict

- **The repository allocates capital among trading strategies and nothing
  else.** Three crates do it (`qip-capital`, `qip-capital-fabric`,
  `qip-daily-mandate`), all on simulated money. No code compares a trade
  with an acquisition, a model subscription or holding cash. Class
  `CONSOLIDATE` for the three, `ADD` for the engine, priority `P1`.
- **The brief's eight pools are adopted by name. In Version A three hold
  money.** Protected reserves, Operating capital and Research capital are
  funded. The other five exist with a balance of zero and a written rule
  for what would fund them. Eight funded pools for one person with no
  revenue would be bookkeeping theatre.
- **No percentage is assigned here.** The brief forbids arbitrary
  allocations, and this review has no verified facts about the owner's
  capital (`OD-04`). The engine is a rule: obligations first, floors second,
  and everything after that competes on one measure.
- **The one measure is expected growth of the logarithm of net worth**,
  which is v14.0's own number (section 44.2). It prices ruin as infinitely
  bad and so sizes risky uses small without a separate risk-aversion knob.
- **A transfer between pools is the owner's act.** The engine proposes; it
  cannot move money, and in Version A it holds no credential that could.

## 2. What exists today

| Thing | Path | State | Disposition |
|---|---|---|---|
| Capital envelopes and limits per strategy | `backend/crates/services/qip-capital` | IMPLEMENTED, TESTED, simulated | Becomes the investment pools' internal allocator |
| A second allocation fabric | `backend/crates/services/qip-capital-fabric` | IMPLEMENTED, TESTED, simulated | CONSOLIDATE into the above |
| A daily mandate | `backend/crates/services/qip-daily-mandate` | IMPLEMENTED, TESTED, simulated; the kernel's daily report uses it since 2026-12-30 | REMOVE the quota, keep the report. v14.0 says the daily number is a report; v13.0's daily target stands until `OD-20` is answered |
| Treasury, extracted by ADR 0385 | `backend/crates/services/qip-treasury` | IMPLEMENTED, TESTED, simulated | KEEP as the reserve's mechanics |
| A survival floor | `backend/crates/services/qip-survival` | IMPLEMENTED, TESTED | KEEP: the floor logic of the protected reserve |
| A paper ledger with a close | `backend/crates/services/qip-money-engine` | IMPLEMENTED, TESTED, simulated, linked by nothing | CONSOLIDATE: its close and tax rules move onto the one posting model ([44](44-Financial-Accounting.md)) |
| A comparison across kinds of use; a real balance; a pool | — | Absent | |

## 3. Design

### 3.1 The order money moves in

```mermaid
flowchart TB
    IN["Money in: verified from statements, reconciled"] --> O1{"Obligations due: tax, debt service, payroll of an owned company"}
    O1 -->|"always first"| PAY["Paid from Operating capital"]
    O1 --> F1{"Protected reserves at their floor?"}
    F1 -->|"no"| R["Fill Protected reserves"]
    F1 -->|"yes"| F2{"Operating capital at its floor?"}
    F2 -->|"no"| OP["Fill Operating capital"]
    F2 -->|"yes"| S["Surplus"]
    S --> C["Candidates: every proposed use, each with the twelve measures"]
    C --> H{"Beats the hurdle after cost, tax and the chance of failure?"}
    H -->|"no"| KEEP["Stays in Protected reserves, earning the bill rate"]
    H -->|"yes"| L{"Inside every limit of the risk plane?"}
    L -->|"no"| KEEP
    L -->|"yes"| RANK["Ranked by expected log growth per dollar, sized at a fraction"]
    RANK --> CH["svc.risk.challenge"]
    CH --> OWN["Owner approves a transfer: L5"]
    OWN --> BOOK["Double entry in the books; pool balances change"]
```

Four properties:

1. **Verified money only.** A balance is what the last reconciled statement
   says, not what a plan says. An unreconciled account contributes nothing
   to a surplus.
2. **Floors are formulas over measured cost**, not sums. Protected reserves:
   a number of months of all fixed outgoings, set by the owner. Operating
   capital: a number of months of platform cost at the current scenario.
3. **Limits are set independently.** The owner sets them; the risk plane
   can tighten them alone and can never loosen them (`BP4-D15`); the
   allocation engine can do neither.
4. **Sizing is fractional.** The share of surplus that maximizes expected
   log growth is computed from estimates, so the engine proposes a stated
   fraction of it. The fraction is the owner's setting and starts at one
   half [A].

### 3.2 The eight pools

| Pool | Holds | Funded from | May be spent on | Version A |
|---|---|---|---|---|
| Protected reserves | Cash and bills; the tax set-aside as a sub-account that cannot be spent on anything else | Income, first | Nothing, except by the owner in an emergency | Funded |
| Operating capital | Months of platform running cost | Income, second | Hosting, models, data, tools ([93](93-FinOps.md)) | Funded |
| Research capital | The budget for building and evaluating | Surplus | Engineering, evaluation, model spend on research | Funded |
| Experimental capital | Small capped tests with an expected total loss | Surplus, capped | Demand tests, technology trials | Zero; funded per experiment |
| Short-term investment capital | Positions held for days to months | Surplus | Trading strategies | Zero; simulated only (`OD-08`) |
| Long-term investment capital | Positions held for years; fund interests | Surplus | Listed holdings, funds | Zero; the owner may invest outside the platform |
| Business acquisition capital | Equity for a purchase, and the costs of trying | Surplus set aside by the owner (`OD-04`) | Injection, diligence, advisers, closing costs | Zero until `OD-04` |
| Portfolio development capital | Money invested in an owned business | The business's own cash flow, or a transfer | Initiatives with a baseline ([60](60-Business-Transformation.md)) | Zero until a business is owned |

Rules between pools: a pool cannot go negative; a pool cannot borrow from
another; money moves down the order of section 3.1 automatically only as a
proposal; any transfer is recorded as two entries and approved at `L5`.
Simulated money is a different type from real money (`BP4-D14`) and is in
none of these pools.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.allocation-proposed.v1` | `svc.acct.capital` | proposal id, from pool, to pool, amount, the twelve measures, hurdle comparison, sizing fraction | `svc.risk.challenge`, `svc.sec.authority` |
| `evt.acct.transfer-recorded.v1` | `svc.acct.capital` | transfer id, pools, amount, approval id, ledger entry ids | `svc.risk.enterprise`, the command center |
| `evt.acct.pool-floor-breached.v1` | `svc.acct.capital` | pool, balance, floor, cause | `svc.risk.enterprise`, the approvals inbox |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acct/pools` | Balances, floors, limits, last reconciliation | L1 | — |
| `GET /v1/acct/allocations` | Proposals and their outcomes | L1 | status, period |
| `POST /v1/acct/allocations` | Propose a use of capital | L2 | candidate with measures and evidence |
| `POST /v1/acct/transfers` | Record an approved transfer | L5 | approval id, pools, amount |
| `PUT /v1/acct/pools/{pool}/floor` | Set a floor | L3 to raise; the owner to lower | floor formula, reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acct.pool` | name, kind, floor_formula, limit_ref, reconciled_at | `svc.acct.capital` | confidential |
| `acct.allocation_proposal` | id, from_pool, to_pool, amount, measures, hurdle_result, status | `svc.acct.capital` | confidential |
| `acct.transfer` | id, proposal_id, approval_id, debit_entry_id, credit_entry_id, at | `svc.acct.capital` | confidential |

## 5. Brief coverage

The brief asks for a unified capital allocation intelligence engine. That is
`svc.acct.capital` in crate `qip-enterprise`.

### 5.1 The alternative uses compared

The engine continuously compares alternative uses of capital. `Evidence
standard` is what a candidate of that kind must bring before it is ranked.

| Use | Pool | Evidence standard | Reversible |
|---|---|---|---|
| Public market investments | Short-term or Long-term investment capital | A scored simulated record that beat its own old copy after costs ([37](37-Strategy-Factory.md)) | Largely |
| Business acquisitions | Business acquisition capital | A memo whose financing survives the stresses ([46](46-Business-Acquisition-Engine.md)) | No |
| Private equity funds | Long-term investment capital | Terms, manager record, commitment schedule ([66](66-Private-Equity-Fund-Investing.md)) | No: locked for years |
| Venture opportunities | Long-term or Experimental capital | Research only in Version A | No |
| Portfolio company expansion | Portfolio development capital | An initiative with a measured baseline | Partly |
| Software product development | Research capital | A named customer or a costed demand test ([71](71-Revenue-Generation.md)) | Sunk once spent |
| Technology modernization | Research capital | A benchmark against what exists ([80](80-Architecture-Optimization.md)) | Mostly |
| Data acquisition | Operating or Research capital | A value-of-information estimate and a trial ([22](22-Value-of-Information.md)) | Yes, at renewal |
| Computing resources | Operating capital | Measured utilization of what is already paid for | Yes |
| Debt reduction | From Operating capital, strengthening Protected reserves | The interest rate saved, which is certain | No, and it needs none |
| Cash preservation | Protected reserves | None: it is the default | Fully |

### 5.2 The twelve measures

Every candidate carries all twelve. A measure the proposer cannot fill is
recorded as unknown, and an unknown in the first four rows blocks ranking.

| Measure | How it is stated | Source |
|---|---|---|
| Expected return | A distribution, after cost and tax, not a point | The proposing engine, with its evidence class |
| Downside exposure | The loss in the worst modelled case, in dollars, including guarantees | Stress results |
| Liquidity | Days to turn it back into cash, and at what discount | The instrument or contract |
| Probability of success | A stated probability with its base rate | Research rows where they exist (`R-16`, `R-17`) |
| Time to value | Months until the first dollar returns | The plan |
| Capital requirements | Now, and further calls later | The plan; commitment schedules |
| Concentration | Share of net worth in this use and its kind after the transfer | The books |
| Economic correlation | What else loses when this loses | The risk plane's scenarios ([42](42-Financial-Risk.md)) |
| Required management effort | Owner-hours a week | The proposer's estimate, then measured |
| Opportunity cost | The best declined alternative and the hurdle | [73](73-Opportunity-Cost.md) |
| Reversibility | What it costs to undo | The contract |
| Strategic benefit | What it makes possible that is not in the return, stated as an option with a value or as zero | The proposer; challenged |

### 5.3 The brief's three rules

| The brief says | How it is held |
|---|---|
| Do not assign arbitrary capital allocations | No fixed percentages anywhere; floors are formulas over measured cost; sizes come from the log-growth rule and the owner's fraction |
| Model alternatives based on verified financial circumstances and independently approved limits | Property 1 and property 3 of section 3.1 |
| Maintain double-entry accounting and reconciliation where appropriate | Every transfer is two entries; a pool's balance is a query over the ledger, never a stored number ([44](44-Financial-Accounting.md)) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read balances; propose an allocation | L1, L2 |
| Raise a floor; tighten a limit | L3 |
| Lower a floor; loosen a limit; set the sizing fraction | The owner |
| Move money between pools; put outside capital to work | L5 |

Financial transfers and increased financial exposure are protected
activities ([86](86-Autonomy-Authorization.md)). The engine has read access
to the books and write access only to proposals.

## 7. Cost and value

The engine is arithmetic over the books; it adds no running cost. Its value
is negative decisions: every proposal that would not have beaten cash, and
is declined with the numbers, is money kept. Until two pools beyond the
funded three hold real money the engine has little to decide, and its
correct output most months is one line: nothing beats the hurdle.

## 8. Validation

- `a_pool_cannot_go_negative`,
  `an_unreconciled_account_contributes_nothing_to_surplus`,
  `a_candidate_with_an_unknown_downside_is_not_ranked`,
  `the_allocation_engine_cannot_loosen_a_limit`,
  `a_transfer_without_an_approval_id_is_refused`,
  `simulated_money_cannot_enter_a_pool` (a compile-time property of the
  money types).
- Replay: pool balances recomputed from the ledger equal the balances
  shown, every day.
- Calibration: each quarter, stated probabilities of success are compared
  with what happened.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Estimates dressed as distributions | A confident ranking of guesses | Evidence class on every measure; the fraction; the challenger |
| Strategic benefit used to rescue a weak case | Money follows the story | It must be stated as an option with a value, or it counts as zero |
| The owner's whole finances are not in the books | The engine optimizes a fragment | It says which accounts it sees; `OD-04` sets the perimeter |
| Log growth is undefined at a total loss | The rule breaks exactly where it matters | A use that can lose more than its pool is refused, not sized |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-41 | Which accounts are inside the perimeter the engine may see? | Owner (`OD-04`) | Phase 2 |
| Q-42 | How many months of fixed outgoings is the floor of Protected reserves? | Owner | Phase 2 |
| Q-43 | What sizing fraction does the owner accept, and should it differ by pool? | Owner | Phase 6 |
