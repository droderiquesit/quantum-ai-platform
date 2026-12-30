# 66 — Private Equity Fund Investing

How the owner would judge a commitment to somebody else's fund: what the
terms take, what the record hides, and what a promise to pay later does to
the money available today. Raising money for the owner's own deal is in
[57](57-Investor-Discovery.md), the pools are in
[72](72-Enterprise-Capital-Allocation.md) and the limits in [42](42-Financial-Risk.md).

## 1. Verdict

- **Nothing is built until the owner has capital that can be out of reach for
  ten years, and asks** (Phase 22). Class `DEFER`, priority `PX`.
- **A commitment is a debt from the day it is signed.** The code already
  takes the whole unfunded balance out of free capital. Keep that rule.
- **The fund's return is not the owner's return.** In the example of section
  3.2 the fund earns 12.5% a year and the money set aside for it earns 7.6%
  [E], because it waits in bills until it is called.
- **In its first years a good fund looks like a bad one** [A]. Both show a
  loss and a manager's estimate. Neither supports a second commitment.
- **Do not build** a fund database, a benchmark, a manager scraper or an
  optimizer of commitments. No fund data is licensed and none is assumed.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Commitments, call notices, penalties, a cash-flow forecast and its lowest point | `backend/crates/libs/qip-financial/src/cashflow.rs` | IMPLEMENTED, TESTED | "The unfunded balance is a hard obligation whether or not a schedule for it exists" [V]. Simulated capital only. An agent in `qip-investment-agents` reports the open ones |
| Sizing that subtracts the whole unfunded balance and refuses when nothing is left | `deployable_capital` in `backend/crates/runtime/qip-kernel/src/platform.rs` | IMPLEMENTED, TESTED | The rule of section 3.3 |
| A commitment read back from the ledger | `backend/crates/tests/qip-acceptance/tests/private_commitment_ledger.rs` | TESTED | Draws are recorded by hand: nothing observes a real call (ADR 0153, accepted) |
| Total value and distributions over paid-in capital, as functions; management and performance fee fields | `PrivateAssetDetails` and `FundDetails` in `backend/crates/libs/qip-financial/src/extensions.rs` | IMPLEMENTED; the functions TESTED | Only tests call the functions. Nothing reads the fees, so no figure computed today is net of them [V] |
| Internal rate of return, public market equivalent, a fund's waterfall or carried interest, any fund data source | — | Absent | A search of every tracked file outside this folder finds no code for any [V] |

## 3. Design

### 3.1 One evaluation

```mermaid
flowchart TB
    ASK["The owner asks about one fund"] --> EL{"Eligible, suitable and free of restrictions? A dated yes for each"}
    EL -->|"no, or unknown"| X["Stop. Nothing is modelled"]
    EL -->|"yes"| T["Terms, each with its page"] --> CF["Net cash flows: base, late, poor"]
    CF --> M["Twelve measures, beside the other routes and bills"] --> LQ{"Every call met under stress? EL-10"}
    LQ -->|"no"| X
    LQ -->|"yes"| MEMO["Memo, challenge, then the owner at L5"]
```

The platform holds a yes, a no or an unknown, its date and who confirmed it,
never the facts behind it (`OD-03`). Unknown is no.

### 3.2 One example, followed to the end

An invented fund, in thousands of dollars at each year's end, net of fees.
100 is committed; years one to seven call 20, 25, 20, 15, 10, 5 and 5; years
four to ten pay out 5, 15, 25, 35, 40, 30 and 20. Six years are shown [E].

| Year | Called | Paid out | Stated value left | Net cash so far | Paid out over paid in | Total value over paid in | Rate of return to date |
|---|---|---|---|---|---|---|---|
| 1 | 20 | 0 | 17 | -20 | 0.00 | 0.85 | — |
| 3 | 20 | 0 | 63 | -65 | 0.00 | 0.97 | -3.1% |
| 4 | 15 | 5 | 84 | **-75** | 0.06 | 1.11 | 6.6% |
| 5 | 10 | 15 | 95 | -70 | 0.22 | 1.28 | 10.9% |
| 7 | 5 | 35 | 86 | -20 | 0.80 | 1.66 | 14.8% |
| 10 | 0 | 20 | 0 | 70 | 1.70 | 1.70 | 12.5% |

- **At year five, 1.06 of the 1.28 is the manager's estimate.** 0.22 is money.
- **The money set aside earns less.** Put 100,000 in bills at signing
  (`R-33`), pay each call from it, return each payment to it. Ten years later
  it is 208,700, or 7.6% a year. Bills alone would be 154,700.
- **Fees are certain and the return is not.** At 2% of the commitment a year
  for ten years and a fifth of the profit, both invented here, a gross result
  of 2.0 times reaches the investor as 1.48.

### 3.3 Calls across several funds and vintages

"Model liquidity requirements across multiple funds and vintage years." The
same fund, 100,000 committed in each of three years, in thousands [E].

| Year | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| Unfunded at the start | 100 | 180 | **235** | 170 | 110 | 65 |
| Called during the year | 20 | 45 | 65 | 60 | 45 | 30 |
| Paid out during the year | 0 | 0 | 0 | 5 | 20 | 45 |

A pacing model would hold 65 in year three. This design holds 235. The 170
between them is what a bad year can ask for at once (`F10`).

1. The call reserve equals the unfunded total, in bills, inside Long-term
   investment capital. Protected reserves do not count, no pool lends to
   another ([72](72-Enterprise-Capital-Allocation.md)), and an expected
   payment out never reduces it.
2. Each notice becomes a dated obligation in [41](41-Capital-Management.md),
   and `EL-10` asks whether every call is met while listed assets are down.

### 3.4 Three routes for the same money

"Evaluate whether direct business acquisition, public market investing or
private fund participation offers the most appropriate risk-adjusted
opportunity." The ranking itself is done by 72.

| Measure | Direct purchase | Public markets | A private fund |
|---|---|---|---|
| Must return, to match bills | The table of [73](73-Opportunity-Cost.md) | The bill rate, each year | Over ten years: 1.55 times if certain, 1.93 at four chances in five, 3.09 at even odds [E] |
| Worst case | The cash and the guarantee: 42,099 and 378,888 on the median deal ([55](55-Acquisition-Financing.md)) | The position | The commitment, plus a penalty if a call is missed |
| Getting out | Months to find and close with a buyer (`R-14`) | Days | About ten years [A], or a sale at a discount |
| Owner's hours | A job, or a manager's pay | Hours a month | Days a year |
| Evidence | One company's documents | A scored record; no strategy has one ([40](40-Portfolio-Management.md)) | What the manager chose to show |
| Open today? | Not before `OD-02` and `OD-04` | Paper only (`OD-08`) | Not before capital exists |

With no capital set aside and no scored record, the honest answer for all
three is "not yet", and bills win.

**No source is assumed.** Managers' cash flows and returns by vintage are
sold under licence [A], so a fund's rank among its peers is shown as unknown.
The inputs are the owner's documents, and public notices of offerings
(`R-23`), which say nothing of a fund's record [A].

**Versions.** A: one fund, judged from its documents. B: commitments and
calls across vintages. C: reporting across several funds and entities.

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.ops.fund-evaluated.v1` | `svc.ops.funds` | evaluation id, fund id, eligibility state, net measures by case, routes compared, verdict | `svc.acct.capital`, `svc.risk.challenge` |
| `evt.ops.capital-call-recorded.v1` | `svc.ops.funds` | commitment id, notice reference, amount, due date, consequence | `svc.acct.capital`, `svc.risk.enterprise` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/ops/funds` | Funds, terms and commitments | L1 | kind, vintage and state filters |
| `POST /v1/ops/funds/{id}/evaluations` | Evaluate one fund | L2 | cases; measures, comparison and gaps out |
| `POST /v1/ops/fund-commitments/{id}/flows` | Record a call, a payment out or a stated value | L5 attestation | kind, amount, date, notice reference |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `ops.fund` | id, kind, vintage, size, terms, term_sources, eligibility_state, confirmed_by_role, confirmed_at | `svc.ops.funds` | confidential |
| `ops.fund_commitment` | id, fund_id, committed, called, recallable, signed_at, approval_id | `svc.ops.funds` | confidential |
| `ops.fund_flow` | id, commitment_id, kind, amount, at, notice_ref, attested_by | `svc.ops.funds` | confidential |
| `ops.fund_evaluation` | id, fund_id, case, measure, value, source_class, computed_at | `svc.ops.funds` | confidential |

## 5. Brief coverage

"Support evaluation of investments in external funds." What each kind or
term usually means is general knowledge of the field [A].

### 5.1 The kinds of fund

| Kind | The first question | Type in the code |
|---|---|---|
| Buyout funds | How much of the return was borrowed money? | `PrivateEquityFund` |
| Growth equity | What can a minority do if there is no sale? | None |
| Venture capital | How much of the record is one company? | `VentureCapitalFund` |
| Private credit | What was lost in the last downturn, and who values the loans? | `PrivateCredit` |
| Infrastructure funds | Who sets the price the asset may charge? | `InfrastructureFund` |
| Real estate funds | What debt is on it, and when does it fall due? | `RealEstate` |
| Secondary funds | At what discount, to a value how old? | `Secondary` |
| Funds of funds | What is left after two layers of fees? | None |
| Co-investments | Why is this one being offered? | None |
| Continuation vehicles | Who set the price, with the manager on both sides? | None |
| Special situations | What if it takes twice as long? | None |

### 5.2 What is evaluated

| Item | What is read | A reason to stop |
|---|---|---|
| Fund management team | Who decides, since when, who left, what they invest of their own | The people behind the record are gone |
| Investment strategy | What they say they buy, beside what they bought | The last deals do not match the words |
| Historical performance | Every earlier fund, net, with dates | Only some are shown |
| Vintage year | Year of the first investment | Compared with funds of other years |
| Fund size | This fund beside the last | Twice the size, the same team |
| Track record | Sold deals apart from unsold ones | Most of it is unsold |
| Sector specialization | Share of the record inside the stated sector | It leaves the sector now |
| Geographic focus | Where assets, courts and currency are | Income in one currency, calls in another |
| Portfolio concentration | Number of positions, share of the largest | One position is the fund |
| Management fees | Base, rate, step-down, other charges | On the commitment to the end |
| Carried interest | Share, preferred return, catch-up, repayment if overpaid | Paid deal by deal and never repaid |
| Distribution waterfalls | The order in which cash is paid | The manager is paid before capital is back |
| Capital commitments | The owner's, against `EL-10`; the manager's own | The manager commits nothing |
| Capital call schedules | Notice days, past pace, penalty | Short notice and forfeiture |
| Liquidity constraints | Right to transfer or sell | Consent may be refused without a reason |
| Fund duration | Term, and who grants extensions | The manager alone |
| Valuation methodology | Who values, how often, who checks | The manager alone |
| Governance | Investor committee, removal, conflicts, reports | The manager cannot be removed |
| Key person risk | Named people, and what happens if one leaves | No such clause |

### 5.3 The twelve measures

| Measure | Formula | What it hides | In the code |
|---|---|---|---|
| IRR | The rate at which all flows, with today's stated value as the last, are worth zero | The money waiting outside; an early payment counts for more than it should | Absent |
| MOIC | (cash returned + value left) / cash invested | Time: 1.7 in three years and in twelve look the same. Usually quoted before fees [A] | Absent |
| TVPI | (paid out + stated value) / paid in | How much is unsold | A function, called by tests |
| DPI | Paid out / paid in | What is still to come: early on, a good fund shows zero | A function, called by tests |
| RVPI | Stated value / paid in, which is TVPI less DPI | Whose opinion the value is | Absent |
| NAV | Stated value of what is unsold, less the fund's debts | Its age and its author | A dated mark with a confidence that decays |
| Public market equivalent | (payments out grown at the index's return to today + stated value) / calls grown the same way | The choice of index, and the lack of an exit | Absent. In the example, 1.40 against bills |
| Net versus gross performance | The gross figure less the net one, on the same dates | Which of the two is on the front page | Absent. The platform shows net only |
| Unfunded commitments | Committed, less called, plus payments out that may be called back | The part that can be called back | Yes, without the last term |
| Capital call exposure | Calls due within a stated time, beside the whole unfunded total | That a pace is a guess | Yes, `demand_within` |
| Distribution forecasts | Expected payments out by date, each with a chance | They slip when they are needed most | One payment per asset |
| J-curve behavior | The lowest net cash, its year, and the year it is back to zero. In the example: -75, year four, year eight | That a smooth curve is a model | The lowest point and its date, `j_curve_trough` |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Read documents the owner supplies; model; compare | L2 | Confidential; model tiers by `OD-12` |
| Record a call, a payment or a stated value | L5 attestation | From the manager's notice |
| Commit, transfer or sell an interest; pay a call | L5 | The owner, outside the platform ([86](86-Autonomy-Authorization.md)) |
| "Verify eligibility, suitability and relevant restrictions before any proposed commitment." | The owner | Counsel or the fund's administrator confirms the first. The second is tested against limits written before the fund was seen (`EL-08`, `Q-283`). The third is read from the documents. A gap refuses |

## 7. Cost and value

A few model calls per set of documents. The value is the fund that is
declined. **Stop condition**: no capital to commit, or two funds in a row
whose managers will not give net, dated cash flows. It then stays a design.

## 8. Validation

- To write; none exists or has run. The example of section 3.2 is the first
  fixture. `an_unknown_eligibility_produces_no_proposal`,
  `only_net_figures_reach_a_fund_memo`,
  `the_call_reserve_equals_the_whole_unfunded_total`,
  `a_payment_that_may_be_called_back_stays_in_the_unfunded_total`.
- Mutation: reserve only the year's scheduled calls, and the third must fail.
- Measure: a real fund's calls and payments against the assumed pace.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| Calls arrive together in a bad year (`F10`) | Default on a commitment, or a forced sale elsewhere | The whole unfunded total held in bills |
| A small investor is shown what larger ones declined | A sample of the worse funds | The memo states how the owner came to see it |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-283 | How much money could be out of reach for ten years without changing the owner's life? | Owner | Phase 22 |
| Q-284 | Who confirms the owner's eligibility, and how often must it be confirmed again? | Counsel, or the fund's administrator | Phase 22 |
| Q-285 | Which public index is the fair comparison for each kind of fund, chosen before any record is read? | Owner, with the challenger | Phase 22 |
| Q-286 | Would licensed fund benchmarks pay for themselves over one or two evaluations? The price is unknown | Owner, on the estimate of [22](22-Value-of-Information.md) | Phase 22 |
| Q-287 | How is a fund interest reported for tax, and when do the forms arrive? | Accountant | Phase 22 |
