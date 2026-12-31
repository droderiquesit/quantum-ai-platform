# 69 — Capital Recycling

What happens to money that comes back: from a sale, a refinancing, a
distribution or a test that ended. The allocation rule itself is in
[72](72-Enterprise-Capital-Allocation.md), the hurdle in
[73](73-Opportunity-Cost.md) and the decision to sell in
[68](68-Exit-Strategies.md).

## 1. Verdict

- **Returned money has no special path.** It is cash. It pays what is owed,
  fills the floors, and then competes like any other dollar. A separate
  "recycling engine" would only be a second allocation rule with a weaker
  memory. Class `ADD`, priority `PX`, Phase 21, as one input to
  [72](72-Enterprise-Capital-Allocation.md).
- **The price is not the proceeds.** Between them stand a fee, a loan, a
  holdback, a tax bill and promises that outlive the sale. Only what is left
  is counted, and only when it has arrived.
- **The most dangerous ninety days are the ones after a sale.** The owner has
  more cash than ever and a system full of ideas. For ninety days [A] the
  money may sit in bills and nothing else, except to pay what is owed.
- **Borrowing against an owned business to fund the next one is not
  recycling. It is new debt**, and it passes every debt limit or it does not
  happen.
- **Do not measure how fast money is redeployed.** A target for speed is a
  target for bad purchases.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| One floor for the simulated book, computed on every construction; a forecast may narrow a release and never widen it | ADR 0159, accepted | TESTED, simulated | `KEEP` the principle for real money: the floor is one number, and a forecast cannot lower it |
| Simulated capital cannot leave the platform: a withdrawal has one possible answer, `Refused` | `backend/crates/services/qip-capital/src/ledger/entitlement.rs` | TESTED | `KEEP`. Real money is moved by the owner and never by this path |
| Reinvestment refused when a reserve floor would be left short | `backend/crates/services/qip-money-engine`, test `reinvestment_leaving_the_reserve_floor_or_hedge_capacity_short_is_refused` | TESTED, simulated, linked by nothing | `CONSOLIDATE` into the allocation rule ([44](44-Financial-Accounting.md)) |
| Pools, floors, ranked candidates, a two-entry transfer | [72](72-Enterprise-Capital-Allocation.md) | DOCUMENTED | Used unchanged |
| A record of proceeds, a holdback or a cooling-off period | — | Absent | Section 3 |

## 3. Design

### 3.1 From gross to free

```mermaid
flowchart TB
    G["Gross amount agreed"] --> F["Less: fees, paid at closing"]
    F --> L["Less: loans repaid, and penalties"]
    L --> E["Less: amounts held in escrow or subject to a condition"]
    E --> A["Arrived: matched to a statement line"]
    A --> T["Tax set-aside at the accountant's estimate"]
    T --> P["Holdback for promises that survive the sale"]
    P --> FL["Floors filled: Protected reserves, then Operating capital"]
    FL --> CO["Ninety days in bills"]
    CO --> S["Surplus: enters the allocation rule of 72"]
    E -.->|"released later"| A
    P -.->|"promise expires or is released in writing"| S
```

Each box is a line in the books. Nothing to the left of `Arrived` is money
the platform may plan with.

### 3.2 The same example, followed through

The purchase of [55](55-Acquisition-Financing.md), sold after five years with
earnings unchanged, from the table in [68](68-Exit-Strategies.md):

| Line | Dollars | Class |
|---|---|---|
| Gross price | 420,987 | [E] |
| Fee at 10% | −42,099 | [E], `R-11` |
| Loan repaid | −235,658 | [E] |
| **Before tax and holdbacks** | **143,230** | [E] |
| Tax | unknown until the accountant answers | Supplied |
| Holdback, if a tenth of the price is held for a year | −42,099 for that year | [A] |
| **Most that could be free in the first year, before tax** | **101,131** | [E] |

A quarter of the headline price is free in the first year, before tax. That
sentence is the reason this document exists.

### 3.3 Where returned money comes from

| Source | Counts when | Not to be counted |
|---|---|---|
| Sale of a whole business | The statement shows it | Escrow, a seller note, a contingent payment |
| Sale of part of one | The same | The value of what is kept |
| Payments on a note the owner holds | Each payment as it arrives | The balance still owed |
| Refinancing | Never as a gain. It is a loan ([68](68-Exit-Strategies.md), `Recapitalized`) | All of it, until every debt limit passes |
| Distributions from an owned company | After the order of [67](67-Holding-Company-Management.md) section 3.6 | Cash the company needs |
| Distributions from a fund | When received; some funds can call it back [A] | Reported value |
| A test that ended | The unspent cap, on the day it closes | — |

### 3.4 The scenarios shown to the owner

At the end of the ninety days the same five scenarios are always drawn, so
that comparing them is a habit and not an argument:

| Scenario | The question it answers |
|---|---|
| Keep it in bills | What does patience pay? ([73](73-Opportunity-Cost.md)) |
| Repay debt | What certain return is available after tax? |
| Strengthen a business already owned | Does its best initiative beat the hurdle on measured results? |
| Buy again | Is there a real deal, not an appetite, with room under `EL-06` and `EL-08`? |
| Spread it across listed holdings | Is the owner now too dependent on one business? |

Each is scored on the twelve measures of [72](72-Enterprise-Capital-Allocation.md).
Splitting between scenarios is allowed and usual. The first and the last need
no counterparty, which is a virtue at that moment.

### 3.5 What is watched

| Measure | Why |
|---|---|
| After-tax cash returned over cash put in, per asset | The only score of the whole exercise |
| Days between arrival and a decision, with a floor of ninety and no ceiling | To see haste, not to reward speed |
| Share of net worth in one business before and after | Recycling into the same bet is not diversification |
| Holdbacks outstanding, with dates | Money that may still go back |

### 3.6 Versions

| Version | Recycling |
|---|---|
| A | Unspent test caps and income surplus, through the ordinary rule |
| B | Distributions from an owned company; the ninety-day rule applied to any single receipt above a sum the owner sets |
| C | Sales, partial sales and fund distributions across entities |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.proceeds-recorded.v1` | `svc.acct.capital` | proceeds_id, source, gross, fee, debt_repaid, held, arrived, tax_set_aside, cooling_until | `svc.ops.holdco`, `svc.risk.enterprise` |
| `evt.acct.holdback-released.v1` | `svc.acct.capital` | holdback_id, amount, reason, document_hash | `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/acct/proceeds` | Record what a sale or distribution produced, line by line | L2; the entries behind it are L5 | source, lines, statement_line_refs |
| `GET /v1/acct/proceeds/{id}/scenarios` | The five scenarios with their measures | L1 | available from the last cooling day |
| `POST /v1/acct/holdbacks/{id}/release` | Release a holdback | L5: the owner | reason, document_hash |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `acct.proceeds` | id, source, asset_ref, gross, fee, debt_repaid, held, arrived, tax_set_aside, cooling_until | `svc.acct.capital` | confidential |
| `acct.holdback` | id, proceeds_id, promise_ref, amount, expires_on, released_at | `svc.acct.capital` | confidential |

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Generate proposed exit strategies and capital redeployment scenarios. | Section 3.4: five scenarios, always the same five |
| Alternative uses of capital; Opportunity costs | Scored by [72](72-Enterprise-Capital-Allocation.md) and [73](73-Opportunity-Cost.md) |
| Transaction expenses; Tax consequences | Section 3.1, as lines that come off first |
| Maintain appropriate approval requirements for all transactions. | Section 6 |

The brief asks for a recycling engine. This review recommends one rule and
one waiting period in its place, for the reason in section 1.

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Record lines, draw scenarios | `L2` | |
| Place money in bills during the ninety days | `L5` | The owner's act; the draft comes from [41](41-Capital-Management.md) |
| Shorten the ninety days | `L5`, with a written reason, not on the day it is asked | A second look the next day |
| Spend a tax set-aside or a holdback on anything else | Not available | |

## 7. Cost and value

- **Cost**: two tables and a timer.
- **Value**: it prevents the pattern in which a good sale funds a hurried
  purchase.
- **Stop condition**: none. It runs only when money returns.

## 8. Validation

- `money_that_has_not_arrived_cannot_enter_a_scenario`
- `borrowed_money_is_never_recorded_as_proceeds`
- `a_scenario_page_before_the_cooling_date_is_refused`
- `a_missing_tax_estimate_blocks_the_surplus`
- `a_holdback_cannot_be_released_without_a_document`
- Mutation: count escrow as arrived; the first test must fail.

Nothing here has been built.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| Tax arrives after the money is spent (`F76`) | A forced sale | Set aside on the day of arrival |
| A buyer claims against the seller's promises | Cash that must go back | Holdbacks with dates |
| Confidence after a good result | A larger, worse purchase | The ninety days; the same screens as the first time |
| Everything goes back into one business | Concentration (`F11`) | `EL-08`; the fifth scenario is always drawn |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-296 | Above what single receipt should the ninety-day rule start? | Owner | Phase 18 |
