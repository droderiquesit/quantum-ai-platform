# 73 — Opportunity Cost

What every use of money and of the owner's time is compared against, and
what the platform itself has to earn to justify existing. The engine that
uses these numbers is in
[72](72-Enterprise-Capital-Allocation.md); the platform's costs are in
[93](93-FinOps.md).

## 1. Verdict

- **Doing nothing has a price, and it is the first row of every
  comparison.** v14.0 already names the hurdle: the three-month bill yield,
  4.46% on 2026-12-29 (`R-33`). The repository computes that hurdle for
  trading strategies and for nothing else. Class `IMPROVE`, priority `P1`.
- **A use with a one-in-five chance of paying must return 5.7 times the
  money in three years just to match bills** [E, computed in section 3.2].
  Most proposals an enthusiastic system generates do not survive that row.
- **The platform is itself a use of capital and has never been put through
  its own test.** At 250 dollars a month it costs what 67,265 dollars of
  bills would earn. That is small. The larger cost is not on any invoice.
- **The owner's time is the scarce resource, and no document in the
  repository prices it.** v14.0 budgets about thirty minutes a week of
  owner attention; 1,084 commits in twenty-five days were not made in
  thirty minutes a week. Every proposal carries owner-hours, and the
  platform's own build is the largest line.
- **The cost of a wrong "no" is real too.** Declined proposals are kept
  with their numbers and revisited, so the hurdle can be shown to be too
  high as well as too low.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| The hurdle as the bill yield; growth of the logarithm of net worth as the one number | Blueprint v14.0 section 44.2 | DOCUMENTED | Adopted unchanged |
| "The daily number is a report, not a quota" | Blueprint v14.0 section 44.2 | DOCUMENTED | Adopted: a quota manufactures trades. In force only once `OD-20` is answered |
| Benefit against cost before a model rung is chosen | `backend/crates/services/qip-cost-router/src/benefit.rs` | IMPLEMENTED, TESTED | Opportunity cost at the scale of one call; the pattern to generalize |
| A falsification ledger that counts trials | `backend/crates/runtime/qip-kernel/src/falsification.rs` | IMPLEMENTED, TESTED | The cost of searching, for strategies |
| Stop rules by phase | Blueprint v14.0 sections 60.1 and 63 | DOCUMENTED | The honest part of v14.0; kept and extended in [107](107-Implementation-Roadmap.md) |
| A price on the owner's hour; a comparison of the platform with not building it | — | Absent | |

## 3. Design

### 3.1 Three costs on every proposal

```mermaid
flowchart TB
    P["A proposed use of money or time"] --> A["1. Against cash: the hurdle after tax"]
    P --> B["2. Against the best declined alternative"]
    P --> C["3. Against the owner's hours"]
    A --> V{"Beats all three?"}
    B --> V
    C --> V
    V -->|"no"| D["Declined, kept with its numbers"]
    V -->|"yes"| R["Ranked in the allocation engine"]
    D -->|"quarterly"| RV["Review: what would the declined uses have returned?"]
    RV --> ADJ["Evidence that the hurdle is too high or too low"]
```

1. **Against cash.** The after-tax bill yield on the same dollars for the
   same period, with the chance of failure counted. The rate is re-read
   monthly from an official source and stored with its date.
2. **Against the best declined alternative.** The allocation engine keeps
   the highest-ranked candidate that did not receive money. A new proposal
   must beat it, not merely the hurdle.
3. **Against the owner's hours.** Owner-hours a week, multiplied by a value
   per hour the owner sets (`Q-44`). A use that pays the hurdle on money and
   consumes ten hours a week is a job, and is labelled as one.

### 3.2 The hurdle, computed

Arithmetic over `tools/deal-inputs.json` and `tools/finops-inputs.json`,
written by `bp4.py deal` and checked by `bp4.py check`. The grid is
illustrative [A]; the rate is `R-33` [V].

<!-- hurdle:begin -->
Hurdle: 4.46% a year (`R-33`). The use of capital either pays once, after the stated years, or returns nothing. The cell is the multiple of the money put in that the payoff must reach for the expected result to equal holding bills. A buyer who dislikes losses needs more.

| Chance it pays | After 1 year | After 3 years | After 5 years |
|---|---|---|---|
| 100% | 1.04 times | 1.14 times | 1.24 times |
| 80% | 1.31 times | 1.42 times | 1.55 times |
| 50% | 2.09 times | 2.28 times | 2.49 times |
| 20% | 5.22 times | 5.70 times | 6.22 times |
| 10% | 10.45 times | 11.40 times | 12.44 times |

| Platform budget a month | Cost a year | Capital that earns the same at the hurdle |
|---|---|---|
| $100 | $1,200 | $26,906 |
| $250 | $3,000 | $67,265 |
| $1,000 | $12,000 | $269,058 |
<!-- hurdle:end -->

Reading it:

- The first table is why base rates matter more than upside stories. With
  about 58% of funded searchers ever acquiring a company (`R-16`), the
  cost of the search itself has to be recovered by the deals that close.
- The second table is the platform's own bar, on cash cost alone. It is
  low. The same arithmetic on the owner's time is not: at any value of an
  hour above a few tens of dollars, the hours already spent dominate every
  scenario in [93](93-FinOps.md).

### 3.3 The platform's own test

| Question | Honest answer today | What would change it |
|---|---|---|
| What has the platform earned? | Nothing. No revenue, nothing deployed ([02](02-Existing-Architecture-Audit.md)) | A first dollar from any source |
| What has it cost in cash? | Not measured in the repository; `OD-11` asks whether a paid environment is running | The cost ledger of [93](93-FinOps.md) |
| What has it cost in time? | Unmeasured; large | A time record, even a rough one |
| What is the best alternative use of that time? | The owner's to say | `Q-44` |
| What would make continuing rational? | A stated belief about future income, with a date at which it is tested | The stop rules of [107](107-Implementation-Roadmap.md) |

This review does not conclude that the platform should stop. It concludes
that the platform has no number that could ever tell the owner to, and adds
one.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.acct.hurdle-updated.v1` | `svc.acct.capital` | rate, source, read date, after-tax rate | Every engine that proposes a use of capital |
| `evt.acct.declined-reviewed.v1` | `svc.acct.capital` | proposal id, what it would have returned, method, evidence class | `svc.res.lab`, the command center |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/acct/hurdle` | The current hurdle with source and date | L1 | — |
| `GET /v1/acct/declined` | Declined proposals with their later review | L1 | period |
| `PUT /v1/acct/owner-hour-value` | Set the value of an owner-hour | The owner | value, reason |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `acct.hurdle` | effective_from, rate, after_tax_rate, source, read_at | `svc.acct.capital` | internal |
| `acct.declined_review` | proposal_id, reviewed_at, counterfactual_return, method, class | `svc.acct.capital` | confidential |
| `acct.owner_time` | week, activity, hours, source | `svc.acct.finops` | confidential |

## 5. Brief coverage

| The brief asks | Where |
|---|---|
| Opportunity cost as one of the twelve measures on every use of capital | Section 3.1; [72](72-Enterprise-Capital-Allocation.md) section 5.2 |
| Cash preservation and debt reduction as alternatives that compete | Row one of every comparison; debt reduction enters as a certain return at the loan's rate |
| Determine whether expected benefits justify the expense, for data, models and compute | The same test at smaller scale: [22](22-Value-of-Information.md), [31](31-Model-Routing.md) |
| Is building a competing company more economical? | The second cost: the best alternative to buying is building ([70](70-Business-Creation.md)) |
| What happens after twelve months without revenue | The platform's own test; [97](97-Failure-Scenarios.md) |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read the hurdle; review declined proposals | L1, L2 |
| Update the rate from its official source | L3 |
| Set the value of an owner-hour; change which rate is the hurdle | The owner |

No agent may lower the hurdle, shorten a comparison period or remove the
cash row from a proposal. The memo template is code, and the cash row is
not optional in it.

## 7. Cost and value

Nothing to run. The value is discipline: a platform that proposes many
things needs one line that most of them fail. The measure of this document
working is the share of proposals declined at the hurdle, which should be
high, and the result of the quarterly review of declined proposals, which
says whether the hurdle was right.

## 8. Validation

- `bp4.py check` proves the tables in section 3.2 equal their inputs.
- `a_proposal_without_a_cash_comparison_cannot_be_issued`,
  `the_hurdle_is_never_older_than_its_review_period`,
  `a_declined_proposal_is_kept_and_reviewed`,
  `owner_hours_are_required_on_every_proposal`.
- Quarterly: the counterfactual return of declined proposals, with the
  honest caveat that it is an estimate.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The hurdle becomes a ritual line nobody reads | Proposals pass by habit | The decline rate is reported; a rate near zero is itself an alert |
| Counterfactuals flatter past decisions | False confidence in the hurdle | The challenger computes them, not the proposer |
| The owner's hour is valued at zero by default | Every time-consuming use looks free | No default: ranking is blocked until `Q-44` is answered |
| Sunk cost: 1.4 million lines argue for continuing | The test is never applied to the platform | Section 3.3 is in the executive summary, not only here |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-44 | What is an hour of the owner's time worth, for the purpose of comparing uses of it? | Owner | Phase 2 |
| Q-45 | What tax rate applies to bill income and to business income, so that comparisons are after tax? | The owner's accountant (`OD-13`) | Phase 2 |
| Q-46 | By what date, and at what income, does the owner want the platform's own test applied? | Owner | Phase 1 |
