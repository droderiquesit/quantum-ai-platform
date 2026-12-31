# 41 — Capital Management

The daily keeping of money: what cash exists, what is already owed, how long
it lasts, and where it waits until a use has earned it. How pools compete for
a surplus is in [72](72-Enterprise-Capital-Allocation.md); what every use is
measured against is in [73](73-Opportunity-Cost.md); the books these figures
are read from are in [44](44-Financial-Accounting.md); the limits are in
[42](42-Financial-Risk.md).

## 1. Verdict

- **Three crates decide where simulated capital sits and nothing records
  what the owner has or owes.** The good parts are the refusals: capital that
  does not exist cannot be promised, a requirement that cannot be funded
  whole is refused, a call larger than the commitment is refused [V]. They
  are reused. The rest waits. Class `CONSOLIDATE` for the three, `ADD` for
  the real position, priority `P1`.
- **For one person with one income, treasury is a calendar and a
  subtraction.** What is owed, on which date, against what is in the
  account. It needs no optimizer, and it is the control most likely to
  prevent a real loss in the first two years.
- **The number that matters is the lowest point, not today's balance.** The
  position is projected forward over every known obligation, and the lowest
  projected balance is what the floor is compared with.
- **Idle cash above the next obligations waits in short government bills.**
  The platform computes the ladder and drafts the instruction; the owner
  places it (`L5`). It holds no bank or broker credential in Version A.
- **Do not build**: sweeping, pre-positioning across venues, currency
  management, or a treasury page with more than four numbers on it. None has
  a real balance to act on.

## 2. What exists today

All of it reasons about simulated capital.

| Thing | Path | State | Disposition |
|---|---|---|---|
| Reserve floor, leverage ceiling, funding between books, financing permissions | `backend/crates/services/qip-treasury`, extracted by ADR 0385 | TESTED | `KEEP`: the refusals become the rules of a real pool |
| A plan that names the source of every unit, or refuses | `qip-treasury`, `funding.rs` | TESTED | `KEEP` |
| A liquidity ladder of seven rungs, cost rising with depth; "This describes depth. It never reaches for it" [V] | `backend/crates/libs/qip-financial/src/ladder.rs` | TESTED | `IMPROVE`: read real positions as well as simulated ones |
| Commitments, scheduled calls, penalties and a forecast that is refused at an instant it was not knowable | `qip-financial/src/cashflow.rs`, used by the kernel | TESTED | `KEEP` for Phase 22 |
| Envelopes per strategy and a paper record of collateral, currency and idle cash | `backend/crates/services/qip-capital` | TESTED | `CONSOLIDATE` into `svc.acct.capital` |
| Placing capital before an opportunity exists | `backend/crates/services/qip-capital-fabric` | TESTED | Dormant until capital has somewhere to go |
| A daily profit mandate | `backend/crates/services/qip-daily-mandate`, whose report the kernel serves since 2026-12-30 | TESTED | Retire the quota; keep the report (v14.0 section 44.2). v13.0's quota stands until the owner answers `OD-20` |
| A real balance, an obligation, a runway figure | — | Absent: no file under `backend/crates` is named for runway [V] | Section 3 |

## 3. Design

### 3.1 The position, projected

```mermaid
flowchart TB
    ST["Statements the owner supplies"] --> REC{"Reconciled in 44?"}
    REC -->|"no"| X["Counts as zero in every surplus"]
    REC -->|"yes"| BAL["Verified balance per pool"]
    OB["Obligation calendar"] --> PROJ["Project day by day"]
    BAL --> PROJ
    INC["Income: only what is contracted or received"] --> PROJ
    PROJ --> LOW["Lowest projected balance and its date"]
    LOW --> F{"Above the floor?"}
    F -->|"yes"| SUR["Surplus: offered to the rule in 72"]
    F -->|"no"| TIGHT["Pool tightens; the owner is told the date"]
    SUR --> WAIT["Until used: short bills, matched to dates"]
```

Expected income that is neither contracted nor received enters the picture as
a separate line and never as a balance. A forecast sale is not cash.

### 3.2 The obligation calendar

One table holds every date on which money must leave. It is the same record
whatever the obligation is, so that nothing is forgotten because it belonged
to another department.

| Kind | From | First present in |
|---|---|---|
| Subscriptions and renewals | The renewal events of [93](93-FinOps.md) | Phase 1 |
| Tax estimates | The set-aside of [44](44-Financial-Accounting.md); the accountant's dates | Phase 10 |
| Insurance premiums | The policy register | Phase 10 |
| Adviser and diligence fees | Engagement terms, per deal | Phase 6 |
| Debt service, a seller-note balloon, an earn-out | The structure chosen in [55](55-Acquisition-Financing.md) | Phase 18 |
| Payroll of an owned company | The company's own calendar, never the platform's | Phase 18 |
| Capital calls | `CallSchedule`; an unscheduled commitment counts whole | Phase 22 |

An obligation has a date, an amount or a range, a certainty (fixed,
estimated, contingent) and a consequence of missing it. A contingent one,
such as a personal guarantee, never enters the daily projection. It enters
the stress in [42](42-Financial-Risk.md), at its full amount.

### 3.3 Where cash waits

| Layer | Purpose | Rule |
|---|---|---|
| Transaction cash | Obligations due within the next two months | Never invested |
| Matched bills | Later known obligations and Protected reserves | A bill matures before the obligation it covers; no maturity beyond six months [A] |
| Everything else | Surplus | Stays here until a use beats the hurdle |

No fund, note or deposit is chosen for a higher yield. The gain from reaching
is small against the amounts here and the loss is not. Whether balances at one
institution exceed its deposit insurance is checked when a balance is large
enough for the question to matter; the limit is looked up then, not quoted
here.

### 3.4 The states of a pool

```mermaid
stateDiagram-v2
    [*] --> Closed: zero balance and a written rule
    Closed --> Open: the owner funds it
    Open --> Tight: lowest projected balance under the floor
    Tight --> Open: back above the floor for a full month
    Open --> Frozen: loss limit reached or unreconciled three days
    Tight --> Frozen: loss limit reached or unreconciled three days
    Frozen --> Open: the owner releases it, with a reason
    Open --> Closed: emptied by the owner
```

`Tight` refuses new uses and keeps paying obligations. `Frozen` refuses
everything except obligations. Entering either is automatic; leaving `Frozen`
is the owner's act.

### 3.5 Versions

| Version | Treasury |
|---|---|
| A | Three funded pools; statements read from files; four numbers a month: verified cash, owed in ninety days, lowest projected balance and its date, months of runway |
| B | One position per owned company, never netted with the owner's or with each other; read-only bank connections |
| C | Lending between entities, on documented terms, if counsel approves the structure ([67](67-Holding-Company-Management.md)) |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.position-projected.v1` | `svc.acct.capital` | entity, as_of, verified_cash, owed_90d, lowest_balance, lowest_date, unreconciled_accounts | `svc.risk.enterprise`, `svc.ctl.command` |
| `evt.acct.obligation-recorded.v1` | `svc.acct.capital` | obligation_id, entity, kind, due_on, amount_or_range, certainty | `svc.risk.enterprise` |
| `evt.acct.obligation-missed.v1` | `svc.acct.capital` | obligation_id, due_on, consequence | `svc.risk.enterprise`, `svc.ctl.command` |
| `evt.acct.pool-state-changed.v1` | `svc.acct.capital` | pool, from_state, to_state, cause | `svc.sec.authority`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/acct/position` | The projected position of one entity | L1 | entity, horizon_days; returns the four numbers and the daily series |
| `GET /v1/acct/obligations` | What is owed, by date | L1 | entity, from, to |
| `POST /v1/acct/obligations` | Record an obligation and its source | L2 | kind, due_on, amount_or_range, certainty, consequence, source_ref |
| `POST /v1/acct/placements` | Draft an instruction to move idle cash into a bill | L2 | pool, amount, matures_before; returns a draft for the owner |
| `POST /v1/acct/pools/{pool}/release` | Release a frozen pool | L5 | approval_id, reason |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `acct.obligation` | id, entity, kind, due_on, amount_low, amount_high, currency, certainty, consequence, source_ref, met_at | `svc.acct.capital` | confidential |
| `acct.projection` | entity, as_of, date, balance, inputs_digest | `svc.acct.capital` | confidential |
| `acct.placement_draft` | id, pool, amount, matures_on, covers_obligation, status | `svc.acct.capital` | confidential |
| `acct.pool_state` | pool, state, since, cause, released_by | `svc.acct.capital` | confidential |

## 5. Brief coverage

The pools, the eleven uses and the twelve measures of the brief's capital
section are in [72](72-Enterprise-Capital-Allocation.md). These of its words
are met here.

| The brief's words | Where it is met |
|---|---|
| Protected reserves | Transaction cash and matched bills; the floor is compared with the lowest projected balance |
| Operating capital | The same projection, over platform costs only |
| Cash preservation | The default state of every dollar; section 3.3 |
| Debt reduction | A use with a certain return: the rate saved. Offered to the rule in 72 whenever a surplus exists |
| Liquidity | The seven-rung ladder, applied to real positions |
| Cash runway monitoring | Months of runway as defined in [98](98-Performance-Metrics.md); the threshold is in [42](42-Financial-Risk.md) |
| Capital call monitoring | Calls are obligations in the calendar; an unscheduled commitment is reserved whole |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read a position; record an obligation; draft a placement | `L1`, `L2` | |
| Tighten or freeze a pool | `L3` | Automatic, and always allowed |
| Release a frozen pool; lower a floor | `L5` | |
| Move money, buy a bill, repay a debt | The owner, outside the platform | Recorded as real entries in [44](44-Financial-Accounting.md) |

Failure handling: a missing statement is not a zero balance and not last
month's balance. The account is marked unreconciled, contributes nothing to a
surplus, and after three days freezes the pool that depends on it.

## 7. Cost and value

- **Cost**: arithmetic; no running cost [E]. The owner's cost is supplying
  statements once a month, estimated at half an hour [A] and measured.
- **Value**: a missed tax date, an uncovered renewal or a payroll that cannot
  be met is found weeks early. At the 250 dollar scenario, twelve months
  without income needs 3,000 dollars set aside
  ([93](93-FinOps.md)), which is the first figure this document produces.
- **Stop condition**: if two monthly positions in a row cannot be reconciled
  to a statement, projections stop being shown. A wrong position is worse
  than none.

## 8. Validation

- `an_unreconciled_account_adds_nothing_to_a_surplus` (shared with 72).
- `the_floor_is_compared_with_the_lowest_projected_balance_and_not_the_current_one`
- `expected_income_never_appears_in_a_balance`
- `a_bill_that_matures_after_the_obligation_it_covers_is_refused`
- `a_commitment_with_no_schedule_is_reserved_whole`: the existing property of
  `CallSchedule`, kept.
- `a_frozen_pool_still_pays_what_it_owes`
- Mutation: compare the floor with today's balance, and the second test must
  fail.
- Measure: projected against actual balance at thirty and ninety days, and
  obligations met on time.

Nothing in this document has run. The crates it reuses have tests that were
not executed for this review.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| An obligation is never entered (`F76`) | Cash that looks free is owed | Each reconciled statement is scanned for recurring payments with no matching row |
| A subscription lapses (`F39`) | A feed or tool stops | Renewal events become obligations automatically |
| Calls arrive together in a bad market (`F10`) | Default on a commitment | Unscheduled commitments reserved whole; the correlated stress in 42 |
| Personal and platform cash mix (`F82`) | Books that prove nothing | One entity per projection; no netting |
| The projection becomes a promise | Decisions on forecast income | Expected income is shown beside the balance and never in it |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-82 | Does the owner want household obligations inside the perimeter, or only the platform's? Outside means the reserve floor cannot be checked honestly | Owner (`OD-04`) | Phase 10 |
| Q-83 | How will statements arrive in Version A: uploaded files, or a read-only aggregator with its own terms and cost? | Owner | Phase 10 |
